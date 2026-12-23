//! Shared data of reader and builder.
//!
//! Events live in their part's arena ([`PartData::events`]) and everything else refers to them by
//! [`EvId`]. Parts are indexed by [`PartId`] (position in the builder's part list), streams by
//! [`StreamId`].

use std::collections::{BTreeMap, HashMap};

use ariolos_score::model::{Accidental, Base, GraceKind, Item, Post};

use crate::num::Q;
use crate::pitch::Spelled;
use crate::xml::ElId;

pub type PartId = usize;
pub type EvId = usize;
pub type StreamId = usize;

/// `Head`: one note head of an event.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Head {
    /// Sounding spelled pitch.
    pub pitch: Option<Spelled>,
    pub drum: Option<&'static str>,
    /// Sounding MIDI key.
    pub key: i64,
    pub tie_start: bool,
    pub tie_stop: bool,
    pub let_ring: bool,
    pub accidental: Option<Accidental>,
    pub post: Vec<Post>,
}

/// The kind of an [`Ev`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvKind {
    Note,
    Rest,
    Mrest,
    Skip,
}

/// `Ev.written`: `{base, dots}` from `<type>`/`<dot>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Written {
    pub base: Base,
    pub dots: u32,
}

/// `Ev.lyrics[verse]`: text groups separated by elisions, hyphens, extender and label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lyric {
    /// Adjacent styled `<text>` runs are joined; an `<elision>` starts a new group.
    pub texts: Vec<String>,
    pub syllabic: String,
    pub extend: bool,
    /// Explicit lyric name, or its number when no name is given. No label is invented
    /// for an unnumbered lyric or for MIDI lyrics.
    pub stanza: Option<String>,
    /// Its position among a note's lyrics when a name identifies an unnumbered
    /// line. Numbered lines keep numeric order; named lines keep first appearance.
    pub name_order: Option<usize>,
}

/// `Ev.slurs` entry `(type, number)`; only start and stop are kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slur {
    pub start: bool,
    pub number: String,
}

/// `Ev`: a timed event (note, rest, measure rest, skip) or a grace note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ev {
    pub kind: EvKind,
    pub staff: i64,
    pub voice: String,
    pub measure: usize,
    /// Within the measure.
    pub onset: Q,
    /// Sounding length in whole notes.
    pub dur: Q,
    pub heads: Vec<Head>,
    pub written: Option<Written>,
    /// `(actual, normal)`.
    pub tm: Option<(i64, i64)>,
    pub tm_unit: Option<Q>,
    pub tup_start: bool,
    pub tup_stop: bool,
    pub grace: Option<GraceKind>,
    pub graces: Vec<EvId>,
    pub post: Vec<Post>,
    pub slurs: Vec<Slur>,
    pub beam: Option<String>,
    /// verse -> lyric (the order never reaches the output).
    pub lyrics: BTreeMap<String, Lyric>,
    /// Sounding display position of a rest.
    pub rest_pos: Option<Spelled>,
    /// The exponent of `ev.tremolo = 2 ** (strokes + 2 + flags)`: the value reaches the model
    /// (`u32`) only when the event is printed.
    pub tremolo: Option<i64>,
    pub pre: Vec<Item>,
    /// Zero-length items after the event.
    pub after: Vec<Item>,
    pub cue: bool,
    pub short_ok: bool,
    pub hidden: bool,
    pub trill_stops: u8,
    /// Original elements, so strict glissandi keep the actual slide type and number.
    pub gliss_start: Option<ElId>,
    pub gliss_stop: Option<ElId>,
    pub gpos: Q,
}

impl Ev {
    /// An event without heads, marks or lyrics.
    pub fn new(kind: EvKind, staff: i64, voice: &str, measure: usize, onset: Q, dur: Q) -> Ev {
        Ev {
            kind,
            staff,
            voice: voice.to_string(),
            measure,
            onset,
            dur,
            heads: Vec::new(),
            written: None,
            tm: None,
            tm_unit: None,
            tup_start: false,
            tup_stop: false,
            grace: None,
            graces: Vec::new(),
            post: Vec::new(),
            slurs: Vec::new(),
            beam: None,
            lyrics: BTreeMap::new(),
            rest_pos: None,
            tremolo: None,
            pre: Vec::new(),
            after: Vec::new(),
            cue: false,
            short_ok: false,
            hidden: false,
            trill_stops: 0,
            gliss_start: None,
            gliss_stop: None,
            gpos: Q::ZERO,
        }
    }
}

/// `Dir`: a `<direction>` at its position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dir {
    pub pos: Q,
    pub staff: i64,
    pub voice: String,
    pub placement: String,
    pub el: ElId,
    pub measure: usize,
    /// Grace head immediately before this direction at the same written beat.
    pub after_grace: Option<EvId>,
}

/// MusicXML attributes carry no voice. Retain the adjacent event to resolve
/// a change at the same beat as the graces of one or more voices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClefAnchor {
    /// An actual event in the part arena.
    AfterGrace(EvId),
    /// Index of the next event in the measure's XML order.
    Before(usize),
}

/// A time signature value `(total, (nums, den) | None, symbol)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeSig {
    pub total: Q,
    pub spec: Option<(Vec<i64>, i64)>,
    pub symbol: Option<String>,
}

/// The value of an `md.attrs` entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AttrValue {
    /// Written fifths; the builder transposes.
    Key {
        fifths: i64,
        mode: String,
    },
    Time(TimeSig),
    Clef {
        sign: String,
        line: Option<i64>,
        octave_change: i64,
    },
    /// Folded `(diatonic, chromatic)`.
    Transpose {
        diatonic: i64,
        chromatic: i64,
    },
}

/// An `md.attrs` entry `(pos, kind, staff, value)`, plus the transposition in effect after
/// the `<attributes>` element it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attr {
    pub pos: Q,
    pub staff: Option<i64>,
    pub value: AttrValue,
    pub transpose: Option<(i64, i64)>,
}

/// A direction stated without a MusicXML element (the MIDI import), at a position within its
/// measure ([`MeasureData::plain`]); `apply_directions` places it as it places the matching
/// `<direction>` content. Texts are final: the front end cleans and limits them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Plain {
    /// A `\tempo` with its own beat unit `(undotted value in whole notes, dots)`, such as a
    /// dotted quarter in compound meter, the beats per minute and an optional text.
    Tempo {
        unit: (Q, u8),
        per_minute: u32,
        text: Option<String>,
    },
    /// A rehearsal mark, `\mark "text"`, once per position.
    Mark(String),
    /// Text on the event of the staff's primary voice sounding at the position.
    Words { staff: i64, text: String },
}

/// `MeasureData`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeasureData {
    pub number: String,
    pub events: Vec<EvId>,
    pub dirs: Vec<Dir>,
    pub attrs: Vec<Attr>,
    /// Written positions of clefs inside the measure, keyed by attribute index.
    pub clef_anchors: BTreeMap<usize, ClefAnchor>,
    pub sounds: Vec<(Q, ElId)>,
    pub length: Q,
    pub implicit: bool,
    /// `(location, barline element)`, location `left` or `right`.
    pub barlines: Vec<(String, ElId)>,
    pub multirest: bool,
    /// Directions without a document (the MusicXML reader never fills them).
    pub plain: Vec<(Q, Plain)>,
}

impl MeasureData {
    pub fn new(number: String) -> MeasureData {
        MeasureData {
            number,
            events: Vec::new(),
            dirs: Vec::new(),
            attrs: Vec::new(),
            clef_anchors: BTreeMap::new(),
            sounds: Vec::new(),
            length: Q::ZERO,
            implicit: false,
            barlines: Vec::new(),
            multirest: false,
            plain: Vec::new(),
        }
    }
}

/// A part as the reader and the builder fill it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartData {
    pub pid: String,
    pub name: String,
    pub abbrev: String,
    /// Zero-based GM program.
    pub program: Option<u8>,
    pub sound: String,
    pub percussion: bool,
    /// score-instrument id -> GM key (in insertion order; the id may be absent).
    pub unpitched_keys: UnpitchedKeys,
    /// Position in the part list (`<part-group>` ranges refer to it).
    pub listed: usize,
    pub measures: Vec<MeasureData>,
    pub staves: i64,
    /// Catalogue name chosen for the part.
    pub instrument: String,
    pub suggested: String,
    pub display: String,
    /// Bar-variable prefix.
    pub base: String,
    /// The part's event arena.
    pub events: Vec<Ev>,
    /// (staff, voice) -> stream.
    pub stream_by: HashMap<(i64, String), StreamId>,
    /// staff -> its streams, primary first.
    pub staff_streams: BTreeMap<i64, Vec<StreamId>>,
}

impl PartData {
    pub fn new(pid: String) -> PartData {
        PartData {
            pid,
            name: String::new(),
            abbrev: String::new(),
            program: None,
            sound: String::new(),
            percussion: false,
            unpitched_keys: UnpitchedKeys::default(),
            listed: 0,
            measures: Vec::new(),
            staves: 1,
            instrument: String::new(),
            suggested: String::new(),
            display: String::new(),
            base: String::new(),
            events: Vec::new(),
            stream_by: HashMap::new(),
            staff_streams: BTreeMap::new(),
        }
    }
}

/// `PartData.unpitched_keys`: an insertion-ordered map with a hashed index (a part may list
/// many `<midi-instrument>`s, and every unpitched note looks one up).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UnpitchedKeys {
    entries: Vec<(Option<String>, i64)>,
    by_id: HashMap<String, usize>,
    no_id: Option<usize>,
}

impl UnpitchedKeys {
    fn slot(&self, id: Option<&str>) -> Option<usize> {
        match id {
            Some(id) => self.by_id.get(id).copied(),
            None => self.no_id,
        }
    }

    /// Sets the key of `id`; a known id keeps its place.
    pub fn insert(&mut self, id: Option<&str>, key: i64) {
        if let Some(i) = self.slot(id) {
            self.entries[i].1 = key;
            return;
        }
        let i = self.entries.len();
        match id {
            Some(id) => {
                self.by_id.insert(id.to_string(), i);
            }
            None => self.no_id = Some(i),
        }
        self.entries.push((id.map(str::to_string), key));
    }

    pub fn get(&self, id: Option<&str>) -> Option<i64> {
        self.slot(id).map(|i| self.entries[i].1)
    }

    /// The key when there is exactly one entry.
    pub fn only(&self) -> Option<i64> {
        match self.entries.as_slice() {
            [(_, key)] => Some(*key),
            _ => None,
        }
    }

    #[cfg(test)]
    pub fn entries(&self) -> &[(Option<String>, i64)] {
        &self.entries
    }
}

/// A creator of the `\header`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Creator {
    Composer,
    /// A lyricist or poet.
    Poet,
    Arranger,
}

impl Creator {
    /// The `\header` field.
    pub fn field(self) -> &'static str {
        match self {
            Creator::Composer => "composer",
            Creator::Poet => "poet",
            Creator::Arranger => "arranger",
        }
    }
}

/// What the printed `\header` states besides `tagline = ##f`, as the front end found it;
/// texts are final (cleaned and limited by the front end).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HeaderInfo {
    /// Also the result's title.
    pub title: Option<String>,
    /// At most one name per creator, printed in this order (the source's order).
    pub creators: Vec<(Creator, String)>,
    /// The `copyright` field.
    pub rights: Option<String>,
}

/// A `<part-group>` with a bracket, square or brace symbol: the parts listed between its start
/// and its stop, as positions in the part list ([`PartData::listed`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    pub symbol: String,
    pub listed: std::ops::Range<usize>,
}

/// `Stream`: one voice line (bar-variable prefix) of one staff.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stream {
    pub name: String,
    pub part: PartId,
    pub staff: i64,
    pub voice: String,
    pub primary: bool,
    /// Timeline in global order.
    pub events: Vec<EvId>,
    /// measure -> zero-length items at its start.
    pub starts: BTreeMap<usize, Vec<Item>>,
    pub trailing: Vec<Item>,
    /// measure -> items after its last event (`st.trailing_of`).
    pub trailing_of: BTreeMap<usize, Vec<Item>>,
    /// Printed line order (starting at "1") -> lyrics variable.
    pub lyrics: BTreeMap<String, String>,
    pub drum: bool,
    /// Cache: event onsets while `onsets.len() == events.len()`.
    pub onsets: Vec<Q>,
}
