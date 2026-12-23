//! Whether the input is a LilyPond file, from its content only (`score import --sniff` asks
//! after the MIDI, zip and MusicXML checks found nothing; the file name is never trusted).
//!
//! LilyPond has no magic bytes, so the rule looks for what a LilyPond file is made of, at code
//! positions only (comments and strings blanked as in the guard, [`blank_inert`]): the first
//! code starts like LilyPond (`\command`, `{`, `<<`, `#(` or `name =`), and at least one
//! LilyPond command stands somewhere. RTF and LaTeX are refused by their own commands. A file
//! with no command at all (bare `{ c'4 }`, or a section file that only defines bar variables)
//! is not recognised; such a file is not importable on its own anyway. UTF-16 text is not
//! recognised either.
//!
//! Text that is not valid UTF-8 is still sniffed (bad bytes dropped), so a Latin-1 LilyPond
//! file is recognised and the import tells the user about the encoding.

use ariolos_lex::guard::blank_inert;

/// How much of the input the sniff reads.
pub const SNIFF_BYTES: usize = 1 << 20;

/// Commands of which one must stand at a code position (not followed by a letter, so
/// `\versionx` is no `\version`). The structure and the music commands any score has.
const COMMANDS: &[&str] = &[
    "version",
    "score",
    "new",
    "relative",
    "fixed",
    "absolute",
    "language",
    "header",
    "layout",
    "midi",
    "paper",
    "book",
    "bookpart",
    "include",
    "time",
    "key",
    "clef",
    "tempo",
    "transpose",
    "repeat",
    "tuplet",
    "times",
    "bar",
    "markup",
    "context",
    "lyricmode",
    "chordmode",
    "drummode",
    "set",
    "override",
    "partial",
    "grace",
];

/// True when `data` looks like a LilyPond file.
pub fn sniff(data: &[u8]) -> bool {
    let head = &data[..data.len().min(SNIFF_BYTES)];
    if head.contains(&0) {
        return false;
    }
    let text: String = head.utf8_chunks().map(|c| c.valid()).collect();
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    let code = blank_inert(text);
    let start = code
        .iter()
        .position(|c| !c.is_whitespace())
        .unwrap_or(code.len());
    if code[start..].starts_with(&['{', '\\', 'r', 't', 'f']) {
        return false;
    }
    let mut command = false;
    for i in (0..code.len()).filter(|&i| code[i] == '\\') {
        let rest = &code[i + 1..];
        if is_latex(rest) {
            return false;
        }
        command = command || COMMANDS.iter().any(|c| word_at(rest, c));
    }
    command && starts_like_lilypond(&code)
}

/// `rest` starts with `word` and no letter follows.
fn word_at(rest: &[char], word: &str) -> bool {
    let n = word.chars().count();
    rest.len() >= n
        && rest[..n].iter().copied().eq(word.chars())
        && !rest.get(n).is_some_and(char::is_ascii_alphabetic)
}

/// After a backslash: `documentclass`, `usepackage`, `begin{` or `end{` (spaces allowed
/// before the brace), which LilyPond never has and a LaTeX (or `.lytex`) file always does.
fn is_latex(rest: &[char]) -> bool {
    let starts = |w: &str| {
        let n = w.chars().count();
        rest.len() >= n && rest[..n].iter().copied().eq(w.chars())
    };
    if starts("documentclass") || starts("usepackage") {
        return true;
    }
    ["begin", "end"].iter().any(|w| {
        starts(w)
            && rest[w.len()..]
                .iter()
                .find(|c| !c.is_whitespace())
                .is_some_and(|&c| c == '{')
    })
}

/// The first code, after the comment markers the blanking keeps (`%`, `%{`, `%}`) and
/// whitespace, is `\<letter>`, `{`, `<<`, `#(` or an assignment `name =`.
fn starts_like_lilypond(code: &[char]) -> bool {
    let mut first = Vec::new();
    let mut k = 0;
    while k < code.len() && first.len() < 256 {
        match (code[k], code.get(k + 1)) {
            ('%', Some('{' | '}')) => k += 2,
            ('%', _) => k += 1,
            (c, _) if c.is_whitespace() && first.is_empty() => k += 1,
            (c, _) => {
                first.push(c);
                k += 1;
            }
        }
    }
    let mut i = match first.as_slice() {
        ['\\', c, ..] if c.is_ascii_alphabetic() => return true,
        ['{', ..] | ['<', '<', ..] | ['#', '(', ..] => return true,
        [c, ..] if c.is_ascii_alphabetic() => 1,
        _ => return false,
    };
    while first
        .get(i)
        .is_some_and(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
    {
        i += 1;
    }
    while first.get(i).is_some_and(|c| c.is_whitespace()) {
        i += 1;
    }
    first.get(i) == Some(&'=')
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    fn files(dir: &Path, keep: &dyn Fn(&Path) -> bool, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                files(&p, keep, out);
            } else if keep(&p) {
                out.push(p);
            }
        }
    }

    fn crates() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
    }

    #[test]
    fn lilypond_files_are_recognised() {
        let mut found = Vec::new();
        let ly = |p: &Path| p.extension().is_some_and(|e| e == "ly");
        files(
            &crates().join("ariolos-engrave/tests/fixtures"),
            &ly,
            &mut found,
        );
        let engraver = found.len();
        assert!(engraver > 100, "{engraver} engraver fixtures");
        let input = |p: &Path| p.file_name().is_some_and(|n| n == "in.ly");
        files(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures"),
            &input,
            &mut found,
        );
        assert!(found.len() > engraver, "the import fixtures' in.ly files");
        let missed: Vec<_> = found
            .iter()
            .filter(|p| !sniff(&std::fs::read(p).unwrap()))
            .collect();
        assert!(missed.is_empty(), "not recognised: {missed:?}");
    }

    #[test]
    fn small_lilypond_texts_are_recognised() {
        for src in [
            "\\version \"2.26.0\"\n\\score { { c'1 } }",
            "\u{feff}\\version \"2.26.0\"\n{ c'4 }",
            "#(set-global-staff-size 18)\n\\score { { c'1 } }",
            "% a comment first\n%{ and a block %}\nmel = { \\clef bass c4 }",
            "mel.1 = { c'1 }\n\\score { \\mel.1 }",
            "<< \\new Staff { c'1 } >>",
            "\\header { title = \"x\" }\r\n\\score { { c'1 } }\r\n",
        ] {
            assert!(sniff(src.as_bytes()), "{src:?}");
        }
        // Latin-1: still LilyPond, so the import can name the encoding
        assert!(sniff(
            b"\\header { title = \"Ch\xe8re\" }\n\\score { { c'1 } }"
        ));
    }

    #[test]
    fn other_files_are_not() {
        for src in [
            "hello",
            "",
            "%PDF-1.7 \\score",
            "# Notes\n\nUse `\\score { }` and \\version in LilyPond.\n",
            "\\documentclass{article}\n\\usepackage{lilypond}\n\\begin{lilypond}\n\\score { c'1 }\n\\end{lilypond}\n",
            "{\\rtf1\\ansi \\score { c'1 } \\version}",
            "{\"text\": \"\\\\version \\\"2.26.0\\\" \\\\score { c'1 }\"}",
            "<?xml version=\"1.0\"?><score-partwise><words>\\version</words></score-partwise>",
            "Some text \\score",
            // bare music has no command: a documented limit
            "{ c'4 d'4 }",
        ] {
            assert!(!sniff(src.as_bytes()), "{src:?}");
        }
        assert!(!sniff(b"\\version \"2.26.0\"\0\\score { }"));
        // UTF-16 is not recognised (a documented limit)
        let utf16: Vec<u8> = "\\version \"2.26.0\" \\score { { c'1 } }"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        assert!(!sniff(&utf16));
    }

    #[test]
    fn musicxml_and_midi_files_are_not() {
        let mut found = Vec::new();
        let musicxml = |p: &Path| p.extension().is_some_and(|e| e == "musicxml");
        files(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/musicxml"),
            &musicxml,
            &mut found,
        );
        assert!(found.len() >= 2, "{} files", found.len());
        let hits: Vec<_> = found
            .iter()
            .filter(|p| sniff(&std::fs::read(p).unwrap()))
            .collect();
        assert!(hits.is_empty(), "recognised as LilyPond: {hits:?}");
        // a MIDI file with a track name, a RIFF MIDI file and a zip (compressed MusicXML)
        let midi =
            b"MThd\0\0\0\x06\0\x01\0\x01\x01\xe0MTrk\0\0\0\x0e\0\xff\x03\x06\\score\0\xff\x2f\0";
        let riff = b"RIFF\x1a\0\0\0RMIDdata\x0e\0\0\0MThd\0\0\0\x06\0\0\0\x01\x01\xe0";
        let zip = b"PK\x03\x04\x14\0\0\0\x08\0score.musicxml \\version";
        for data in [&midi[..], &riff[..], &zip[..]] {
            assert!(!sniff(data), "{data:?}");
        }
    }

    #[test]
    fn only_the_first_mebibyte_is_read() {
        let mut big = vec![b' '; SNIFF_BYTES];
        big.extend_from_slice(b"\\version \"2.26.0\"");
        assert!(!sniff(&big));
        big[0..9].copy_from_slice(b"\\score { ");
        assert!(sniff(&big));
    }
}
