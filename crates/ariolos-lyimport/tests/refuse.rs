//! The refusal and failure paths: what the guard and the read stage refuse, with codes and lines
//! and never the file's text, and the readings the report names.

use ariolos_import::FailureCode;
use ariolos_lyimport::{import_ly, import_ly_bytes, LyError, Options};

fn refused(src: &str) -> Vec<(String, Option<u32>, Option<String>)> {
    match import_ly(src, &Options::default()) {
        Err(LyError::Refused(v)) => v.into_iter().map(|i| (i.code, i.line, i.at)).collect(),
        other => panic!("not refused: {other:?}"),
    }
}

fn failed(data: &[u8]) -> FailureCode {
    match import_ly_bytes(data, &Options::default()) {
        Err(LyError::Failed(f)) => f.code,
        other => panic!("not failed: {other:?}"),
    }
}

const HEAD: &str = "\\version \"2.26.0\"\n\\language \"english\"\n";

#[test]
fn scheme_is_refused_by_line_without_echo() {
    let src = format!("{HEAD}\\header {{ title = \"x\" tagline = ##f }}\nmel.1 = {{ c'1 }}\nsecret = #(system \"rm\")\nmel = {{ \\mel.1 | }}\n\\score {{ \\new Staff \\mel \\layout {{}} \\midi {{}} }}\n");
    assert_eq!(refused(&src), [("scheme".to_string(), Some(5), None)]);
}

#[test]
fn a_file_without_score_is_refused() {
    let src = format!("{HEAD}mel.1 = {{ c'1 }}\nmel = {{ \\mel.1 | }}\n");
    assert_eq!(refused(&src), [("no_score".to_string(), None, None)]);
}

#[test]
fn file_constructs_are_refused() {
    let src = format!(
        "{HEAD}\\include \"articulate.ly\"\n\\score {{ {{ c'1 }} }}\n\\score {{ {{ d'1 }} }}\n"
    );
    assert_eq!(
        refused(&src),
        [
            ("include".to_string(), Some(3), None),
            ("scores".to_string(), Some(5), None),
        ]
    );
}

#[test]
fn a_text_only_bar_is_refused_at_its_place() {
    // `\alternative` inside a bar keeps it text-only
    let src = format!(
        "{HEAD}mel.1 = {{ \\repeat volta 2 {{ c'2 d'2 }} \\alternative {{ {{ e'1 }} {{ f'1 }} }} }}\nmel = {{ \\mel.1 | }}\n\\score {{ \\new Staff \\mel }}\n"
    );
    assert_eq!(
        refused(&src),
        [("text_only".to_string(), Some(3), Some("mel.1".to_string()))]
    );
}

#[test]
fn unreadable_input_fails_with_stable_codes() {
    assert_eq!(failed(b"\\score { \xff }"), FailureCode::BadFile);
    assert_eq!(failed(b"  \n\t"), FailureCode::Empty);
    assert_eq!(
        failed(&vec![b' '; ariolos_lyimport::MAX_INPUT_BYTES + 1]),
        FailureCode::TooLarge
    );
    assert_eq!(failed(b"\\score { c'1 }\0"), FailureCode::BadFile);
}

#[test]
fn deutsch_and_relative_read_and_are_reported() {
    // The read stage alone: inline music like this is refused later (not strict v1).
    let src = "\\version \"2.24.0\"\n\\language \"deutsch\"\n\\header { title = \"Lied\" tagline = ##f }\nmel = \\relative c'' { \\time 2/4 cis4 h4 | es2 | }\n\\score { \\new Staff \\mel \\layout { } \\midi { } }\n";
    let doc = ariolos_lyimport::read::read(src, &Options::default()).unwrap();
    let report = doc.report.entries();
    let codes: Vec<&str> = report.iter().map(|e| e.code.as_str()).collect();
    assert_eq!(codes, ["ly.absolute", "ly.language"]);
    let text = ariolos_score::print_score(&doc.score).unwrap();
    assert!(text.contains("\\language \"english\""), "{text}");
    assert!(text.contains("cs''4 b'4"), "{text}");
    assert!(text.contains("ef''2"), "{text}");
}

#[test]
fn a_deutsch_barwise_file_imports_checked() {
    let src = "\\version \"2.26.0\"\n\\language \"deutsch\"\n\\header { title = \"Lied\" tagline = ##f }\nmel.1 = { cis''4 h'4 }\nmel.2 = { es''2 }\nmel = {\n  \\clef treble \\key c \\major \\time 2/4\n  \\mel.1 | \\mel.2 | \\bar \"|.\"\n}\n\\score {\n  \\new Staff \\with { midiInstrument = \"flute\" } \\mel\n  \\layout {}\n  \\midi {}\n}\n";
    let r = import_ly(
        src,
        &Options {
            title: Some("Fallback".into()),
        },
    )
    .unwrap();
    let codes: Vec<&str> = r.report.iter().map(|e| e.code.as_str()).collect();
    assert_eq!(codes, ["ly.language"]);
    assert!(r.text.contains("\\language \"english\""), "{}", r.text);
    assert!(r.text.contains("cs''4 b'4"), "{}", r.text);
    assert_eq!(r.title.as_deref(), Some("Lied"));
    assert_eq!(r.stats.notes, 3);
    assert_eq!(r.bar_starts.len(), 2);
    assert!(r.engravable);
}

#[test]
fn the_strict_check_of_a_text_as_written_still_refuses_what_the_import_rewrites() {
    // `guard::rewrite` belongs to the import: a text checked as written (`ariolos score check
    // --ly`) keeps every guard refusal.
    let src = "\\version \"2.26.0\"\n\\language \"english\"\n\\include \"english.ly\"\n#(set-global-staff-size 18)\n\\header { tagline = ##f }\nmel.1 = { c'1 }\nmel = { \\clef treble \\key c \\major \\time 4/4 \\mel.1 | }\n\\score { \\new Staff \\with { midiInstrument = \"flute\" } \\mel \\layout {} }\n\\score { \\new Staff \\with { midiInstrument = \"flute\" } \\mel \\midi {} }\n";
    let v = ariolos_lyimport::strict::check_source(src).unwrap();
    let codes: Vec<&str> = v.errors.iter().map(|i| i.code.as_str()).collect();
    for code in ["include", "scheme", "scores"] {
        assert!(codes.contains(&code), "{code}: {codes:?}");
    }
    // the import's rewrite makes the same text importable
    let r = ariolos_lyimport::guard::rewrite(src).expect("rewritten");
    assert!(
        ariolos_lyimport::guard::check(&r.text).is_ok(),
        "{}",
        r.text
    );
    let codes: Vec<String> = r.entries().into_iter().map(|e| e.code).collect();
    assert_eq!(
        codes,
        [
            "ly.include_language",
            "ly.layout_removed",
            "ly.scores_merged"
        ]
    );
    // and the import runs it first
    let imported =
        ariolos_lyimport::import_ly(src, &ariolos_lyimport::Options::default()).expect("imported");
    for code in [
        "ly.include_language",
        "ly.layout_removed",
        "ly.scores_merged",
    ] {
        assert!(imported.report.iter().any(|e| e.code == code), "{code}");
    }
}
