//! Engraving input: what the front end ([`crate::front`]) builds from the score model and what
//! notation and layout read. Musical facts only, no geometry.
//!
//! Time is exact ([`Frac`], in whole notes). Pitches are written pitches as in the source
//! (sounding pitch in strict notation); a head on a drum staff carries its instrument
//! ([`Drum`]) instead of a pitch. Indices (`staff`, `voice`, measure position) are
//! positions in the vectors of [`Piece`]. Lyrics ([`LyricLine`]) point at the events their
//! syllables are sung on ([`EventRef`]).

use ariolos_score::frac::Frac;

/// A whole piece, ready for notation and layout.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    pub header: Header,
    /// Staves from top to bottom.
    pub staves: Vec<Staff>,
    /// Braces and brackets, outermost first; each spans a contiguous range of staves.
    pub groups: Vec<Group>,
    /// Streams in source order (`Score.streams`), each bound to one staff.
    pub voices: Vec<Voice>,
    /// Measures in source order (repeats are not unfolded).
    pub measures: Vec<Measure>,
    /// Lyric lines (`\new Lyrics \lyricsto "voice" \verse`) in score order.
    pub lyrics: Vec<LyricLine>,
    /// `\repeat volta` sections in order of their first measure (an enclosing repeat before
    /// the ones inside it). Their bar lines are also in [`Measure::bar_end`].
    pub repeats: Vec<Repeat>,
}

/// A `\repeat volta n { … }`, optionally with `\alternative { { … } { … } }`, in measure
/// indices ([`Piece::measures`]); the measures stay in source order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repeat {
    /// First measure of the repeated music.
    pub first: usize,
    /// Last measure of the repeated music before the endings.
    pub body_last: usize,
    /// How often the music is played (`\repeat volta 3`: 3).
    pub times: u32,
    /// The `\alternative` endings in source order; empty without `\alternative`.
    pub endings: Vec<Ending>,
}

/// One ending (volta) of a repeat: measures `first..=last` under a bracket numbered with the
/// passes it is played on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ending {
    pub first: usize,
    pub last: usize,
    /// The passes, from 1: the first ending of `\repeat volta 3` with two endings is played
    /// on passes 1 and 2, the second on pass 3 (LilyPond's numbering).
    pub passes: Vec<u32>,
}

impl Piece {
    /// The staff `event` of voice `voice` stands on: the voice's own, or the other one after a
    /// `\change Staff`.
    pub fn staff_of(&self, voice: usize, event: &Event) -> usize {
        event.staff.unwrap_or_else(|| self.voices.get(voice).map_or(0, |v| v.staff))
    }
}

impl Ending {
    /// The bracket's text: "1." "2."; two passes "1.2."; a run of three or more "1.–3.", shorter
    /// than the list (the form of the two-pass label: reason open).
    pub fn label(&self) -> String {
        let mut out = String::new();
        let mut i = 0;
        while i < self.passes.len() {
            let mut j = i;
            while j + 1 < self.passes.len() && self.passes[j + 1] == self.passes[j] + 1 {
                j += 1;
            }
            if j >= i + 2 {
                out.push_str(&format!("{}.\u{2013}{}.", self.passes[i], self.passes[j]));
            } else {
                for p in &self.passes[i..=j] {
                    out.push_str(&format!("{p}."));
                }
            }
            i = j + 1;
        }
        out
    }
}

/// One line of lyrics (a verse) sung to one voice, printed under that voice's staff.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LyricLine {
    /// The voice it is sung to (index into [`Piece::voices`]).
    pub voice: usize,
    /// The staff it is printed under (the voice's staff).
    pub staff: usize,
    /// Place among the lines under that staff, from the staff down (0 = first verse).
    pub verse: usize,
    /// Syllables in singing order; `_` skips are not syllables (they lengthen the syllable
    /// before them).
    pub syllables: Vec<Syllable>,
}

/// A syllable and the notes it is sung to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Syllable {
    /// The printed text, unquoted; `_` inside an unquoted syllable is a space (LilyPond).
    pub text: String,
    /// `--` follows: a hyphen to the next syllable.
    pub hyphen: bool,
    /// `__` follows: an extender line to the end of the melisma.
    pub extender: bool,
    /// The note the syllable is sung on (its first note).
    pub at: EventRef,
    /// The last note sung to the syllable: `at` itself for one note, else the end of the
    /// melisma (tied continuations, notes under a slur after its first, notes taken by `_`).
    pub last: EventRef,
    /// The verse number set before it (`\set stanza = "1."`), printed before the syllable.
    pub stanza: Option<String>,
}

impl Syllable {
    /// Sung to more than one note.
    pub fn melisma(&self) -> bool {
        self.last != self.at
    }
}

/// An event by position: measure index ([`Piece::measures`]), voice slot (index into that
/// measure's [`Measure::voices`], as in the layout's note records) and event index
/// ([`VoiceMeasure::events`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EventRef {
    pub measure: usize,
    pub voice: usize,
    pub event: usize,
}

/// `\header` fields, unquoted. Only plain strings exist in strict notation.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Header {
    pub title: Option<String>,
    pub subtitle: Option<String>,
    pub subsubtitle: Option<String>,
    pub meter: Option<String>,
    pub composer: Option<String>,
    pub arranger: Option<String>,
    pub poet: Option<String>,
    pub opus: Option<String>,
    pub piece: Option<String>,
    pub dedication: Option<String>,
    pub copyright: Option<String>,
}

impl Header {
    /// The text of a field when it prints: set and not empty.
    pub fn text(&self, field: crate::scene::HeaderField) -> Option<&str> {
        use crate::scene::HeaderField as F;
        let slot = match field {
            F::Dedication => &self.dedication,
            F::Title => &self.title,
            F::Subtitle => &self.subtitle,
            F::Subsubtitle => &self.subsubtitle,
            F::Poet => &self.poet,
            F::Composer => &self.composer,
            F::Meter => &self.meter,
            F::Arranger => &self.arranger,
            F::Piece => &self.piece,
            F::Opus => &self.opus,
            F::Copyright => &self.copyright,
        };
        slot.as_deref().filter(|t| !t.is_empty())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Staff {
    /// `instrumentName`; for a piano staff it sits on the group, not here.
    pub name: Option<String>,
    pub short_name: Option<String>,
    pub kind: StaffKind,
    /// Number of staff lines (5; drum staves too).
    pub lines: u8,
    /// The staff is shown on another staff (the first player's), which carries its voices
    /// (display combining of player pairs); it is never drawn. Staff numbers stay source
    /// indices, so nothing else is renumbered. `None` for every staff the front end builds.
    pub merged_into: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StaffKind {
    Pitched,
    /// `\new DrumStaff`: heads are drums ([`Sound::Drum`]), a percussion clef, no key
    /// signature and no accidentals.
    Drum,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    pub kind: GroupKind,
    /// First and last staff index, inclusive.
    pub first: usize,
    pub last: usize,
    pub name: Option<String>,
    pub short_name: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupKind {
    /// `PianoStaff` (also harp): brace, bar lines through the gap.
    Brace,
    /// `StaffGroup`: bracket, bar lines through the gaps.
    Bracket,
    /// `ChoirStaff`: bracket, bar lines per staff.
    ChoirBracket,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Voice {
    /// Bar-variable prefix (`upper`), which is also the assembly name.
    pub stream: String,
    pub staff: usize,
    /// `\voiceOne` .. `\voiceFour` as 1..4; `None` for a single voice on its staff.
    pub role: Option<u8>,
    /// The piano pedal stream: spacers with pedal marks only.
    pub pedal: bool,
}

/// One measure across all staves.
#[derive(Debug, Clone, PartialEq)]
pub struct Measure {
    /// The bar label (`upper.12` has label 12; 0 is a pickup).
    pub label: u32,
    /// Actual length: the meter's length, or the `\partial` length for a pickup.
    pub length: Frac,
    pub time: TimeSig,
    /// The time signature is printed at the start of this measure.
    pub time_change: bool,
    /// Per staff, the clef and key in effect at the start of this measure.
    pub staves: Vec<StaffAttrs>,
    /// Bar line at the end of the measure.
    pub bar_end: BarLine,
    /// `\tempo` at the start of the measure.
    pub tempo: Option<Tempo>,
    /// `\mark \default` (rehearsal mark number) or `\sectionLabel`.
    pub mark: Option<RehearsalMark>,
    /// Texts and signs at its bar lines (`\textMark`, `\fine`, `\segnoMark`), in source order.
    pub bar_marks: Vec<BarMark>,
    /// Clef changes inside the measure (not at its start), in onset order. The next measure's
    /// [`StaffAttrs::clef`] already holds the last of them.
    pub clef_changes: Vec<ClefChange>,
    /// Visual octave changes inside the measure, including a closing change at its end.
    pub ottava_changes: Vec<OttavaChange>,
    /// `\tempo` inside the measure (not at its start), in onset order.
    pub tempo_changes: Vec<(Frac, Tempo)>,
    /// One entry per voice that has a bar here, in [`Piece::voices`] order.
    pub voices: Vec<VoiceMeasure>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StaffAttrs {
    pub clef: Clef,
    /// The clef is printed here (a change, not the line-start repetition).
    pub clef_change: bool,
    pub key: KeySig,
    pub key_change: bool,
    /// Visual octave displacement at this measure's start; sounding pitches stay unchanged.
    pub ottava: i8,
    /// Written at this start, even if the same level restarts its bracket.
    pub ottava_change: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClefChange {
    pub staff: usize,
    /// Onset from the start of the measure (also zero between initial grace notes).
    pub onset: Frac,
    /// Remaining grace time before the main onset; zero at the main note. Larger is earlier.
    pub grace_before: Frac,
    pub clef: Clef,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OttavaChange {
    pub staff: usize,
    pub onset: Frac,
    /// Remaining grace time before the main onset; zero at the main note. Larger is earlier.
    pub grace_before: Frac,
    pub level: i8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Clef {
    Treble,
    Bass,
    Alto,
    Tenor,
    /// `"treble_8"`: sounds an octave lower than written on a treble staff.
    Treble8,
    /// `"bass_8"`.
    Bass8,
    Percussion,
    Soprano,
    Mezzosoprano,
    Baritone,
    Varbaritone,
    Subbass,
    French,
    TrebleUp8,
    BassUp8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClefSign { G, F, C, Percussion }

/// The notation properties of one clef. Positions count half spaces from the middle line;
/// octave is the printed octave transposition, not a change to the sounding pitches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClefData {
    pub name: &'static str,
    pub sign: ClefSign,
    pub position: i32,
    pub octave: i8,
    pub glyph: u32,
    pub change_glyph: Option<u32>,
}

impl ClefData {
    pub const fn middle_c(self) -> i32 {
        let offset = match self.sign {
            ClefSign::G => -4,
            ClefSign::F => 4,
            ClefSign::C | ClefSign::Percussion => 0,
        };
        self.position + offset - 7 * self.octave as i32
    }
}

impl Clef {
    /// In enum order. Both positioning and glyph selection read this single table.
    pub const fn data(self) -> ClefData { CLEF_DATA[self as usize] }
}

const CLEF_DATA: [ClefData; 15] = {
    use crate::smufl::*;
    use ClefSign::*;
    [
        ClefData { name: "treble", sign: G, position: -2, octave: 0, glyph: G_CLEF, change_glyph: Some(G_CLEF_CHANGE) },
        ClefData { name: "bass", sign: F, position: 2, octave: 0, glyph: F_CLEF, change_glyph: Some(F_CLEF_CHANGE) },
        ClefData { name: "alto", sign: C, position: 0, octave: 0, glyph: C_CLEF, change_glyph: Some(C_CLEF_CHANGE) },
        ClefData { name: "tenor", sign: C, position: 2, octave: 0, glyph: C_CLEF, change_glyph: Some(C_CLEF_CHANGE) },
        ClefData { name: "treble_8", sign: G, position: -2, octave: -1, glyph: G_CLEF_8VB, change_glyph: None },
        ClefData { name: "bass_8", sign: F, position: 2, octave: -1, glyph: F_CLEF_8VB, change_glyph: None },
        ClefData { name: "percussion", sign: Percussion, position: 0, octave: 0, glyph: UNPITCHED_PERCUSSION_CLEF_1, change_glyph: None },
        ClefData { name: "soprano", sign: C, position: -4, octave: 0, glyph: C_CLEF, change_glyph: Some(C_CLEF_CHANGE) },
        ClefData { name: "mezzosoprano", sign: C, position: -2, octave: 0, glyph: C_CLEF, change_glyph: Some(C_CLEF_CHANGE) },
        ClefData { name: "baritone", sign: C, position: 4, octave: 0, glyph: C_CLEF, change_glyph: Some(C_CLEF_CHANGE) },
        ClefData { name: "varbaritone", sign: F, position: 0, octave: 0, glyph: F_CLEF, change_glyph: Some(F_CLEF_CHANGE) },
        ClefData { name: "subbass", sign: F, position: 4, octave: 0, glyph: F_CLEF, change_glyph: Some(F_CLEF_CHANGE) },
        ClefData { name: "french", sign: G, position: -4, octave: 0, glyph: G_CLEF, change_glyph: Some(G_CLEF_CHANGE) },
        ClefData { name: "treble^8", sign: G, position: -2, octave: 1, glyph: G_CLEF_8VA, change_glyph: None },
        ClefData { name: "bass^8", sign: F, position: 2, octave: 1, glyph: F_CLEF_8VA, change_glyph: None },
    ]
};

/// Key signature as a count of fifths: positive sharps, negative flats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeySig {
    pub fifths: i8,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TimeSig {
    /// Beat groups of the numerator: `\time 3/4` is `[3]`, `\time 2,2,3 7/8` is `[2, 2, 3]`.
    pub groups: Vec<u32>,
    pub den: u32,
}

impl TimeSig {
    pub fn num(&self) -> u32 {
        self.groups.iter().sum()
    }
}

/// The bar line between a measure and the next. A repeat that starts with the next measure
/// is part of it (`RepeatStart`, `RepeatBoth`); where the line breaks there, the layout
/// prints the line-end part at the end of the line and `.|:` at the start of the next
/// ([`BarLine::line_end`], [`BarLine::starts_repeat`]), where the repeated passage begins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarLine {
    Single,
    /// `\bar "||"`.
    Double,
    /// `\bar "|."`.
    Final,
    RepeatStart,
    RepeatEnd,
    RepeatBoth,
}

impl BarLine {
    /// A repeat starts after this bar line.
    pub fn starts_repeat(self) -> bool {
        matches!(self, BarLine::RepeatStart | BarLine::RepeatBoth)
    }

    /// The bar line as printed at the end of a line: without its repeat start, which moves
    /// to the start of the next line.
    pub fn line_end(self) -> BarLine {
        match self {
            BarLine::RepeatStart => BarLine::Single,
            BarLine::RepeatBoth => BarLine::RepeatEnd,
            other => other,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tempo {
    pub text: Option<String>,
    /// The metronome mark (beat unit, beats per minute); `None` for a tempo given by text alone.
    pub beat: Option<(Written, TempoRate)>,
}

/// Beats per minute of a metronome mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TempoRate {
    /// `4 = 96`.
    One(u32),
    /// `4 = 60-70`: from the first to the second, the second greater.
    Range(u32, u32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RehearsalMark {
    Number(u32),
    Label(String),
}

/// A text or a sign standing at a bar line of a measure, not tied to a note.
#[derive(Debug, Clone, PartialEq)]
pub struct BarMark {
    pub content: BarMarkContent,
    /// The bar line it stands at: the measure's start or its end.
    pub edge: BarMarkEdge,
    /// How it lines up with that bar line.
    pub align: BarMarkAlign,
    pub side: BarMarkSide,
    /// Size as a factor of the text size (signs: of the size the layout gives signs at a bar
    /// line).
    pub size: f32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BarMarkContent {
    Text(Vec<TextRun>),
    /// A SMuFL glyph (segno, coda) printed `count` times side by side.
    Glyph { code: u32, count: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BarMarkEdge {
    Start,
    End,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarMarkAlign {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BarMarkSide {
    Above,
    Below,
}

/// A piece of text in one style; a text of several styles is several runs on one baseline, one
/// word space apart (`\markup { \bold "Solo" \italic "dolce" }`: two runs).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextRun {
    pub text: String,
    pub style: crate::scene::TextStyle,
}

/// The music of one stream in one measure (one bar variable).
#[derive(Debug, Clone, PartialEq)]
pub struct VoiceMeasure {
    pub voice: usize,
    /// Events in source order, with onsets from the measure start. A bar holding
    /// `<< { } \\ { } >>` is split into sub-voices: `sub` 0 is the first branch.
    pub events: Vec<Event>,
    pub tuplets: Vec<TupletSpan>,
    /// Written grace-command blocks, distinct even when adjacent blocks have the same kind.
    pub grace_groups: Vec<GraceGroup>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    /// Onset from the start of the measure. Grace notes take the onset of the note they lead to.
    pub onset: Frac,
    /// Remaining written grace time, including this event, before the main onset. Zero for
    /// main notes; unlike a grace-column count this aligns unequal durations across voices.
    pub grace_before: Frac,
    /// Sounding length (tuplet scaling applied); zero for grace notes.
    pub dur: Frac,
    pub written: Written,
    pub kind: EventKind,
    /// The written position of a pitched rest. It follows the clef and stays fixed in polyphony.
    pub rest_at: Option<Pitch>,
    /// The staff the event stands on where that is not its voice's own (after a
    /// `\change Staff`); [`Piece::staff_of`] reads it.
    pub staff: Option<usize>,
    /// Branch of an in-bar `<< \\ >>`: 0 outside one, else 1-based branch number.
    pub sub: u8,
    pub grace: Option<GraceKind>,
    /// Post-events in source order.
    pub marks: Vec<Mark>,
    /// A manual beam (`[`, `]`, `\noBeam`); not a [`Mark`], so mark addresses keep their indices.
    pub beam: Option<BeamMark>,
    /// Under `\autoBeamOff`, a note of a manual beam after its first: sung to the syllable before.
    pub beam_holds: bool,
    /// A label the display adds above the event when two players share a staff. The front end
    /// never sets it; it is not part of the source.
    pub part_label: Option<PartLabel>,
    /// Where the event comes from, for click-to-source and element ids.
    pub src: SrcRef,
}

/// A manual beam mark of an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BeamMark {
    /// `[`: a beam starts here.
    Start,
    /// `]`: the beam ends here.
    End,
    /// `\noBeam`: the event stays out of the automatic beam.
    Off,
}

/// The label of an event on a staff two players share.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartLabel {
    /// "a2": both players play it.
    ADue,
    /// "1.": the first player alone.
    First,
    /// "2.": the second player alone.
    Second,
}

#[derive(Debug, Clone, PartialEq)]
pub enum EventKind {
    Chord(Vec<Head>),
    Rest,
    /// `R1`, `R2.`: a whole-measure rest.
    MeasureRest,
    /// `s4`: takes time, prints nothing.
    Spacer,
}

/// A written duration: `base` 0 = whole, 1 = half, 2 = quarter ... 7 = 128th; -1 = breve.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Written {
    pub base: i8,
    pub dots: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Head {
    /// What the head stands for: a written pitch, or a drum on a drum staff.
    pub sound: Sound,
    pub accidental: AccidentalRequest,
    /// A tie starts here (`~`, on the chord or on this note); it continues on the next head
    /// with an equal [`Head::sound`].
    pub tie: bool,
    /// The side written for the tie (`^~`, `_~`); [`Side::Auto`] without one or without a tie.
    pub tie_side: Side,
}

impl Head {
    /// The written pitch; `None` for a drum.
    pub fn pitch(&self) -> Option<Pitch> {
        self.sound.pitch()
    }
}

/// What a head stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Sound {
    /// A written pitch (pitched staves).
    Pitch(Pitch),
    /// A drum by its instrument (drum staves). The notation stage gives it its staff
    /// position, notehead and stem side ([`crate::notation::drum_style`]); it has no pitch.
    Drum(Drum),
}

impl Sound {
    pub fn pitch(&self) -> Option<Pitch> {
        match self {
            Sound::Pitch(p) => Some(*p),
            Sound::Drum(_) => None,
        }
    }

    pub fn drum(&self) -> Option<Drum> {
        match self {
            Sound::Drum(d) => Some(*d),
            Sound::Pitch(_) => None,
        }
    }
}

/// Defines [`Drum`] and its names in one list.
macro_rules! drums {
    ($($(#[$m:meta])* $variant:ident = $long:literal $short:literal;)*) => {
        /// Distinct Strict techniques may share a percussion key.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum Drum {
            $($(#[$m])* $variant,)*
        }

        impl Drum {
            /// Every drum, in General MIDI key order.
            pub const ALL: &'static [Drum] = &[$(Drum::$variant,)*];

            /// Every name [`Drum::from_name`] reads, long then short, in [`Drum::ALL`] order.
            pub const NAMES: &'static [&'static str] = &[$($long, $short,)*];

            /// The drum for a long (`bassdrum`) or short (`bd`) name.
            pub fn from_name(name: &str) -> Option<Drum> {
                match name {
                    $($long | $short => Some(Drum::$variant),)*
                    _ => None,
                }
            }

            /// LilyPond's long name (`bassdrum`).
            pub const fn name(self) -> &'static str {
                match self {
                    $(Drum::$variant => $long,)*
                }
            }

            /// LilyPond's short name (`bd`).
            pub const fn short_name(self) -> &'static str {
                match self {
                    $(Drum::$variant => $short,)*
                }
            }
        }
    };
}

drums! {
    AcousticBassDrum = "acousticbassdrum" "bda";
    BassDrum = "bassdrum" "bd";
    SideStick = "sidestick" "ss";
    HiSideStick = "hisidestick" "ssh";
    LoSideStick = "losidestick" "ssl";
    AcousticSnare = "acousticsnare" "sna";
    Snare = "snare" "sn";
    HandClap = "handclap" "hc";
    ElectricSnare = "electricsnare" "sne";
    LowFloorTom = "lowfloortom" "tomfl";
    ClosedHiHat = "closedhihat" "hhc";
    HiHat = "hihat" "hh";
    HighFloorTom = "highfloortom" "tomfh";
    PedalHiHat = "pedalhihat" "hhp";
    SplashHiHat = "splashhihat" "hhs";
    LowTom = "lowtom" "toml";
    OpenHiHat = "openhihat" "hho";
    HalfOpenHiHat = "halfopenhihat" "hhho";
    LowMidTom = "lowmidtom" "tomml";
    HiMidTom = "himidtom" "tommh";
    CrashCymbalA = "crashcymbala" "cymca";
    CrashCymbal = "crashcymbal" "cymc";
    HighTom = "hightom" "tomh";
    RideCymbalA = "ridecymbala" "cymra";
    RideCymbal = "ridecymbal" "cymr";
    ChineseCymbal = "chinesecymbal" "cymch";
    RideBell = "ridebell" "rb";
    Tambourine = "tambourine" "tamb";
    SplashCymbal = "splashcymbal" "cyms";
    Cowbell = "cowbell" "cb";
    CrashCymbalB = "crashcymbalb" "cymcb";
    Vibraslap = "vibraslap" "vibs";
    RideCymbalB = "ridecymbalb" "cymrb";
    HiBongo = "hibongo" "boh";
    OpenHiBongo = "openhibongo" "boho";
    MuteHiBongo = "mutehibongo" "bohm";
    LoBongo = "lobongo" "bol";
    OpenLoBongo = "openlobongo" "bolo";
    MuteLoBongo = "mutelobongo" "bolm";
    MuteHiConga = "mutehiconga" "cghm";
    MuteLoConga = "muteloconga" "cglm";
    OpenHiConga = "openhiconga" "cgho";
    HiConga = "hiconga" "cgh";
    LoConga = "loconga" "cgl";
    OpenLoConga = "openloconga" "cglo";
    HiTimbale = "hitimbale" "timh";
    LoTimbale = "lotimbale" "timl";
    HiAgogo = "hiagogo" "agh";
    LoAgogo = "loagogo" "agl";
    Cabasa = "cabasa" "cab";
    Maracas = "maracas" "mar";
    ShortWhistle = "shortwhistle" "whs";
    LongWhistle = "longwhistle" "whl";
    ShortGuiro = "shortguiro" "guis";
    LongGuiro = "longguiro" "guil";
    Guiro = "guiro" "gui";
    Claves = "claves" "cl";
    HiWoodBlock = "hiwoodblock" "wbh";
    LoWoodBlock = "lowoodblock" "wbl";
    MuteCuica = "mutecuica" "cuim";
    OpenCuica = "opencuica" "cuio";
    MuteTriangle = "mutetriangle" "trim";
    OpenTriangle = "opentriangle" "trio";
    Triangle = "triangle" "tri";
}

// One row per key of the General MIDI Level 1 percussion key map (35 to 81), headed by the
// drum name of that key's GM instrument. The names after `+` are drum names of the LilyPond
// input language that GM does not list: playing techniques and unnumbered forms of an
// instrument. Each plays the key of the row it stands in.
macro_rules! gm_percussion {
    ($($key:literal => $gm:ident $(+ $($also:ident),+)?;)*) => {
        impl Drum {
            /// General MIDI percussion note number (MusicXML adds one on output).
            pub const fn midi_key(self) -> u8 {
                match self {
                    $(Drum::$gm $($(| Drum::$also)+)? => $key,)*
                }
            }
        }

        /// The import catalogue, with long and abbreviated Strict names per key.
        pub static GM_DRUMS: &[(i64, &[(&str, &str)])] = &[
            $(($key, &[
                (Drum::$gm.name(), Drum::$gm.short_name()),
                $($((Drum::$also.name(), Drum::$also.short_name()),)+)?
            ]),)*
        ];
    };
}

gm_percussion! {
    35 => AcousticBassDrum;
    36 => BassDrum;
    37 => SideStick + HiSideStick, LoSideStick;
    38 => AcousticSnare + Snare;
    39 => HandClap;
    40 => ElectricSnare;
    41 => LowFloorTom;
    42 => ClosedHiHat + HiHat;
    43 => HighFloorTom;
    44 => PedalHiHat + SplashHiHat;
    45 => LowTom;
    46 => OpenHiHat + HalfOpenHiHat;
    47 => LowMidTom;
    48 => HiMidTom;
    49 => CrashCymbalA + CrashCymbal;
    50 => HighTom;
    51 => RideCymbalA + RideCymbal;
    52 => ChineseCymbal;
    53 => RideBell;
    54 => Tambourine;
    55 => SplashCymbal;
    56 => Cowbell;
    57 => CrashCymbalB;
    58 => Vibraslap;
    59 => RideCymbalB;
    60 => HiBongo + OpenHiBongo, MuteHiBongo;
    61 => LoBongo + OpenLoBongo, MuteLoBongo;
    62 => MuteHiConga + MuteLoConga;
    63 => OpenHiConga + HiConga;
    64 => LoConga + OpenLoConga;
    65 => HiTimbale;
    66 => LoTimbale;
    67 => HiAgogo;
    68 => LoAgogo;
    69 => Cabasa;
    70 => Maracas;
    71 => ShortWhistle;
    72 => LongWhistle;
    73 => ShortGuiro;
    74 => LongGuiro + Guiro;
    75 => Claves;
    76 => HiWoodBlock;
    77 => LoWoodBlock;
    78 => MuteCuica;
    79 => OpenCuica;
    80 => MuteTriangle;
    81 => OpenTriangle + Triangle;
}

/// A written pitch: `step` 0 = C .. 6 = B, `alter` in semitones, `octave` scientific
/// (`c'` = 4, `c` = 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Pitch {
    pub octave: i8,
    pub step: u8,
    pub alter: i8,
}

impl Pitch {
    /// Diatonic number: octave * 7 + step (C4 = 28).
    pub fn diatonic(&self) -> i32 {
        self.octave as i32 * 7 + self.step as i32
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AccidentalRequest {
    #[default]
    Auto,
    /// `c'!`: always print the sign.
    Forced,
    /// `c'?`: print it in parentheses.
    Cautionary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GraceKind {
    Grace,
    Acciaccatura,
    Appoggiatura,
    /// `\slashedGrace`: the slash of an acciaccatura without its slur.
    Slashed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraceGroup {
    /// Inclusive indices in the voice measure's events; an empty block has no group.
    pub first: usize,
    pub last: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TupletSpan {
    /// Event index range, inclusive, within [`VoiceMeasure::events`].
    pub first: usize,
    pub last: usize,
    /// `\tuplet 3/2`: 3 notes in the time of 2.
    pub actual: u32,
    pub normal: u32,
}

/// Post-events of an event, in source order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mark {
    /// `(`; `side` as written (`^(`, `_(`), [`Side::Auto`] without one.
    SlurStart { side: Side },
    SlurEnd,
    /// `\(`: a phrasing slur starts, a phrase that may hold slurs of its own.
    PhrasingStart { side: Side },
    /// `\)`.
    PhrasingEnd,
    /// `\repeatTie`: a tie into this note from the one before, with no note to start it.
    RepeatTie { side: Side, head: Option<u16> },
    /// `\laissezVibrer`: the note rings on (a tie from it to no note).
    LaissezVibrer { side: Side, head: Option<u16> },
    /// `\startTrillSpan`: a trill that lasts to its `\stopTrillSpan`.
    TrillStart { side: Side },
    /// `\stopTrillSpan`.
    TrillEnd,
    /// `\glissando`: a line from this note to the next.
    Glissando,
    /// `\breathe`, `\caesura`: a break in sound after the event.
    Breath(BreathKind),
    /// A script by its LilyPond name without the backslash (`staccato`, `accent`, `fermata`,
    /// `trill`, ...), shorthand articulations already spelled out.
    Articulation { name: String, side: Side },
    Dynamic(String),
    HairpinStart { crescendo: bool },
    /// Ends a hairpin or a spelled-out [`Mark::TextSpan`] (`\!`).
    HairpinEnd,
    /// `\cresc`, `\dim`, `\decresc`: a spelled-out crescendo or diminuendo with a dashed
    /// line, ended like a hairpin.
    TextSpan { kind: TextSpanKind },
    /// `c'4:32`: strokes through the stem for repeated `division` notes.
    Tremolo { division: u32 },
    /// `\repeat tremolo n { a b }`: beams between the two notes; `start` on the first.
    TremoloPair { division: u32, start: bool },
    Arpeggio,
    /// Text on the note (`^"pizz."`, `_\markup { \italic "dolce" }`), its runs in order.
    Text { runs: Vec<TextRun>, side: Side },
    /// `-3` (one finger) or `\finger "4-5"` (a finger change, read left to right). `head`: the
    /// chord member it is written on, an index of [`EventKind::Chord`]; `None` on a note, a whole
    /// chord or a rest.
    Fingering { fingers: Vec<u8>, side: Side, head: Option<u16> },
    SustainOn,
    SustainOff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BreathKind {
    /// `\breathe`: a breath, taken from the length of the note before it.
    Comma,
    /// `\caesura`: a short silence that does not shorten the note before it.
    Caesura,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextSpanKind {
    Cresc,
    Dim,
    Decresc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Auto,
    Above,
    Below,
}

/// Source of an event: the bar variable and the event's position in it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SrcRef {
    pub stream: String,
    pub label: u32,
    /// Index of the event among the bar's events in source order.
    pub index: u32,
}

impl SrcRef {
    /// Element id used in the scene and the SVG: `stream.label:index`.
    pub fn id(&self) -> String {
        format!("{}.{}:{}", self.stream, self.label, self.index)
    }
}
