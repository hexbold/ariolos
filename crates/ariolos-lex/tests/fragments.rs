//! Fragments: a text lexed alone gives the tokens it has inside a file, when the lexer is
//! told the mode and the language the file has reached there.

mod support;

use ariolos_lex::{tokenize, tokenize_in, Kind as K, Language, Mode, Start, Token};
use support::file;

/// Asserts that `text`, lexed alone from `start`, has the tokens it has in the file
/// `before + text + after`, with every offset moved by the length of `before`.
#[track_caller]
fn same_inside(start: Start, text: &str, before: &str, after: &str) {
    let alone = tokenize_in(text, start);
    assert!(!alone.is_empty(), "{text:?}");
    let source = format!("{before}{text}{after}");
    let inside: Vec<Token> = tokenize(&source)
        .into_iter()
        .filter(|t| t.byte >= before.len() && t.byte_end() <= before.len() + text.len())
        .collect();
    assert_eq!(alone.len(), inside.len(), "{text:?}");
    let chars = before.chars().count();
    for (index, (a, b)) in alone.iter().zip(&inside).enumerate() {
        assert_eq!(
            (a.kind, a.mode, &a.text),
            (b.kind, b.mode, &b.text),
            "{text:?}"
        );
        assert_eq!(
            (a.start + chars, a.end + chars, a.byte + before.len()),
            (b.start, b.end, b.byte)
        );
        // The first token's flags describe the whitespace before the fragment.
        if index > 0 {
            assert_eq!(
                (a.space, a.nl, a.blank),
                (b.space, b.nl, b.blank),
                "{text:?}"
            );
        }
    }
}

fn start(mode: Mode) -> Start {
    Start {
        mode,
        language: Language::DEFAULT,
    }
}

#[test]
fn the_text_of_a_group_alone_has_the_tokens_it_has_in_its_file() {
    same_inside(
        start(Mode::Note),
        "c'4 <e g>8-. r\n\\mf d=' 2*3",
        "{ ",
        " }",
    );
    same_inside(
        start(Mode::Chord),
        "c1:m7 d2/fis g:sus4 c/g2",
        "\\chordmode { ",
        " }",
    );
    same_inside(start(Mode::Chord), "c1:m7 d2/fis", "x = \\chords {", "}");
    same_inside(
        start(Mode::Drum),
        "bd4 <sn hh>8 toms 4",
        "\\drummode { ",
        " }",
    );
    same_inside(
        start(Mode::Figure),
        "<6 4+>4 <_!>2 r q8 <<6>>",
        "\\figuremode { ",
        " }",
    );
    same_inside(
        start(Mode::Lyric),
        "la -- la __ _ \"x\"4 \\markup { y } é2",
        "\\lyricmode { ",
        " }",
    );
    same_inside(start(Mode::Lyric), "c r4 s", "\\addlyrics { ", " }");
    same_inside(
        start(Mode::Paper),
        "indent = 2\\cm x = -1.5 c = q",
        "\\paper { ",
        " }",
    );
    same_inside(
        start(Mode::Block),
        "title = \"x\" c = 3 \\markup \\bold y",
        "\\header { ",
        " }",
    );
    same_inside(
        start(Mode::Block),
        "m = { c4 } \\score { \\m }",
        "% é\n",
        "\n",
    );
}

#[test]
fn a_fragment_with_groups_of_its_own() {
    same_inside(
        start(Mode::Note),
        "c << { d } \\\\ { e } >> \\drummode { bd } f",
        "{ ",
        " }",
    );
    same_inside(
        start(Mode::Lyric),
        "a { b } \\notemode { c } d",
        "\\lyricmode { ",
        " }",
    );
}

#[test]
fn a_fragment_needs_the_language_of_its_file() {
    let english = Language::named("english").expect("english");
    let german = Language::named("deutsch").expect("deutsch");
    same_inside(
        Start {
            mode: Mode::Note,
            language: english,
        },
        "cs'4 bf e-flat",
        "\\language \"english\" { ",
        " }",
    );
    same_inside(
        Start {
            mode: Mode::Chord,
            language: german,
        },
        "h1:m b",
        "\\include \"deutsch.ly\" \\chordmode { ",
        " }",
    );
}

#[test]
fn music_without_braces_needs_note_mode() {
    // At block level the word before `=` is the name of an assignment.
    let block = tokenize_in("c = 4", start(Mode::Block));
    assert_eq!(
        support::pairs(&block),
        [(K::Word, "c"), (K::Equals, "="), (K::Number, "4")]
    );
    let note = tokenize_in("c = 4", start(Mode::Note));
    assert_eq!(
        support::pairs(&note),
        [(K::Note, "c"), (K::OctaveCheck, "="), (K::Duration, "4")]
    );
    assert!(note.iter().all(|t| t.mode == Mode::Note));
}

#[test]
fn a_verse_in_its_wrapper() {
    let tokens = tokenize("\\lyricmode { la -- la }");
    assert_eq!(Mode::entered_by(&tokens[0].text), Some(Mode::Lyric));
    assert_eq!(
        (tokens[1].kind, tokens[1].mode),
        (K::BraceOpen, Mode::Lyric)
    );
    let last = tokens.last().expect("tokens");
    assert_eq!((last.kind, last.mode), (K::BraceClose, Mode::Lyric));
    assert_eq!(
        support::pairs(&tokens[2..tokens.len() - 1]),
        [
            (K::Syllable, "la"),
            (K::LyricHyphen, "--"),
            (K::Syllable, "la")
        ]
    );
}

#[test]
fn verse_commands_lexed_bare_are_read_at_block_level() {
    file(
        "\\set stanza = \"1.\"",
        &[
            (K::Command, "\\set"),
            (K::Word, "stanza"),
            (K::Equals, "="),
            (K::String, "\"1.\""),
        ],
    );
    file(
        "\\override LyricText.font-shape = #'italic",
        &[
            (K::Command, "\\override"),
            (K::Word, "LyricText"),
            (K::Dot, "."),
            (K::Word, "font-shape"),
            (K::Equals, "="),
            (K::Scheme, "#'italic"),
        ],
    );
}

#[test]
fn every_closer_carries_the_mode_of_its_opener() {
    let source = "\\header { title = \"x\" }\n\
                  m = { c << { d } \\\\ { e } >> }\n\
                  \\score { << \\new Staff { \\m } \\new Lyrics \\lyricsto \"v\" { a } \
                  \\drums { bd } >> \\layout { \\context { \\Staff } } }";
    let mut open: Vec<(K, Mode)> = Vec::new();
    let mut pairs = 0;
    for token in tokenize(source) {
        match token.kind {
            K::BraceOpen | K::SimOpen => open.push((token.kind, token.mode)),
            K::BraceClose | K::SimClose => {
                let (kind, mode) = open.pop().expect("an opener");
                assert_eq!(kind == K::BraceOpen, token.kind == K::BraceClose);
                assert_eq!(mode, token.mode, "{token:?}");
                pairs += 1;
            }
            _ => {}
        }
    }
    assert!(open.is_empty());
    assert_eq!(pairs, 12);
}

#[test]
fn a_block_brace_is_told_from_a_music_brace_by_its_mode() {
    let tokens = tokenize("\\score { \\new Staff { c } }");
    let braces: Vec<bool> = tokens
        .iter()
        .filter(|t| t.kind == K::BraceOpen)
        .map(|t| t.mode.is_block())
        .collect();
    assert_eq!(braces, [true, false]);
}
