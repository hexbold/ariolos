//! MusicXML import: the deterministic importer and the import note check, always at sounding
//! pitch. [`read_musicxml`] gives the text, report, parts, staff map, bar starts, title, stats
//! and source notes, or fails with a [`FailureCode`]. It writes octave clefs for octave-down
//! transposition, caps the staves and the size of the printed score, keeps keys within seven
//! accidentals and writes only what strict notation accepts.
//! The crate also hosts the MIDI import ([`midi`]: [`midi::read_midi`] and [`midi::analyze`]).

#![forbid(unsafe_code)]

mod assemble;
mod builder;
pub mod catalogue;
pub mod check;
pub mod container;
mod failure;
pub mod midi;
mod num;
pub mod output;
mod pitch;
mod read;
mod reader;
mod report;
mod reserved;
mod result;
mod source_notes;
mod tables;
mod text;
mod types;
mod unicode;
pub mod written;
mod xml;
mod zip;

use std::collections::BTreeMap;

pub use check::{CheckDetail, CheckResult, MidiError};
pub use failure::{catch, install_quiet_panic_hook, FailureCode, ImportFailure};
pub use midi::model::{Analysis, MidiImport, MidiInfo, MidiOptions, Stage, MIDI_REPORT_CODES};
pub use midi::{analyze, read_midi};
pub use num::Q;
pub use read::read_musicxml;
pub use report::{BarLabel, ReportEntry};
pub use result::{ImportResult, PartInfo, SourceNote, Stats};

/// Largest number of parts imported (`MAX_PARTS`).
pub const MAX_PARTS: usize = 64;
/// Largest number of measures per part (`MAX_MEASURES`).
pub const MAX_MEASURES: usize = 5000;
/// Largest number of note heads (`MAX_NOTES`).
pub const MAX_NOTES: usize = 200_000;
/// Largest staff number of a note or rest: one part has at most 16 staves (`<staves>` counts
/// up to 8 anyway); each staff makes its own streams.
pub const MAX_STAVES: i64 = 16;
/// `\version` of the printed score (`LILYPOND_VERSION`).
pub const LILYPOND_VERSION: &str = "2.26.0";

/// Largest input `ariolos score import` reads from stdin.
pub const MAX_INPUT_BYTES: usize = 64 * 1024 * 1024;
/// Largest MIDI file the check reads.
pub const MAX_MIDI_BYTES: usize = 64 * 1024 * 1024;
/// Largest option value (`--instruments`, `--title`).
pub const MAX_OPTION_BYTES: usize = 64 * 1024;

// Limits of the MIDI import. The input itself is capped by
// `MAX_INPUT_BYTES`, heads after building by `MAX_NOTES`, parts by `MAX_PARTS`, measures by
// `MAX_MEASURES`.

/// `MTrk` chunks read; the rest are ignored and reported (`midi_not_imported`).
pub const MIDI_MAX_TRACKS: usize = 65_535;
/// Events in the file; over it is `too_large`.
pub const MIDI_MAX_EVENTS: usize = 4_000_000;
/// Note-ons before the collapse into notes (twice [`MAX_NOTES`]); over it is `too_large`.
pub const MIDI_MAX_NOTE_ONS: usize = 2 * MAX_NOTES;
/// Open notes per (port, channel, key); beyond it the oldest is closed at the new onset.
pub const MIDI_MAX_OPEN_NOTES: usize = 128;
/// Lyric verses; further verses are dropped and reported.
pub const MIDI_MAX_VERSES: usize = 8;
/// Bytes kept of a text meta event; the rest is cut silently.
pub const MIDI_MAX_META_BYTES: usize = 4096;
/// Tempo events; over it is `too_large`.
pub const MIDI_MAX_TEMPO_EVENTS: usize = 200_000;
/// Time-signature events; over it is `too_large`.
pub const MIDI_MAX_TIME_EVENTS: usize = 200_000;
/// Largest tick (2^48); a sum beyond it is `too_large`.
pub const MIDI_MAX_TICK: u64 = 1 << 48;

/// What [`read_musicxml`] takes besides the bytes; the result is always at sounding pitch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    /// Part id -> catalogue name; names outside the catalogue are ignored.
    pub instruments: BTreeMap<String, String>,
    /// Title when the file states none (such as the file-name stem).
    pub default_title: Option<String>,
    /// `MusicXML` or `MIDI`, for the COMPOSITION NOTES style line.
    pub source_label: String,
    /// MuseScore MIDI-import part names (`"Violin, <track>"`): the track name states the
    /// instrument and is preferred over the program.
    pub track_names: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            instruments: BTreeMap::new(),
            default_title: None,
            source_label: "MusicXML".to_string(),
            track_names: false,
        }
    }
}
