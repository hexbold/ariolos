//! LilyPond import: a LilyPond file to strict Ariolos notation
//! (`docs/notation.md`, strict v1), with a report of every change.
//!
//! The import only makes known rewrites and refuses what it cannot place, with a code. Its gate
//! is the self-check at the end: the result must be strict ([`strict`]) and must mean and sound
//! the same as the original ([`meaning`]); anything else is refused. The converter never runs
//! LilyPond (only the tests do).
//!
//! Pipeline, one function per stage, so each stage can be built and tested alone:
//! [`guard`] -> [`read`] -> [`transforms`] in order -> [`emit`] -> [`strict::check`] ->
//! [`meaning::check`] -> the reply ([`report::facts`], [`json`]).
//!
//! Before the guard, a carriage return without a line feed fails the import as `bad_file`
//! (LilyPond ends a `%` comment there, our reader does not); after the read, music that would
//! hold more than `transforms::unfold::MAX_WRITTEN` items written out fails as `too_large`.
//!
//! A file no stage changes is returned as it came in, byte for byte (less a leading byte order
//! mark, reported as `ly.bom`): the printer would only reformat it, and an unchanged text needs
//! no meaning check. See README.md for the command line contract, the transforms, the checks
//! and the codes.

#![forbid(unsafe_code)]

pub mod emit;
pub mod explain;
pub mod guard;
pub mod ir;
pub mod json;
pub mod meaning;
pub mod read;
pub mod report;
pub mod smf;
pub mod sniff;
pub mod strict;
pub mod transforms;

use std::collections::BTreeMap;
use std::fmt;

use ariolos_import::{catch, FailureCode, ImportFailure, PartInfo, ReportEntry, Stats, Q};
use ariolos_score::Score;

pub use report::Issue;

/// Largest input: what the score parser reads (`ariolos_score::parser::MAX_SOURCE_BYTES`).
pub const MAX_INPUT_BYTES: usize = ariolos_score::parser::MAX_SOURCE_BYTES;
/// Most refusals a reply lists (the first ones found).
pub const MAX_REFUSALS: usize = 20;
/// `\version` of a converted file.
pub const LILYPOND_VERSION: &str = "2.26.0";

/// What the import takes besides the text.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Options {
    /// Title when the file states none (`--title`).
    pub title: Option<String>,
}

/// A converted file and what the reply says about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LyImport {
    /// Strict Ariolos notation: the input itself when no stage changed it, else the printed
    /// model (print, parse, print again: a fixpoint).
    pub text: String,
    /// The model of `text` (`parse_detailed`).
    pub score: Score,
    /// The header's title, else [`Options::title`].
    pub title: Option<String>,
    /// The changes, `ly.*` codes. Empty when `text` is the input (`ly.bom` alone when only a
    /// byte order mark was removed).
    pub report: Vec<ReportEntry>,
    /// Non-blocking warnings for the converted score (see report::WARNING_CODES).
    pub warnings: Vec<Issue>,
    /// Parts, staff names and bar starts in the shapes of the MusicXML import.
    pub parts: Vec<PartInfo>,
    /// Staff context name -> part id.
    pub staff_parts: BTreeMap<String, String>,
    /// (bar label, start in whole notes) per measure.
    pub bar_starts: Vec<(String, Q)>,
    pub stats: Stats,
    /// Kept for wire compatibility. Every successful import passes the strict
    /// check and the engraver front, so this is always true.
    pub engravable: bool,
}

/// Why there is no result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LyError {
    /// The input cannot be read as a LilyPond file at all (`bad_file`, `too_large`, `empty`),
    /// or the importer failed (`internal`): exit 2, one stderr line.
    Failed(ImportFailure),
    /// A LilyPond file the import cannot convert while keeping its meaning: exit 3, the codes
    /// and places (at most [`MAX_REFUSALS`]). Never empty.
    Refused(Vec<Issue>),
}

impl From<ImportFailure> for LyError {
    fn from(f: ImportFailure) -> LyError {
        LyError::Failed(f)
    }
}

impl From<Issue> for LyError {
    fn from(i: Issue) -> LyError {
        LyError::Refused(vec![i])
    }
}

impl From<Vec<Issue>> for LyError {
    fn from(v: Vec<Issue>) -> LyError {
        debug_assert!(!v.is_empty(), "a refusal names at least one issue");
        LyError::Refused(v)
    }
}

impl fmt::Display for LyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LyError::Failed(e) => fmt::Display::fmt(e, f),
            LyError::Refused(v) => {
                let codes: Vec<&str> = v.iter().map(|i| i.code.as_str()).collect();
                write!(f, "refused: {}", codes.join(", "))
            }
        }
    }
}

impl std::error::Error for LyError {}

/// Imports raw bytes: at most [`MAX_INPUT_BYTES`], UTF-8 text, not blank. The command line's
/// entry point.
pub fn import_ly_bytes(data: &[u8], opts: &Options) -> Result<LyImport, LyError> {
    if data.len() > MAX_INPUT_BYTES {
        return Err(ImportFailure::new(FailureCode::TooLarge, "the file is too large").into());
    }
    let Ok(text) = std::str::from_utf8(data) else {
        return Err(ImportFailure::new(FailureCode::BadFile, "the file is not UTF-8").into());
    };
    import_ly(text, opts)
}

/// Imports LilyPond text. A panic (a bug) is `internal`, never a crash.
pub fn import_ly(source: &str, opts: &Options) -> Result<LyImport, LyError> {
    let result = catch(|| Ok(run(source, opts)));
    match result {
        Ok(Ok(done)) => Ok(done),
        Ok(Err(LyError::Refused(mut v))) => {
            v.truncate(MAX_REFUSALS);
            Err(LyError::Refused(v))
        }
        Ok(Err(e)) => Err(e),
        Err(failure) => Err(LyError::Failed(failure)),
    }
}

/// The pipeline.
fn run(source: &str, opts: &Options) -> Result<LyImport, LyError> {
    // A UTF-8 byte order mark, which some editors write: LilyPond skips it, the strict check
    // would refuse it as text before `\version`. Lines stay as they are.
    let (source, bom) = match source.strip_prefix('\u{feff}') {
        Some(rest) => (rest, true),
        None => (source, false),
    };
    if source.len() > MAX_INPUT_BYTES {
        return Err(ImportFailure::new(FailureCode::TooLarge, "the file is too large").into());
    }
    if source.contains('\0') {
        return Err(
            ImportFailure::new(FailureCode::BadFile, "the file is not LilyPond text").into(),
        );
    }
    if source.trim().is_empty() {
        return Err(ImportFailure::new(FailureCode::Empty, "the file is empty").into());
    }
    // A carriage return without a line feed ends a line comment for LilyPond 2.26, but not
    // for our reader, which would read the code after it as comment text.
    if source
        .match_indices('\r')
        .any(|(i, _)| !source[i + 1..].starts_with('\n'))
    {
        return Err(ImportFailure::new(
            FailureCode::BadFile,
            "the file has a carriage return without a line feed",
        )
        .into());
    }
    // File-level rewrites whose meaning is known (page size, note-name includes, part books, a
    // printed and a played score), then `\relative` and `\fixed` music that uses a variable's
    // notes written out as LilyPond reads it. Both keep the lines; the import reads that text,
    // and the meaning check compares the result with it.
    let rewritten = guard::rewrite(source);
    let source = rewritten.as_ref().map_or(source, |r| r.text.as_str());
    guard::check(source)?;
    let expanded = read::expand_references(source);
    let source = expanded.as_ref().map_or(source, |e| e.text.as_str());
    let mut doc = read::read(source, opts)?;
    if let Some(r) = &rewritten {
        doc.print_names = r.print_names.clone();
    }
    // Before anything writes the music out (the original's interpretation first).
    if transforms::unfold::written_size(&doc.score) > transforms::unfold::MAX_WRITTEN {
        return Err(ImportFailure::new(
            FailureCode::TooLarge,
            "the music written out is too large",
        )
        .into());
    }
    if let Some(e) = &expanded {
        e.report(&mut doc.report);
    }
    let as_read = doc.score.clone();
    if let Err(e) = transforms::run(&mut doc) {
        return Err(match e {
            LyError::Refused(mut v) => {
                made_lines(&doc, &mut v);
                transforms::visit::fill_lines(source, &mut v);
                LyError::Refused(v)
            }
            other => other,
        });
    }
    // After the transforms: `layout` lists its direction commands first in `ly.layout_removed`.
    if let Some(r) = &rewritten {
        r.report(&mut doc.report);
    }
    // Every transform reports what it changes; the model comparison keeps a forgotten report
    // from returning the input for a changed model.
    let unchanged = doc.report.is_empty() && doc.score == as_read;
    drop(as_read);
    let out = emit::emit(&doc, unchanged)?;
    let verdict = strict::check(&out.text, &out.parsed);
    if !verdict.errors.is_empty() {
        let mut errors = verdict.errors;
        // Refusals name lines of the input: a converted text's lines are found again by
        // place in the input (a place the input does not have keeps no line).
        if !unchanged {
            for e in &mut errors {
                e.line = None;
            }
        }
        // An unchanged input keeps the lines the check found; an error found without one (the
        // engraver front's) gets its place's line too.
        made_lines(&doc, &mut errors);
        transforms::visit::fill_lines(source, &mut errors);
        errors.sort_by_key(|i| i.line.unwrap_or(u32::MAX));
        return Err(errors.into());
    }
    // The input itself means and sounds the same by construction.
    if !unchanged {
        if let Err(e) = meaning::check(&doc, &out.text) {
            return Err(match e {
                LyError::Refused(mut v) => {
                    made_lines(&doc, &mut v);
                    transforms::visit::fill_lines(source, &mut v);
                    LyError::Refused(v)
                }
                other => other,
            });
        }
    }
    let facts = report::facts(&out)?;
    // After `unchanged` was decided: the text without the mark is the input as LilyPond reads it.
    if bom {
        doc.report.add("ly.bom", None, None);
    }
    let report = doc.report.entries();
    let emit::Emitted { text, parsed } = out;
    Ok(LyImport {
        text,
        score: parsed.score,
        title: facts.title.or_else(|| opts.title.clone()),
        report,
        warnings: verdict.warnings,
        parts: facts.parts,
        staff_parts: facts.staff_parts,
        bar_starts: facts.bar_starts,
        stats: facts.stats,
        engravable: verdict.engravable,
    })
}

/// Gives a refusal at a place a transform made (a bar cut from inline music, a new assembly)
/// the source line that place's music came from ([`ir::Doc::made_lines`]).
fn made_lines(doc: &ir::Doc<'_>, issues: &mut [Issue]) {
    for i in issues.iter_mut().filter(|i| i.line.is_none()) {
        let at = i.at.as_deref().map(|a| a.split(':').next().unwrap_or(a));
        if let Some(&l) = at.and_then(|a| doc.made_lines.get(a)) {
            i.line = Some(l);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STRICT: &str = "\\version \"2.26.0\"\n\\language \"english\"\n\\header { tagline = ##f }\nmel.1 = { c'1 }\nmel = { \\clef treble \\key c \\major \\time 4/4 \\mel.1 | }\n\\score { \\new Staff \\with { midiInstrument = \"flute\" } \\mel \\layout {} \\midi {} }\n";

    fn codes(r: &LyImport) -> Vec<&str> {
        r.report.iter().map(|e| e.code.as_str()).collect()
    }

    #[test]
    fn version_details_never_echo_free_text() {
        for version in ["2.24.0", "2.24 old draft", "2\nextra"] {
            let input = STRICT.replace("2.26.0", version);
            let result = import_ly(&input, &Options::default()).unwrap();
            assert_eq!(codes(&result), ["ly.version"]);
            let expected = if version == "2.24.0" { vec![version] } else { vec![] };
            assert_eq!(result.report[0].details, expected);
            assert!(result.text.starts_with("\\version \"2.26.0\""));
        }
    }

    #[test]
    fn a_byte_order_mark_is_removed_and_reported() {
        let plain = import_ly(STRICT, &Options::default()).unwrap();
        assert!(plain.report.is_empty());
        let marked = import_ly(&format!("\u{feff}{STRICT}"), &Options::default()).unwrap();
        // the strict text itself, only the mark removed
        assert_eq!(marked.text, STRICT);
        assert_eq!(codes(&marked), ["ly.bom"]);
        assert_eq!(marked.report[0].count, 1);
        // with other changes, the mark is one more entry
        let old = STRICT.replace("2.26.0", "2.24.0");
        let both = import_ly(&format!("\u{feff}{old}"), &Options::default()).unwrap();
        assert_eq!(codes(&both), ["ly.bom", "ly.version"]);
        assert!(!both.text.starts_with('\u{feff}'));
        let bytes = import_ly_bytes(format!("\u{feff}{STRICT}").as_bytes(), &Options::default());
        assert_eq!(bytes.unwrap().text, STRICT);
        // a converted file with comments: the same text as without the mark, every comment
        // line once
        let src = "% head\n\\version \"2.24.0\"\n\\language \"deutsch\"\n\\header { title = \"T\" tagline = ##f }\n% bar 1\nmel.1 = { c'4 d' e' fis' } % end\nmel = { \\clef treble \\key c \\major \\time 4/4 \\mel.1 | }\n\\score { \\new Staff \\with { midiInstrument = \"flute\" } \\mel \\layout {} \\midi {} }\n";
        let plain = import_ly(src, &Options::default()).unwrap();
        let marked = import_ly(&format!("\u{feff}{src}"), &Options::default()).unwrap();
        assert_eq!(marked.text, plain.text);
        let mut with_mark = codes(&marked);
        with_mark.retain(|c| *c != "ly.bom");
        assert_eq!(with_mark, codes(&plain));
        assert_eq!(codes(&marked).len(), codes(&plain).len() + 1);
        for comment in ["% head", "% bar 1", "% end"] {
            assert_eq!(marked.text.matches(comment).count(), 1, "{comment}");
        }
    }

    #[test]
    fn a_byte_order_mark_keeps_lines_and_only_one_is_removed() {
        let refused = import_ly(
            "\u{feff}\\version \"2.26.0\"\nx = #(display 1)\n",
            &Options::default(),
        );
        let Err(LyError::Refused(v)) = refused else {
            panic!("{refused:?}");
        };
        assert_eq!((v[0].code.as_str(), v[0].line), ("scheme", Some(2)));
        let Err(LyError::Failed(f)) = import_ly("\u{feff}\n ", &Options::default()) else {
            panic!("a mark alone is an empty file");
        };
        assert_eq!(f.code, FailureCode::Empty);
        assert!(import_ly(&format!("\u{feff}\u{feff}{STRICT}"), &Options::default()).is_err());
    }

    #[test]
    fn a_carriage_return_without_a_line_feed_is_a_bad_file() {
        // LilyPond ends the comment at the carriage return and plays d'2; our reader would not
        let src = STRICT.replace("mel.1 = { c'1 }", "mel.1 = { c'2 % note\r d'2 }");
        let Err(LyError::Failed(f)) = import_ly(&src, &Options::default()) else {
            panic!("a lone carriage return is refused");
        };
        assert_eq!(f.code, FailureCode::BadFile);
        let hidden = STRICT.replace("\\header", "% note\r#(display 1)\n\\header");
        assert!(matches!(
            import_ly(&hidden, &Options::default()),
            Err(LyError::Failed(_))
        ));
        // Windows line ends are read as they are
        let crlf = STRICT.replace('\n', "\r\n");
        assert!(import_ly(&crlf, &Options::default()).is_ok());
    }
}
