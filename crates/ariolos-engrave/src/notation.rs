//! Notation decisions per measure, from the IR alone (no x positions): staff positions, head
//! shapes, printed accidentals, stems, flags and beam groups, tuplet brackets, rest positions,
//! dots, key signatures.
//!
//! [`notate_measure`] is a pure function of one measure, the piece's staves and voices, and the
//! [`CarryState`] entering the measure, so the layout can cache its result per measure under
//! that key. [`notate`] runs it over the whole piece, measure by measure.
//!
//! What crosses a bar line ([`CarryState`]):
//! - Clef and key need no carrying: the IR gives every measure the clef and key in effect at
//!   its start ([`ir::StaffAttrs`]) and the clef changes inside it ([`ir::Measure::clef_changes`],
//!   which set the staff positions of the events from their onset on). The previous key is
//!   carried only for the cancellation naturals of a key change.
//! - Accidentals never carry: a sign lasts to the end of its measure (the common convention,
//!   which every reader knows). The exception is a tie: a head tied over the bar line prints no sign,
//!   and its line and octave then count as "unknown" for the rest of the measure, so the next
//!   untied note there prints its sign again. Inside the measure, heads of one moment on one
//!   line and octave with different alterations each print their sign when one of them is
//!   struck (a head tied in beside it too), and a head struck sets
//!   the memory before a tie continuing beside it (see `accidentals()`): there the engraver
//!   differs from LilyPond's default style and from the MusicXML export.
//! - Nothing else: stem context and beaming look only inside the measure.
//!
//! Staff positions are steps (half spaces): 0 = middle line, positive = up.
//!
//! Drum staves ([`StaffKind::Drum`]): a drum head's staff position, notehead and stem side come
//! from the drum table ([`drum_style`]), not from a pitch and clef; no key signature, no
//! accidentals. In a single voice a stem points up when a hand plays (drums, cymbals, the
//! hi-hat played with sticks) and down when only feet play (bass drums, the hi-hat pedal), the
//! common drumset convention; in `<< { } \\ { } >>` the voices keep their sides as written.

use std::cmp::Ordering;
use std::collections::HashMap;

use ariolos_score::frac::Frac;

use crate::ir::{
    self, AccidentalRequest, BeamMark, Clef, Drum, Event, EventKind, KeySig, Measure, Piece, Pitch, Side,
    Sound, StaffKind, TimeSig, VoiceMeasure,
};

// ------------------------------------------------------------------------------------------
// Output
// ------------------------------------------------------------------------------------------

/// The notation of a whole piece: one entry per [`Piece::measures`] entry.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Notated {
    pub measures: Vec<MeasureNotation>,
}

/// The notation of one measure.
#[derive(Debug, Clone, PartialEq)]
pub struct MeasureNotation {
    /// Per staff, in [`Piece::staves`] order.
    pub staves: Vec<StaffNotation>,
    /// Parallel to [`Measure::voices`].
    pub voices: Vec<VoiceNotation>,
}

/// Clef and key signature of a staff at the start of a measure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StaffNotation {
    pub clef: Clef,
    pub key: KeySig,
    /// The key signature's signs in print order, left to right (printed at every line start
    /// and where [`ir::StaffAttrs::key_change`] is set). Empty for C major, A minor and on a
    /// drum staff (a percussion clef on a pitched staff places it as an alto clef does).
    pub key_signature: Vec<KeyAccidental>,
    /// Naturals printed before the new signature on a key change: one for every step the old
    /// key alters and the new key leaves natural or alters otherwise, at the old sign's place,
    /// in the old key's order, so they read as the old signature cancelled (what the MusicXML
    /// export marks with `<cancel>`). Empty without a key change.
    pub key_cancellation: Vec<KeyAccidental>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyAccidental {
    pub sign: Sign,
    /// Staff position.
    pub pos: i32,
}

/// The notation of one voice in one measure.
#[derive(Debug, Clone, PartialEq)]
pub struct VoiceNotation {
    /// Index into [`Piece::voices`].
    pub voice: usize,
    /// Parallel to [`VoiceMeasure::events`].
    pub events: Vec<EventNotation>,
    /// Beam groups in order of their first event.
    pub beams: Vec<BeamGroup>,
    /// Parallel to [`VoiceMeasure::tuplets`].
    pub tuplets: Vec<TupletNotation>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EventNotation {
    pub item: Item,
    /// Augmentation dots from the written duration (none on whole-bar rests and spacers).
    pub dots: u8,
    /// Stem direction; `None` for whole notes, breves, rests and spacers.
    pub stem: Option<Dir>,
    /// Flags from the written duration: eighth 1, sixteenth 2 ... 128th 5. Drawn as flags when
    /// [`EventNotation::beam`] is `None`, as beams otherwise.
    pub flags: u8,
    /// Index into [`VoiceNotation::beams`].
    pub beam: Option<usize>,
    /// The side of the voice in a texture of several voices (voice role or `<< \\ >>` branch:
    /// odd up, even down), for dots on lines, ties, articulations and rests. `None` in a
    /// single voice, except for drum chords in a single voice: their stem side (hands up, feet
    /// down), as a kit's two voices would have it; a drum grace note the side away from its
    /// stem (its slur at the heads).
    pub voice_dir: Option<Dir>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    /// Heads parallel to the IR chord's heads (source order, not sorted).
    Chord(Vec<HeadNotation>),
    Rest(RestNotation),
    /// A whole-bar rest (`R`): printed centred in the measure, never dotted.
    MeasureRest(RestNotation),
    Spacer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeadNotation {
    /// Staff position from the clef (`"treble_8"` and `"bass_8"` place a note an octave above
    /// its sounding pitch, like LilyPond), or of a drum from the drum table ([`drum_style`]).
    pub pos: i32,
    /// The head by duration.
    pub shape: HeadShape,
    /// The head's form: [`HeadStyle::Normal`] for pitched notes, a drum's from the drum table.
    pub style: HeadStyle,
    pub accidental: Option<PrintedAccidental>,
    /// The head continues a tie from the previous note of its voice (equal pitch or drum).
    pub tied: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeadShape {
    DoubleWhole,
    Whole,
    Half,
    Black,
}

/// The form of a notehead apart from its duration (SMuFL's notehead sets). Each has a
/// whole, half and black head; a breve takes the whole head's form where SMuFL has none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HeadStyle {
    Normal,
    /// A cross: cymbals and the hi-hat.
    X,
    /// A cross in a circle.
    CircleX,
    /// A triangle pointing up.
    Triangle,
    Diamond,
}

/// Who plays a drum: its stem side when one voice holds the whole kit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Limb {
    Hand,
    Foot,
}

/// How a drum is written on a drum staff ([`drum_style`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrumStyle {
    /// Staff position (steps from the middle line).
    pub pos: i32,
    pub head: HeadStyle,
    pub limb: Limb,
    /// A playing technique printed over or under the note, by LilyPond script name: `open`
    /// (o), `halfopen` (a circle with a slash) and `stopped` (+). The front end adds it to the
    /// event's marks, so the marks layout places it like any articulation.
    pub script: Option<(&'static str, Side)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrintedAccidental {
    pub sign: Sign,
    /// Cautionary (`c'?`): printed in parentheses.
    pub cautionary: bool,
}

/// An accidental sign. `NaturalSharp` and `NaturalFlat` are LilyPond's `extraNatural`: a sign
/// that lessens an alteration in force (double sharp to sharp) gets a natural first (SMuFL
/// `accidentalNaturalSharp`, `accidentalNaturalFlat`, or two glyphs).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sign {
    DoubleFlat,
    Flat,
    Natural,
    Sharp,
    DoubleSharp,
    NaturalFlat,
    NaturalSharp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RestNotation {
    /// A written pitch fixes this rest's height even when another voice is present.
    pub fixed: bool,
    /// The rest glyph as a duration base ([`ir::Written::base`]): -1 breve, 0 whole, 1 half,
    /// 2 quarter, 3 eighth ... 7 128th.
    pub glyph: i8,
    /// Staff position of the glyph's SMuFL origin: the line a whole rest hangs from, the line a
    /// half rest or breve rest sits on, the centre line of the shorter rests.
    pub pos: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Dir {
    Up,
    Down,
}

impl Dir {
    pub fn sign(self) -> i32 {
        match self {
            Dir::Up => 1,
            Dir::Down => -1,
        }
    }
}

/// The side a partial beam (beamlet) points to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Hook {
    Left,
    Right,
}

/// Events under one beam.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BeamGroup {
    /// Event indices into [`VoiceMeasure::events`], ascending; two or more.
    pub events: Vec<usize>,
    /// Common stem direction (the beam's side).
    pub dir: Dir,
    /// The beam runs between two staves (`\change Staff`): the notes of the upper one stem down
    /// to it, those of the lower one up, whatever `dir` says.
    pub knee: bool,
    /// Beams per event, parallel to `events`.
    pub counts: Vec<u8>,
    /// Beam segments by level (1 = primary), each from one event to another; a segment with
    /// `first == last` is a beamlet pointing to `hook`.
    pub segments: Vec<BeamSegment>,
    /// A group of grace notes.
    pub grace: bool,
    /// A two-note tremolo (`\repeat tremolo`): `counts` holds the tremolo's beams; as many of
    /// them as the written value has flags join the stems, the others float between them
    /// (Gould, "Tremolos"). The notes of a whole-note tremolo have no
    /// stems.
    pub tremolo: bool,
}

/// What a group of [`BeamGroup`] is made of, while notating.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BeamKind {
    Main,
    Grace,
    /// A two-note tremolo with this many beams.
    Tremolo(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BeamSegment {
    pub level: u8,
    /// Event indices into [`VoiceMeasure::events`].
    pub first: usize,
    pub last: usize,
    /// Set for a beamlet (`first == last`).
    pub hook: Option<Hook>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TupletNotation {
    /// The printed number (`\tuplet 3/2` prints 3).
    pub number: u32,
    /// A bracket is drawn unless one beam group holds exactly the tuplet's notes.
    pub bracket: bool,
    /// Above or below the notes: the voice's side, else the stem side.
    pub side: Dir,
}

/// What a measure needs from the measures before it. See the module documentation.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct CarryState {
    /// Key per staff at the end of the previous measure; empty before the first measure.
    pub keys: Vec<KeySig>,
    /// Heads tied over the bar line into this measure, sorted.
    pub ties: Vec<TiedHead>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TiedHead {
    /// Index into [`Piece::voices`].
    pub voice: usize,
    /// `<< \\ >>` branch ([`Event::sub`]).
    pub sub: u8,
    pub sound: Sound,
    /// Another voice changed the staff clef while this note was sounding.
    pub crossed_clef: bool,
}

// ------------------------------------------------------------------------------------------
// Entry points
// ------------------------------------------------------------------------------------------

/// Notation of every measure, carrying [`CarryState`] from one measure to the next.
pub fn notate(piece: &Piece) -> Notated {
    let mut state = CarryState::default();
    let mut measures = Vec::with_capacity(piece.measures.len());
    for index in 0..piece.measures.len() {
        let (m, next) = notate_measure(piece, index, &state);
        measures.push(m);
        state = next;
    }
    Notated { measures }
}

/// Notation of measure `index` given the state entering it; also returns the state leaving it.
/// Reads only that measure, [`Piece::staves`] and [`Piece::voices`].
pub fn notate_measure(
    piece: &Piece,
    index: usize,
    entering: &CarryState,
) -> (MeasureNotation, CarryState) {
    let Some(m) = piece.measures.get(index) else {
        let empty = MeasureNotation { staves: Vec::new(), voices: Vec::new() };
        return (empty, entering.clone());
    };
    let staves = (0..piece.staves.len()).map(|s| staff_notation(piece, m, s, entering)).collect();
    let sides = visit_sides(piece, m);
    let mut voices: Vec<VoiceNotation> =
        m.voices.iter().enumerate().map(|(vi, vm)| notate_voice(piece, m, vi, vm, &sides)).collect();
    accidentals(piece, m, entering, &mut voices);
    let next = CarryState { keys: m.staves.iter().map(|a| a.key).collect(), ties: leaving_ties(piece, m) };
    (MeasureNotation { staves, voices }, next)
}

/// Staff position of a written pitch under a clef.
pub fn staff_pos(clef: Clef, pitch: Pitch) -> i32 {
    pitch.diatonic() - middle_line(clef)
}

/// Diatonic number ([`Pitch::diatonic`]) of the pitch on the middle line.
fn middle_line(clef: Clef) -> i32 {
    28 - clef.data().middle_c()
}

// ------------------------------------------------------------------------------------------
// Drums
// ------------------------------------------------------------------------------------------

/// Where and how a drum is written on a five-line drum staff. Positions as steps from the
/// middle line, named here as on a treble staff (F4 = -3, C5 = +1, G5 = +5).
///
/// The drum set follows Norman Weinberg's drumset notation guide (Percussive Arts Society) as
/// LilyPond's `weinberg-drums-style` does: 18 of its 22 entries are equal. The four that
/// differ: `chinesecymbal` has a circled cross (LilyPond: a cross), `closedhihat` no sign
/// (LilyPond: stopped), `cowbell` stands on G5 (LilyPond: E5) and `ridecymbala` on F5
/// (LilyPond: D5). The key: bass drum F4, snare C5, toms
/// downwards from the top of the staff to the floor tom A4, ride cymbal on the top line F5,
/// hi-hat with sticks G5 and with the foot D4 under the staff, crash cymbal A5 on the ledger
/// line; drums with normal heads, cymbals and the hi-hat with crosses (Gould, "Behind Bars",
/// "Percussion": distinct heads for distinct instruments of one staff). Within that:
/// - Six toms (General MIDI has six) in pitch order: floor toms G4 and A4, the low tom on the
///   middle line, then D5, E5 and F5 (the snare's space stays the snare's).
/// - Cross stick (`sidestick`): a cross in the snare's space (PAS). The second bass drum
///   (`acousticbassdrum`, General MIDI's "bass drum 2") under the first, E4. The electric
///   snare is the kit's snare too.
/// - Hi-hat states by a sign above the cross: `openhihat` o, `halfopenhihat` the half-open
///   circle, `closedhihat` and `hihat` no sign (a plain hi-hat note is closed); `splashhihat`
///   (the foot's splash) the foot's cross with o below.
/// - The second ride a step under the first, the bell of the ride a diamond on the ride's line;
///   the second crash a step above the first; splash and china cymbals a circled cross at the
///   height of the first and second crash.
///
/// No standard places the rest on a drum-set staff; this placement keeps every one of them
/// apart from the drum set and from each other by position or head, high instruments high:
/// - Hand drums (normal heads) on the tom places, high to low: bongos F5 and E5, timbales D5
///   and B4, congas A4 and G4 (a part rarely has both toms and hand drums); the cuica under
///   the staff on C4. Muted strokes +, open strokes o.
/// - Bells and blocks with triangle heads: claves C5, woodblocks D5 and E5, cowbell G5,
///   agogo A5 and B5, triangle C6 (muted +).
/// - Shakers and scrapers with diamonds: guiro D5 (short) and E5, cabasa G5, maracas A5,
///   vibraslap B5, whistles C6 (long) and D6 (short).
/// - Tambourine and hand clap with a circled cross: tambourine C6, hand clap in the snare's
///   space.
///
/// Signs go above the note, for notes under the staff (foot splash, cuica) below it. One
/// voice puts the stems of hands up and of feet down ([`Limb`]).
pub fn drum_style(d: Drum) -> DrumStyle {
    use Drum::*;
    use HeadStyle as H;
    let (pos, head) = match d {
        // Drum set.
        AcousticBassDrum => (-4, H::Normal),
        BassDrum => (-3, H::Normal),
        LowFloorTom => (-2, H::Normal),
        HighFloorTom => (-1, H::Normal),
        LowTom => (0, H::Normal),
        Snare | AcousticSnare | ElectricSnare => (1, H::Normal),
        SideStick | HiSideStick | LoSideStick => (1, H::X),
        LowMidTom => (2, H::Normal),
        HiMidTom => (3, H::Normal),
        HighTom => (4, H::Normal),
        PedalHiHat | SplashHiHat => (-5, H::X),
        HiHat | ClosedHiHat | OpenHiHat | HalfOpenHiHat => (5, H::X),
        RideCymbal | RideCymbalA => (4, H::X),
        RideBell => (4, H::Diamond),
        RideCymbalB => (3, H::X),
        CrashCymbal | CrashCymbalA => (6, H::X),
        SplashCymbal => (6, H::CircleX),
        CrashCymbalB => (7, H::X),
        ChineseCymbal => (7, H::CircleX),
        // Hand drums.
        HiBongo | OpenHiBongo | MuteHiBongo => (4, H::Normal),
        LoBongo | OpenLoBongo | MuteLoBongo => (3, H::Normal),
        HiTimbale => (2, H::Normal),
        LoTimbale => (0, H::Normal),
        HiConga | OpenHiConga | MuteHiConga => (-1, H::Normal),
        LoConga | OpenLoConga | MuteLoConga => (-2, H::Normal),
        MuteCuica | OpenCuica => (-6, H::Normal),
        // Bells and blocks.
        Claves => (1, H::Triangle),
        LoWoodBlock => (2, H::Triangle),
        HiWoodBlock => (3, H::Triangle),
        Cowbell => (5, H::Triangle),
        LoAgogo => (6, H::Triangle),
        HiAgogo => (7, H::Triangle),
        Triangle | OpenTriangle | MuteTriangle => (8, H::Triangle),
        // Shakers and scrapers.
        ShortGuiro => (2, H::Diamond),
        Guiro | LongGuiro => (3, H::Diamond),
        Cabasa => (5, H::Diamond),
        Maracas => (6, H::Diamond),
        Vibraslap => (7, H::Diamond),
        LongWhistle => (8, H::Diamond),
        ShortWhistle => (9, H::Diamond),
        // Jingles and claps.
        Tambourine => (8, H::CircleX),
        HandClap => (1, H::CircleX),
    };
    let limb = match d {
        AcousticBassDrum | BassDrum | PedalHiHat | SplashHiHat => Limb::Foot,
        _ => Limb::Hand,
    };
    let script = match d {
        OpenHiHat | OpenHiBongo | OpenLoBongo | OpenHiConga | OpenLoConga => Some(("open", Side::Above)),
        HalfOpenHiHat => Some(("halfopen", Side::Above)),
        // Under the staff: the sign goes under the note.
        SplashHiHat | OpenCuica => Some(("open", Side::Below)),
        MuteCuica => Some(("stopped", Side::Below)),
        MuteHiBongo | MuteLoBongo | MuteHiConga | MuteLoConga | MuteTriangle => Some(("stopped", Side::Above)),
        _ => None,
    };
    DrumStyle { pos, head, limb, script }
}

/// Staff position and head form of a head: from the clef for a pitch, from the drum table for
/// a drum.
fn head_place(clef: Clef, sound: Sound) -> (i32, HeadStyle) {
    match sound {
        Sound::Pitch(p) => (staff_pos(clef, p), HeadStyle::Normal),
        Sound::Drum(d) => {
            let s = drum_style(d);
            (s.pos, s.head)
        }
    }
}

/// The stem side of a drum chord in a single voice: up when a hand plays, down when only feet
/// do; `None` for a chord that is not all drums.
fn drum_want(heads: &[ir::Head]) -> Option<Want> {
    let limbs: Option<Vec<Limb>> = heads.iter().map(|h| h.sound.drum().map(|d| drum_style(d).limb)).collect();
    match limbs {
        Some(l) if !l.is_empty() => Some(if l.contains(&Limb::Hand) { Want::Up } else { Want::Down }),
        _ => None,
    }
}

// ------------------------------------------------------------------------------------------
// Key signatures
// ------------------------------------------------------------------------------------------

/// Steps in the order sharps are added (F C G D A E B) and flats (B E A D G C F).
const SHARP_STEPS: [u8; 7] = [3, 0, 4, 1, 5, 2, 6];
const FLAT_STEPS: [u8; 7] = [6, 2, 5, 1, 4, 0, 3];

/// Staff positions of the seven sharps and the seven flats in each clef, in the order they are
/// added: the conventional places of engraved music, each sign in the octave that keeps the
/// signature on the staff (the tenor clef starts its sharps low). Clefs that put the same
/// note names on the same lines share a row; a clef's octave mark does not move the signs.
/// Every row equals what LilyPond prints for that clef (its `KeySignature` sharp and flat
/// positions), the rarer clefs and the percussion clef included.
fn key_positions(clef: Clef, sharps: bool) -> [i32; 7] {
    use Clef::*;
    let (sharp, flat) = match clef {
        Treble | Treble8 | TrebleUp8 | Subbass => ([4, 1, 5, 2, -1, 3, 0], [0, 3, -1, 2, -2, 1, -3]),
        Bass | Bass8 | BassUp8 | French => ([2, -1, 3, 0, -3, 1, -2], [-2, 1, -3, 0, -4, -1, -5]),
        Alto | Percussion => ([3, 0, 4, 1, -2, 2, -1], [-1, 2, -2, 1, -3, 0, -4]),
        Tenor => ([-2, 2, -1, 3, 0, 4, 1], [1, 4, 0, 3, -1, 2, -2]),
        Soprano => ([-1, -4, 0, -3, 1, -2, 2], [2, -2, 1, -3, 0, -4, -1]),
        Mezzosoprano => ([1, -2, 2, -1, -4, 0, -3], [-3, 0, -4, -1, 2, -2, 1]),
        Baritone | Varbaritone => ([0, -3, 1, -2, 2, -1, 3], [-4, -1, -5, -2, 1, -3, 0]),
    };
    if sharps {
        sharp
    } else {
        flat
    }
}

/// Alteration per step (C..B, semitones) of a key signature.
pub fn key_alters(key: KeySig) -> [i8; 7] {
    let mut out = [0i8; 7];
    let n = usize::from(key.fifths.unsigned_abs()).min(7);
    if key.fifths > 0 {
        for &s in &SHARP_STEPS[..n] {
            out[usize::from(s)] = 1;
        }
    } else {
        for &s in &FLAT_STEPS[..n] {
            out[usize::from(s)] = -1;
        }
    }
    out
}

/// The signs of a key signature in print order.
pub fn key_signature(clef: Clef, key: KeySig) -> Vec<KeyAccidental> {
    let sharps = key.fifths > 0;
    let pos = key_positions(clef, sharps);
    let n = usize::from(key.fifths.unsigned_abs()).min(7);
    let sign = if sharps { Sign::Sharp } else { Sign::Flat };
    pos[..n].iter().map(|&p| KeyAccidental { sign, pos: p }).collect()
}

/// Cancellation naturals for a change from `old` to `new` (see [`StaffNotation`]).
pub fn key_cancellation(clef: Clef, old: KeySig, new: KeySig) -> Vec<KeyAccidental> {
    let sharps = old.fifths > 0;
    let pos = key_positions(clef, sharps);
    let (was, now) = (key_alters(old), key_alters(new));
    let steps = if sharps { SHARP_STEPS } else { FLAT_STEPS };
    let n = usize::from(old.fifths.unsigned_abs()).min(7);
    (0..n)
        .filter(|&i| {
            let s = usize::from(steps[i]);
            now[s] != was[s]
        })
        .map(|i| KeyAccidental { sign: Sign::Natural, pos: pos[i] })
        .collect()
}

fn staff_notation(piece: &Piece, m: &Measure, s: usize, entering: &CarryState) -> StaffNotation {
    let attrs = m.staves.get(s).copied().unwrap_or(ir::StaffAttrs {
        clef: Clef::Treble,
        clef_change: false,
        key: KeySig { fifths: 0 },
        key_change: false,
        ottava: 0,
        ottava_change: false,
    });
    let drum = piece.staves.get(s).is_some_and(|st| st.kind == StaffKind::Drum);
    let (key_signature, key_cancellation) = if drum {
        (Vec::new(), Vec::new())
    } else {
        let cancel = match entering.keys.get(s) {
            Some(&old) if attrs.key_change && old != attrs.key => {
                key_cancellation(attrs.clef, old, attrs.key)
            }
            _ => Vec::new(),
        };
        (key_signature(attrs.clef, attrs.key), cancel)
    };
    StaffNotation { clef: attrs.clef, key: attrs.key, key_signature, key_cancellation }
}

// ------------------------------------------------------------------------------------------
// Exact time helpers (Frac exposes only construction, add, mul and order)
// ------------------------------------------------------------------------------------------

fn q(n: i128, d: i128) -> Frac {
    Frac::new(n, d).unwrap_or(Frac::ZERO)
}

/// Overflow needs denominators near 2^63, which no written duration reaches; the left operand
/// is then kept, so notation degrades instead of panicking.
fn add(a: Frac, b: Frac) -> Frac {
    a.checked_add(b).unwrap_or(a)
}

fn sub(a: Frac, b: Frac) -> Frac {
    b.checked_mul(Frac::int(-1)).and_then(|nb| a.checked_add(nb)).unwrap_or(a)
}

fn is_integral(x: Frac) -> bool {
    let x = if x < Frac::ZERO { sub(Frac::ZERO, x) } else { x };
    let mut hi: i128 = 1;
    while Frac::int(hi) <= x {
        if hi > 1 << 100 {
            return false;
        }
        hi *= 2;
    }
    let mut lo: i128 = 0;
    while hi - lo > 1 {
        let mid = lo + (hi - lo) / 2;
        if Frac::int(mid) <= x {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    x == Frac::int(lo)
}

/// `x` is a whole multiple of `1 / per_whole`.
fn on_grid(x: Frac, per_whole: i128) -> bool {
    x.checked_mul(Frac::int(per_whole)).is_some_and(is_integral)
}

fn end_of(e: &Event) -> Frac {
    add(e.onset, e.dur)
}

// ------------------------------------------------------------------------------------------
// Voices: heads, rests, stems, beams, tuplets
// ------------------------------------------------------------------------------------------

/// Side of a voice: the `<< \\ >>` branch first, then the stream's voice role (odd up, even
/// down: LilyPond's `\voiceOne` .. `\voiceFour`).
fn voice_dir(sub: u8, role: Option<u8>) -> Option<Dir> {
    let n = if sub > 0 { Some(sub) } else { role };
    n.map(|n| if n % 2 == 1 { Dir::Up } else { Dir::Down })
}

fn head_shape(base: i8) -> HeadShape {
    match base {
        i8::MIN..=-1 => HeadShape::DoubleWhole,
        0 => HeadShape::Whole,
        1 => HeadShape::Half,
        _ => HeadShape::Black,
    }
}

fn flag_count(base: i8) -> u8 {
    if base >= 3 {
        (base - 2) as u8
    } else {
        0
    }
}

/// Default rest position. A single voice: the whole rest hangs from the fourth line, the
/// others sit on or centre at the middle line (SMuFL origins). In a voice: four steps (two
/// spaces) towards the voice's side, so each voice's rests stand on its side, and a whole
/// rest hangs from the outer line of its side (voice 1 from the top line, voice 2 from the
/// bottom line), where it still hangs from a line and reads as a whole rest; `R\breve` in 4/2
/// is a breve rest on the middle line. The distance: reason open. Collisions with other
/// voices are the layout's job.
fn rest_pos(glyph: i8, dir: Option<Dir>) -> i32 {
    match (glyph, dir) {
        (0, None) => 2,
        (_, None) => 0,
        (_, Some(d)) => 4 * d.sign(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Want {
    Up,
    Down,
    Neutral,
}

impl Want {
    fn of(d: Dir) -> Want {
        match d {
            Dir::Up => Want::Up,
            Dir::Down => Want::Down,
        }
    }
}

/// Away from the head farthest from the middle line; `None` when the outer heads are equally
/// far.
fn farthest(pos: &[i32]) -> Option<Want> {
    let top = pos.iter().copied().max()?;
    let bottom = pos.iter().copied().min()?;
    match top.max(0).cmp(&(-bottom).max(0)) {
        Ordering::Greater => Some(Want::Down),
        Ordering::Less => Some(Want::Up),
        Ordering::Equal => None,
    }
}

fn majority(up: usize, down: usize) -> Want {
    match up.cmp(&down) {
        Ordering::Greater => Want::Up,
        Ordering::Less => Want::Down,
        Ordering::Equal => Want::Neutral,
    }
}

/// Stem of one chord in a single voice (Gould, "Stems"): away from the head farthest from the
/// middle line; outer heads equally far:
/// away from the side holding more heads; still equal: neutral, settled by
/// [`resolve_neutral`].
fn chord_want(pos: &[i32]) -> Want {
    farthest(pos).unwrap_or_else(|| {
        let above = pos.iter().filter(|&&p| p > 0).count();
        let below = pos.iter().filter(|&&p| p < 0).count();
        majority(below, above)
    })
}

/// The stem a chord would take by itself: [`chord_want`], a neutral one down. What stands
/// where the stem of a stemless note would be (tremolo strokes) takes its side from this.
pub fn lone_stem_dir(pos: &[i32]) -> Dir {
    if chord_want(pos) == Want::Up {
        Dir::Up
    } else {
        Dir::Down
    }
}

/// Stem of a beam group: one direction for the whole group (Gould, "Beams"), away from the
/// head farthest from the middle line over all its chords; equally far: the majority of the
/// stems' own wishes; still equal: neutral. Voice sides and grace groups are forced; a group
/// of drum chords in a single voice points up when a hand plays in it, else down.
fn group_want(
    members: &[usize],
    grace: bool,
    events: &[EventNotation],
    wants: &[Option<Want>],
    drum_wants: &[Option<Want>],
) -> Want {
    if let Some(d) = members.iter().find_map(|&i| events[i].voice_dir) {
        return Want::of(d);
    }
    if grace {
        return Want::Up;
    }
    let drums: Option<Vec<Want>> = members.iter().map(|&i| drum_wants[i]).collect();
    if let Some(d) = drums {
        return if d.contains(&Want::Up) { Want::Up } else { Want::Down };
    }
    let mut pos = Vec::new();
    for &i in members {
        if let Item::Chord(heads) = &events[i].item {
            pos.extend(heads.iter().map(|h| h.pos));
        }
    }
    farthest(&pos).unwrap_or_else(|| {
        let up = members.iter().filter(|&&i| wants[i] == Some(Want::Up)).count();
        let down = members.iter().filter(|&&i| wants[i] == Some(Want::Down)).count();
        majority(up, down)
    })
}

/// Neutral stems (middle-line notes, balanced chords and groups) point down, unless the
/// nearest decided stems before and after them in the same voice branch and measure both
/// point up; then up. Gould ("Stems") lets a middle-line stem follow its neighbours; this is
/// a deterministic reading of it, local to the measure so it caches. Down as the default
/// otherwise: reason open.
fn resolve_neutral(
    evs: &[Event],
    group_of: &[Option<usize>],
    group_wants: &mut [Want],
    single_wants: &mut [Option<Want>],
) {
    #[derive(Clone, Copy)]
    enum Unit {
        Group(usize),
        Single(usize),
    }
    let mut subs: Vec<u8> = evs.iter().map(|e| e.sub).collect();
    subs.sort_unstable();
    subs.dedup();
    for s in subs {
        let mut units: Vec<Unit> = Vec::new();
        for (i, e) in evs.iter().enumerate() {
            if e.sub != s || e.grace.is_some() {
                continue;
            }
            match group_of[i] {
                Some(g) if !matches!(units.last(), Some(Unit::Group(h)) if *h == g) => {
                    units.push(Unit::Group(g));
                }
                Some(_) => {}
                None if single_wants[i].is_some() => units.push(Unit::Single(i)),
                None => {}
            }
        }
        let original: Vec<Want> = units
            .iter()
            .map(|&u| match u {
                Unit::Group(g) => group_wants[g],
                Unit::Single(i) => single_wants[i].unwrap_or(Want::Neutral),
            })
            .collect();
        for (k, &u) in units.iter().enumerate() {
            if original[k] != Want::Neutral {
                continue;
            }
            let before = original[..k].iter().rev().find(|w| **w != Want::Neutral);
            let after = original[k + 1..].iter().find(|w| **w != Want::Neutral);
            let w = if before == Some(&Want::Up) && after == Some(&Want::Up) {
                Want::Up
            } else {
                Want::Down
            };
            match u {
                Unit::Group(g) => group_wants[g] = w,
                Unit::Single(i) => single_wants[i] = Some(w),
            }
        }
    }
}

/// The clef and visual octave level at a main onset. See staff_state_at for grace notes.
/// Changes are staff-local; a plain rest keeps its usual position regardless of this state.
pub fn staff_state(m: &Measure, staff: usize, onset: Frac) -> (Clef, i8) {
    staff_state_at(m, staff, onset, Frac::ZERO)
}

/// Staff state at the exact grace moment (larger `grace_before` is earlier).
pub fn staff_state_at(m: &Measure, staff: usize, onset: Frac, grace_before: Frac) -> (Clef, i8) {
    let (start_clef, start_ottava) = m.staves.get(staff).map_or((Clef::Treble, 0), |a| (a.clef, a.ottava));
    let clef = m.clef_changes.iter().filter(|c| c.staff == staff
        && (c.onset < onset || c.onset == onset && c.grace_before >= grace_before))
        .max_by_key(|c| (c.onset, std::cmp::Reverse(c.grace_before))).map_or(start_clef, |c| c.clef);
    let ottava = m.ottava_changes.iter().filter(|c| c.staff == staff
        && (c.onset < onset || c.onset == onset && c.grace_before >= grace_before))
        .max_by_key(|c| (c.onset, std::cmp::Reverse(c.grace_before))).map_or(start_ottava, |c| c.level);
    (clef, ottava)
}

/// The sides of the notes and rests on a staff that a voice of the other staff visits, by
/// (measure voice, event), where they are not those of their own voices ([`voice_dir`]):
/// - a visiting note alone at its time stands as in a single voice;
/// - with music of the staff at the same time, it takes the side it comes from (from the upper
///   staff the upper side) and that music, unless it is in voices of its own, the other;
/// - visitors that sound together keep the sides of their voices.
///
/// Empty for a measure without a visit.
fn visit_sides(piece: &Piece, m: &Measure) -> HashMap<(usize, usize), Option<Dir>> {
    let mut out = HashMap::new();
    if m.voices.iter().flat_map(|vm| &vm.events).all(|e| e.staff.is_none()) {
        return out;
    }
    struct Span {
        at: (usize, usize),
        staff: usize,
        /// The staff it comes from.
        from: Option<usize>,
        voice: (usize, u8),
        start: Frac,
        end: Frac,
        own: Option<Dir>,
    }
    let mut spans: Vec<Span> = Vec::new();
    for (vi, vm) in m.voices.iter().enumerate() {
        let Some(voice) = piece.voices.get(vm.voice) else { continue };
        for (ei, e) in vm.events.iter().enumerate() {
            let end = match e.kind {
                EventKind::Spacer => continue,
                EventKind::MeasureRest => m.length,
                _ => end_of(e),
            };
            spans.push(Span {
                at: (vi, ei),
                staff: e.staff.unwrap_or(voice.staff),
                from: e.staff.map(|_| voice.staff),
                voice: (vm.voice, e.sub),
                start: e.onset,
                end,
                own: voice_dir(e.sub, voice.role),
            });
        }
    }
    let together = |a: &Span, b: &Span| a.staff == b.staff && a.voice != b.voice && (a.start == b.start || a.start < b.end && b.start < a.end);
    for a in &spans {
        let mut others = spans.iter().filter(|b| together(a, b));
        let side = match a.from {
            Some(from) => {
                let side = if from < a.staff { Dir::Up } else { Dir::Down };
                if spans.iter().any(|b| b.from.is_some() && together(a, b)) {
                    Some(a.own.unwrap_or(side))
                } else {
                    others.next().map(|_| side)
                }
            }
            None if a.own.is_some() => continue,
            None => match others.find_map(|b| b.from) {
                Some(from) => Some(if from < a.staff { Dir::Down } else { Dir::Up }),
                None => continue,
            },
        };
        out.insert(a.at, side);
    }
    out
}

/// How the stems of a beam over two staves stand: `None` for a knee (the beam between the
/// staves), else all to the side that a voice of its own staff forces on them: the notes of the
/// upper staff up, over another voice below them, or those of the lower staff down.
fn cross_beam(piece: &Piece, vm: &VoiceMeasure, members: &[usize], events: &[EventNotation]) -> Option<Dir> {
    let staff = |i: usize| piece.staff_of(vm.voice, &vm.events[i]);
    let upper = members.iter().map(|&i| staff(i)).min();
    let forced = |on_upper: bool, dir: Dir| {
        members.iter().any(|&i| (Some(staff(i)) == upper) == on_upper && events[i].voice_dir == Some(dir))
    };
    match (forced(true, Dir::Up), forced(false, Dir::Down)) {
        (true, false) => Some(Dir::Up),
        (false, true) => Some(Dir::Down),
        _ => None,
    }
}

fn notate_voice(
    piece: &Piece,
    m: &Measure,
    vi: usize,
    vm: &VoiceMeasure,
    sides: &HashMap<(usize, usize), Option<Dir>>,
) -> VoiceNotation {
    let voice = piece.voices.get(vm.voice);
    let role = voice.and_then(|v| v.role);
    // Each grace retains its own written moment, also between adjacent grace blocks.
    let state_at = |e: &Event| voice.map_or((Clef::Treble, 0), |v| staff_state_at(m, e.staff.unwrap_or(v.staff), e.onset, e.grace_before));
    let evs = &vm.events;
    // Gould: the whole-bar rest is a whole rest in every meter shorter than a breve.
    let whole_bar_glyph = if m.length >= Frac::int(2) { -1 } else { 0 };

    let mut events: Vec<EventNotation> = evs
        .iter()
        .enumerate()
        .map(|(ei, e)| {
            let vdir = sides.get(&(vi, ei)).copied().unwrap_or_else(|| voice_dir(e.sub, role));
            let (item, dots, flags) = match &e.kind {
                EventKind::Chord(heads) => {
                    let (clef, ottava) = state_at(e);
                    let heads = heads
                        .iter()
                        .map(|h| {
                            let (mut pos, style) = head_place(clef, h.sound);
                            if matches!(h.sound, Sound::Pitch(_)) { pos -= 7 * i32::from(ottava); }
                            HeadNotation { pos, shape: head_shape(e.written.base), style, accidental: None, tied: false }
                        })
                        .collect();
                    (Item::Chord(heads), e.written.dots, flag_count(e.written.base))
                }
                EventKind::Rest => {
                    let glyph = e.written.base;
                    let pos = e.rest_at.map_or_else(|| rest_pos(glyph, vdir), |pitch| {
                        let (clef, ottava) = state_at(e);
                        staff_pos(clef, pitch) - 7 * i32::from(ottava) + rest_pos(glyph, None)
                    });
                    let rest = RestNotation { glyph, pos, fixed: e.rest_at.is_some() };
                    (Item::Rest(rest), e.written.dots, 0)
                }
                EventKind::MeasureRest => {
                    let glyph = whole_bar_glyph;
                    let rest = RestNotation { glyph, pos: rest_pos(glyph, vdir), fixed: false };
                    (Item::MeasureRest(rest), 0, 0)
                }
                EventKind::Spacer => (Item::Spacer, 0, 0),
            };
            EventNotation { item, dots, stem: None, flags, beam: None, voice_dir: vdir }
        })
        .collect();

    // Beam groups, then the two-note tremolos, each with its beam count; sorted by first event.
    let mut groups: Vec<(Vec<usize>, BeamKind)> = beam_members(m, vm)
        .into_iter()
        .map(|(g, grace)| (g, if grace { BeamKind::Grace } else { BeamKind::Main }))
        .chain(tremolo_pairs(vm).into_iter().map(|(g, n)| (g, BeamKind::Tremolo(n))))
        .collect();
    groups.sort_by_key(|(g, _)| g[0]);

    // Drum chords in a single voice: hands up, feet down.
    let drum_wants: Vec<Option<Want>> = evs
        .iter()
        .map(|e| match &e.kind {
            EventKind::Chord(h) => drum_want(h),
            _ => None,
        })
        .collect();
    // Each event's own stem wish; None = no stem.
    let wants: Vec<Option<Want>> = evs
        .iter()
        .zip(&events)
        .enumerate()
        .map(|(i, (e, n))| {
            let Item::Chord(heads) = &n.item else {
                return None;
            };
            if e.written.base < 1 || heads.is_empty() {
                return None;
            }
            if let Some(d) = n.voice_dir {
                return Some(Want::of(d));
            }
            if e.grace.is_some() {
                // Grace stems point up in a single voice (Gould, "Grace notes").
                return Some(Want::Up);
            }
            if let Some(w) = drum_wants[i] {
                return Some(w);
            }
            let pos: Vec<i32> = heads.iter().map(|h| h.pos).collect();
            Some(chord_want(&pos))
        })
        .collect();

    let mut group_of: Vec<Option<usize>> = vec![None; evs.len()];
    for (g, (members, _)) in groups.iter().enumerate() {
        for &i in members {
            group_of[i] = Some(g);
        }
    }
    let mut group_wants: Vec<Want> = groups
        .iter()
        .map(|(members, kind)| group_want(members, *kind == BeamKind::Grace, &events, &wants, &drum_wants))
        .collect();
    // Beams over two staves: one side for all, or a knee.
    let mut knees = vec![false; groups.len()];
    for (g, (members, _)) in groups.iter().enumerate() {
        if members.iter().any(|&i| evs[i].staff != evs[members[0]].staff) {
            let all = cross_beam(piece, vm, members, &events);
            knees[g] = all.is_none();
            group_wants[g] = Want::of(all.unwrap_or(Dir::Down));
        }
    }
    let on_upper = |i: usize| {
        let other = groups[group_of[i].unwrap_or(0)].0.iter().map(|&j| piece.staff_of(vm.voice, &evs[j])).max();
        Some(piece.staff_of(vm.voice, &evs[i])) != other
    };
    let stemmed: Vec<bool> = wants.iter().map(Option::is_some).collect();
    let mut single_wants = wants;
    resolve_neutral(evs, &group_of, &mut group_wants, &mut single_wants);

    for (i, n) in events.iter_mut().enumerate() {
        let w = match group_of[i] {
            Some(g) if knees[g] => Some(Want::of(if on_upper(i) { Dir::Down } else { Dir::Up })),
            // Whole notes of a two-note tremolo stay stemless.
            Some(g) if stemmed[i] => Some(group_wants[g]),
            Some(_) => None,
            None => single_wants[i],
        };
        n.stem = w.map(|w| if w == Want::Up { Dir::Up } else { Dir::Down });
        // A drum kit in one voice is two parts, hands and feet: their notes take the side of
        // their stems for scripts, ties and dots, as the two voices of a kit would. Grace notes
        // (flams, drags) take the side away from their stems, so the slur to the main note
        // curves at the heads (Gould, "Grace notes").
        if n.voice_dir.is_none() && drum_wants[i].is_some() {
            let want = drum_wants[i].map(|w| if w == Want::Up { Dir::Up } else { Dir::Down });
            n.voice_dir = match (evs[i].grace, n.stem) {
                (None, stem) => stem.or(want),
                (Some(_), Some(Dir::Up)) => Some(Dir::Down),
                (Some(_), Some(Dir::Down)) => Some(Dir::Up),
                (Some(_), None) => None,
            };
        }
    }

    let beams: Vec<BeamGroup> = groups
        .into_iter()
        .enumerate()
        .map(|(g, (members, kind))| {
            for &i in &members {
                events[i].beam = Some(g);
            }
            let dir = if group_wants[g] == Want::Up { Dir::Up } else { Dir::Down };
            let (counts, segments) = match kind {
                BeamKind::Tremolo(n) => {
                    let (first, last) = (members[0], members[members.len() - 1]);
                    let segments = (1..=n).map(|level| BeamSegment { level, first, last, hook: None }).collect();
                    (vec![n; members.len()], segments)
                }
                _ => {
                    let counts: Vec<u8> = members.iter().map(|&i| events[i].flags.max(1)).collect();
                    let segments = beam_segments(m, evs, &members, &counts);
                    (counts, segments)
                }
            };
            let grace = kind == BeamKind::Grace;
            let tremolo = matches!(kind, BeamKind::Tremolo(_));
            BeamGroup { events: members, dir, knee: knees[g], counts, segments, grace, tremolo }
        })
        .collect();

    let tuplets = vm.tuplets.iter().map(|t| tuplet_notation(t, evs, &events, &beams)).collect();

    VoiceNotation { voice: vm.voice, events, beams, tuplets }
}

// ------------------------------------------------------------------------------------------
// Beam grouping
// ------------------------------------------------------------------------------------------

/// Beam limits of a meter, as boundary lists from 0 to the meter's length. `coarse` (the
/// eighth unit) limits every group; `fine` (the beats, a superset of `coarse`) limits a beat
/// that holds a sixteenth or shorter or a tuplet smaller than the beat, and the groups inside a
/// tuplet of a beat or longer.
struct Units {
    coarse: Vec<Frac>,
    fine: Vec<Frac>,
}

fn bounds(lens: &[Frac]) -> Vec<Frac> {
    let mut out = vec![Frac::ZERO];
    let mut t = Frac::ZERO;
    for &l in lens {
        t = add(t, l);
        out.push(t);
    }
    out
}

/// Default beat groups, in units of the denominator, of a meter with a denominator of 8 or
/// more written without groups: compound meters by the dotted beat; 5 = 3+2 and 7 = 2+2+3
/// (common readings, Gould "Irregular time signatures"; measured LilyPond 2.26 beams 5/8 3+2
/// but leaves 7/8 unbeamed); 8 = 3+3+2; otherwise pairs, ending in a three when odd.
fn default_groups(num: i128) -> Vec<i128> {
    match num {
        n if n >= 3 && n % 3 == 0 => vec![3; (n / 3) as usize],
        5 => vec![3, 2],
        7 => vec![2, 2, 3],
        8 => vec![3, 3, 2],
        n if n <= 2 => vec![n.max(1)],
        n if n % 2 == 0 => vec![2; (n / 2) as usize],
        n => {
            let mut g = vec![2; ((n - 3) / 2) as usize];
            g.push(3);
            g
        }
    }
}

/// Beaming units from engraving practice (Gould, Behind Bars, "Beaming"):
/// - x/8, x/16: the beat groups (compound meters the dotted beat; 5/8 3+2, 7/8 2+2+3; written
///   groups such as `\time 2,2,3 7/8` win), for eighths and shorter alike.
/// - Eighths in x/4 and x/2: 4/4 by the half bar, never across the middle; 2/4 and 3/4 the
///   whole bar; 6/4, 9/4, 12/4 by the dotted half; 2/2, 3/2 by the half-note beat; other x/4
///   by the beat; written groups (`\time 3,2 5/4`) win.
/// - Sixteenths and shorter in those meters: by the quarter (also in 2/2 and 3/2).
///
/// Measured against LilyPond 2.26 (grob dump of the beams' stems): equal, except that
/// LilyPond beams 2/4 by the beat (the engraver beams the bar, Gould's whole-bar group),
/// leaves 7/8 unbeamed, and beams a half-note beat that holds sixteenths under one beam in 2/2
/// and 3/2 (the engraver keeps the quarter, which keeps every beat readable without subdivided
/// secondary beams).
fn units(time: &TimeSig) -> Units {
    let den = i128::from(time.den.max(1));
    let num = i128::from(time.num().max(1));
    let explicit = time.groups.len() > 1;
    let groups: Vec<i128> = if explicit {
        time.groups.iter().map(|&g| i128::from(g)).collect()
    } else if den >= 8 {
        default_groups(num)
    } else {
        Vec::new()
    };
    if den >= 8 {
        let lens: Vec<Frac> = groups.iter().map(|&g| q(g, den)).collect();
        let b = bounds(&lens);
        return Units { coarse: b.clone(), fine: b };
    }
    let coarse: Vec<Frac> = if explicit {
        groups.iter().map(|&g| q(g, den)).collect()
    } else {
        match (num, den) {
            (4, 4) => vec![q(1, 2), q(1, 2)],
            (1..=3, 4) => vec![q(num, 4)],
            (n, 4) if n % 3 == 0 => vec![q(3, 4); (n / 3) as usize],
            (n, _) => vec![q(1, den); n as usize],
        }
    };
    // With a denominator of 4 or less the bar is a whole number of quarters.
    let quarters = (num * 4 / den).max(1);
    let fine = vec![q(1, 4); quarters as usize];
    Units { coarse: bounds(&coarse), fine: bounds(&fine) }
}

/// Splits `run` before every element but the first for which `cut` holds.
fn split_at(run: &[usize], cut: impl Fn(usize) -> bool) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = Vec::new();
    for (k, &i) in run.iter().enumerate() {
        match out.last_mut() {
            Some(last) if k > 0 && !cut(i) => last.push(i),
            _ => out.push(vec![i]),
        }
    }
    out
}

/// Offset of measure onsets within the meter: a pickup ends at the bar line, so its onsets
/// shift by the missing part of the bar.
fn meter_shift(m: &Measure) -> Frac {
    let meter = q(i128::from(m.time.num()), i128::from(m.time.den.max(1)));
    if m.length < meter {
        sub(meter, m.length)
    } else {
        Frac::ZERO
    }
}

/// An eighth or shorter chord that may join a meter beam; the notes of a two-note tremolo
/// are beamed only to each other ([`tremolo_pairs`]).
fn beamable(e: &Event) -> bool {
    matches!(&e.kind, EventKind::Chord(h) if !h.is_empty())
        && e.written.base >= 3
        && e.beam != Some(BeamMark::Off)
        && !e.marks.iter().any(|m| matches!(m, ir::Mark::TremoloPair { .. }))
}

/// Two-note tremolos (`\repeat tremolo`): the first note (`start`) and the next note of its
/// branch, with the tremolo's beam count: `log2(division) - 2` (a sixteenth tremolo has two
/// beams), at least one.
fn tremolo_pairs(vm: &VoiceMeasure) -> Vec<(Vec<usize>, u8)> {
    let evs = &vm.events;
    let mut out = Vec::new();
    for (i, e) in evs.iter().enumerate() {
        let Some(division) = e.marks.iter().find_map(|m| match m {
            ir::Mark::TremoloPair { division, start: true } => Some(*division),
            _ => None,
        }) else {
            continue;
        };
        let Some(j) = (i + 1..evs.len()).find(|&j| evs[j].sub == e.sub && evs[j].grace.is_none()) else { continue };
        let partner = evs[j].marks.iter().any(|m| matches!(m, ir::Mark::TremoloPair { start: false, .. }));
        let chords = [e, &evs[j]].iter().all(|x| matches!(&x.kind, EventKind::Chord(h) if !h.is_empty()));
        if partner && chords {
            out.push((vec![i, j], tremolo_beams(division)));
        }
    }
    out
}

/// Beams of a two-note tremolo, or strokes of a single-note tremolo before the note's own
/// flags are taken off: `log2(division) - 2`, from 1 to 5.
pub fn tremolo_beams(division: u32) -> u8 {
    let log = 31 - division.max(1).leading_zeros() as i32;
    (log - 2).clamp(1, 5) as u8
}

/// Beam groups as event index lists (two or more), with a grace flag, sorted by first event.
///
/// Main notes: consecutive eighths or shorter of one branch, adjacent in time. Rests,
/// spacers and longer notes end a group. Grace notes neither join nor break the main beams
/// (our choice; LilyPond cuts a main beam at a beamed grace group). Then the meter
/// ([`units`]), wherever the group starts:
/// - A group never crosses a coarse boundary (the eighth unit: a half bar of 4/4, a bar of
///   2/4 or 3/4, a dotted beat). After a rest or a longer note the remaining eighths of the
///   unit are one group: `r8 [c8 c8 c8]` in a 4/4 half, `r8 [c8 c8 c8 c8 c8]` in 3/4, as in
///   print.
/// - A beat that holds a sixteenth or shorter, or a tuplet smaller than the beat, is a group
///   of its own (sixteenths by the beat, Gould); the eighths around it keep their unit:
///   `c8 c16 c16 [c8 c8 c8 c8]` in 3/4.
/// - A tuplet smaller than a beat joins the beat it lies in (`[c8 \tuplet 3/2 { c16 c16
///   c16 }]`, then with a bracket); a tuplet of a beat or longer is beamed on its own (Gould,
///   "Tuplets"), split inside at the beats.
///
/// A boundary splits only where an event starts on it: a note held over it keeps the group
/// together.
///
/// Grace notes: each run of flagged notes inside one written grace block is one group.
/// Explicit groups are removed first and never split at meter or tuplet boundaries.
fn beam_members(m: &Measure, vm: &VoiceMeasure) -> Vec<(Vec<usize>, bool)> {
    let evs = &vm.events;

    // Outermost tuplet of each event.
    let mut tuplet_of: Vec<Option<usize>> = vec![None; evs.len()];
    let mut size: Vec<usize> = vec![0; evs.len()];
    for (k, t) in vm.tuplets.iter().enumerate() {
        let span = t.last.saturating_sub(t.first) + 1;
        for i in t.first..=t.last.min(evs.len().saturating_sub(1)) {
            if tuplet_of[i].is_none() || span > size[i] {
                tuplet_of[i] = Some(k);
                size[i] = span;
            }
        }
    }

    let u = units(&m.time);
    let shift = meter_shift(m);
    let pos = |i: usize| add(evs[i].onset, shift);

    // A tuplet smaller than a beat and inside one belongs to that beat's beam; the others are
    // beamed on their own ([`within_beat`]).
    let small: Vec<bool> = vm.tuplets.iter().map(|t| within_beat(t, evs, shift, &u.fine)).collect();
    let own = |i: usize| tuplet_of[i].filter(|&k| !small[k]);

    let mut subs: Vec<u8> = evs.iter().map(|e| e.sub).collect();
    subs.sort_unstable();
    subs.dedup();

    let mut out: Vec<(Vec<usize>, bool)> = Vec::new();
    let mut manual = vec![false; evs.len()];
    for s in subs {
        manual_beams(evs, (0..evs.len()).filter(|&i| evs[i].sub == s && evs[i].grace.is_none()), false, &mut manual, &mut out);
        for group in &vm.grace_groups {
            manual_beams(evs, (group.first..=group.last).filter(|&i| evs[i].sub == s), true, &mut manual, &mut out);
        }
        // Main notes.
        let mut runs: Vec<Vec<usize>> = Vec::new();
        let mut run: Vec<usize> = Vec::new();
        for (i, e) in evs.iter().enumerate() {
            if e.sub != s || e.grace.is_some() {
                continue;
            }
            let joins = run.last().is_some_and(|&p| end_of(&evs[p]) == e.onset && own(p) == own(i));
            let automatic = beamable(e) && !manual[i];
            if (!joins || !automatic) && !run.is_empty() {
                runs.push(std::mem::take(&mut run));
            }
            if automatic {
                run.push(i);
            }
        }
        if !run.is_empty() {
            runs.push(run);
        }
        for run in runs {
            if own(run[0]).is_some() {
                // Only the beat limit applies inside a tuplet, so `\tuplet 3/2 { c8 x 6 }`
                // in 4/4 shows its two beats.
                let fine = split_at(&run, |i| u.fine.contains(&pos(i)));
                out.extend(fine.into_iter().map(|g| (g, false)));
                continue;
            }
            for piece in split_at(&run, |i| u.coarse.contains(&pos(i))) {
                // Beats of the unit; a beat with a sixteenth or a small tuplet stands alone,
                // neighbouring beats of eighths join again.
                let mut group: Vec<usize> = Vec::new();
                let mut group_alone = false;
                for beat in split_at(&piece, |i| u.fine.contains(&pos(i))) {
                    let alone = beat.iter().any(|&i| evs[i].written.base >= 4 || tuplet_of[i].is_some());
                    if group.is_empty() || alone || group_alone {
                        if !group.is_empty() {
                            out.push((std::mem::take(&mut group), false));
                        }
                        group_alone = alone;
                    }
                    group.extend(beat);
                }
                if !group.is_empty() {
                    out.push((group, false));
                }
            }
        }

        // A new written command starts a new beam, even at the same onset. Otherwise a
        // plain grace block could swallow the first stem (and slash) of a slashed block.
        for group in &vm.grace_groups {
            let mut run: Vec<usize> = Vec::new();
            for (i, e) in evs.iter().enumerate().take(group.last + 1).skip(group.first) {
                if e.sub != s {
                    continue;
                }
                if e.grace.is_some() && beamable(e) && !manual[i] {
                    run.push(i);
                } else {
                    if run.len() >= 2 {
                        out.push((std::mem::take(&mut run), true));
                    }
                    run.clear();
                }
            }
            if run.len() >= 2 {
                out.push((run, true));
            }
        }
    }
    out.retain(|(g, _)| g.len() >= 2);
    out.sort_by_key(|(g, _)| g[0]);
    out
}

/// The front has validated each bracket pair within this branch (or grace block).
fn manual_beams(
    evs: &[Event],
    indices: impl Iterator<Item = usize>,
    grace: bool,
    claimed: &mut [bool],
    out: &mut Vec<(Vec<usize>, bool)>,
) {
    let mut open = false;
    let mut group = Vec::new();
    for i in indices {
        if evs[i].beam == Some(BeamMark::Start) {
            open = true;
            group.clear();
        }
        if open {
            group.push(i);
            claimed[i] = true;
        }
        if evs[i].beam == Some(BeamMark::End) && open {
            if group.len() >= 2 {
                out.push((std::mem::take(&mut group), grace));
            }
            open = false;
        }
    }
}

/// The tuplet lies inside one beat (`fine` unit) and is shorter than it, such as a triplet
/// of sixteenths in 4/4 or 6/8: its notes are part of that beat, as in print. A tuplet of a
/// whole beat or longer, or one across a beat, is not.
fn within_beat(t: &ir::TupletSpan, evs: &[Event], shift: Frac, fine: &[Frac]) -> bool {
    let (Some(first), Some(last)) = (evs.get(t.first), evs.get(t.last.min(evs.len().saturating_sub(1)))) else {
        return false;
    };
    let start = add(first.onset, shift);
    let end = add(end_of(last), shift);
    fine.windows(2).any(|w| w[0] <= start && end <= w[1] && (w[0], w[1]) != (start, end))
}

/// Beam segments of a group. Level 1 spans the group; a deeper level spans every run of
/// neighbours that have that many beams (secondary beams are not subdivided). A note alone at
/// a level gets a beamlet: at the group's start it points right, at its end left; inside,
/// towards the neighbour with more beams; between equal neighbours, right if the note starts
/// a unit of the next longer value (an eighth for a sixteenth's beamlet), left if it ends one,
/// else left (Gould, "Partial beams": a beamlet points to the note it belongs to in the
/// rhythm, so a dotted eighth and sixteenth point left, a sixteenth and dotted eighth right).
/// An event alone at several levels points the same way at all of them.
fn beam_segments(m: &Measure, evs: &[Event], members: &[usize], counts: &[u8]) -> Vec<BeamSegment> {
    let n = members.len();
    let shift = meter_shift(m);
    let hook_of = |j: usize, level: u8| -> Hook {
        if j == 0 {
            return Hook::Right;
        }
        if j + 1 == n {
            return Hook::Left;
        }
        let (left, right) = (counts[j - 1], counts[j + 1]);
        if left != right {
            return if left > right { Hook::Left } else { Hook::Right };
        }
        let e = &evs[members[j]];
        // Units of the value with one beam less: an eighth (8 per whole) for level 2.
        let per_whole = 1i128 << (u32::from(level) + 1).min(100);
        if on_grid(add(e.onset, shift), per_whole) {
            Hook::Right
        } else {
            Hook::Left
        }
    };
    let mut hooks: Vec<Option<Hook>> = vec![None; n];
    let mut out = Vec::new();
    let max = counts.iter().copied().max().unwrap_or(1);
    for level in 1..=max {
        let mut j = 0;
        while j < n {
            if counts[j] < level {
                j += 1;
                continue;
            }
            let mut k = j;
            while k + 1 < n && counts[k + 1] >= level {
                k += 1;
            }
            let hook =
                if k > j { None } else { Some(*hooks[j].get_or_insert_with(|| hook_of(j, level))) };
            out.push(BeamSegment { level, first: members[j], last: members[k], hook });
            j = k + 1;
        }
    }
    out
}

// ------------------------------------------------------------------------------------------
// Tuplets
// ------------------------------------------------------------------------------------------

/// Bracket unless exactly one beam group holds the tuplet's notes (Gould, "Tuplets"). Side:
/// the voice's side; else the stem side (Gould), which for mixed stems is the side of the
/// majority of stems, so the bracket stands by most of the group's stem ends; above on a tie
/// or without stems (our choice).
fn tuplet_notation(
    t: &ir::TupletSpan,
    evs: &[Event],
    events: &[EventNotation],
    beams: &[BeamGroup],
) -> TupletNotation {
    let members: Vec<usize> = (t.first..=t.last)
        .take_while(|&i| i < evs.len())
        .filter(|&i| evs[i].grace.is_none())
        .collect();
    let bracket = !beams.iter().any(|g| !g.grace && !g.tremolo && g.events == members);
    let voice = members.iter().find_map(|&i| events[i].voice_dir);
    let stems = members.iter().filter_map(|&i| events[i].stem);
    let (up, down) = stems.fold((0, 0), |(u, d), s| match s {
        Dir::Up => (u + 1, d),
        Dir::Down => (u, d + 1),
    });
    let side = match voice {
        Some(d) => d,
        None if down > up => Dir::Down,
        None => Dir::Up,
    };
    TupletNotation { number: t.actual, bracket, side }
}

// ------------------------------------------------------------------------------------------
// Accidentals
// ------------------------------------------------------------------------------------------

fn sign_of(alter: i8, restore: bool) -> Sign {
    match alter {
        0 => Sign::Natural,
        1 if restore => Sign::NaturalSharp,
        -1 if restore => Sign::NaturalFlat,
        1 => Sign::Sharp,
        -1 => Sign::Flat,
        a if a >= 2 => Sign::DoubleSharp,
        _ => Sign::DoubleFlat,
    }
}

/// A sign that keeps the direction of the alteration in force but lessens it gets a natural
/// first (LilyPond calls it `extraNatural`); reason open.
fn restores_first(previous: i8, alter: i8) -> bool {
    alter != 0 && previous.signum() == alter.signum() && alter.abs() < previous.abs()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TieIn {
    None,
    SameClef,
    AcrossClef,
}

/// `tied[event][head]`: the head continues a tie from the previous note of the same voice and
/// branch (grace notes skipped; the notes adjacent in time), or from the previous measure
/// through `entering`. Only equal pitches (or drums) count, each target head once.
fn tied_heads(piece: &Piece, m: &Measure, vm: &VoiceMeasure, entering: &CarryState) -> Vec<Vec<TieIn>> {
    let evs = &vm.events;
    let mut tied: Vec<Vec<TieIn>> = evs
        .iter()
        .map(|e| match &e.kind {
            EventKind::Chord(h) => vec![TieIn::None; h.len()],
            _ => Vec::new(),
        })
        .collect();
    let mut prev_of_sub: HashMap<u8, usize> = HashMap::new();
    for (i, e) in evs.iter().enumerate() {
        if e.grace.is_some() {
            continue;
        }
        let staff = Some(piece.staff_of(vm.voice, e));
        let previous = prev_of_sub.insert(e.sub, i);
        let EventKind::Chord(heads) = &e.kind else {
            continue;
        };
        // A tie runs between two principal onsets. A change at the source (even
        // before its graces) already applies there, a change at the target counts.
        let mut connect = |p: Sound, crossed: bool| {
            if let Some(k) = (0..heads.len()).find(|&k| heads[k].sound == p && tied[i][k] == TieIn::None) {
                tied[i][k] = if crossed { TieIn::AcrossClef } else { TieIn::SameClef };
            }
        };
        if let Some(p) = previous {
            if let EventKind::Chord(ph) = &evs[p].kind {
                if end_of(&evs[p]) == e.onset && ph.iter().any(|h| h.tie) {
                    let crossed = m.clef_changes.iter().any(|c| {
                        Some(c.staff) == staff && evs[p].onset < c.onset && c.onset <= e.onset
                    });
                    for h in ph.iter().filter(|h| h.tie) {
                        connect(h.sound, crossed);
                    }
                }
            }
        } else if e.onset == Frac::ZERO {
            for t in entering.ties.iter().filter(|t| t.voice == vm.voice && t.sub == e.sub) {
                let crossed = t.crossed_clef
                    || staff.and_then(|s| m.staves.get(s)).is_some_and(|s| s.clef_change)
                    || m.clef_changes.iter().any(|c| Some(c.staff) == staff && c.onset == Frac::ZERO);
                connect(t.sound, crossed);
            }
        }
    }
    tied
}

/// Heads whose tie runs over the bar line: those of the last note of each voice branch that
/// ends at the bar line.
fn leaving_ties(piece: &Piece, m: &Measure) -> Vec<TiedHead> {
    let mut out = Vec::new();
    for vm in &m.voices {
        let mut last_of_sub: HashMap<u8, usize> = HashMap::new();
        for (i, e) in vm.events.iter().enumerate() {
            if e.grace.is_none() {
                last_of_sub.insert(e.sub, i);
            }
        }
        for (&sub, &i) in &last_of_sub {
            let e = &vm.events[i];
            if let EventKind::Chord(heads) = &e.kind {
                if end_of(e) == m.length {
                    for h in heads.iter().filter(|h| h.tie) {
                        let staff = piece.staff_of(vm.voice, e);
                        let crossed_clef = m.clef_changes.iter().any(|c| c.staff == staff && c.onset > e.onset);
                        out.push(TiedHead { voice: vm.voice, sub, sound: h.sound, crossed_clef });
                    }
                }
            }
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

fn chord_mut(voices: &mut [VoiceNotation], k: usize, i: usize) -> Option<&mut Vec<HeadNotation>> {
    match voices.get_mut(k).and_then(|v| v.events.get_mut(i)).map(|e| &mut e.item) {
        Some(Item::Chord(heads)) => Some(heads),
        _ => None,
    }
}

/// Printed accidentals per staff, by the common convention (a sign holds for its line and
/// octave to the end of the measure) with two changes. All voices of
/// a staff share one memory per line and octave for the measure, starting from the key, so a
/// sign in one voice holds for the later notes of the others, as a reader of the whole staff
/// reads it. Heads are visited in time order, grace notes before the main notes at their onset,
/// at their exact remaining grace duration before that main onset. Heads sounding
/// together (chords, other voices; the grace notes of the voices that stand in one grace
/// column) are judged against the memory before that moment. A head tied in is not struck: it
/// prints nothing unless forced, cautionary, crossing a clef change or clashing as below,
/// and leaves its line "unknown" when its alteration differs from the memory.
///
/// The changes, where a reader of the whole staff would otherwise misread a pitch:
/// - when heads of one moment share a line and octave but differ in alteration, and at least
///   one of them is struck, each of them prints its sign, a head tied in too (the struck
///   head's sign beside a bare tied head would read as the tied head's), and the line and
///   octave are "unknown" after that moment, so the next head there prints its sign whatever
///   its alteration (`<c' cs'> c'` prints natural, sharp, natural; LilyPond only the sharp).
///   LilyPond's modern-voice style prints the same where all of them are struck;
/// - after a moment, the first head struck there in score order sets its line and octave, and
///   only where none is struck the first head tied in (the export takes the first head in
///   score order, tied or not, so a held note could hide the sign struck beside it).
///
/// The MusicXML export (`crates/ariolos-musicxml/src/layout.rs`, `compute_accidentals`)
/// prints LilyPond's default style; these two rules are where the engraver and the export
/// differ.
fn accidentals(piece: &Piece, m: &Measure, entering: &CarryState, voices: &mut [VoiceNotation]) {
    #[derive(Clone, Copy, PartialEq)]
    enum St {
        Alter(i8),
        Unknown,
    }
    let ties: Vec<_> = m.voices.iter().map(|vm| tied_heads(piece, m, vm, entering)).collect();
    for (k, row) in ties.iter().enumerate() {
        for (i, flags) in row.iter().enumerate() {
            if let Some(heads) = chord_mut(voices, k, i) {
                for (h, &t) in heads.iter_mut().zip(flags) {
                    h.tied = t != TieIn::None;
                }
            }
        }
    }

    for (s, attrs) in m.staves.iter().enumerate() {
        if piece.staves.get(s).is_some_and(|st| st.kind == StaffKind::Drum) {
            continue;
        }
        let key = key_alters(attrs.key);
        // Exact written moment, then voice and event: different grace durations in
        // parallel voices need not align by their ordinal position before the main note.
        let mut items: Vec<(Frac, std::cmp::Reverse<Frac>, usize, usize, usize)> = Vec::new();
        for (k, vm) in m.voices.iter().enumerate() {
            for (i, e) in vm.events.iter().enumerate() {
                if matches!(e.kind, EventKind::Chord(_)) && piece.staff_of(vm.voice, e) == s {
                    items.push((e.onset, std::cmp::Reverse(e.grace_before), vm.voice, k, i));
                }
            }
        }
        items.sort();
        let mut state: HashMap<(i8, u8), St> = HashMap::new();
        let mut clefs = m.clef_changes.iter().filter(|c| c.staff == s).peekable();
        let mut a = 0;
        while a < items.len() {
            // Process a change only when its exact grace moment has arrived, once per
            // staff, so simultaneous voices share the fresh memory.
            while clefs.peek().is_some_and(|c| (c.onset, std::cmp::Reverse(c.grace_before)) <= (items[a].0, items[a].1)) {
                // Forget changed accidentals, not the key itself: a previous C sharp
                // needs an explicit natural after the change, and a cancelled key sharp
                // needs an explicit sharp when restored. Key-default pitches stay known.
                for (&(_, step), value) in &mut state {
                    if *value != St::Alter(key[usize::from(step.min(6))]) {
                        *value = St::Unknown;
                    }
                }
                clefs.next();
            }
            // One moment: the main notes at an onset, or the grace notes of one grace column
            // there (the voices' grace notes that stand in one column read together).
            let mut b = a + 1;
            while b < items.len() && items[b].0 == items[a].0 && items[b].1 == items[a].1 {
                b += 1;
            }
            // Lines and octaves where the heads of this moment (a chord, other voices) differ
            // in alteration and at least one is struck (not all tied continuations): each
            // prints its sign, and the line is unknown afterwards.
            // (line and octave, alteration, struck)
            let mut sounding: Vec<((i8, u8), i8, bool)> = Vec::new();
            for &(_, _, _, k, i) in &items[a..b] {
                let EventKind::Chord(heads) = &m.voices[k].events[i].kind else {
                    continue;
                };
                for (hi, head) in heads.iter().enumerate() {
                    let Some(h) = head.pitch() else { continue };
                    let tied = head.accidental == AccidentalRequest::Auto && ties[k][i][hi] != TieIn::None;
                    sounding.push(((h.octave, h.step), h.alter, !tied));
                }
            }
            let clash = |slot: (i8, u8)| {
                let mut here = sounding.iter().filter(|(s, _, _)| *s == slot);
                let differ = here.clone().next().is_some_and(|&(_, first, _)| here.clone().any(|&(_, a, _)| a != first));
                differ && here.any(|&(_, _, struck)| struck)
            };
            // (line and octave, state after the moment, struck)
            let mut updates: Vec<((i8, u8), St, bool)> = Vec::new();
            for &(_, _, _, k, i) in &items[a..b] {
                let EventKind::Chord(heads) = &m.voices[k].events[i].kind else {
                    continue;
                };
                let mut signs = Vec::with_capacity(heads.len());
                for (hi, head) in heads.iter().enumerate() {
                    let Some(h) = head.pitch() else {
                        signs.push(None);
                        continue;
                    };
                    let slot = (h.octave, h.step);
                    let current = state
                        .get(&slot)
                        .copied()
                        .unwrap_or(St::Alter(key[usize::from(h.step.min(6))]));
                    let auto = head.accidental == AccidentalRequest::Auto;
                    let restore =
                        matches!(current, St::Alter(prev) if restores_first(prev, h.alter));
                    if auto && ties[k][i][hi] != TieIn::None {
                        let st =
                            if current == St::Alter(h.alter) { current } else { St::Unknown };
                        updates.push((slot, st, false));
                        // A tie remains sounding, but after a clef change its target must
                        // state an alteration that the new staff memory does not establish.
                        // It still leaves unknown memory for the next actual attack.
                        let need = clash(slot) || (ties[k][i][hi] == TieIn::AcrossClef && current != St::Alter(h.alter));
                        signs.push(need.then(|| PrintedAccidental {
                            sign: sign_of(h.alter, restore),
                            cautionary: false,
                        }));
                        continue;
                    }
                    let need = current != St::Alter(h.alter) || !auto || clash(slot);
                    updates.push((slot, St::Alter(h.alter), true));
                    signs.push(need.then(|| PrintedAccidental {
                        sign: sign_of(h.alter, restore),
                        cautionary: head.accidental == AccidentalRequest::Cautionary,
                    }));
                }
                if let Some(hn) = chord_mut(voices, k, i) {
                    for (h, sign) in hn.iter_mut().zip(signs) {
                        h.accidental = sign;
                    }
                }
            }
            // A head struck sets its line before a tie continuing there: the reader goes by
            // what was struck (and signed) last.
            let mut set: Vec<(i8, u8)> = Vec::new();
            for pass in [true, false] {
                for &(slot, st, is_struck) in &updates {
                    if is_struck == pass && !set.contains(&slot) {
                        set.push(slot);
                        state.insert(slot, if clash(slot) { St::Unknown } else { st });
                    }
                }
            }
            a = b;
        }
    }
}
