//! Printer behaviour that is easiest to state directly: layout of a small score, the models
//! that cannot be printed, and bounds. `fixtures.rs` compares whole files byte for byte.

use ariolos_score::model::Score;
use ariolos_score::{print_measure, print_score, PrintError};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

fn score(v: Value) -> Score {
    Score::from_json(&v.to_string()).unwrap()
}

fn note(step: &str, octave: i32, base: u32) -> Value {
    json!({"type": "note", "pitch": {"step": step, "alter": 0, "octave": octave}, "dur": {"base": base}})
}

#[test]
fn two_streams_share_columns_and_glue_zero_length_items() {
    let s = score(json!({
        "format": "ariolos-score", "version": 1, "lilypond_version": "2.24.0",
        "head": [], "streams": ["up", "lo"], "tail": [],
        "measures": [{"label": "1", "bars": {
            "up": {"comments": [" one"], "items": [
                {"type": "clef", "value": "treble"}, note("c", 5, 4), note("d", 5, 8), note("e", 5, 8),
                {"type": "grace", "kind": "grace", "items": [note("f", 5, 16)]}, note("g", 5, 2)]},
            "lo": {"items": [note("c", 3, 2), note("g", 2, 2)]}
        }}]
    }));
    let text = print_score(&s).unwrap();
    assert_eq!(
        text,
        "\\version \"2.24.0\"\n\\language \"english\"\n\n% one\n\
         up.1 = { \\clef treble c''4 d''8 e''8 \\grace { f''16 } g''2 }\n\
         lo.1 = { c2                          g,2                   }\n"
    );
    // The bar-local print is the same block that sits inside the score.
    let block = print_measure(&s.measures[0], &s.streams).unwrap();
    assert!(text.contains(&block));
    // One stream alone: no padding against the other.
    let one = print_measure(&s.measures[0], &["lo".to_string()]).unwrap();
    assert_eq!(one, "lo.1 = { c2 g,2 }");
}

#[test]
fn printing_errors_have_stable_codes() {
    let text = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sources/errors.model.json"),
    )
    .unwrap();
    let s = Score::from_json(&text).unwrap();
    let by_label = |label: &str| {
        let m = s.measures.iter().find(|m| m.label == label).unwrap();
        print_measure(m, &s.streams)
    };
    assert_eq!(by_label("1").unwrap(), "a.1 = { c'1 }");
    assert_eq!(by_label("2"), Err(PrintError::EmptyMeasure));
    assert_eq!(by_label("3"), Err(PrintError::MissingPitch));
    assert_eq!(by_label("4"), Err(PrintError::MissingBpm));
    assert_eq!(by_label("5"), Err(PrintError::MissingPitch));
    assert_eq!(by_label("6"), Err(PrintError::NotOneLine));
    assert_eq!(by_label("7"), Err(PrintError::NotOneLine));
    assert_eq!(print_score(&s), Err(PrintError::EmptyMeasure));
    assert_eq!(PrintError::Overflow.code(), "print_overflow");
    assert_eq!(PrintError::NotOneLine.code(), "print_not_one_line");
}

#[test]
fn lengths_beyond_exact_arithmetic_are_an_error_not_a_wrong_answer() {
    // Four coprime scale denominators near 2^32 push the common denominator past i128.
    let scaled = |d: u64| {
        json!({"type": "note", "pitch": {"step": "c", "alter": 0, "octave": 4},
        "dur": {"base": 128, "scale": [1, d]}})
    };
    let s = score(json!({
        "format": "ariolos-score", "version": 1, "lilypond_version": null, "head": [], "tail": [],
        "streams": ["a"], "measures": [{"label": "1", "bars": {"a": {"items": [
            scaled(4294967291), scaled(4294967279), scaled(4294967231), scaled(4294967197),
            scaled(4294967189)]}}}]
    }));
    assert_eq!(print_score(&s), Err(PrintError::Overflow));
}

#[test]
fn deep_nesting_within_the_json_limit_prints_without_overflowing_the_stack() {
    let mut inner = json!({"type": "seq", "items": [note("c", 4, 1)]});
    for _ in 0..55 {
        inner = json!({"type": "seq", "items": [inner]});
    }
    let v = json!({
        "format": "ariolos-score", "version": 1, "lilypond_version": null, "head": [],
        "streams": [], "measures": [], "tail": [{"type": "assign", "name": "deep", "value": inner}]
    });
    let s = score(v.clone());
    let text = print_score(&s).unwrap();
    assert!(text.starts_with("\\language \"english\"\n\ndeep = {\n"));
    assert!(text.contains("c'1"));
    // One more level than serde_json accepts is refused, not a crash.
    let mut too_deep = v["tail"][0]["value"].clone();
    for _ in 0..40 {
        too_deep = json!({"type": "seq", "items": [too_deep]});
    }
    let mut v2 = v;
    v2["tail"][0]["value"] = too_deep;
    assert_eq!(
        Score::from_json(&v2.to_string()).unwrap_err().code(),
        "invalid_model"
    );
}
