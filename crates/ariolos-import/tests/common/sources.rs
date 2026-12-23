//! The LilyPond sources of the round-trip tests (`tests/fixtures/ly`): one notation construct
//! each, a few bars. LilyPond's MIDI of every source is stored beside it.

use std::path::PathBuf;

fn dir() -> PathBuf {
    super::fixture_dir().join("ly")
}

/// The names of all sources, sorted.
pub fn names() -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(dir())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "ly"))
        .map(|p| p.file_stem().unwrap().to_string_lossy().into_owned())
        .collect();
    out.sort();
    assert_eq!(out.len(), 29, "{out:?}");
    out
}

/// The text of one source.
pub fn source(name: &str) -> String {
    let path = dir().join(format!("{name}.ly"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// LilyPond's MIDI of one source.
pub fn lilypond_midi(name: &str) -> Vec<u8> {
    let path = dir().join(format!("{name}.midi"));
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}
