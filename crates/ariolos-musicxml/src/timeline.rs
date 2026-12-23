//! The interpreted score: parts, staves and voices with timed events, before measures exist.

use crate::q::Q;
use ariolos_score::model::Dir;

pub type PartId = usize;
pub type StaffId = usize;
pub type VoiceId = usize;

/// A written pitch: `step` 0..6 is C..B, `alter` in quarter tones, scientific `octave`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SPitch {
    pub step: u8,
    pub alter: i8,
    pub octave: i8,
}

const NATURAL: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];

impl SPitch {
    /// Pitch height in quarter tones.
    pub fn height(self) -> i32 {
        (i32::from(self.octave) * 12 + NATURAL[usize::from(self.step)]) * 2 + i32::from(self.alter)
    }

    /// Diatonic index (octave * 7 + step).
    pub fn diatonic(self) -> i32 {
        i32::from(self.octave) * 7 + i32::from(self.step)
    }

    pub fn transposed(self, iv: Interval) -> Option<SPitch> {
        let d = self.diatonic() + iv.steps;
        let octave = d.div_euclid(7);
        let step = d.rem_euclid(7);
        let natural = (octave * 12 + NATURAL[step as usize]) * 2;
        let alter = self.height() + iv.halves - natural;
        if !(-4..=4).contains(&alter) || !(-20..=30).contains(&octave) {
            return None;
        }
        Some(SPitch {
            step: step as u8,
            alter: alter as i8,
            octave: octave as i8,
        })
    }

    pub fn letter(self) -> &'static str {
        ["C", "D", "E", "F", "G", "A", "B"][usize::from(self.step)]
    }
}

/// Distance between two pitches: diatonic steps and quarter tones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Interval {
    pub steps: i32,
    pub halves: i32,
}

impl Interval {
    pub fn between(from: SPitch, to: SPitch) -> Interval {
        Interval {
            steps: to.diatonic() - from.diatonic(),
            halves: to.height() - from.height(),
        }
    }

    pub fn then(self, o: Interval) -> Interval {
        Interval {
            steps: self.steps + o.steps,
            halves: self.halves + o.halves,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteType {
    Maxima,
    Long,
    Breve,
    /// 1 = whole, 2 = half, ... 1024.
    Frac(u32),
}

impl NoteType {
    pub fn name(self) -> &'static str {
        match self {
            NoteType::Maxima => "maxima",
            NoteType::Long => "long",
            NoteType::Breve => "breve",
            NoteType::Frac(n) => match n {
                1 => "whole",
                2 => "half",
                4 => "quarter",
                8 => "eighth",
                16 => "16th",
                32 => "32nd",
                64 => "64th",
                128 => "128th",
                256 => "256th",
                512 => "512th",
                _ => "1024th",
            },
        }
    }

    /// Number of beams (0 for a quarter or longer).
    pub fn beams(self) -> u32 {
        match self {
            NoteType::Frac(n) if n >= 8 => n.trailing_zeros() - 2,
            _ => 0,
        }
    }

    pub fn length(self) -> Q {
        match self {
            NoteType::Maxima => Q::int(8),
            NoteType::Long => Q::int(4),
            NoteType::Breve => Q::int(2),
            NoteType::Frac(n) => Q::new(1, i128::from(n)).unwrap_or(Q::ONE),
        }
    }
}

/// The written value of a note: type and dots.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Written {
    pub ty: NoteType,
    pub dots: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TupletRef {
    /// Unique per tuplet bracket.
    pub id: usize,
    pub actual: u32,
    pub normal: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GraceInfo {
    pub slash: bool,
    /// Length on the grace timeline, including the local tuplet scale.
    pub length: Q,
    /// Percentage of the previous note stolen by an after-grace.
    pub steal_previous: Option<u32>,
    /// After-graces stay in the measure of their main note.
    pub after: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccMark {
    Force,
    Cautionary,
}

#[derive(Debug, Clone)]
pub struct Head {
    pub pitch: SPitch,
    pub accidental: Option<AccMark>,
    /// `~` written on this chord member.
    pub tie_post: bool,
    pub tie_start: bool,
    pub tie_stop: bool,
    /// A written incoming half tie; independent of a resolved sounding tie.
    pub repeat_tie: bool,
    pub repeat_tie_dir: Option<Dir>,
    /// `\laissezVibrer` applies to this head; a whole-chord mark sets every head.
    pub let_ring: bool,
    pub let_ring_dir: Option<Dir>,
    pub src: Option<usize>,
    pub transposed: bool,
    /// Written on this chord member: the text, and the side when `^` or `_` forces it.
    pub fingerings: Vec<(String, Option<Dir>)>,
    pub parenthesized: bool,
    /// Tied from a differently spelled note (`af'~ gs'`): its accidental still prints.
    pub tie_respelled: bool,
    /// A drum note: canonical name, General MIDI key (none for a drum General MIDI lacks)
    /// and note head; `pitch` is then the display position.
    pub drum: Option<(&'static str, Option<u8>, &'static str)>,
    /// MusicXML notehead of a pitched note other than the normal one (`\deadNote`: "x").
    pub notehead: Option<Notehead>,
    /// `\harmonic` on this note: the touched node of a harmonic (diamond head, harmonic mark).
    pub harmonic: bool,
    /// `\improvisationOn`: no accidental is printed.
    pub hide_accidental: bool,
}

/// A MusicXML notehead shape. `filled` is a fill that does not follow the duration:
/// LilyPond's harmonic head is hollow at every length, `harmonic-black` always black.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Notehead {
    pub shape: &'static str,
    pub filled: Option<bool>,
}

impl Notehead {
    pub const fn shape(shape: &'static str) -> Self {
        Notehead {
            shape,
            filled: None,
        }
    }

    /// The hollow diamond of `\harmonic` and `\harmonicsOn`.
    pub const HARMONIC: Notehead = Notehead {
        shape: "diamond",
        filled: Some(false),
    };

    /// The MusicXML head of a `NoteHead.style`; `None` for the normal head and for styles
    /// MusicXML has no head for (mensural and shape-note styles among them).
    pub fn of_style(style: &str) -> Option<Notehead> {
        Some(match style {
            "cross" => Notehead::shape("x"),
            "xcircle" => Notehead::shape("circle-x"),
            "diamond" => Notehead::shape("diamond"),
            "harmonic" => Notehead::HARMONIC,
            "harmonic-black" => Notehead {
                shape: "diamond",
                filled: Some(true),
            },
            // Hollow up to the half note, black below: a diamond's own fill.
            "harmonic-mixed" => Notehead::shape("diamond"),
            "triangle" => Notehead::shape("triangle"),
            "slash" => Notehead::shape("slash"),
            _ => return None,
        })
    }
}

#[derive(Debug, Clone)]
pub enum EvKind {
    Note(Vec<Head>),
    /// A rest; `pos` for pitched rests, `measure` for full-bar rests (`R`).
    Rest {
        pos: Option<SPitch>,
        measure: bool,
    },
    Skip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Start,
    Stop,
}

/// Notation attached to one event (MusicXML `<notations>` and friends).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mark {
    Articulation(&'static str),
    OtherArticulation(String),
    Ornament(&'static str),
    /// The mordent family: `inverted` for the prall sign, `long` for the doubled sign, with
    /// the hook or line the sign starts (`approach`) or ends (`departure`) with.
    Mordent {
        inverted: bool,
        long: bool,
        approach: Option<&'static str>,
        departure: Option<&'static str>,
    },
    /// Placement and MusicXML fermata shape ("" for the normal sign).
    Fermata(Option<Dir>, &'static str),
    Arpeggiate(Arpeggio),
    Glissando(Side),
    TrillSpan(Side),
    /// The auxiliary note of `\pitchedTrill`.
    TrillPitch(SPitch),
    Slur(Side, u32),
    Breath,
    Caesura,
    Tremolo(TremoloKind, u32),
    Technical(&'static str),
    /// The text (`3`, `4-5`), and the side when `^` or `_` forces it.
    Fingering(String, Option<Dir>),
    StringNumber(i64),
    /// `\laissezVibrer`: every head lets ring.
    LetRing,
}

/// An `\arpeggio` in the style in force: a roll up, down or without arrow, or the bracket of
/// a chord not to be rolled. `staff`: the roll is drawn per staff (no `connectArpeggios`
/// across the staves of its part).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Arpeggio {
    pub style: ArpeggioStyle,
    pub per_staff: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ArpeggioStyle {
    #[default]
    Normal,
    Up,
    Down,
    Bracket,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TremoloKind {
    Single,
    Start,
    Stop,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextRun {
    pub text: String,
    pub italic: bool,
    pub bold: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DirKind {
    Dynamic(String),
    /// A hairpin start ("crescendo", "diminuendo") or its "stop". `niente`: the circled tip
    /// (from or to nothing) is at this end; `number` tells overlapping hairpins of one part
    /// apart (set when the part is laid out).
    Wedge {
        ty: &'static str,
        niente: bool,
        number: u32,
    },
    Words(Vec<TextRun>),
    Dashes(Side),
    Pedal(PedalMark),
    /// A markup that mixes dynamics and words (`\markup { \dynamic p \italic dolce }`), in
    /// order; `editorial`: the dynamics are in brackets.
    DynamicText {
        parts: Vec<DynPart>,
        editorial: bool,
    },
    /// `\tempo \markup { \rhythm {..} = \rhythm {..} }`: two note groups set equal.
    MetricRelation(Vec<MetNote>, Vec<MetNote>),
    OctaveShift(&'static str, u32),
    Rehearsal {
        text: String,
        bold: bool,
    },
    /// `\mark \default` (None) or `\mark #n`, lettered per part in time order.
    MarkAuto(Option<u32>),
    Segno,
    Coda,
    /// `\segnoMark` or `\codaMark`: the sign `count` times side by side (the second segno is
    /// two signs), at the start of the measure at its moment, or at the end of the one that
    /// ends there (`end`: the coda, as LilyPond keeps it at the end of a line).
    Signs {
        sign: FormSign,
        count: u8,
        end: bool,
    },
    Tempo {
        words: Vec<TextRun>,
        unit: Option<Written>,
        bpm: Option<(i64, Option<i64>)>,
    },
    /// `\startTextSpan` / `\stopTextSpan` with the text of the latest
    /// `\override TextSpanner.bound-details.left.text` (both ends carry it): words and dashes
    /// (`rit. - - -`), read for playback too.
    TextSpan {
        side: Side,
        words: Vec<TextRun>,
    },
    /// A mark of the musical form: the signs and instructions of `\repeat segno`, `\fine`,
    /// `\jump` and `\textEndMark`, with the playback jump as MusicXML `<sound>` attributes
    /// (in order). `end`: it belongs to the end of the measure that ends at its moment.
    /// Without sign and words only the `<sound>` is written.
    Form {
        sign: Option<FormSign>,
        words: Vec<TextRun>,
        sound: Vec<(&'static str, String)>,
        end: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormSign {
    Segno,
    Coda,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DynPart {
    Dynamic(String),
    Words(TextRun),
}

/// One note of a metric relation: its value, beams (level, state) and, for a tuplet's first
/// or last note, the tuplet side with its ratio (actual, normal).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetNote {
    pub written: Written,
    pub beams: Vec<(u32, &'static str)>,
    pub tuplet: Option<(Side, u32, u32)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pedal {
    Sustain,
    Sostenuto,
    UnaCorda,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PedalAction {
    Down,
    Up,
    /// Up and down at once (one mark in the bracket styles).
    Change,
}

/// `pedalSustainStyle` and its kin: printed text (`Ped.` / `*`), a bracket line, or both.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PedalStyle {
    #[default]
    Text,
    Bracket,
    Mixed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PedalMark {
    pub pedal: Pedal,
    pub action: PedalAction,
    pub style: PedalStyle,
}

/// `\repeat percent`: `count` passes of `len` from `start` in one staff, written out; the
/// passes after the first are printed as repeat signs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Percent {
    pub staff: StaffId,
    pub start: Q,
    pub len: Q,
    pub count: u32,
    /// The pattern's notes are all of one length with this many beams (slashes of a beat
    /// repeat); `None` for mixed lengths.
    pub beams: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirEv {
    pub kind: DirKind,
    pub placement: Option<&'static str>,
    /// Source offset of the directive, for the source map.
    pub src: Option<usize>,
    /// While walking for the engraving: the entry of a dynamic, hairpin, text crescendo or
    /// text span in its voice's log (`posts::DynEntry`), until the walk settles them.
    pub tag: Option<DynTag>,
}

/// A voice and an index into the log of its dynamics (`posts::PostState::dyn_log`).
pub type DynTag = (VoiceId, usize);

/// `melismaBusyProperties`: which of `\melisma`, slurs, ties and beams hold a lyric
/// melisma. LilyPond's default lists all of them (a beam only counts with automatic beaming
/// off).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MelismaBusy {
    /// `melismaBusy`, set by `\melisma` .. `\melismaEnd`.
    pub manual: bool,
    pub slur: bool,
    pub tie: bool,
    pub beam: bool,
}

impl Default for MelismaBusy {
    fn default() -> Self {
        MelismaBusy {
            manual: true,
            slur: true,
            tie: true,
            beam: true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct LyricSyl {
    pub verse: u32,
    /// Text between elisions, each in runs of one font style (one `<text>` each).
    /// Adjacent runs within a group are one syllable, not an elision.
    pub text: Vec<Vec<TextRun>>,
    pub syllabic: &'static str,
    pub extend: bool,
    /// The verse's `\set stanza` label (`<lyric name>`).
    pub name: Option<String>,
    /// Printed above the staff (`alignAboveContext`).
    pub above: bool,
}

#[derive(Debug, Clone)]
pub struct Event {
    pub onset: Q,
    /// Sounding length (0 for grace notes).
    pub dur: Q,
    pub kind: EvKind,
    /// Written value; `None` for whole-bar rests and lengths without a note value.
    pub written: Option<Written>,
    pub tuplets: Vec<TupletRef>,
    pub grace: Option<GraceInfo>,
    pub staff: StaffId,
    /// Staff named by the last `\change Staff`, resolved after walking.
    pub staff_name: Option<String>,
    pub stem: Option<Dir>,
    pub auto_beam: bool,
    pub manual_beam: Option<Side>,
    pub melisma_busy: MelismaBusy,
    /// Inside `\melisma` .. `\melismaEnd` (the Voice's `melismaBusy`).
    pub melisma: bool,
    pub marks: Vec<Mark>,
    /// Explicit side of the trill span starting on this event; no playback effect.
    pub trill_dir: Option<Dir>,
    /// Directions printed before this event.
    pub dirs: Vec<DirEv>,
    /// Directions printed after this event (the dashes of a text crescendo).
    pub dirs_after: Vec<DirEv>,
    pub lyrics: Vec<LyricSyl>,
    /// `~` on the whole event.
    pub tie_post: bool,
    pub slur_open: bool,
    pub slur_close: bool,
    /// Net implicit grace-slur change for lyric melismata. The slur starts on the first
    /// grace note and ends on the next note after its group, including another grace.
    /// A stop and start on the same note cancel here; both remain in `marks`.
    pub grace_slur: Option<Side>,
    /// Slur marks above that LilyPond does not engrave as they stand: (side, number, the
    /// number it engraves), `None` where it ignores the `(` or `)`. Applied for the MusicXML
    /// only; the playback reads the marks as written.
    pub slur_fixes: Vec<(Side, u32, Option<u32>)>,
    pub src: Option<usize>,
    /// Notated length in whole notes (dots and scale, no tuplet), for the source map.
    pub notated: Q,
    /// For split pieces: true on every piece after the first.
    pub continuation: bool,
    pub tremolo_beams: Option<u32>,
    pub chord_repeat: bool,
    /// Moment of a delayed turn (`\after d \turn`), for playback.
    pub turn_at: Option<Q>,
}

#[derive(Debug, Clone)]
pub enum Anchor {
    /// At a moment in one staff, preferably in the given voice.
    Time {
        staff: StaffId,
        voice: Option<VoiceId>,
        at: Q,
    },
}

#[derive(Debug, Clone)]
pub struct TimedDir {
    pub dir: DirEv,
    pub anchor: Anchor,
    /// Insertion order (directions at one moment keep their order).
    pub seq: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clef {
    pub sign: &'static str,
    pub line: Option<u32>,
    pub octave: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Key {
    pub fifths: i32,
    pub mode: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Transp {
    pub diatonic: i32,
    pub chromatic: i32,
    pub octave: i32,
}

#[derive(Debug, Clone)]
pub struct Staff {
    pub part: PartId,
    /// 1-based staff number inside the part.
    pub number: u32,
    pub name: Option<String>,
    pub clefs: Vec<(Q, usize, Clef)>,
    pub keys: Vec<(Q, usize, Key)>,
    pub transpositions: Vec<(Q, usize, Transp)>,
    pub implicit_voice: Option<VoiceId>,
    pub drum: bool,
    /// Staff lines other than five (`\override StaffSymbol.line-count` in `\with`, one for a
    /// RhythmicStaff).
    pub lines: Option<u32>,
    /// A RhythmicStaff: LilyPond prints no clef on it (it has no Clef_engraver).
    pub clef_hidden: bool,
}

#[derive(Debug, Clone)]
pub struct Voice {
    pub part: PartId,
    pub home: StaffId,
    pub name: Option<String>,
    pub hint: u32,
    /// 0 for staff voices and voices with `\voiceOne`..`\voiceFour`, 1 for other
    /// temporary voices (numbered after the others).
    pub priority: u8,
    pub events: Vec<Event>,
    /// Absorbed into this voice when it has no sounding events.
    pub merge_into: Option<VoiceId>,
    pub number: u32,
    /// Start and end of each first branch of `<< .. \\ .. >>`: LilyPond engraves it in a
    /// Voice context of its own ("1"), so no beam crosses these moments.
    pub branches: Vec<(Q, Q)>,
    /// A `NullVoice`: it aligns lyrics and is never played.
    pub null: bool,
}

#[derive(Debug, Clone)]
pub struct Part {
    pub name: Option<String>,
    pub abbr: Option<String>,
    pub midi: Option<String>,
    pub staves: Vec<StaffId>,
    pub dirs: Vec<TimedDir>,
    pub drum: bool,
    /// Instrument changes in the music (`\set Staff.instrumentName` / `midiInstrument`
    /// after the start), in time order: the part's name, short name and MIDI instrument
    /// from that moment on.
    pub changes: Vec<InstrumentChange>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstrumentChange {
    pub at: Q,
    pub name: Option<String>,
    pub abbr: Option<String>,
    pub midi: Option<String>,
}

impl Part {
    /// The MIDI instrument in force at moment `t`.
    pub fn midi_at(&self, t: Q) -> Option<&str> {
        self.changes
            .iter()
            .rev()
            .find(|c| c.at <= t)
            .map_or(self.midi.as_deref(), |c| c.midi.as_deref())
    }
}

#[derive(Debug, Clone)]
pub struct Group {
    pub first: PartId,
    /// Exclusive end.
    pub end: PartId,
    pub symbol: &'static str,
    /// Bar lines drawn through the group's staves: a StaffGroup's, not a ChoirStaff's.
    pub barline: bool,
    pub name: Option<String>,
    pub abbr: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSig {
    pub num: u32,
    pub den: u32,
    pub numeric: bool,
}

/// Beaming settings that differ from the time signature's defaults (Timing's `beatBase`,
/// `beatStructure`, `beamExceptions`). Every `\time` starts a new rule; `\time 2,2,3 7/8`
/// gives it a beat structure.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BeatRule {
    /// Beat lengths in `base` units (in 1/den units without a `base`).
    pub structure: Option<Vec<i64>>,
    pub base: Option<Q>,
    /// `beamExceptions` that replace the meter's: `end` groups (in units of the note
    /// length) by note length; empty, the beat structure alone decides.
    pub exceptions: Option<Vec<(Q, Vec<i64>)>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RepeatEv {
    Forward,
    Backward(Option<u32>),
    EndingStart(String),
    EndingStop(String),
    EndingDiscontinue(String),
}

#[derive(Debug, Clone, Default)]
pub struct Header {
    pub fields: Vec<(String, Vec<TextRun>)>,
}

impl Timeline {
    /// Leading graces still to come after a staff command, measured back from the main note.
    pub fn staff_command_grace_time(
        &self,
        seq: usize,
        staff: StaffId,
        at: Q,
    ) -> crate::error::R<Q> {
        let position = self.staff_command_positions.get(&seq).copied().or_else(|| {
            let v = self.staves[staff].implicit_voice?;
            let next = self.voices[v].events.partition_point(|e| e.onset < at);
            Some((v, next))
        });
        let events = position
            .and_then(|(v, next)| self.voices[v].events.get(next..))
            .unwrap_or_default();
        events
            .iter()
            .take_while(|e| e.onset == at)
            .map_while(|e| e.grace.filter(|g| !g.after))
            .try_fold(Q::ZERO, |sum, g| sum.add(g.length))
    }

    pub fn previous_graces(&self, seq: usize, at: Q) -> usize {
        self.staff_command_positions
            .get(&seq)
            .and_then(|&(v, next)| self.voices[v].events.get(..next))
            .unwrap_or_default()
            .iter()
            .rev()
            .take_while(|e| e.onset == at && e.grace.is_some_and(|g| !g.after))
            .count()
    }

    /// Cadenzas as `[on, off)`: timing stops at `\cadenzaOn` and resumes at the next
    /// `\cadenzaOff` (or the end). Sorted and disjoint; empty ones are left out.
    pub fn cadenzas(&self) -> Vec<(Q, Q)> {
        let mut marks = self.cadenza_marks.clone();
        // At one moment an off closes the earlier cadenza before an on opens the next.
        marks.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
        let mut out = Vec::new();
        let mut open: Option<Q> = None;
        for (t, on) in marks {
            match (on, open) {
                (true, None) => open = Some(t),
                (false, Some(from)) => {
                    if t > from {
                        out.push((from, t));
                    }
                    open = None;
                }
                _ => {}
            }
        }
        if let Some(from) = open.filter(|f| *f < self.end) {
            out.push((from, self.end));
        }
        out
    }

    /// The beaming rule in force at moment `t`.
    pub fn beat_rule_at(&self, t: Q) -> Option<&BeatRule> {
        self.beat_rules
            .iter()
            .filter(|(m, _, _)| *m <= t)
            .max_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)))
            .map(|(_, _, r)| r)
    }
}

impl Header {
    pub fn get(&self, name: &str) -> Option<String> {
        self.fields
            .iter()
            .rev()
            .find(|(k, _)| k == name)
            .map(|(_, v)| {
                v.iter()
                    .map(|r| r.text.as_str())
                    .collect::<Vec<_>>()
                    .join(" ")
            })
    }
}

#[derive(Debug, Clone, Default)]
pub struct Timeline {
    pub header: Header,
    pub parts: Vec<Part>,
    pub staves: Vec<Staff>,
    pub voices: Vec<Voice>,
    pub groups: Vec<Group>,
    pub times: Vec<(Q, usize, TimeSig)>,
    /// Beaming rules from a moment on (absent: the time signature's defaults).
    pub beat_rules: Vec<(Q, usize, BeatRule)>,
    pub partials: Vec<(Q, Q)>,
    pub barlines: Vec<(Q, String)>,
    /// Printed volta repeats: repeat barlines and endings.
    pub repeats: Vec<(Q, usize, RepeatEv)>,
    /// Sequence numbers of the repeats above that are manual bar lines (`\bar ".|:"`):
    /// played like the others, while LilyPond's MIDI plays them once.
    pub manual_repeats: Vec<usize>,
    /// The interpretation is of a `\midi`-only score, not of the engraved one.
    pub other_score: bool,
    /// The same structure for `\repeat segno`: played like a volta repeat, printed with
    /// segno, coda and D.C./D.S. marks instead (`DirKind::Form`).
    pub segno_repeats: Vec<(Q, usize, RepeatEv)>,
    /// `\volta n` music inside a printed repeat's body or alternative: `[from, to)` is
    /// played only on the listed passes (none: `\volta #'()`).
    pub volta_music: Vec<(Q, Q, Vec<u32>)>,
    /// `\unfolded` music inside a printed repeat was left out (it is only played).
    pub unfolded: bool,
    /// Only in a playback interpretation: `[from, to)` holds `\unfolded` music, played but
    /// not printed (sorted, disjoint).
    pub unprinted: Vec<(Q, Q)>,
    pub percents: Vec<Percent>,
    /// `\cadenzaOn` (true) and `\cadenzaOff` at a moment (Timing is shared by all staves).
    pub cadenza_marks: Vec<(Q, bool)>,
    /// Compressed full-bar rests switched on (true) or off at a moment.
    pub compress: Vec<(Q, bool)>,
    /// `extraNatural` set (None: unset) at a moment, for one staff or (None) the score.
    pub extra_natural: Vec<(Q, Option<StaffId>, Option<bool>)>,
    /// Forced line breaks (`\break`; true for `\pageBreak`) at a moment.
    pub breaks: Vec<(Q, bool)>,
    /// Source offset of clef, key, time and transposition events, by their sequence number.
    pub srcs: std::collections::HashMap<usize, usize>,
    /// Written voice and index of the following event for clef and octave commands.
    pub staff_command_positions: std::collections::HashMap<usize, (VoiceId, usize)>,
    /// Source offset of each part's own `\time` at a moment.
    pub time_srcs: std::collections::HashMap<(PartId, Q), usize>,
    /// Post-events of dissolved spacer lines: (voice they moved to, moment, head offset).
    pub moved_attach: Vec<(VoiceId, Q, usize)>,
    /// Chord symbols (ChordNames), in the part of the staff they belong to.
    pub harmonies: Vec<HarmonyEv>,
    /// Figured bass groups (FiguredBass), in the part of their bass staff.
    pub figures: Vec<FigureEv>,
    pub end: Q,
}

#[derive(Debug, Clone)]
pub struct HarmonyEv {
    pub at: Q,
    pub staff: StaffId,
    pub harmony: crate::harmony::Harmony,
    /// False for a chord `chordChanges` does not print again.
    pub print: bool,
    pub seq: usize,
}

#[derive(Debug, Clone)]
pub struct FigureEv {
    pub at: Q,
    pub dur: Q,
    pub staff: StaffId,
    pub figures: Vec<crate::figures::Figure>,
    pub seq: usize,
}
