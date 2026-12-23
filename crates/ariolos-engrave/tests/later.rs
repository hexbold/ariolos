//! The known gaps kept as construct files, `tests/fixtures/m4/later-*.ly`: edge cases that are
//! not fixed yet (README, "Known gaps"). Each file says what is wrong in it.
//! This test only holds that they engrave: the
//! engraver refuses none of them and draws every one as pages and as the endless strip.
//! When a gap is closed, rename its file, give it a rule test and take its README line out.

use std::path::PathBuf;

use ariolos_engrave::engrave;
use ariolos_engrave::layout::Options;

/// The files, each with a `% Known gap:` line that says what is wrong in it.
const LATER: [&str; 1] = [
    "later-long-beat-beside-sixteenths",
];

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/m4")
}

#[test]
fn the_list_names_every_later_fixture() {
    let mut found: Vec<String> = std::fs::read_dir(dir())
        .unwrap()
        .filter_map(|e| e.unwrap().file_name().into_string().ok())
        .filter_map(|n| n.strip_suffix(".ly").filter(|s| s.starts_with("later-")).map(str::to_string))
        .collect();
    found.sort();
    let mut listed: Vec<String> = LATER.iter().map(|name| name.to_string()).collect();
    listed.sort();
    assert_eq!(found, listed);
}

#[test]
fn every_later_fixture_states_its_gap() {
    for name in LATER {
        let src = std::fs::read_to_string(dir().join(format!("{name}.ly"))).unwrap();
        assert!(src.contains("% Known gap: "), "{name}: no known-gap line");
    }
}

#[test]
fn every_later_fixture_engraves_in_both_views() {
    for name in LATER {
        let src = std::fs::read_to_string(dir().join(format!("{name}.ly"))).unwrap();
        for (view, opts) in [("pages", Options::default()), ("strip", Options::endless())] {
            let (eng, warnings) = engrave(&src, &opts).unwrap_or_else(|e| panic!("{name} ({view}): {e}"));
            assert!(warnings.is_empty(), "{name} ({view}): {warnings:?}");
            assert!(!eng.pages.is_empty(), "{name} ({view}): no page");
            let items: usize = eng.pages.iter().flat_map(|p| &p.systems).map(|s| s.items.len()).sum();
            assert!(items > 0, "{name} ({view}): nothing drawn");
            assert!(eng.warnings.is_empty(), "{name} ({view}): {:?}", eng.warnings);
        }
    }
}
