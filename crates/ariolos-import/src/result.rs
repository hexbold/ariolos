//! `ImportResult` and the records it carries.

use std::collections::BTreeMap;

use ariolos_score::Score;

use crate::num::Q;
use crate::report::ReportEntry;

/// `ImportResult` (the model is the parsed, canonical one).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportResult {
    pub score: Score,
    /// Canonical barwise LilyPond (printed, parsed, printed again).
    pub text: String,
    pub report: Vec<ReportEntry>,
    pub parts: Vec<PartInfo>,
    /// Part id -> source notes, in part order.
    pub source_notes: Vec<(String, Vec<SourceNote>)>,
    /// Staff context name -> part id.
    pub staff_parts: BTreeMap<String, String>,
    /// (bar label, start in whole notes) per measure.
    pub bar_starts: Vec<(String, Q)>,
    pub title: Option<String>,
    pub stats: Stats,
}

/// One entry of `ImportResult.parts`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartInfo {
    pub id: String,
    pub name: String,
    pub instrument: String,
    pub suggested: String,
    /// Zero-based General MIDI program.
    pub program: Option<u8>,
    pub percussion: bool,
    pub staves: i64,
    pub notes: usize,
    pub label: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stats {
    pub parts: usize,
    pub bars: usize,
    pub notes: usize,
}

/// A note the source states. Grace notes have `dur`, `graced`, `staff`, `tie_start` and
/// `tie_stop` absent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceNote {
    pub on: Q,
    pub key: i64,
    pub dur: Option<Q>,
    pub grace: bool,
    pub short: bool,
    pub graced: Option<bool>,
    pub staff: Option<i64>,
    pub bar: String,
    pub tie_start: Option<bool>,
    pub tie_stop: Option<bool>,
}
