//! The .mscx as the writer emits it: parts, staves of measures with up to four voice streams
//! of timed elements, and an arena of chords that spanners point into.

use crate::frac::Frac;
use crate::instruments::Template;

pub struct Out {
    pub meta: Vec<(&'static str, String)>,
    pub vbox: Vec<VText>,
    pub parts: Vec<OutPart>,
    /// `staves[s][m]`: measure `m` of global staff `s`.
    pub staves: Vec<Vec<OutMeasure>>,
    pub chords: Vec<ChordOut>,
    pub mmrests: bool,
}

pub struct VText {
    pub style: &'static str,
    /// MuseScore rich text (escaped).
    pub text: String,
    pub size: Option<String>,
    pub left: bool,
}

pub struct OutPart {
    pub track_name: String,
    pub instrument: InstrOut,
    pub staves: Vec<StaffOut>,
}

#[derive(Clone)]
pub struct InstrOut {
    pub template: Template,
    pub long_name: String,
    pub short_name: Option<String>,
    pub track_name: String,
    /// Written to sounding, octaves included: (diatonic, chromatic).
    pub transpose: (i32, i32),
    pub program: u8,
    pub drums: Option<Vec<DrumOut>>,
    /// Default clefs of staves after the first whose header clef is not G: (staff, type).
    pub clefs: Vec<(usize, &'static str)>,
}

#[derive(Clone)]
pub struct DrumOut {
    pub pitch: u8,
    pub head: &'static str,
    pub line: i32,
    pub name: String,
    pub stem: u8,
}

pub struct StaffOut {
    pub drum: bool,
    /// A RhythmicStaff: no key signatures (`keysig` 0), its notes on the line.
    pub rhythmic: bool,
    pub lines: u32,
    /// (type, span in staves, column).
    pub brackets: Vec<(u8, usize, usize)>,
    pub bar_line_span: bool,
}

#[derive(Default)]
pub struct OutMeasure {
    pub len: Option<Frac>,
    pub irregular: bool,
    /// A multi-measure rest may not continue into this measure (`breakMultiMeasureRest`).
    pub break_mm_rest: bool,
    pub start_repeat: bool,
    pub end_repeat: Option<u32>,
    pub layout_break: Option<&'static str>,
    pub markers: Vec<MarkerOut>,
    pub jumps: Vec<JumpOut>,
    pub repeat_count: Option<u32>,
    pub voices: [Vec<El>; 4],
}

pub struct MarkerOut {
    pub right: bool,
    pub text: String,
    pub label: String,
    pub kind: &'static str,
    pub visible: bool,
}

pub struct JumpOut {
    pub text: String,
    pub jump_to: String,
    pub play_until: String,
    pub continue_at: String,
}

pub struct El {
    pub tick: Frac,
    pub rank: u8,
    pub seq: usize,
    pub kind: ElKind,
}

/// Ranks at one tick, in MuseScore's order.
pub mod rank {
    pub const CLEF: u8 = 0;
    pub const KEY: u8 = 1;
    pub const TIME: u8 = 2;
    pub const CHANGE: u8 = 3;
    pub const TEXT: u8 = 4;
    pub const SPAN_END: u8 = 5;
    pub const SPAN_START: u8 = 6;
    pub const CHORD: u8 = 7;
    pub const BARLINE: u8 = 9;
}

pub enum ElKind {
    Clef {
        ty: &'static str,
        header: bool,
        visible: bool,
    },
    KeySig {
        concert: i32,
        actual: Option<i32>,
        mode: Option<&'static str>,
    },
    TimeSig {
        n: u32,
        d: u32,
        symbol: u8,
        visible: bool,
    },
    InstrumentChange(Box<InstrOut>, String),
    Tempo {
        tempo: f64,
        text: String,
        follow: bool,
        visible: bool,
    },
    /// StaffText, Expression or RehearsalMark with rich text.
    Text {
        tag: &'static str,
        text: String,
        below: bool,
    },
    PlayTech {
        kind: &'static str,
        text: String,
        below: bool,
    },
    Dynamic {
        subtype: String,
        text: Option<String>,
        velocity: Option<u32>,
        above: bool,
    },
    Harmony {
        root: Option<i32>,
        name: Option<String>,
        bass: Option<i32>,
        visible: bool,
    },
    Figured {
        ticks: Frac,
        items: Vec<FigureOut>,
    },
    Span(SpanEl),
    Chord(usize),
    MeasureRepeat {
        n: u32,
        dur: Frac,
    },
    BarLine(Option<&'static str>),
}

pub struct FigureOut {
    pub prefix: Option<u8>,
    pub digit: Option<String>,
    pub suffix: Option<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Loc {
    pub measures: i64,
    pub fractions: Frac,
    pub grace: Option<usize>,
    pub notes: i64,
}

#[derive(Clone, Debug)]
pub enum SpanInner {
    Slur,
    Tie,
    Gliss,
    HairPin {
        subtype: u8,
        niente: bool,
        above: bool,
        text: Option<String>,
    },
    Pedal {
        line_visible: bool,
        begin_hook: Option<u8>,
        end_hook: Option<u8>,
    },
    Ottava(&'static str),
    Trill {
        placement: Option<bool>,
    },
    Volta {
        text: String,
        endings: String,
        hook: bool,
    },
    TextLine {
        text: Option<String>,
        below: bool,
    },
}

impl SpanInner {
    pub fn type_name(&self) -> &'static str {
        match self {
            SpanInner::Slur => "Slur",
            SpanInner::Tie => "Tie",
            SpanInner::Gliss => "Glissando",
            SpanInner::HairPin { .. } => "HairPin",
            SpanInner::Pedal { .. } => "Pedal",
            SpanInner::Ottava(_) => "Ottava",
            SpanInner::Trill { .. } => "Trill",
            SpanInner::Volta { .. } => "Volta",
            SpanInner::TextLine { .. } => "TextLine",
        }
    }
}

#[derive(Clone, Debug)]
pub enum SpanEl {
    Start(SpanInner, Loc),
    End(&'static str, Loc),
}

pub struct ChordOut {
    pub staff: usize,
    pub voice: usize,
    pub measure: usize,
    pub tick: Frac,
    /// Grace marker element and index among its principal note's graces of that kind.
    pub grace: Option<(&'static str, usize, bool)>,
    pub rest: bool,
    pub rest_offset: Option<f64>,
    pub dur_type: &'static str,
    pub dots: u8,
    /// Written as `<duration>`: measure rests and two-chord tremolos.
    pub duration: Option<Frac>,
    /// Length on the timeline (zero for graces).
    pub actual: Frac,
    pub beam: Option<&'static str>,
    pub stem: Option<&'static str>,
    pub staff_move: i32,
    pub visible: bool,
    pub notes: Vec<NoteOut>,
    pub artics: Vec<&'static str>,
    pub ornaments: Vec<&'static str>,
    pub arpeggio: Option<(u8, Option<usize>)>,
    pub tremolo: Option<(bool, &'static str)>,
    pub chordlines: Vec<u8>,
    pub lyrics: Vec<LyricOut>,
    pub spans: Vec<SpanEl>,
    pub fermata: Option<&'static str>,
    pub breath: Option<&'static str>,
    pub tuplet: Option<TupletOut>,
    pub tuplet_end: bool,
    pub graces: Vec<usize>,
}

pub struct NoteOut {
    pub pitch: i32,
    pub tpc: i32,
    pub tpc2: Option<i32>,
    pub acc: Option<AccOut>,
    pub head: Option<&'static str>,
    pub head_type: Option<&'static str>,
    pub parens: bool,
    pub visible: bool,
    /// Drawn on the staff line whatever its pitch (`fixed`, MuseScore's rhythmic slash
    /// notation; the line is the first one, MuseScore's default `fixedLine` 0).
    pub fixed: bool,
    pub fingerings: Vec<String>,
    pub let_ring: bool,
    pub spans: Vec<SpanEl>,
}

pub struct AccOut {
    pub subtype: &'static str,
    pub bracket: Option<u8>,
}

pub struct LyricOut {
    pub no: u32,
    pub syllabic: Option<&'static str>,
    pub ticks: Option<Frac>,
    pub text: String,
    pub above: bool,
}

pub struct TupletOut {
    pub normal: u32,
    pub actual: u32,
    pub base: &'static str,
    pub visible: bool,
}
