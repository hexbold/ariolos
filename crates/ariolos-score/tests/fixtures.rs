//! Recorded results: small sources under `fixtures/sources` (the `*.model.json` ones are
//! hand-written models that skip the parser) and, under `fixtures/expected`, the model, print,
//! bar-local prints and parse details expected for each.

mod common;
mod parsing;

use std::path::Path;

/// Sources under `fixtures/sources`: LilyPond files and hand-written models.
const LY_SOURCES: usize = 5;
const MODEL_SOURCES: usize = 4;

#[test]
fn models_print_as_recorded() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/expected");
    let report = common::check_dir(&dir);
    println!("{}", report.summary());
    for failure in &report.failures {
        println!("FAIL {failure}");
    }
    assert_eq!(report.files, LY_SOURCES + MODEL_SOURCES);
    assert_eq!(report.ok, report.files, "every fixture is parseable");
    assert_eq!(report.schema_invalid, 0, "fixtures conform to the schema");
    assert!(report.failures.is_empty());
    assert_eq!(report.models_match, report.ok);
    assert_eq!(report.prints_match, report.ok);
    assert_eq!(report.measures_match, report.measures);
    assert_eq!(report.bars_match, report.bars);
}

#[test]
fn sources_parse_as_recorded() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/expected");
    let report = parsing::check_dir(&dir);
    println!("{}", report.summary());
    for failure in &report.failures {
        println!("FAIL {failure}");
    }
    assert_eq!(report.sources, LY_SOURCES);
    assert_eq!(report.parsed, LY_SOURCES);
    assert!(report.failures.is_empty());
    assert_eq!(report.models_match, LY_SOURCES);
    assert_eq!(report.details_match, LY_SOURCES);
    assert_eq!(report.fixpoints_match, LY_SOURCES);
    assert_eq!(report.exports_match, LY_SOURCES);
}
