//! The names the MusicXML importer writes from its tables, for the strict gate's closed lists:
//! `crates/ariolos-lyimport/tests/musicxml.rs` holds each list to what the Ariolos engraver
//! draws (`ariolos_engrave::script_names()`, `dynamic_names()`, `clef_names()`). This crate
//! does not depend on the engraver.

/// Every script the importer writes after a note (`-\accent`, `\fermata`, `\flageolet`).
pub fn script_names() -> Vec<&'static str> {
    crate::tables::script_names()
}

/// Every dynamic the importer writes as a command (`\p`, `\sfz`); a MusicXML dynamic
/// LilyPond has no command for becomes the nearest of them, or an italic text.
pub fn dynamic_names() -> Vec<&'static str> {
    crate::tables::dynamic_names()
}

/// Every clef the importer writes (`\clef treble`, `\clef "bass_8"`).
pub fn clef_names() -> &'static [&'static str] {
    crate::builder::WRITTEN_CLEFS
}

/// Every `\bar` the importer writes.
pub fn bar_lines() -> &'static [&'static str] {
    crate::builder::WRITTEN_BARLINES
}

/// Every command the importer writes after a note (`\arpeggio`, `\sustainOn`) or between
/// notes (`\breathe`, `\caesura`).
pub fn commands() -> &'static [&'static str] {
    &[
        "arpeggio",
        "breathe",
        "caesura",
        "glissando",
        "startTrillSpan",
        "stopTrillSpan",
        "sustainOff",
        "sustainOn",
    ]
}
