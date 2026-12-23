//! Records of the MIDI front end. The stages read and write these and nothing else, so every
//! stage can be tested against them alone.
//!
//! Rules for all of them:
//!
//! - **Positions** `Q` are whole notes counted from the axis origin (the first bar's start;
//!   a pickup bar starts at zero and is shorter than its meter). **Ticks** are `u64` counted
//!   from tick 0 of the file; the origin check (S1) records where the music starts.
//! - **No floating point** in a record: every number that decides something is an integer
//!   (fixed point in millionths, `_micro`), so a stage never compares floats (determinism).
//! - **Part, staff and voice numbers** follow the builder: parts by position in
//!   [`Analysis::parts`], staves and voices 1-based within the part.

use std::collections::BTreeMap;
use std::fmt;

use crate::num::Q;
use crate::pitch::Spelled;
use crate::types::Lyric;
use crate::ImportResult;

// ---------------------------------------------------------------------------------------
// Options, stages and results of the public entry points

/// What `read_midi` and `analyze` take besides the bytes (`--source-notes` and `--check-midi`
/// are output concerns of the CLI).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MidiOptions {
    /// Part id (`P1`, ...) -> catalogue name; names outside the catalogue are ignored. The
    /// choice also drives the keyboard split and the clefs (S9).
    pub instruments: BTreeMap<String, String>,
    /// Title when the file states none (the file-name stem).
    pub default_title: Option<String>,
    /// Collect [`Analysis::decisions`] (`--explain`). Never changes the result.
    pub explain: bool,
}

/// A point in the pipeline; `analyze(.., upto)` runs the stages up to and including it. The
/// order is the pipeline's order (derived `Ord`), so `upto >= Stage::Tempo` asks "did S4 run".
/// S13 (drums) and S14 (lyrics, markers, title) belong to no stage of their own: drums run
/// with the parts and the quantization, text with [`Stage::Notation`] and [`Stage::Emit`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Stage {
    /// S0 `smf.rs` and S1 `events.rs`: [`Source`]. The earliest stage `analyze` stops at.
    Read,
    /// S2 `parts.rs`: [`SourcePart`]s.
    Parts,
    /// S3 `situation.rs`: [`Situation`].
    Situation,
    /// S4 `tempo.rs`: the musical axis, tempo marks and fermatas of [`Timing`].
    Tempo,
    /// S5 `meter.rs`: [`Timing::bars`].
    Meter,
    /// S6 `key.rs`: [`Timing::keys`].
    Key,
    /// S7 `ornament.rs`: ornaments and grace notes; the first [`QNote`]s.
    Ornaments,
    /// S8 `quantize.rs`: exact rational onsets and ends.
    Quantize,
    /// S9 `staff.rs`: staves and clefs.
    Staves,
    /// S10 `voices.rs`: chords and voices.
    Voices,
    /// S11 `spell.rs`: pitch spelling.
    Spelling,
    /// S12 `notate.rs`: written values, ties, rests, tuplets (inside `emit`).
    Notation,
    /// S15 `emit.rs`: the builder's input; the whole pipeline.
    Emit,
}

impl Stage {
    /// Every stage in pipeline order.
    pub const ALL: [Stage; 13] = [
        Stage::Read,
        Stage::Parts,
        Stage::Situation,
        Stage::Tempo,
        Stage::Meter,
        Stage::Key,
        Stage::Ornaments,
        Stage::Quantize,
        Stage::Staves,
        Stage::Voices,
        Stage::Spelling,
        Stage::Notation,
        Stage::Emit,
    ];

    /// The stage number as a label (`s3`); the whole pipeline is `full`.
    pub fn label(self) -> &'static str {
        match self {
            Stage::Read => "s1",
            Stage::Parts => "s2",
            Stage::Situation => "s3",
            Stage::Tempo => "s4",
            Stage::Meter => "s5",
            Stage::Key => "s6",
            Stage::Ornaments => "s7",
            Stage::Quantize => "s8",
            Stage::Staves => "s9",
            Stage::Voices => "s10",
            Stage::Spelling => "s11",
            Stage::Notation => "s12",
            Stage::Emit => "full",
        }
    }

    /// Inverse of [`Stage::label`]; `s15` is accepted for `full`.
    pub fn from_label(label: &str) -> Option<Stage> {
        if label == "s15" {
            return Some(Stage::Emit);
        }
        Stage::ALL.iter().copied().find(|s| s.label() == label)
    }
}

/// `read_midi`'s result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiImport {
    /// What every import returns (text, report, parts, source notes, ...).
    pub result: ImportResult,
    /// The optional `midi` object of the CLI output.
    pub midi: MidiInfo,
    /// Everything the stages decided. `decisions` is empty unless [`MidiOptions::explain`].
    pub analysis: Analysis,
}

/// The `midi` object of the CLI output: `{format, ppq, situation, parts, tempo_bpm, meter, key,
/// ariolos_marker}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiInfo {
    pub format: u16,
    /// Ticks per quarter (the nominal 120 for an SMPTE file).
    pub ppq: u32,
    pub situation: FileSituation,
    /// Every part: the situation it was quantized under (`Grid` for an exact part, else the
    /// file's) and whether it is exact.
    pub parts: Vec<MidiPartInfo>,
    /// Quarter notes per minute of the first tempo mark (the median tempo of a `Free` file).
    pub tempo_bpm: u32,
    /// The first bar's time signature.
    pub meter: Meter,
    /// The score key: the majority over pitched tracks (S6).
    pub key: KeySummary,
    /// The file carries the Ariolos AI marker (copyright meta).
    pub ariolos_marker: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiPartInfo {
    pub id: String,
    pub situation: FileSituation,
    pub exact: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeySummary {
    pub fifths: i8,
    pub mode: Mode,
}

/// What `analyze(.., upto)` and `read_midi` know after the stages that ran. Fields of stages
/// that did not run are empty or `None`. `--explain` prints `decisions`; the report counts
/// come from `note_map`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Analysis {
    /// The last stage that ran.
    pub stage: Stage,
    /// S0/S1: always present.
    pub source: Source,
    /// S2.
    pub parts: Vec<SourcePart>,
    /// S3.
    pub situation: Option<Situation>,
    /// S4-S6.
    pub timing: Option<Timing>,
    /// S7 onward; at the end of the pipeline they are the notes the builder gets, in order of
    /// (part, staff, voice, onset, key).
    pub qnotes: Vec<QNote>,
    /// Parts split into two staves by S9 (part ids).
    pub staves_split: Vec<String>,
    /// What each stage chose between (only with [`MidiOptions::explain`]).
    pub decisions: Vec<Decision>,
    /// What became of every source note, indexed by [`SrcNote::id`]. `Pending` until the
    /// stage that decides it ran.
    pub note_map: Vec<NoteFate>,
}

impl Analysis {
    /// The state after S0/S1: every note `Pending`.
    pub fn after_read(source: Source) -> Analysis {
        let note_map = vec![NoteFate::Pending; source.notes.len()];
        Analysis {
            stage: Stage::Read,
            source,
            parts: Vec::new(),
            situation: None,
            timing: None,
            qnotes: Vec::new(),
            staves_split: Vec::new(),
            decisions: Vec::new(),
            note_map,
        }
    }
}

/// One choice of a stage with the integer scores of its candidates (`--explain`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decision {
    pub stage: Stage,
    /// What was decided: `meter`, `pickup`, `key`, `situation`, ...
    pub what: String,
    pub candidates: Vec<Candidate>,
    /// Index into `candidates` of the one taken.
    pub chosen: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub label: String,
    /// Fixed point (millionths); the stage's own scale, higher or lower is better as the stage
    /// documents.
    pub score: i64,
}

/// What became of a source note.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NoteFate {
    /// The stage that decides it has not run.
    #[default]
    Pending,
    /// Written as its own note in part `part` (index into [`Analysis::parts`]) from `on` to
    /// `off`.
    Kept { part: u16, on: Q, off: Q },
    /// Part of an ornament sign: `by` is the [`SrcNote::id`] of the note that carries it.
    Absorbed { by: u32, kind: Ornament },
    /// Not written.
    Dropped(DropReason),
}

/// Why a note is not written; each reason has its report code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropReason {
    /// `zero_length_notes`.
    ZeroLength,
    /// `duplicate_notes`: a same-key duplicate with equal onset and end that no voice can take.
    Duplicate,
    /// `midi_not_imported` "chord playback": the track is LilyPond's ChordNames context.
    ChordPlayback,
}

// ---------------------------------------------------------------------------------------
// S0, S1: the file's notes and conductor

/// What S0 and S1 deliver.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub conductor: Conductor,
    /// FIFO-paired notes, ids dense from 0 in file order (track, then event order).
    pub notes: Vec<SrcNote>,
    pub controllers: Controllers,
}

/// A note as the file states it, in ticks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SrcNote {
    pub id: u32,
    pub track: u16,
    pub port: u8,
    /// Channel, 0-based.
    pub ch: u8,
    pub key: u8,
    pub vel: u8,
    pub on: u64,
    pub off: u64,
}

impl SrcNote {
    pub fn source(&self) -> SourceKey {
        SourceKey {
            track: self.track,
            port: self.port,
            ch: self.ch,
        }
    }
}

/// The source of a note: track, port (meta 0x21; 0 without one) and channel. Channels reused
/// across ports stay apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SourceKey {
    pub track: u16,
    pub port: u8,
    pub ch: u8,
}

/// The file's global events and counts, merged over tracks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conductor {
    /// Ticks per quarter; the nominal 120 after an SMPTE division was converted.
    pub ppq: u32,
    /// The header's format (0, 1 or 2).
    pub format: u16,
    /// The header gave an SMPTE division.
    pub smpte: bool,
    /// Tick where the music starts (S1 origin check; 0 unless LilyPond shifted a piece that
    /// starts with grace notes).
    pub origin: u64,
    /// Tempo events merged from all tracks, stable by (tick, track, index); two at one tick:
    /// the later wins.
    pub tempo: Vec<TempoEvent>,
    /// Valid time-signature events, merged likewise.
    pub time: Vec<TimeEvent>,
    /// Key-signature events stay per track (S6).
    pub keys: Vec<KeyEvent>,
    pub texts: Vec<TextEvent>,
    pub programs: Vec<ProgramEvent>,
    /// Channels the file declares as rhythm (GS sysex; bank MSB 120, 126, 127).
    pub rhythm_channels: Vec<RhythmChannel>,
    /// Events and data not imported, counted by kind (`midi_not_imported`).
    pub ignored: Vec<(IgnoredKind, u32)>,
}

impl Conductor {
    /// An empty conductor.
    pub fn new(ppq: u32, format: u16) -> Conductor {
        Conductor {
            ppq,
            format,
            smpte: false,
            origin: 0,
            tempo: Vec::new(),
            time: Vec::new(),
            keys: Vec::new(),
            texts: Vec::new(),
            programs: Vec::new(),
            rhythm_channels: Vec::new(),
            ignored: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TempoEvent {
    pub tick: u64,
    pub us_per_quarter: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeEvent {
    pub tick: u64,
    pub time: Meter,
}

/// A key-signature event of one track. `fifths` is within -7..=7 (others are ignored).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyEvent {
    pub tick: u64,
    pub track: u16,
    pub fifths: i8,
    pub minor: bool,
}

/// A text meta event with its raw bytes (at most 4 KiB, [`crate::MIDI_MAX_META_BYTES`]);
/// `text.rs` decodes them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextEvent {
    pub tick: u64,
    pub track: u16,
    /// Port in effect on the track at the tick.
    pub port: u8,
    /// Channel prefix (meta 0x20) in effect, 0-based: names of a format-0 file are scoped by it.
    pub ch: Option<u8>,
    pub kind: TextKind,
    pub bytes: Vec<u8>,
}

/// Meta event types 0x01-0x0F.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextKind {
    Text,
    Copyright,
    TrackName,
    InstrumentName,
    Lyric,
    Marker,
    CuePoint,
    ProgramName,
    DeviceName,
    /// 0x0A-0x0F.
    Other(u8),
}

impl TextKind {
    /// The kind of a meta type; `None` outside 0x01-0x0F.
    pub fn from_meta(kind: u8) -> Option<TextKind> {
        Some(match kind {
            0x01 => TextKind::Text,
            0x02 => TextKind::Copyright,
            0x03 => TextKind::TrackName,
            0x04 => TextKind::InstrumentName,
            0x05 => TextKind::Lyric,
            0x06 => TextKind::Marker,
            0x07 => TextKind::CuePoint,
            0x08 => TextKind::ProgramName,
            0x09 => TextKind::DeviceName,
            0x0A..=0x0F => TextKind::Other(kind),
            _ => return None,
        })
    }
}

/// A program change with the bank selected on its channel at that point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProgramEvent {
    pub tick: u64,
    pub track: u16,
    pub port: u8,
    pub ch: u8,
    pub bank_msb: Option<u8>,
    pub bank_lsb: Option<u8>,
    /// Zero-based General MIDI program.
    pub program: u8,
}

/// A channel the file declares as rhythm (or, for GS value 0, as a normal part).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RhythmChannel {
    pub port: u8,
    pub ch: u8,
    pub source: RhythmSource,
    /// `false` for GS "use for rhythm part" = 0: the channel is a normal part even if it is 10.
    pub percussion: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RhythmSource {
    /// The GS "use for rhythm part" system exclusive.
    GsSysex,
    /// Bank MSB 120 (GM2) selected before the channel's first note.
    Gm2Bank,
    /// Bank MSB 127 (XG drum kit) or 126 (XG SFX kit).
    XgBank,
}

/// Data the importer does not use, each a kind of the `midi_not_imported` report entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum IgnoredKind {
    SustainPedal,
    Sostenuto,
    PitchBend,
    ChannelPressure,
    PolyPressure,
    /// CC7, CC11 and CC2 curves.
    ControllerCurves,
    /// Program changes after a channel's first note.
    ProgramChanges,
    Sysex,
    /// Parts whose velocities take more than 3 distinct values (counted at emit).
    VelocityChanges,
    /// Format 2 patterns after the first.
    FurtherPatterns,
    /// `MTrk` chunks beyond [`crate::MIDI_MAX_TRACKS`].
    FurtherTracks,
    ChordPlayback,
    /// A track or event cut short by damaged data.
    DamagedData,
    LyricsWithoutNotes,
    /// Verses beyond [`crate::MIDI_MAX_VERSES`].
    VersesBeyondLimit,
}

impl IgnoredKind {
    /// The language-neutral detail token of `midi_not_imported`.
    pub fn token(self) -> &'static str {
        match self {
            IgnoredKind::SustainPedal => "sustain_pedal",
            IgnoredKind::Sostenuto => "sostenuto",
            IgnoredKind::PitchBend => "pitch_bend",
            IgnoredKind::ChannelPressure => "channel_pressure",
            IgnoredKind::PolyPressure => "poly_pressure",
            IgnoredKind::ControllerCurves => "controller_curves",
            IgnoredKind::ProgramChanges => "program_changes",
            IgnoredKind::Sysex => "sysex",
            IgnoredKind::VelocityChanges => "velocity_changes",
            IgnoredKind::FurtherPatterns => "further_patterns",
            IgnoredKind::FurtherTracks => "further_tracks",
            IgnoredKind::ChordPlayback => "chord_playback",
            IgnoredKind::DamagedData => "damaged_data",
            IgnoredKind::LyricsWithoutNotes => "lyrics_without_notes",
            IgnoredKind::VersesBeyondLimit => "verses_beyond_limit",
        }
    }
}

/// Controller data S1 keeps for later stages (the rest is only counted in
/// [`Conductor::ignored`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Controllers {
    /// CC64 down intervals per (port, channel), sorted by (port, channel, from); S8 uses them
    /// as a duration hint in `click` and `free` files.
    pub pedal: Vec<PedalSpan>,
    /// Pitch-bend events per (port, channel) (MPE detection, S2).
    pub pitch_bends: Vec<ChannelCount>,
    /// MPE configuration messages (RPN 6) seen: (port, master channel).
    pub mpe_masters: Vec<(u8, u8)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PedalSpan {
    pub port: u8,
    pub ch: u8,
    pub from: u64,
    pub to: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChannelCount {
    pub port: u8,
    pub ch: u8,
    pub count: u32,
}

// ---------------------------------------------------------------------------------------
// S2: parts

/// A part of the score before its notes are placed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourcePart {
    /// `P1`..`Pn` in order of the first source (track, then channel).
    pub pid: String,
    /// Display name.
    pub name: String,
    /// LilyPond context name (the part of a `Context:Voice` track name before the colon).
    pub context: Option<String>,
    /// Instrument name meta (0x04, else 0x08).
    pub instr_name: Option<String>,
    /// Zero-based General MIDI program of the part's main channel.
    pub program: Option<u8>,
    /// Bank (MSB, LSB) selected with it.
    pub bank: Option<(u8, u8)>,
    pub percussion: Option<PercSource>,
    /// Catalogue name suggested by the instrument rule (rule 8 in `parts.rs`).
    pub suggested: &'static str,
    pub origin: PartOrigin,
    /// One entry per staff of the file's own layout (several for a merged keyboard part);
    /// S9 may split a single-stream keyboard part later.
    pub staves: Vec<StaffSource>,
}

/// The notes of one staff come from these sources.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StaffSource {
    pub sources: Vec<SourceKey>,
}

/// Why a part is percussion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PercSource {
    Channel10,
    Gm2Bank,
    XgDrumKit,
    XgSfxKit,
    GsRhythm,
    /// The percussion detector (`percussion_guessed`).
    Guessed,
}

/// How the part came about (reported as `parts_from_channels` and `tracks_merged`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartOrigin {
    /// One track, one staff.
    Track,
    /// Channels of one track, or of a format-0 file, became separate parts.
    FromChannels,
    /// Tracks joined into one multi-staff part.
    TracksMerged,
}

// ---------------------------------------------------------------------------------------
// S3-S6: situation, time axis, bars, key

/// How the file's onsets relate to a tick grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileSituation {
    /// Onsets on an exact tick grid.
    Grid,
    /// Played against the file's tempo map.
    Click,
    /// No usable click.
    Free,
}

impl FileSituation {
    /// `grid`, `click` or `free` (the JSON value).
    pub fn label(self) -> &'static str {
        match self {
            FileSituation::Grid => "grid",
            FileSituation::Click => "click",
            FileSituation::Free => "free",
        }
    }
}

/// S3's result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Situation {
    pub file: FileSituation,
    /// Part ids quantized exactly although the file is not `Grid`.
    pub exact_parts: Vec<String>,
    pub stats: SituationStats,
}

/// The numbers behind S3's choice (all integers).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SituationStats {
    /// Onsets in the sample O.
    pub onsets: u32,
    /// Length of the chosen prefix of the division order.
    pub prefix: u8,
    /// Onsets on the prefix's points.
    pub hits: u32,
    /// Share of a quarter covered by the prefix's tolerance windows, millionths.
    pub coverage_micro: u32,
    /// log10 of the binomial tail, millionths (negative).
    pub tail_log10_micro: i64,
    /// Onsets used by the click test.
    pub click_onsets: u32,
    /// Median absolute residual of the click test, millionths of a quarter.
    pub residual_micro: u32,
}

/// A time signature: `num` 1..=32, `den` a power of two up to 64 (anything else in a file is
/// ignored).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Meter {
    pub num: u8,
    pub den: u8,
}

impl Meter {
    /// `None` outside the valid range.
    pub fn new(num: u8, den: u8) -> Option<Meter> {
        let valid = (1..=32).contains(&num) && den.is_power_of_two() && den <= 64;
        valid.then_some(Meter { num, den })
    }

    /// The nominal bar length in whole notes.
    pub fn bar_len(self) -> Q {
        Q::new(i128::from(self.num), i128::from(self.den))
    }
}

impl fmt::Display for Meter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.num, self.den)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Mode {
    Major,
    Minor,
}

/// How a tick maps to a musical position (S4).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Axis {
    /// Position = tick / (4 ppq) whole notes, from the origin.
    #[default]
    Ticks,
    /// The tick axis plus a smooth local offset: `(tick, offset in millionths of a tick)` knots,
    /// interpolated between them (`click` files; bar lines do not move).
    TicksWithOffset(Vec<(u64, i64)>),
    /// Tracked beats: `(tick, position in whole notes)`, piecewise linear between them
    /// (`free` files).
    Beats(Vec<(u64, Q)>),
}

/// A bar of the score.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bar {
    pub start: Q,
    /// Sounding length: the meter's length except for a pickup and an irregular bar.
    pub len: Q,
    pub time: Meter,
    pub pickup: bool,
}

/// A tempo mark in the score.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TempoMark {
    /// Beat unit: the undotted value in whole notes and the number of dots (a dotted quarter
    /// in compound meter).
    pub unit: (Q, u8),
    pub per_minute: u32,
    pub text: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TempoAt {
    pub pos: Q,
    pub mark: TempoMark,
}

/// A key signature in the score.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyAt {
    pub pos: Q,
    /// The staff (index within the file's staves) when tracks disagree, else `None`.
    pub staff: Option<u16>,
    pub fifths: i8,
    pub mode: Mode,
}

/// S4-S6's result: the time frame everything after them uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Timing {
    pub axis: Axis,
    pub bars: Vec<Bar>,
    pub tempo: Vec<TempoAt>,
    /// Positions of fermatas read from tempo dips.
    pub fermatas: Vec<Q>,
    pub keys: Vec<KeyAt>,
    /// S5 (iv), a DAW's padded pickup: the axis position where the score starts, zero
    /// otherwise. All positions here and of the later stages stay axis positions, so the first
    /// bar starts at this value (a pickup bar) and no tempo mark or key comes before it; the
    /// score position of an axis position `x` is `x - origin_shift` (the silence before is
    /// left out).
    pub origin_shift: Q,
}

impl Default for Timing {
    /// The tick axis, nothing else (`origin_shift` zero).
    fn default() -> Timing {
        Timing {
            axis: Axis::default(),
            bars: Vec::new(),
            tempo: Vec::new(),
            fermatas: Vec::new(),
            keys: Vec::new(),
            origin_shift: Q::ZERO,
        }
    }
}

// ---------------------------------------------------------------------------------------
// S7-S11: notes on the musical axis

/// An ornament sign (or the notes it stands for).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ornament {
    Trill,
    Mordent,
    Prall,
    Turn,
    Arpeggio,
    /// A tremolo or roll with this many strokes.
    Tremolo {
        strokes: u8,
    },
}

impl Ornament {
    /// The detail token of `ornaments_recognised`.
    pub fn token(self) -> &'static str {
        match self {
            Ornament::Trill => "trill",
            Ornament::Mordent => "mordent",
            Ornament::Prall => "prall",
            Ornament::Turn => "turn",
            Ornament::Arpeggio => "arpeggio",
            Ornament::Tremolo { .. } => "tremolo",
        }
    }
}

/// A note on the musical axis, one per written note (an absorbed ornament note is not one).
/// Created by S7, completed by S8-S11; `notate` and `emit` turn it into events.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QNote {
    /// Index into [`Analysis::parts`].
    pub part: u16,
    /// The source notes it stands for: one, or several for an ornament (the first carries the
    /// sign; the others are `Absorbed` in the note map).
    pub src: Vec<u32>,
    /// Sounding MIDI key.
    pub key: u8,
    /// Written onset and end in whole notes; a grace note has `on == off` at its main note.
    pub on: Q,
    pub off: Q,
    /// Onset group (S8): notes of one source struck together, quantized as a unit.
    pub group: u32,
    /// Staff within the part, 1-based.
    pub staff: u8,
    /// Voice within the staff, 1-based, at most 4.
    pub voice: u8,
    pub grace: bool,
    pub ornament: Option<Ornament>,
    pub staccato: bool,
    /// Set by S11; percussion is not spelled.
    pub spelled: Option<Spelled>,
    /// Drum token (`tables::drum_token`) of a percussion note.
    pub drum: Option<&'static str>,
    /// Syllables on this note: (verse, 1-based; at most [`crate::MIDI_MAX_VERSES`], syllable).
    pub lyrics: Vec<(u8, Lyric)>,
    /// Written position differs from the source tick by more than the tolerance (`quantized`).
    pub moved: bool,
    /// Value lengthened by gate repair or staccato (`durations_completed`).
    pub completed: bool,
}

// ---------------------------------------------------------------------------------------
// Report codes

/// The report codes the MIDI path adds, sorted.
pub const MIDI_REPORT_CODES: &[&str] = &[
    "duplicate_notes",
    "durations_completed",
    "fermata_from_tempo",
    "key_estimated",
    "meter_estimated",
    "midi_not_imported",
    "ornaments_recognised",
    "overlapping_notes",
    "parts_from_channels",
    "percussion_guessed",
    "pickup_estimated",
    "quantized",
    "staves_split",
    "swing",
    "tempo_estimated",
    "tempo_simplified",
    "text_encoding_guessed",
    "tracks_merged",
    "zero_length_notes",
];

/// Existing codes the MIDI path also produces.
pub const MIDI_REUSED_CODES: &[&str] =
    &["irregular_measure", "percussion_unmapped", "voices_merged"];

// ---------------------------------------------------------------------------------------
// Learned data

/// Features per bar position in a [`MeterProfile`]: onset, duration-weighted accent, bass
/// onset, chord onset, pitch-class-set change (S5).
pub const FEATURES: usize = 5;

/// The beat divisions S8 chooses between, in the index order of [`DivisionPrior::logp`].
pub const DIVISIONS: [u8; 7] = [1, 2, 3, 4, 6, 8, 12];

/// Everything fitted or learned. The stages read it through `profiles::PROFILES`, which a
/// learning tool writes. A table that is empty means "no data": the stage treats it as flat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Profiles {
    pub meters: &'static [MeterProfile],
    pub divisions: &'static [DivisionPrior],
    pub keys: KeyProfiles,
    pub params: Params,
}

/// Per-position log-likelihood weights of one meter (S5), millionths.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeterProfile {
    pub time: Meter,
    /// Log prior of the meter, millionths.
    pub prior: i32,
    pub tatums_per_quarter: u8,
    /// One row per tatum of the bar, one weight per feature.
    pub weights: &'static [[i32; FEATURES]],
}

/// Log probabilities of the divisions of a beat given meter, beat in the bar and the previous
/// beat's division (S8), millionths.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DivisionPrior {
    pub time: Meter,
    /// Beat index within the bar, 0-based.
    pub beat: u8,
    /// Index into [`DIVISIONS`] of the previous beat's division; `DIVISIONS.len()` at a bar
    /// start with no previous beat.
    pub prev: u8,
    pub logp: [i32; DIVISIONS.len()],
}

/// Log-likelihood of each pitch class above the tonic, millionths (S6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyProfiles {
    pub major: [i32; 12],
    pub minor: [i32; 12],
}

/// The fitted parameters. Fixed point is millionths (`_micro`); times in milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Params {
    // S3
    /// Share of the sample the shortest prefix of the division order must hold.
    pub grid_hit_share_micro: u32,
    /// log10 of the largest binomial tail for `grid` before dividing by the prefix length
    /// (1e-9).
    pub grid_tail_log10_micro: i32,
    /// Fewer onsets than this: the sample is all onsets.
    pub grid_sample_min_onsets: u32,
    /// A part needs this many onsets to be tested alone (exact part).
    pub exact_part_min_onsets: u32,
    /// Median absolute residual (quarters) up to which a file is `click`: theta.
    pub click_residual_max_micro: u32,
    /// Fewer isolated onsets than this: quantize provisionally as `click`.
    pub click_min_onsets: u32,
    // S4
    /// Window of the local offset estimate, W.
    pub tempo_window_ms: u32,
    /// Tempo states of the beat tracker (steps of `tempo_bin_step_micro` around the start).
    pub tempo_bins: u32,
    pub tempo_bin_step_micro: u32,
    /// Centre of the log-normal tempo prior, quarter notes per minute.
    pub tempo_prior_bpm: u32,
    /// A dip is a fermata when the tempo falls to at most this share of the level before.
    pub fermata_ratio_micro: u32,
    // S6
    /// Shortest run of bars with one estimated key.
    pub key_min_run_bars: u32,
    // S7
    /// Longest grace note, share of a quarter (1/8).
    pub grace_max_quarter_micro: u32,
    pub grace_max_ms: u32,
    /// Tolerance of a grace before an onset: ticks in `grid` files, milliseconds otherwise.
    pub grace_eps_ticks: u32,
    pub grace_eps_ms: u32,
    /// Longest IOI of an ornament pattern in a `grid` file.
    pub ornament_ioi_ms: u32,
    /// In `click` and `free` files a pattern takes part only below this share of a 32nd.
    pub ornament_fast_micro: u32,
    // S8
    /// Notes of one source within this window form an onset group.
    pub group_window_ms: u32,
    /// Member ends within this share of the IOI count as one end.
    pub end_share_micro: u32,
    /// A gap below this share of the IOI is closed (gate repair).
    pub gate_close_share_micro: u32,
    /// A note sounding between these shares of the step to the next onset can be staccato.
    pub staccato_min_micro: u32,
    pub staccato_max_micro: u32,
    /// Off-beat positions between these shares of the beat are swung eighths.
    pub swing_min_micro: u32,
    pub swing_max_micro: u32,
    // S9
    /// Share of notes below C4 and above it that makes a part need both clefs.
    pub split_share_micro: u32,
    /// Shortest clef segment.
    pub clef_min_bars: u32,
    // S10
    pub voice_beam_width: u32,
    // S11
    pub spell_pre: u32,
    pub spell_post: u32,
    // S12
    /// A grace note shorter than this is slashed.
    pub grace_slash_ms: u32,
}

impl Params {
    /// The starting values before fitting.
    pub const DEFAULT: Params = Params {
        grid_hit_share_micro: 990_000,
        grid_tail_log10_micro: -9_000_000,
        grid_sample_min_onsets: 8,
        exact_part_min_onsets: 32,
        click_residual_max_micro: 45_000,
        click_min_onsets: 16,
        tempo_window_ms: 1500,
        tempo_bins: 24,
        tempo_bin_step_micro: 30_000,
        tempo_prior_bpm: 100,
        fermata_ratio_micro: 750_000,
        key_min_run_bars: 4,
        grace_max_quarter_micro: 125_000,
        grace_max_ms: 80,
        grace_eps_ticks: 2,
        grace_eps_ms: 20,
        ornament_ioi_ms: 70,
        ornament_fast_micro: 750_000,
        group_window_ms: 40,
        end_share_micro: 250_000,
        gate_close_share_micro: 125_000,
        staccato_min_micro: 400_000,
        staccato_max_micro: 600_000,
        swing_min_micro: 550_000,
        swing_max_micro: 670_000,
        split_share_micro: 100_000,
        clef_min_bars: 4,
        voice_beam_width: 16,
        spell_pre: 10,
        spell_post: 40,
        grace_slash_ms: 50,
    };
}

impl Default for Params {
    fn default() -> Params {
        Params::DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_codes_are_sorted_unique_snake_case() {
        let mut sorted = MIDI_REPORT_CODES.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted, MIDI_REPORT_CODES);
        assert_eq!(MIDI_REPORT_CODES.len(), 19);
        for code in MIDI_REPORT_CODES.iter().chain(MIDI_REUSED_CODES) {
            assert!(
                !code.is_empty() && code.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'),
                "{code}"
            );
        }
        for reused in MIDI_REUSED_CODES {
            assert!(!MIDI_REPORT_CODES.contains(reused), "{reused}");
        }
    }

    #[test]
    fn stages_are_ordered_and_their_labels_round_trip() {
        assert!(Stage::ALL.windows(2).all(|w| w[0] < w[1]));
        for stage in Stage::ALL {
            assert_eq!(Stage::from_label(stage.label()), Some(stage));
        }
        assert_eq!(Stage::from_label("s3"), Some(Stage::Situation));
        assert_eq!(Stage::from_label("s15"), Some(Stage::Emit));
        assert_eq!(Stage::from_label("full"), Some(Stage::Emit));
        assert_eq!(Stage::from_label("s13"), None);
        assert!(Stage::Meter >= Stage::Tempo && Stage::Read < Stage::Parts);
    }

    #[test]
    fn meters_outside_the_valid_range_are_refused() {
        assert_eq!(Meter::new(6, 8).map(|m| m.to_string()), Some("6/8".into()));
        assert!(Meter::new(32, 64).is_some());
        for (num, den) in [(0, 4), (33, 4), (4, 0), (4, 3), (4, 128), (4, 6)] {
            assert_eq!(Meter::new(num, den), None, "{num}/{den}");
        }
        assert_eq!(Meter::new(6, 8).unwrap().bar_len(), Q::new(3, 4));
        assert_eq!(Meter::new(4, 4).unwrap().bar_len(), Q::int(1));
    }

    #[test]
    fn meta_types_map_to_text_kinds() {
        assert_eq!(TextKind::from_meta(0x00), None);
        assert_eq!(TextKind::from_meta(0x03), Some(TextKind::TrackName));
        assert_eq!(TextKind::from_meta(0x05), Some(TextKind::Lyric));
        assert_eq!(TextKind::from_meta(0x0C), Some(TextKind::Other(0x0C)));
        assert_eq!(TextKind::from_meta(0x10), None);
        assert_eq!(TextKind::from_meta(0x2F), None);
    }

    #[test]
    fn report_tokens_are_distinct() {
        let kinds = [
            IgnoredKind::SustainPedal,
            IgnoredKind::Sostenuto,
            IgnoredKind::PitchBend,
            IgnoredKind::ChannelPressure,
            IgnoredKind::PolyPressure,
            IgnoredKind::ControllerCurves,
            IgnoredKind::ProgramChanges,
            IgnoredKind::Sysex,
            IgnoredKind::VelocityChanges,
            IgnoredKind::FurtherPatterns,
            IgnoredKind::FurtherTracks,
            IgnoredKind::ChordPlayback,
            IgnoredKind::DamagedData,
            IgnoredKind::LyricsWithoutNotes,
            IgnoredKind::VersesBeyondLimit,
        ];
        let mut tokens: Vec<&str> = kinds.iter().map(|k| k.token()).collect();
        tokens.sort_unstable();
        tokens.dedup();
        assert_eq!(tokens.len(), kinds.len());
        let ornaments = [
            Ornament::Trill,
            Ornament::Mordent,
            Ornament::Prall,
            Ornament::Turn,
            Ornament::Arpeggio,
            Ornament::Tremolo { strokes: 2 },
        ];
        let mut tokens: Vec<&str> = ornaments.iter().map(|o| o.token()).collect();
        tokens.sort_unstable();
        tokens.dedup();
        assert_eq!(tokens.len(), ornaments.len());
    }

    #[test]
    fn a_fresh_analysis_has_every_note_pending() {
        let mut conductor = Conductor::new(480, 1);
        conductor.tempo.push(TempoEvent {
            tick: 0,
            us_per_quarter: 500_000,
        });
        let notes = (0..3)
            .map(|id| SrcNote {
                id,
                track: 0,
                port: 0,
                ch: 0,
                key: 60 + id as u8,
                vel: 80,
                on: u64::from(id) * 480,
                off: u64::from(id) * 480 + 240,
            })
            .collect::<Vec<_>>();
        assert_eq!(
            notes[1].source(),
            SourceKey {
                track: 0,
                port: 0,
                ch: 0
            }
        );
        let a = Analysis::after_read(Source {
            conductor,
            notes,
            controllers: Controllers::default(),
        });
        assert_eq!(a.stage, Stage::Read);
        assert_eq!(a.note_map, vec![NoteFate::Pending; 3]);
        assert!(a.parts.is_empty() && a.situation.is_none() && a.timing.is_none());
    }

    #[test]
    fn default_parameters_are_the_design_values() {
        let p = Params::default();
        // S3: theta 0.045 quarter, 99 % of the sample, 1e-9 tail
        assert_eq!(p.click_residual_max_micro, 45_000);
        assert_eq!(p.grid_hit_share_micro, 990_000);
        assert_eq!(p.grid_tail_log10_micro, -9_000_000);
        // S4: window 1.5 s, 24 bins of 3 %, fermata at 0.75
        assert_eq!(
            (p.tempo_window_ms, p.tempo_bins, p.tempo_bin_step_micro),
            (1500, 24, 30_000)
        );
        assert_eq!(p.fermata_ratio_micro, 750_000);
        // S7 / S8 / S10 / S11
        assert_eq!(
            (p.grace_max_ms, p.grace_eps_ticks, p.grace_eps_ms),
            (80, 2, 20)
        );
        assert_eq!(p.group_window_ms, 40);
        assert_eq!(
            (p.voice_beam_width, p.spell_pre, p.spell_post),
            (16, 10, 40)
        );
        assert!(p.staccato_min_micro < p.staccato_max_micro);
        assert!(p.swing_min_micro < p.swing_max_micro);
    }
}
