//! Refusals: a score the writer cannot express exactly is refused as a whole, with a code
//! naming the construct, never written as a partial file. Messages hold only fixed
//! vocabulary (codes and the names of MusicXML elements the reader knows), never text from
//! the input.

use std::fmt;

pub type R<T> = Result<T, Refusal>;

macro_rules! codes {
    ($($variant:ident => $code:literal, $what:literal;)*) => {
        /// Why a score is refused.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Code {
            $($variant,)*
        }

        impl Code {
            pub fn as_str(self) -> &'static str {
                match self {
                    $(Code::$variant => $code,)*
                }
            }

            pub fn description(self) -> &'static str {
                match self {
                    $(Code::$variant => $what,)*
                }
            }
        }

        /// Every refusal code with a one-line description.
        pub const CODES: &[(&str, &str)] = &[$(($code, $what),)*];
    };
}

codes! {
    Unreadable => "unreadable", "not UTF-8, not well-formed XML, too large or too deep";
    NotPartwise => "not_partwise", "the root is not a MusicXML 4 score-partwise";
    Structure => "structure", "MusicXML the exporter never writes (missing part list, divisions, parts without measures, unknown part ids)";
    UnknownElement => "unknown_element", "an element the writer does not know, named by its parent";
    Limit => "limit", "a number, position or size outside the writer's limits";
    PartMeasures => "part_measures", "parts with different measure counts";
    TooManyVoices => "too_many_voices", "more than four voices on one staff";
    VoiceOverlap => "voice_overlap", "notes of one voice that overlap";
    OverfullMeasure => "overfull_measure", "a voice longer than its measure";
    Duration => "duration", "a note whose duration does not match its written type, dots and time modification";
    NoteType => "note_type", "a written type MuseScore has no value for";
    Microtone => "microtone", "a quarter-tone or other fractional alteration";
    PitchRange => "pitch_range", "a pitch outside MIDI 0-127 or a spelling outside MuseScore's tpc range";
    RestMarks => "rest_marks", "articulations, ornaments, lyrics, slurs or tremolos on a rest";
    ChordMix => "chord_mix", "a chord mixing notes and rests, or pitched and unpitched notes";
    TupletNested => "tuplet_nested", "a tuplet inside another tuplet, or a tuplet changing its ratio";
    TupletShape => "tuplet_shape", "time-modified notes that never fill whole base notes, or a tuplet bracket MuseScore cannot close";
    GraceUnattached => "grace_unattached", "a grace note without a principal note in its voice and measure";
    GraceType => "grace_type", "a grace note value or slash MuseScore cannot write (slashed 16th, quarter after-grace)";
    SpannerGrace => "spanner_grace", "a slur, tie or glissando at an after-grace note";
    SlurUnpaired => "slur_unpaired", "a slur without its start or stop";
    SlurAcross => "slur_across", "a slur between two voices or staves";
    TieUnpaired => "tie_unpaired", "a tie without the note it ties to (repeat ties)";
    TieAcross => "tie_across", "a tie between two voices or staves";
    GlissandoUnpaired => "glissando_unpaired", "a glissando without both ends in one voice";
    SpanUnpaired => "span_unpaired", "a hairpin, pedal, octave line, trill line, text line or volta without both ends";
    SostenutoPedal => "sostenuto_pedal", "a sostenuto pedal (MuseScore plays only the damper pedal)";
    OctaveShift => "octave_shift", "an octave line other than 8va, 8vb, 15ma and 15mb";
    TrillAccidental => "trill_accidental", "an accidental on a trill or ornament";
    Tremolo => "tremolo", "a tremolo MuseScore has no subtype for";
    Clef => "clef", "a clef MuseScore has no type for";
    Key => "key", "a non-traditional key signature, a key change inside a measure, or a concert key outside seven sharps or flats";
    Time => "time", "a time signature of several parts, one inside a measure, or different ones in different parts";
    Transposition => "transposition", "different transpositions on the staves of one part, or a transposition change without an instrument change";
    StaffLines => "staff_lines", "a staff with more than five lines";
    DrumNote => "drum_note", "an unpitched note without a MIDI drum sound, or one drum sound on two staff lines";
    Metronome => "metronome", "a metronome mark relating two note values";
    Jump => "jump", "a segno, coda, fine or jump inside a measure, or a jump without its target";
    Repeat => "repeat", "a repeat sign inside a measure, a repeat nested in another one, or a beat repeat";
    Barline => "barline", "a bar line style MuseScore cannot write";
    Ending => "ending", "a volta bracket that does not start and stop on bar lines";
    Lyric => "lyric", "a malformed or unsupported elision, an unknown syllable kind or verse number";
    Harmony => "harmony", "a chord symbol MuseScore cannot write";
    FiguredBass => "figured_bass", "a figured bass figure MuseScore cannot write";
    Instrument => "instrument", "an instrument change inside the first measure";
    InstrumentUnmapped => "instrument_unmapped", "a sound without a MuseScore template id in the writer's table";
    RestPosition => "rest_position", "a positioned whole, breve or measure rest in voice 1 (voices 2-4 leave rests to MuseScore)";
    MeasureRepeat => "measure_repeat", "a measure repeat holding slurs, ties or lyrics, or one MuseScore cannot write";
    Notehead => "notehead", "a notehead MuseScore cannot write";
}

/// A refused score: the code and, for unknown elements, the known parent element.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub code: Code,
    pub detail: Option<&'static str>,
}

impl Refusal {
    pub fn new(code: Code) -> Refusal {
        Refusal { code, detail: None }
    }

    pub fn at(code: Code, detail: &'static str) -> Refusal {
        Refusal {
            code,
            detail: Some(detail),
        }
    }
}

/// `<code>` or `<code>:<detail>`.
impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self.detail {
            Some(d) => write!(f, "{}:{}", self.code.as_str(), d),
            None => f.write_str(self.code.as_str()),
        }
    }
}

impl std::error::Error for Refusal {}

pub fn refuse<T>(code: Code) -> R<T> {
    Err(Refusal::new(code))
}

pub fn refuse_at<T>(code: Code, detail: &'static str) -> R<T> {
    Err(Refusal::at(code, detail))
}
