//! A file that is already strict v1 imports to itself: the engraver fixtures
//! (`crates/ariolos-engrave/tests/fixtures/m1..m4`) come back byte for byte, with an empty
//! report, engravable. Every transform must leave such a file alone.
//!
//! Nine of the 198 are not strict v1 (`NOT_STRICT`, checked in `tests/checks.rs`): they group
//! bars by stream, put `midiInstrument` on a piano's inner staves or leave it out, or put the
//! lyric variables after the assemblies. They are converted, not returned as they are.

use std::path::PathBuf;

use ariolos_lyimport::{import_ly, Options};

fn fixtures() -> Vec<PathBuf> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../ariolos-engrave/tests/fixtures");
    let mut out = Vec::new();
    for dir in ["m1", "m2", "m3", "m4"] {
        for entry in std::fs::read_dir(root.join(dir)).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|e| e == "ly") {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

/// The engraver fixtures that are not strict v1.
const NOT_STRICT: &[&str] = &[
    "3.7-lyrics-choir.ly",
    "3.7-lyrics-shared-staff.ly",
    "curves-slur-leap-signs.ly",
    "curves-slur-tie-start.ly",
    "curves-slur-voices.ly",
    "curves-tuplets-slurs.ly",
    "marks-dynamics-voices.ly",
    "marks-rest-fermata-voices.ly",
    "marks-tempo-after-rest.ly",
];

#[test]
fn engraver_fixtures_import_to_themselves() {
    let files = fixtures();
    assert_eq!(files.len(), 198, "the engraver fixtures changed in number");
    let mut failures = Vec::new();
    for path in &files {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        if NOT_STRICT.contains(&name.as_str()) {
            continue;
        }
        let src = std::fs::read_to_string(path).unwrap();
        match import_ly(&src, &Options::default()) {
            Err(e) => failures.push(format!("{name}: {e}")),
            Ok(r) => {
                if r.text != src {
                    failures.push(format!("{name}: text changed"));
                }
                if !r.report.is_empty() {
                    let codes: Vec<&str> = r.report.iter().map(|e| e.code.as_str()).collect();
                    failures.push(format!("{name}: report {codes:?}"));
                }
                if !r.engravable {
                    let codes: Vec<&str> = r.warnings.iter().map(|w| w.code.as_str()).collect();
                    failures.push(format!("{name}: not engravable {codes:?}"));
                }
                if r.stats.parts == 0 || r.stats.bars == 0 {
                    failures.push(format!("{name}: stats {:?}", r.stats));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
