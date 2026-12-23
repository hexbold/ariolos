//! Front end: strict Ariolos notation (`docs/notation.md`, v1) to the
//! engraving IR ([`crate::ir`]).
//!
//! [`build`] parses with `ariolos_score::parse_detailed` and walks the model: the `\header`,
//! the `\score` context tree (staves, groups, voices), each stream's assembly (measure order,
//! clef, key, time, tempo, marks, bar lines, repeats) and the bars (events with exact onsets).
//!
//! Anything outside v1 that would change the printed music is refused with a `front.*` code
//! and a message that says what to write instead; the first refusal is the `Err`. Things
//! skipped on purpose come back as warnings: `\paper` and other layout settings, MIDI-only
//! settings and spellings the parser has already normalised.
//!
//! Lyrics: `\new Lyrics \lyricsto "voice" \verse` directly after the staff that
//! holds `\new Voice = "voice"`, the verse a variable `verse = \lyricmode { … }` of syllables,
//! `--`, `__` and `_`. Several lines under one staff are verses, numbered from the staff down.
//! Syllables go to the voice's sung onsets as LilyPond's `\lyricsto` assigns them: rests,
//! spacers and grace notes get none, nor do tied continuations and notes under a slur after
//! its first (LilyPond's `tieMelismaBusy` and `slurMelismaBusy`), or notes held by a manual
//! beam opened with automatic beaming off. `ignoreMelismata` gives each note a syllable;
//! settings are read with the next assigned syllable and affect the following note.
//! `_` takes a note without a syllable and lengthens the
//! syllable before it. Leftover syllables or notes are a `front.lyrics_count` warning;
//! Verse labels (`\set stanza`, also `Lyrics.stanza`) precede the next nonempty syllable;
//! interior `~` joins words sung on one note. `\addlyrics`, inline syllables, durations,
//! other commands in a verse and a sung voice split by `<< \\ >>` are refused
//! (`front.lyrics`).
//!
//! - `c'4:32`: `Mark::Tremolo`, first among the marks.
//! - `\repeat tremolo 4 { c'16 e'16 }`: two events that each show the whole length (written
//!   half note) and sound for half of it; `Mark::TremoloPair` first on each, `start` on the
//!   first. With one note it is `Mark::Tremolo`.
//! - `\cresc`, `\dim`, `\decresc`: `Mark::TextSpan`, ended like a hairpin, at `\!`
//!   (`Mark::HairpinEnd`) or the next dynamic.
//! - `\breathe`, `\caesura`: `Mark::Breath` on the note, chord or rest written last before it
//!   in its voice of the bar (LilyPond prints the sign after that event). Refused where there
//!   is none (the start of a bar or of a `<< \\ >>` voice, after `<< >>`, a grace note, a
//!   spacer or `R`, inside grace notes) and as a second sign on one event.
//! - `\tempo "Andante"` (the text alone), `\tempo 4 = 72`, `\tempo "Andante" 4 = 72` and a range
//!   `\tempo 4 = 60-70` (the lower number first, with or without a text): `ir::Tempo`.
//! - Scripts: the names of `layout::marks::script_names()`, written as post commands
//!   (`\fermata`, `\prallup`) or shorthands (`-.`), are `Mark::Articulation`; LilyPond's other
//!   scripts (`\heel`, `\ictus`, `\sforzato`) are refused (`front.post`). Dynamics: the names of
//!   `layout::marks::dynamic_names()`, `\sp \spp \sff` among them; any other is refused.
//! - Text: `^"pizz."` is one run; `\markup` is read by [`markup_text`] into runs of one style
//!   each (`\bold`, `\italic` and both on the next item, groups and `\line { … }`).
//!
//! Post-events written after a `\tuplet` group belong to its last event, as in LilyPond.
//!
//! `-3` and `\finger "4-5"` (read by `ariolos_score::vocab::finger_post`) are one
//! `Mark::Fingering`, on a note, a chord, a chord's member or a rest. A spacer or a whole-bar
//! rest has no place for one: refused.
//!
//! Repeats: `\repeat volta n { … }`, optionally followed by `\alternative { { … }
//! { … } }`, written the same in every assembly, become [`ir::Repeat`]s (the measures stay in
//! source order) and bar lines: the bar line before the repeated music starts the repeat
//! (none at the start of the piece), the one after it, or after every ending but the last,
//! ends it. More endings than passes are refused (LilyPond drops the extra ones).
//!
//! Drums: `\new DrumStaff \with { instrumentName … shortInstrumentName … }
//! \drumsPart` shows one drum stream, whose bars are `dr.1 = \drummode { bd4 sn4 }`. A drum head
//! carries its instrument ([`ir::Sound::Drum`], the names of [`ir::Drum`]); the notation stage
//! places it. A drum's playing-technique sign (open hi-hat o, muted conga +) is added to the
//! event's marks from the drum table ([`crate::notation::drum_style`]), before the written ones.
//! The staff takes no clef or `\clef percussion` (the default), and ignores `\key`. Two voices in
//! a drum bar, `<< { hh8 … } \\ { bd4 … } >>`, are text-only bars in the parser (the
//! drum-mode `<<` is not typed in a bar); [`build`] reads their music with
//! `ariolos_score::parse_export`, which reads text-only bars, and walks it as a typed bar would
//! be walked. [`from_parsed`] has no source and refuses them.
//!
//! Change flags: `clef_change`, `key_change` and `time_change` are set only where the value
//! differs from the one before, never on the first measure (the line start prints all three
//! anyway). A restated equal `\key` or `\clef` is no change. A `\clef` or `\tempo` inside a bar
//! (not at its start or end) goes to `Measure::clef_changes` or `tempo_changes` with its onset;
//! the next measure starts with the last clef. A clef at the bar's end belongs to the next
//! measure. Measures follow the bar references
//! of the first stream's assembly (`Score.streams` order); every other assembly must reference
//! the same bars in the same order.
//!
//! Source positions (click-to-source, [`crate::source`]): [`build_with_sources`] also records
//! where each event's heads, marks, ties and tuplet and each syllable are written, as a
//! [`SourceMap`] beside the piece; the piece is the same as [`build`]'s. The music of text-only
//! drum bars is walked in the export parse's model, whose positions it takes.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::fmt;

use ariolos_score::frac::Frac;
use ariolos_score::model as m;
use ariolos_score::parser::{Category, Finding, Parsed};
use ariolos_score::vocab::{finger_post, is_finger_function};
use ariolos_score::ExportParsed;

use crate::ir::{
    self, AccidentalRequest, BarLine, BarMark, BarMarkAlign, BarMarkContent, BarMarkEdge,
    BarMarkSide, BeamMark, BreathKind, Clef, Drum, Event, EventKind, EventRef, GraceGroup, GraceKind, Group, GroupKind,
    Head, Header, KeySig, LyricLine, Mark, Piece, RehearsalMark, Side, Sound, SrcRef, Staff,
    StaffAttrs, StaffKind, Syllable, Tempo, TempoRate, TextRun, TextSpanKind, TimeSig, TupletSpan,
    Voice, VoiceMeasure, Written,
};
use crate::notation::drum_style;
use crate::scene::TextStyle;
use crate::source::{EventSrc, LyricTok, PostsAt, SourceMap, SrcIndex, SyllableSrc};
use crate::Error;

/// Builds the engraving IR from Ariolos source. `Ok` carries the warnings (things skipped on
/// purpose); `Err` is the first refusal.
pub fn build(source: &str) -> Result<(Piece, Vec<Error>), Error> {
    let parsed = ariolos_score::parse_detailed(source).map_err(|e| parse_refusal(e.category()))?;
    // Only a file with text-only drum bars needs the second parse.
    let export = if has_text_drum_bars(&parsed.score) { ariolos_score::parse_export(source).ok() } else { None };
    from_parsed_with_export(&parsed, export.as_ref())
}

/// [`build`], and where in `source` each event, mark and syllable is written (module comment,
/// "Source positions").
pub fn build_with_sources(source: &str) -> Result<(Piece, Vec<Error>, SourceMap), Error> {
    let parsed = ariolos_score::parse_detailed(source).map_err(|e| parse_refusal(e.category()))?;
    from_parsed_with_sources(source, &parsed)
}

/// [`build_with_sources`] for a model the caller has parsed from `source` with
/// `ariolos_score::parse_detailed` (its positions are those of `source`).
pub fn from_parsed_with_sources(source: &str, parsed: &Parsed) -> Result<(Piece, Vec<Error>, SourceMap), Error> {
    let export = if has_text_drum_bars(&parsed.score) { ariolos_score::parse_export(source).ok() } else { None };
    let mut index = SrcIndex::new(source, &parsed.score, &parsed.positions);
    if let Some(e) = &export {
        index.add_text_bars(e);
    }
    let (piece, warnings, map) = walk(parsed, export.as_ref(), Some(index))?;
    Ok((piece, warnings, map.unwrap_or_default()))
}

/// [`build`] for a model the caller has already parsed. Drum bars with two voices (text-only
/// in the model) are refused: they need [`from_parsed_with_export`] or [`build`].
pub fn from_parsed(parsed: &Parsed) -> Result<(Piece, Vec<Error>), Error> {
    from_parsed_with_export(parsed, None)
}

/// [`from_parsed`] with `ariolos_score::parse_export` of the same source, from which the music of
/// text-only drum bars (two voices in a drum bar) is read. Only those bars are taken from it:
/// a bar must be text-only in both parses with the same text and hold one `\drummode { … }`.
pub fn from_parsed_with_export(parsed: &Parsed, export: Option<&ExportParsed>) -> Result<(Piece, Vec<Error>), Error> {
    walk(parsed, export, None).map(|(piece, warnings, _)| (piece, warnings))
}

/// The walk behind the `build` functions; with `index` it also collects source positions.
fn walk<'a>(
    parsed: &'a Parsed,
    export: Option<&'a ExportParsed>,
    index: Option<SrcIndex>,
) -> Result<(Piece, Vec<Error>, Option<SourceMap>), Error> {
    let mut f = Front::new(&parsed.score);
    f.src = index.map(|index| Collect { index, map: SourceMap::default() });
    if let Some(e) = export {
        f.drum_text_bars(e);
    }
    f.findings(&parsed.findings)?;
    let header = f.header()?;
    let tree = f.score_tree()?;
    let (voices, plans) = f.voices(&tree)?;
    let measures = f.measures(&tree, &voices, &plans)?;
    f.unreferenced(&voices, &plans);
    let lyrics = f.lyric_lines(&tree, &voices, &plans, &measures)?;
    let repeats = repeats(&plans[0]);
    let piece = Piece { header, staves: tree.staves, groups: tree.groups, voices, measures, lyrics, repeats };
    if let Some(error) = crate::layout::glissandi::collect(&piece).1 { return Err(error); }
    Ok((piece, f.warnings, f.src.map(|c| c.map)))
}

fn parse_refusal(c: Category) -> Error {
    let message = match c {
        Category::Language => "only \\language \"english\" is supported; write english note names (cs, bf)",
        Category::NoLanguage => "put \\language \"english\" before the music",
        Category::DuplicateBar => "a bar variable is defined twice; keep one definition per stream and label",
        Category::Unbalanced => "brackets do not match; close every { << < and \" in the order opened",
        Category::Unterminated => "the file ends inside an open { << or string; close it",
        Category::TooLarge => "the source is too large",
        Category::TooDeep => "music is nested too deeply",
        Category::Malformed | Category::Unrepresentable => {
            "the source cannot be read; check durations (1 to 128, at most 32 dots) and scale factors"
        }
    };
    Error::new("front.parse", format!("{message} (unsupported:{})", c.code()))
}

// ---- exact time ------------------------------------------------------------------------------------

/// Exact rational in whole notes, reduced, positive denominator. [`Frac`] has no accessors
/// for messages, so the walk computes with this and converts at the end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Q {
    n: i128,
    d: i128,
}

fn gcd(mut a: i128, mut b: i128) -> i128 {
    a = a.abs();
    b = b.abs();
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

fn overflow() -> Error {
    Error::new("front.overflow", "note lengths are too large for exact arithmetic; use ordinary durations")
}

impl Q {
    const ZERO: Q = Q { n: 0, d: 1 };
    const ONE: Q = Q { n: 1, d: 1 };

    fn new(n: i128, d: i128) -> Result<Q, Error> {
        if d == 0 || n == i128::MIN || d == i128::MIN {
            return Err(overflow());
        }
        let g = gcd(n, d).max(1);
        let (n, d) = (n / g, d / g);
        Ok(if d < 0 { Q { n: -n, d: -d } } else { Q { n, d } })
    }

    fn add(self, o: Q) -> Result<Q, Error> {
        let a = self.n.checked_mul(o.d).ok_or_else(overflow)?;
        let b = o.n.checked_mul(self.d).ok_or_else(overflow)?;
        Q::new(a.checked_add(b).ok_or_else(overflow)?, self.d.checked_mul(o.d).ok_or_else(overflow)?)
    }

    fn mul(self, o: Q) -> Result<Q, Error> {
        Q::new(self.n.checked_mul(o.n).ok_or_else(overflow)?, self.d.checked_mul(o.d).ok_or_else(overflow)?)
    }

    fn frac(self) -> Frac {
        Frac::new(self.n, self.d).expect("reduced fraction with a nonzero denominator")
    }
}

impl Ord for Q {
    fn cmp(&self, o: &Q) -> Ordering {
        self.frac().cmp(&o.frac())
    }
}

impl PartialOrd for Q {
    fn partial_cmp(&self, o: &Q) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

impl fmt::Display for Q {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.d == 1 {
            write!(f, "{}", self.n)
        } else {
            write!(f, "{}/{}", self.n, self.d)
        }
    }
}

fn written(d: &m::Duration, place: &str) -> Result<Written, Error> {
    let base = match d.base {
        m::Base::Fraction(n) => n.trailing_zeros() as i8,
        m::Base::Breve => -1,
        m::Base::Longa | m::Base::Maxima => {
            return Err(Error::new("front.duration_value", "\\longa and \\maxima are not supported; write tied notes")
                .at(place))
        }
    };
    Ok(Written { base, dots: d.dots.map_or(0, |x| x.get()) })
}

/// Length of a written value: 2^-base whole notes, each dot adding half of the previous.
fn written_len(w: Written) -> Result<Q, Error> {
    let dots = u32::from(w.dots);
    if dots > 60 || !(-60..=60).contains(&w.base) {
        return Err(overflow());
    }
    let (n, d) = if w.base < 0 { (1_i128 << (-w.base) as u32, 1_i128) } else { (1, 1_i128 << w.base as u32) };
    Q::new(n * ((1_i128 << (dots + 1)) - 1), d << dots)
}

/// Full length of a duration including a `*n/d` scale.
fn dur_len(d: &m::Duration, place: &str) -> Result<Q, Error> {
    let mut v = written_len(written(d, place)?)?;
    if let Some([n, k]) = d.scale {
        v = v.mul(Q::new(i128::from(n.get()), i128::from(k.get()))?)?;
    }
    Ok(v)
}

// ---- small value readers ---------------------------------------------------------------------------

fn step_index(s: m::Step) -> u8 {
    match s {
        m::Step::C => 0,
        m::Step::D => 1,
        m::Step::E => 2,
        m::Step::F => 3,
        m::Step::G => 4,
        m::Step::A => 5,
        m::Step::B => 6,
    }
}

fn semitones(a: m::Alter, place: &str) -> Result<i8, Error> {
    let halves = a.halves();
    if halves % 2 != 0 {
        return Err(Error::new(
            "front.quarter_tone",
            "quarter-tone alterations (qs, qf, tqs, tqf) are not supported; write a semitone spelling such as cs or cf",
        )
        .at(place));
    }
    Ok(halves / 2)
}

fn pitch(p: &m::Pitch, place: &str) -> Result<ir::Pitch, Error> {
    let octave = p.octave.ok_or_else(|| {
        Error::new("front.pitch", "a note has no octave; write absolute pitches such as c'").at(place)
    })?;
    Ok(ir::Pitch { octave, step: step_index(p.step), alter: semitones(p.alter, place)? })
}

/// What a note head stands for: a pitch on a pitched staff, a drum on a drum staff.
fn sound(p: Option<&m::Pitch>, drum_name: Option<&str>, drum_staff: bool, place: &str) -> Result<Sound, Error> {
    let refuse = |msg: String| Err(Error::new("front.drums", msg).at(place));
    match (p, drum_name, drum_staff) {
        (Some(p), _, false) => Ok(Sound::Pitch(pitch(p, place)?)),
        (Some(_), _, true) => refuse(
            "a pitched note on a drum staff; write the drum bars in drum mode: dr.1 = \\drummode { bd4 sn4 bd4 sn4 }".into(),
        ),
        (None, Some(name), true) => match Drum::from_name(name) {
            Some(d) => Ok(Sound::Drum(d)),
            None => refuse(format!(
                "{name} is not a drum name; write a General MIDI drum name such as bd (bass drum), sn (snare), hh (hi-hat), hho (open hi-hat), cymc (crash), cymr (ride), tomh (high tom)"
            )),
        },
        (None, Some(name), false) => refuse(format!(
            "the drum note {name} on a pitched staff; show the drum stream with \\new DrumStaff \\drumsPart"
        )),
        (None, None, _) => refuse("a note without a pitch or drum name".into()),
    }
}

/// Adds the technique signs of a chord's drums (open hi-hat o, muted conga +; the drum table,
/// [`drum_style`]) to its marks, after a `:n` tremolo and before the written post-events,
/// each sign once.
/// Returns where in `marks` the signs were inserted.
fn drum_scripts(heads: &[Head], marks: &mut Vec<Mark>) -> std::ops::Range<usize> {
    let at = usize::from(matches!(marks.first(), Some(Mark::Tremolo { .. })));
    let mut add: Vec<Mark> = Vec::new();
    for d in heads.iter().filter_map(|h| h.sound.drum()) {
        if let Some((name, side)) = drum_style(d).script {
            let mk = Mark::Articulation { name: name.to_string(), side };
            if !add.contains(&mk) && !marks.contains(&mk) {
                add.push(mk);
            }
        }
    }
    let range = at..at + add.len();
    marks.splice(at..at, add);
    range
}

fn accidental(a: Option<m::Accidental>) -> AccidentalRequest {
    match a {
        None => AccidentalRequest::Auto,
        Some(m::Accidental::Force) => AccidentalRequest::Forced,
        Some(m::Accidental::Cautionary) => AccidentalRequest::Cautionary,
    }
}

fn side(d: Option<m::Dir>) -> Side {
    match d {
        None => Side::Auto,
        Some(m::Dir::Up) => Side::Above,
        Some(m::Dir::Down) => Side::Below,
    }
}

/// A whole-chord tie includes every head. A side written on an individual head
/// takes precedence over the chord-wide side.
fn tie_chord(heads: &mut [Head], side: Side) {
    for h in heads {
        h.tie = true;
        if h.tie_side == Side::Auto {
            h.tie_side = side;
        }
    }
}

/// Every clef name the front reads, with LilyPond's other spellings of the same clefs.
const CLEFS: &[(&str, Clef)] = &[
    ("treble", Clef::Treble),
    ("violin", Clef::Treble),
    ("G", Clef::Treble),
    ("G2", Clef::Treble),
    ("bass", Clef::Bass),
    ("F", Clef::Bass),
    ("alto", Clef::Alto),
    ("C", Clef::Alto),
    ("tenor", Clef::Tenor),
    ("treble_8", Clef::Treble8),
    ("G_8", Clef::Treble8),
    ("bass_8", Clef::Bass8),
    ("F_8", Clef::Bass8),
    ("percussion", Clef::Percussion),
    ("soprano", Clef::Soprano),
    ("mezzosoprano", Clef::Mezzosoprano),
    ("baritone", Clef::Baritone),
    ("varbaritone", Clef::Varbaritone),
    ("subbass", Clef::Subbass),
    ("french", Clef::French),
    ("treble^8", Clef::TrebleUp8),
    ("bass^8", Clef::BassUp8),
];

const CLEF_NAMES: [&str; CLEFS.len()] = crate::table_names(CLEFS);

/// The clef names the front reads, unquoted (`treble`, `treble_8`), other spellings included.
pub fn clef_names() -> &'static [&'static str] {
    &CLEF_NAMES
}

fn clef(value: &str, place: &str) -> Result<Clef, Error> {
    match CLEFS.iter().find(|(n, _)| *n == value) {
        Some(&(_, c)) => Ok(c),
        None => Err(Error::new(
            "front.clef",
            format!("\\clef \"{value}\" is not supported; write {}", CLEF_NAMES.join(", ")),
        )
        .at(place)),
    }
}

/// Each mode the front reads, as fifths from the major key on its tonic (D dorian is C major).
const MODES: &[(&str, i32)] = &[
    ("major", 0),
    ("ionian", 0),
    ("minor", -3),
    ("aeolian", -3),
    ("dorian", -2),
    ("phrygian", -4),
    ("lydian", 1),
    ("mixolydian", -1),
    ("locrian", -5),
];

const MODE_NAMES: [&str; MODES.len()] = crate::table_names(MODES);

/// The `\key` modes the front reads (`major`, `dorian`, ...).
pub fn mode_names() -> &'static [&'static str] {
    &MODE_NAMES
}

/// Fifths of a `\key` as the front counts them (sharps > 0, unbounded), if it reads mode and tonic.
pub fn key_fifths(k: &m::Key) -> Option<i32> {
    let mode = MODES.iter().find(|(n, _)| *n == k.mode)?.1;
    let halves = k.tonic.alter.halves();
    // Fifths of the major key on each natural step; a sharp adds 7, a flat subtracts 7.
    let base: i32 = match k.tonic.step {
        m::Step::C => 0,
        m::Step::D => 2,
        m::Step::E => 4,
        m::Step::F => -1,
        m::Step::G => 1,
        m::Step::A => 3,
        m::Step::B => 5,
    };
    (halves % 2 == 0).then(|| base + 7 * i32::from(halves / 2) + mode)
}

fn key(k: &m::Key, place: &str) -> Result<KeySig, Error> {
    if !MODE_NAMES.contains(&k.mode.as_str()) {
        let other = &k.mode;
        return Err(Error::new(
            "front.key",
            format!("\\{other} is not a supported mode; write \\major, \\minor or a church mode such as \\dorian"),
        )
        .at(place));
    }
    // A quarter-tone tonic has a refusal of its own.
    semitones(k.tonic.alter, place)?;
    let fifths = key_fifths(k).filter(|f| (-7..=7).contains(f)).ok_or_else(|| {
        Error::new(
            "front.key",
            "this key needs more than seven sharps or flats; write the enharmonic key (gf major, not fs major)",
        )
        .at(place)
    })?;
    Ok(KeySig { fifths: fifths as i8 })
}

/// `"3/4"` with no groups, or groups `"2,2,3"` and `"7/8"`. The denominator must be a note value.
fn time_sig(groups: &str, frac: &str) -> Option<TimeSig> {
    let (num, den) = frac.split_once('/')?;
    let num: u32 = num.parse().ok()?;
    let den: u32 = den.parse().ok()?;
    if num == 0 || num > 256 || den == 0 || den > 128 || !den.is_power_of_two() {
        return None;
    }
    let groups: Vec<u32> = if groups.is_empty() {
        vec![num]
    } else {
        groups.split(',').map(|g| g.trim().parse::<u32>().ok().filter(|&x| x > 0)).collect::<Option<Vec<u32>>>()?
    };
    (groups.iter().sum::<u32>() == num).then_some(TimeSig { groups, den })
}

fn time_len(t: &TimeSig) -> Result<Q, Error> {
    Q::new(i128::from(t.num()), i128::from(t.den))
}

fn barline(value: &str, place: &str) -> Result<BarLine, Error> {
    Ok(match value {
        "|" => BarLine::Single,
        "||" => BarLine::Double,
        "|." => BarLine::Final,
        other => {
            return Err(Error::new(
                "front.barline",
                format!("\\bar \"{other}\" is not supported; write \\bar \"||\" or \\bar \"|.\", and \\repeat volta for repeats"),
            )
            .at(place))
        }
    })
}

/// `\tempo "Andante"`, `\tempo 4 = 72`, `\tempo "Andante" 4 = 72`, and a range `\tempo 4 = 60-70`
/// (the lower number first) with or without a text. A text alone must hold a word.
fn tempo(t: &m::Tempo, place: &str) -> Result<Tempo, Error> {
    let refuse = |what: &str| {
        Error::new("front.tempo", format!("{what}; write \\tempo \"Andante\", \\tempo 4 = 72 or \\tempo \"Andante\" 4 = 72"))
            .at(place)
    };
    if t.text_lily.is_some() {
        return Err(refuse("tempo text must be a plain string"));
    }
    let Some(bpm) = &t.bpm else {
        return match (&t.unit, &t.text) {
            (None, Some(text)) if !text.trim().is_empty() => Ok(Tempo { text: Some(text.clone()), beat: None }),
            (None, Some(_)) => Err(refuse("a tempo text alone must hold a word")),
            _ => Err(refuse("a tempo needs a metronome number or a text")),
        };
    };
    let Some(unit) = &t.unit else {
        return Err(refuse("a tempo needs a metronome number or a text"));
    };
    if unit.scale.is_some() {
        return Err(refuse("the tempo unit takes no scale factor"));
    }
    let positive = |n: i64| u32::try_from(n).ok().filter(|&b| b > 0);
    let rate = match bpm.values() {
        [n] => TempoRate::One(positive(*n).ok_or_else(|| refuse("the metronome number must be positive"))?),
        [lo, hi] => match (positive(*lo), positive(*hi)) {
            (Some(lo), Some(hi)) if lo < hi => TempoRate::Range(lo, hi),
            (Some(_), Some(_)) => return Err(refuse("a tempo range takes the lower number first")),
            _ => return Err(refuse("the metronome numbers must be positive")),
        },
        _ => return Err(refuse("a tempo takes one number or a range")),
    };
    Ok(Tempo { text: t.text.clone(), beat: Some((written(unit, place)?, rate)) })
}

/// A plain LilyPond string `"…"` without its quotes; `None` for anything else (markup, Scheme).
fn unquote(value: &str) -> Option<String> {
    let inner = value.trim().strip_prefix('"')?.strip_suffix('"')?;
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some(x) => out.push(x),
                None => return None,
            },
            '"' => return None,
            c => out.push(c),
        }
    }
    Some(out)
}

#[derive(Debug, PartialEq)]
enum MTok {
    Cmd(String),
    Open,
    Close,
    Text(String),
}

fn markup_tokens(lily: &str) -> Option<Vec<MTok>> {
    let mut out = Vec::new();
    let mut chars = lily.chars().peekable();
    while let Some(&c) = chars.peek() {
        match c {
            c if c.is_whitespace() => {
                chars.next();
            }
            '{' => {
                chars.next();
                out.push(MTok::Open);
            }
            '}' => {
                chars.next();
                out.push(MTok::Close);
            }
            // A comment, `%{ … %}` or to the line end; inside a word `%` is text.
            '%' => {
                chars.next();
                if chars.next_if_eq(&'{').is_some() {
                    let mut prev = ' ';
                    loop {
                        let c = chars.next()?;
                        if prev == '%' && c == '}' {
                            break;
                        }
                        prev = c;
                    }
                } else {
                    while chars.next_if(|&c| c != '\n' && c != '\r').is_some() {}
                }
            }
            '"' => {
                chars.next();
                let mut s = String::new();
                loop {
                    match chars.next()? {
                        '"' => break,
                        '\\' => s.push(chars.next()?),
                        c => s.push(c),
                    }
                }
                out.push(MTok::Text(s));
            }
            '\\' => {
                chars.next();
                let mut s = String::new();
                while let Some(&c) = chars.peek() {
                    if c.is_ascii_alphanumeric() || c == '-' {
                        s.push(c);
                        chars.next();
                    } else {
                        break;
                    }
                }
                out.push(MTok::Cmd(s));
            }
            _ => {
                let mut s = String::new();
                while let Some(&c) = chars.peek() {
                    if c.is_whitespace() || matches!(c, '{' | '}' | '"' | '\\') {
                        break;
                    }
                    s.push(c);
                    chars.next();
                }
                out.push(MTok::Text(s));
            }
        }
    }
    Some(out)
}

/// A markup's text as runs of one style (`ir::TextRun`): `\markup` then one item, or one
/// braced group of items. An item is a quoted string or a bare word, a braced group of items or
/// `\line { … }`, or `\italic` or `\bold` before an item, which styles that item only;
/// styles nest (`\bold \italic "x"`). Items stand one word space apart, and neighbouring items
/// of one style join into one run (`{ \italic "a" "b" }`: "a" italic, "b" upright, as LilyPond
/// sets it). `None` for anything else: another command, a stray brace, an empty text.
fn markup_text(lily: &str) -> Option<Vec<TextRun>> {
    let toks = markup_tokens(lily)?;
    let body: &[MTok] = toks.strip_prefix(&[MTok::Cmd("markup".into())][..])?;
    let mut words: Vec<(String, TextStyle)> = Vec::new();
    let end = markup_item(body, 0, TextStyle::Regular, &mut words)?;
    // An empty string is no item: it prints nothing and takes no word space.
    words.retain(|(w, _)| !w.trim().is_empty());
    if end != body.len() || words.is_empty() {
        return None;
    }
    let mut runs: Vec<TextRun> = Vec::new();
    for (w, style) in words {
        match runs.last_mut() {
            Some(r) if r.style == style => {
                r.text.push(' ');
                r.text.push_str(&w);
            }
            _ => runs.push(TextRun { text: w, style }),
        }
    }
    Some(runs)
}

/// One item of a markup from `toks[i]` in `style` ([`markup_text`]): its words go to `words`;
/// the index after it.
fn markup_item(toks: &[MTok], i: usize, style: TextStyle, words: &mut Vec<(String, TextStyle)>) -> Option<usize> {
    match toks.get(i)? {
        MTok::Text(w) => {
            words.push((w.clone(), style));
            Some(i + 1)
        }
        MTok::Open => {
            let mut j = i + 1;
            while *toks.get(j)? != MTok::Close {
                j = markup_item(toks, j, style, words)?;
            }
            Some(j + 1)
        }
        MTok::Cmd(c) if c == "line" => matches!(toks.get(i + 1), Some(MTok::Open)).then(|| markup_item(toks, i + 1, style, words))?,
        MTok::Cmd(c) if c == "italic" => markup_item(toks, i + 1, style.with_italic(), words),
        MTok::Cmd(c) if c == "bold" => markup_item(toks, i + 1, style.with_bold(), words),
        _ => None,
    }
}

/// A script the front draws: the names of `layout::marks::script_names`, which the parser hands
/// over as post-event commands. Any other script name of LilyPond is refused ([`Front::posts`]).
fn is_script(name: &str) -> bool {
    crate::layout::marks::script_def(name).is_some()
}

/// Commands that only steer LilyPond's layout; the Ariolos engraver decides these itself.
const LAYOUT_ONLY: &[&str] = &[
    "voiceOne",
    "voiceTwo",
    "voiceThree",
    "voiceFour",
    "oneVoice",
    "stemUp",
    "stemDown",
    "stemNeutral",
    "slurUp",
    "slurDown",
    "slurNeutral",
    "tieUp",
    "tieDown",
    "tieNeutral",
    "dynamicUp",
    "dynamicDown",
    "dynamicNeutral",
    "phrasingSlurUp",
    "phrasingSlurDown",
    "phrasingSlurNeutral",
    "tupletUp",
    "tupletDown",
    "tupletNeutral",
    "break",
    "noBreak",
    "pageBreak",
    "noPageBreak",
    "shiftOn",
    "shiftOnn",
    "shiftOnnn",
    "shiftOff",
    "mergeDifferentlyDottedOn",
    "mergeDifferentlyDottedOff",
    "mergeDifferentlyHeadedOn",
    "mergeDifferentlyHeadedOff",
    "textLengthOn",
    "textLengthOff",
    "markLengthOn",
    "markLengthOff",
    "numericTimeSignature",
    "defaultTimeSignature",
    "compressEmptyMeasures",
    "expandEmptyMeasures",
    "pointAndClickOff",
    "pointAndClickOn",
    "dotsUp",
    "dotsDown",
    "dotsNeutral",
    "textSpannerUp",
    "textSpannerDown",
    "textSpannerNeutral",
    "tiny",
    "teeny",
    "small",
    "normalsize",
    "large",
    "huge",
    "showStaffSwitch",
    "hideStaffSwitch",
];

fn is_layout_only(name: &str) -> bool {
    LAYOUT_ONLY.contains(&name)
}

/// The commands the front skips as layout only (`\stemUp`, `\break`, `\tiny`, ...).
pub fn layout_names() -> &'static [&'static str] {
    LAYOUT_ONLY
}

fn voice_role(name: &str) -> Option<u8> {
    Some(match name {
        "voiceOne" => 1,
        "voiceTwo" => 2,
        "voiceThree" => 3,
        "voiceFour" => 4,
        _ => return None,
    })
}

fn drum_voice_refusal() -> Error {
    Error::new(
        "front.drums",
        "\\new DrumVoice is not part of strict notation; show the drum stream with \\new DrumStaff \\drumsPart and write two voices inside the bars: \\drummode { << { hh8 … } \\\\ { bd4 … } >> }",
    )
    .at("\\new DrumVoice")
}

/// Whether the model holds a text-only bar in drum mode.
fn has_text_drum_bars(score: &m::Score) -> bool {
    score.measures.iter().flat_map(|meas| meas.bars.values()).any(|b| match b {
        m::Bar::TextOnly(c) => c.lily.trim_start().starts_with("\\drummode"),
        m::Bar::Structured(_) => false,
    })
}

/// The music of a drum bar read from a text-only bar: the items of its one `\drummode { … }`.
fn drum_mode_items(items: &[m::Item]) -> Option<&[m::Item]> {
    match non_comment(items).as_slice() {
        [m::Item::Mode(md)] if md.mode == m::ModeKind::Drummode => match md.music.as_ref() {
            m::Item::Seq(g) => Some(&g.items),
            _ => None,
        },
        _ => None,
    }
}

/// The parser types every drum bar except `<< \\ >>` in it, so a text-only drum bar's music is
/// accepted only where a typed bar would be, plus that: `<< >>` of `{ }` voices at the top of
/// the bar, no other braces.
fn plain_drum_bar(items: &[m::Item]) -> bool {
    items.iter().all(|it| match it {
        m::Item::Seq(_) | m::Item::Mode(_) => false,
        m::Item::Sim(g) => g.items.iter().all(|x| match x {
            m::Item::Seq(b) => b.items.iter().all(|y| !matches!(y, m::Item::Seq(_) | m::Item::Sim(_) | m::Item::Mode(_))),
            m::Item::VoiceSep(_) | m::Item::Comment(_) => true,
            _ => false,
        }),
        _ => true,
    })
}

/// The drum names the front reads in a drum bar, long and short (`bassdrum`, `bd`).
pub fn drum_names() -> &'static [&'static str] {
    Drum::NAMES
}

/// Whether the front reads the text-only drum bar `lily` (`\drummode` with voices).
pub fn drum_bar_readable(lily: &str) -> bool {
    let source = format!("\\language \"english\"\ndrumBar.1 = {lily}\n");
    let Ok(export) = ariolos_score::parse_export(&source) else { return false };
    match export.text_bars.as_slice() {
        [bar] => drum_mode_items(&bar.items).is_some_and(plain_drum_bar),
        _ => false,
    }
}

fn non_comment(items: &[m::Item]) -> Vec<&m::Item> {
    items.iter().filter(|i| !matches!(i, m::Item::Comment(_))).collect()
}

fn score_music(what: &str) -> Error {
    Error::new(
        "front.score_music",
        format!("{what}: \\score holds only contexts; move \\clef \\key \\time \\tempo \\bar into the assemblies"),
    )
    .at("\\score")
}

fn merge<T: PartialEq + Clone>(
    slot: &mut Option<(T, usize)>,
    value: &Option<T>,
    v: usize,
    conflict: impl FnOnce(usize) -> Error,
) -> Result<(), Error> {
    if let Some(x) = value {
        match slot {
            Some((y, _)) if y == x => {}
            Some((_, w)) => return Err(conflict(*w)),
            None => *slot = Some((x.clone(), v)),
        }
    }
    Ok(())
}

// ---- directives (clef, key, time, ...) -------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
enum MarkReq {
    Default,
    Label(String),
}

/// A change at a point in time: in an assembly before a bar reference, or inside a bar.
#[derive(Debug, Clone, PartialEq)]
enum Attr {
    AutoBeam(bool),
    Clef(Clef, u8, usize),
    Ottava(i8, Option<usize>, u8, usize),
    Key(KeySig),
    Time(TimeSig),
    Tempo(Tempo),
    Mark(MarkReq),
    Partial(Q),
    Bar(BarLine),
}

impl Attr {
    fn what(&self) -> &'static str {
        match self {
            Attr::AutoBeam(true) => "\\autoBeamOn",
            Attr::AutoBeam(false) => "\\autoBeamOff",
            Attr::Clef(..) => "\\clef",
            Attr::Ottava(..) => "\\ottava",
            Attr::Key(_) => "\\key",
            Attr::Time(_) => "\\time",
            Attr::Tempo(_) => "\\tempo",
            Attr::Mark(MarkReq::Default) => "\\mark",
            Attr::Mark(MarkReq::Label(_)) => "\\sectionLabel",
            Attr::Partial(_) => "\\partial",
            Attr::Bar(_) => "\\bar",
        }
    }
}

/// What one voice sets at the start of a measure; within a voice the later setting wins.
#[derive(Debug, Clone, Default)]
struct Sets {
    clef: Option<Clef>,
    ottava: Option<i8>,
    ottava_source: Option<usize>,
    key: Option<KeySig>,
    time: Option<TimeSig>,
    tempo: Option<Tempo>,
    mark: Option<MarkReq>,
    partial: Option<Q>,
}

impl Sets {
    fn set(&mut self, a: Attr) {
        match a {
            Attr::AutoBeam(_) => unreachable!("beaming is kept per voice"),
            Attr::Clef(c, _, _) => self.clef = Some(c),
            Attr::Ottava(level, source, _, _) => { self.ottava = Some(level); self.ottava_source = source; }
            Attr::Key(k) => self.key = Some(k),
            Attr::Time(t) => self.time = Some(t),
            Attr::Tempo(t) => self.tempo = Some(t),
            Attr::Mark(m) => self.mark = Some(m),
            Attr::Partial(p) => self.partial = Some(p),
            Attr::Bar(_) => unreachable!("bar lines are kept apart"),
        }
    }

    fn is_empty(&self) -> bool {
        self.clef.is_none()
            && self.ottava.is_none()
            && self.key.is_none()
            && self.time.is_none()
            && self.tempo.is_none()
            && self.mark.is_none()
            && self.partial.is_none()
    }
}

// ---- score tree, assemblies, bars ------------------------------------------------------------------

#[derive(Debug, Default)]
struct Tree {
    staves: Vec<Staff>,
    /// `\new Staff = "name"`, one each.
    names: Vec<Option<String>>,
    groups: Vec<Group>,
    bindings: Vec<Binding>,
    lyrics: Vec<PendingLyrics>,
}

impl Tree {
    /// The named staves of the innermost piano staff that holds `staff`, `staff` among them.
    fn pair(&self, staff: usize) -> Vec<(&str, usize)> {
        let braces = self.groups.iter().filter(|g| g.kind == GroupKind::Brace && g.first <= staff && staff <= g.last);
        braces.min_by_key(|g| g.last - g.first).map_or(Vec::new(), |g| {
            (g.first..=g.last).filter_map(|s| Some((self.names.get(s)?.as_deref()?, s))).collect()
        })
    }
}

/// A `\new Lyrics \lyricsto` line before its syllables are matched to notes.
#[derive(Debug)]
struct PendingLyrics {
    /// The Voice id named by `\lyricsto`.
    voice_name: String,
    /// The lyric variable.
    var: String,
    staff: usize,
    verse: usize,
    items: Vec<m::Syllable>,
}

/// A variable shown on a staff, optionally inside `\new Voice = "name"`.
#[derive(Debug)]
struct Binding {
    name: String,
    staff: usize,
    in_voice: bool,
    voice_name: Option<String>,
}

/// A bar mark as written between bar references, before the signs are counted
/// ([`Front::measures`]).
#[derive(Debug, Clone, PartialEq)]
enum BarMarkReq {
    /// `\textMark` (at the start of the bar after it) or `\textEndMark` (`end`: at the end of
    /// the bar before it).
    Text { runs: Vec<TextRun>, end: bool },
    /// `\jump "D.C."`: at the end of the bar before it.
    Jump(Vec<TextRun>),
    /// `\fine`: at the end of the bar before it.
    Fine,
    /// `\segnoMark` with its number (`None`: `\default`): at the start of the bar after it.
    Segno(Option<u32>),
    /// `\codaMark` with its number: at the end of the bar before it.
    Coda(Option<u32>),
}

impl BarMarkReq {
    /// It stands at the end of the bar before it (LilyPond's line-break rule: such a mark
    /// stays at the end of a line), else at the start of the bar after it.
    fn at_end(&self) -> bool {
        match self {
            BarMarkReq::Text { end, .. } => *end,
            BarMarkReq::Jump(_) | BarMarkReq::Fine | BarMarkReq::Coda(_) => true,
            BarMarkReq::Segno(_) => false,
        }
    }

    fn word(&self) -> &'static str {
        match self {
            BarMarkReq::Text { end: false, .. } => "\\textMark",
            BarMarkReq::Text { end: true, .. } => "\\textEndMark",
            BarMarkReq::Jump(_) => "\\jump",
            BarMarkReq::Fine => "\\fine",
            BarMarkReq::Segno(_) => "\\segnoMark",
            BarMarkReq::Coda(_) => "\\codaMark",
        }
    }

    /// One of a kind at a bar line: a second `\jump`, `\fine`, `\segnoMark` or `\codaMark`
    /// there contradicts the first (LilyPond keeps one); texts stack.
    fn once(&self) -> bool {
        !matches!(self, BarMarkReq::Text { .. })
    }
}

/// The text of `\textMark`, `\textEndMark` or `\jump` after `word`: a plain string or a styled
/// text ([`markup_text`]); `None` for anything else or an empty text.
fn bar_mark_text(lily: &str, word: &str) -> Option<Vec<TextRun>> {
    let body = lily.trim().strip_prefix(word)?.trim();
    let runs = if body.starts_with('"') {
        let text = unquote(body)?;
        vec![TextRun {
            text,
            style: TextStyle::Regular,
        }]
    } else {
        markup_text(body)?
    };
    (!runs.iter().all(|r| r.text.trim().is_empty())).then_some(runs)
}

/// The number after `\segnoMark` or `\codaMark`: `Some(None)` for `\default`, `Some(Some(n))`
/// for 1 or 2, `None` for anything else.
fn sign_number(lily: &str) -> Option<Option<u32>> {
    let words: Vec<&str> = lily.split_whitespace().collect();
    match words.as_slice() {
        [_, "\\default"] => Some(None),
        [_, n] => n
            .parse::<u32>()
            .ok()
            .filter(|n| (1..=2).contains(n))
            .map(Some),
        _ => None,
    }
}

/// The parser's kinds of the level-2 placeholders that are bar marks (`ariolos-score`
/// `parser/text.rs nav_kind`): `\textMark` and `\textEndMark`, `\jump`, `\segnoMark`,
/// `\codaMark`.
fn bar_mark_kind(kind: &str) -> bool {
    matches!(kind, "text_mark" | "jump" | "segno" | "coda")
}

/// `\jump` texts are italic: each run in italics, a bold one in bold italics.
fn italic_runs(runs: Vec<TextRun>) -> Vec<TextRun> {
    runs.into_iter()
        .map(|r| {
            let style = match r.style {
                TextStyle::Bold | TextStyle::BoldItalic => TextStyle::BoldItalic,
                _ => TextStyle::Italic,
            };
            TextRun { style, ..r }
        })
        .collect()
}

/// The size of a `\textMark` and `\textEndMark` text against the other texts: 2^(0.5/6), a
/// little larger than a note's text, which a text at a bar line is not (LilyPond's TextMark,
/// font-size 0.5); less than a section label, which names a section.
const TEXT_MARK_SIZE: f32 = 1.059_463;

#[derive(Debug, Default)]
struct Entry {
    label: String,
    /// Changes written before this reference.
    attrs: Vec<Attr>,
    /// Ottava settings after the final reference, attached to its ending moment.
    end_ottavas: Vec<Attr>,
    /// Bar marks at the start of this measure (written before the reference), in source order.
    start_marks: Vec<BarMarkReq>,
    /// Bar marks at the end of this measure (written after the reference), in source order.
    end_marks: Vec<BarMarkReq>,
    /// A `\repeat volta` starts with this measure.
    start_repeat: bool,
    /// A `\repeat volta` ends with this measure.
    end_repeat: bool,
    /// `\bar` written after this reference.
    end_bar: Option<BarLine>,
}

#[derive(Debug, Default)]
struct Plan {
    assembly: String,
    stream: String,
    role: Option<u8>,
    has_clef: bool,
    entries: Vec<Entry>,
    /// `\repeat volta` sections by entry index, in order of their first entry (enclosing
    /// ones first).
    repeats: Vec<PlanRepeat>,
}

/// A `\repeat volta` of an assembly: first and last entry of the repeated music, how often
/// it is played, and the first and last entry of each `\alternative` ending.
#[derive(Debug, Clone, PartialEq, Eq)]
struct PlanRepeat {
    first: usize,
    body_last: usize,
    times: u32,
    endings: Vec<(usize, usize)>,
}

impl PlanRepeat {
    fn last(&self) -> usize {
        self.endings.last().map_or(self.body_last, |e| e.1)
    }
}

#[derive(Default)]
struct AsmState {
    pending: Vec<Attr>,
    /// Bar marks for the start of the next measure.
    marks: Vec<BarMarkReq>,
    repeat_start: bool,
}

/// The bar being walked.
struct BarCtx<'b> {
    /// `stream.label`, for messages.
    place: &'b str,
    stream: &'b str,
    label: u32,
    /// The stream is shown on a drum staff.
    drum: bool,
    /// The staff of the stream.
    home: usize,
    /// The staves `\change Staff` can name: those of the stream's piano staff.
    pair: Vec<(&'b str, usize)>,
}

/// What the walk of one bar produces.
#[derive(Default)]
struct Out {
    index: u32,
    events: Vec<Event>,
    /// Source positions of `events`, one each (empty entries when not collected).
    srcs: Vec<EventSrc>,
    tuplets: Vec<TupletSpan>,
    grace_groups: Vec<GraceGroup>,
    /// Directives with their onset in the bar.
    attrs: Vec<(Q, Attr)>,
}

#[derive(Clone, Copy)]
struct Cur {
    onset: Q,
    scale: Q,
    sub: u8,
    /// The staff a `\change Staff` moved the voice to, unless it is its own.
    staff: Option<usize>,
    grace: Option<GraceKind>,
    auto_beam: bool,
    /// Whether a manual group is open and was opened with automatic beaming off.
    beam_open: Option<bool>,
    next_beam: Option<BeamMark>,
    last_beam_explicit: bool,
    tuplet_depth: u16,
}

// ---- the walk --------------------------------------------------------------------------------------

struct Front<'a> {
    score: &'a m::Score,
    warnings: Vec<Error>,
    seen: HashSet<(&'static str, String, Option<String>)>,
    vars: HashMap<&'a str, &'a m::Item>,
    /// stream -> label -> bar.
    bars: HashMap<&'a str, HashMap<&'a str, &'a m::Bar>>,
    /// (stream, label) -> the music of a text-only drum bar ([`from_parsed_with_export`]).
    drum_text: HashMap<(String, String), &'a [m::Item]>,
    /// Source positions, collected for [`build_with_sources`].
    src: Option<Collect>,
}

/// What [`build_with_sources`] collects while walking.
struct Collect {
    index: SrcIndex,
    map: SourceMap,
}

/// Source positions of one post-event list ([`Front::posts`]): where its post-events start
/// (when the tokens agree with the list), and what was found for the marks and the tie.
#[derive(Default)]
struct PostSrc {
    units: Option<Vec<usize>>,
    /// One entry per mark pushed.
    marks: Vec<Option<usize>>,
    /// The `~`.
    tie: Option<usize>,
}

/// What the refusals of fingerings tell the writer.
const FINGERING_FORMS: &str = "write a fingering -3 or a finger change \\finger \"4-5\" on a note or chord";

/// What a post-event list stands on, for its fingerings ([`Front::posts`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PostsOn {
    /// A note or a whole chord.
    Event,
    /// A positioned or ordinary rest, which can carry fingerings but has no tied head.
    Rest,
    /// A chord's member, by its index among the heads.
    Member(u16),
    /// A spacer or a whole-bar rest: the layout has no place for a fingering there.
    Silent,
}

impl<'a> Front<'a> {
    fn new(score: &'a m::Score) -> Front<'a> {
        let mut vars = HashMap::new();
        for top in score.head.iter().chain(&score.tail) {
            if let m::Top::Assign(a) = top {
                vars.insert(a.name.as_str(), &a.value);
            }
        }
        let mut bars: HashMap<&'a str, HashMap<&'a str, &'a m::Bar>> = HashMap::new();
        for meas in &score.measures {
            for (stream, bar) in &meas.bars {
                bars.entry(stream.as_str()).or_default().insert(meas.label.as_str(), bar);
            }
        }
        Front { score, warnings: Vec::new(), seen: HashSet::new(), vars, bars, drum_text: HashMap::new(), src: None }
    }

    /// Takes the music of the text-only drum bars from the export parse: bars text-only in both
    /// parses with the same text, holding one `\drummode { … }`.
    fn drum_text_bars(&mut self, e: &'a ExportParsed) {
        for c in &e.text_bars {
            let Some(meas) = e.parsed.score.measures.get(c.measure) else { continue };
            let (Some(m::Bar::TextOnly(theirs)), Some(m::Bar::TextOnly(ours))) =
                (meas.bars.get(&c.stream), self.bar(&c.stream, &meas.label))
            else {
                continue;
            };
            if theirs.lily != ours.lily || !ours.lily.trim_start().starts_with("\\drummode") {
                continue;
            }
            if let Some(items) = drum_mode_items(&c.items) {
                self.drum_text.insert((c.stream.clone(), meas.label.clone()), items);
            }
        }
    }

    fn bar(&self, stream: &str, label: &str) -> Option<&'a m::Bar> {
        self.bars.get(stream).and_then(|b| b.get(label)).copied()
    }

    /// The parser's head offset of a model node, when collecting source positions.
    fn head_of<T>(&self, node: &T) -> Option<usize> {
        self.src.as_ref().and_then(|c| c.index.head(node))
    }

    /// Where the post-events after the head at `head` start, when collecting.
    fn post_src(&self, head: Option<usize>, at: PostsAt) -> PostSrc {
        PostSrc { units: self.src.as_ref().and_then(|c| c.index.post_units(head, at)), ..PostSrc::default() }
    }

    fn warn(&mut self, code: &'static str, message: impl Into<String>, at: Option<&str>) {
        let message = message.into();
        let at = at.map(str::to_string);
        if self.seen.insert((code, message.clone(), at.clone())) {
            self.warnings.push(Error { code, message, at });
        }
    }

    fn findings(&mut self, findings: &[Finding]) -> Result<(), Error> {
        for f in findings {
            let at = f.location.as_str();
            match f.rule {
                "L1.duration" => return Err(Error::new(
                    "front.duration",
                    "an event has no duration; write it on every note, rest, chord and spacer (c'4 d'4, not c'4 d')",
                )
                .at(at)),
                "L1.q" => return Err(Error::new("front.q", "q repeats a chord; write the chord again").at(at)),
                "L1.absolute" => {
                    return Err(Error::new(
                        "front.relative",
                        format!("{} changes pitches; write absolute pitches (c' is middle C)", f.detail),
                    )
                    .at(at))
                }
                "L1.syntax" if f.detail == "duration without a pitch" => {
                    return Err(Error::new(
                        "front.pitchless",
                        "a duration without a pitch; write the note again (c'4 c'4)",
                    )
                    .at(at))
                }
                "L1.syntax" => self.warn("front.spelling", format!("read as v1: {}", f.detail), Some(at)),
                // Text-only bars are refused where they are used, with their place.
                "L3.text_only" => {}
                other => self.warn("front.finding", format!("{other}: {}", f.detail), Some(at)),
            }
        }
        Ok(())
    }

    // ---- header and top level ----

    fn header(&mut self) -> Result<Header, Error> {
        let mut h = Header::default();
        let score = self.score;
        for top in score.head.iter().chain(&score.tail) {
            match top {
                m::Top::Block(b) => match b.head {
                    m::TopHead::Header => self.header_items(&b.items, &mut h),
                    m::TopHead::Paper => {
                        self.warn("front.layout", "\\paper is ignored: page format is an app setting", None)
                    }
                    m::TopHead::Layout | m::TopHead::Midi => {
                        if b.items.iter().any(|i| !matches!(i, m::BlockItem::Comment(_))) {
                            self.warn("front.layout", format!("the content of {} is ignored", b.head.text()), None);
                        }
                    }
                },
                m::Top::Expr(e) => match &e.value {
                    m::Item::Comment(_) => {}
                    m::Item::Command(c) if is_layout_only(&c.name) => {
                        self.warn("front.layout", format!("\\{} is ignored", c.name), None)
                    }
                    _ => {
                        return Err(Error::new(
                            "front.toplevel",
                            "music or markup outside variables and \\score; put the music in bar variables",
                        ))
                    }
                },
                m::Top::Score(s) => {
                    for e in &s.items {
                        if let m::ScoreEntry::Block(b) = e {
                            if b.head == m::ScoreHead::Header {
                                self.warn("front.header", "\\header inside \\score: move it to the top level", None);
                                self.header_items(&b.items, &mut h);
                            }
                        }
                    }
                }
                m::Top::Comment(_) | m::Top::Assign(_) => {}
            }
        }
        Ok(h)
    }

    fn header_items(&mut self, items: &[m::BlockItem], h: &mut Header) {
        for it in items {
            let (name, value) = match it {
                m::BlockItem::Assign(a) => (a.name.as_str(), a.value.as_str()),
                m::BlockItem::Comment(_) => continue,
                _ => {
                    self.warn("front.header", "only name = \"text\" fields are read from \\header", None);
                    continue;
                }
            };
            if name == "tagline" {
                continue;
            }
            let slot = match name {
                "title" => &mut h.title,
                "subtitle" => &mut h.subtitle,
                "subsubtitle" => &mut h.subsubtitle,
                "meter" => &mut h.meter,
                "composer" => &mut h.composer,
                "arranger" => &mut h.arranger,
                "poet" => &mut h.poet,
                "opus" => &mut h.opus,
                "piece" => &mut h.piece,
                "dedication" => &mut h.dedication,
                "copyright" => &mut h.copyright,
                other => {
                    self.warn("front.header", format!("header field {other} is not engraved yet"), None);
                    continue;
                }
            };
            match unquote(value) {
                Some(s) => *slot = Some(s),
                None => self.warn(
                    "front.header",
                    format!("{name} is not a plain string and is skipped; write {name} = \"…\""),
                    None,
                ),
            }
        }
    }

    // ---- \score ----

    fn score_tree(&mut self) -> Result<Tree, Error> {
        let score = self.score;
        let scores: Vec<&'a m::ScoreItems> = score
            .head
            .iter()
            .chain(&score.tail)
            .filter_map(|t| if let m::Top::Score(s) = t { Some(s) } else { None })
            .collect();
        let s = match scores.as_slice() {
            [s] => *s,
            [] => {
                return Err(Error::new(
                    "front.score",
                    "the file has no \\score; end it with one \\score { … \\layout {} \\midi {} }",
                ))
            }
            _ => return Err(Error::new("front.score", "write exactly one \\score")),
        };
        let mut music: Option<&'a m::Item> = None;
        for e in &s.items {
            match e {
                m::ScoreEntry::Block(b) => {
                    if b.head != m::ScoreHead::Header && b.items.iter().any(|i| !matches!(i, m::BlockItem::Comment(_)))
                    {
                        self.warn(
                            "front.layout",
                            format!("the content of {} is ignored", b.head.text()),
                            Some("\\score"),
                        );
                    }
                }
                m::ScoreEntry::Item(m::Item::Comment(_)) => {}
                m::ScoreEntry::Item(it) => {
                    if music.replace(it).is_some() {
                        return Err(Error::new(
                            "front.score",
                            "\\score holds more than one music expression; wrap the parts in << >>",
                        ));
                    }
                }
            }
        }
        let music = music.ok_or_else(|| Error::new("front.score", "\\score holds no music"))?;
        let mut tree = Tree::default();
        self.group_level(music, &mut tree)?;
        if tree.staves.is_empty() {
            return Err(Error::new("front.score", "\\score shows no staff; write \\new Staff \\name"));
        }
        Ok(tree)
    }

    fn group_level(&mut self, it: &'a m::Item, t: &mut Tree) -> Result<(), Error> {
        match it {
            m::Item::Comment(_) => Ok(()),
            m::Item::Sim(g) => {
                // The staff a `\new Lyrics` right here would stand under: the staff written just
                // before it (or before the lyric lines that follow that staff).
                let mut before: Option<usize> = None;
                for x in &g.items {
                    match x {
                        m::Item::Comment(_) => {}
                        m::Item::Context(c) if c.context == "Lyrics" => self.lyrics_context(c, before, t)?,
                        m::Item::Context(c) if c.context == "Staff" => {
                            self.group_level(x, t)?;
                            before = t.staves.len().checked_sub(1);
                        }
                        _ => {
                            self.group_level(x, t)?;
                            before = None;
                        }
                    }
                }
                Ok(())
            }
            m::Item::Seq(g) => match non_comment(&g.items).as_slice() {
                [x] => self.group_level(x, t),
                _ => Err(score_music("{ } with several items in \\score")),
            },
            m::Item::Context(c) if c.context == "Lyrics" => self.lyrics_context(c, None, t),
            m::Item::Context(c) => self.context(c, t),
            m::Item::Ref(r) => Err(Error::new(
                "front.context",
                format!("\\{0} stands directly in \\score; write \\new Staff \\{0}", r.name),
            )
            .at("\\score")),
            m::Item::Lyricsto(_) | m::Item::Addlyrics(_) | m::Item::Lyrics(_) => Err(Error::new(
                "front.lyrics",
                "lyrics stand in their own line: \\new Lyrics \\lyricsto \"voice\" \\verse, directly after the staff that holds \\new Voice = \"voice\"",
            )
            .at("\\score")),
            _ => Err(score_music("music directly in \\score")),
        }
    }

    fn context(&mut self, c: &'a m::Context, t: &mut Tree) -> Result<(), Error> {
        let place = format!("\\new {}", c.context);
        if c.keyword == m::ContextKeyword::Context {
            return Err(
                Error::new("front.context", format!("write \\new {0} instead of \\context {0}", c.context)).at(place)
            );
        }
        let kind = match c.context.as_str() {
            "Staff" => {
                let (name, short_name) = self.with_names(&c.with, &place);
                let staff = t.staves.len();
                t.staves.push(Staff { name, short_name, kind: StaffKind::Pitched, lines: 5, merged_into: None });
                t.names.push(c.name.clone());
                return self.staff_music(&c.music, staff, None, t);
            }
            "DrumStaff" => {
                let (name, short_name) = self.with_names(&c.with, &place);
                let staff = t.staves.len();
                t.staves.push(Staff { name, short_name, kind: StaffKind::Drum, lines: 5, merged_into: None });
                t.names.push(c.name.clone());
                return match unwrap_single(&c.music) {
                    m::Item::Ref(_) => self.staff_music(&c.music, staff, None, t),
                    _ => Err(Error::new(
                        "front.drums",
                        "a drum staff shows one drum stream: \\new DrumStaff \\drumsPart; write two voices inside the bars: \\drummode { << { hh8 … } \\\\ { bd4 … } >> }",
                    )
                    .at(place)),
                };
            }
            "PianoStaff" | "GrandStaff" => GroupKind::Brace,
            "StaffGroup" => GroupKind::Bracket,
            "ChoirStaff" => GroupKind::ChoirBracket,
            "DrumVoice" => return Err(drum_voice_refusal()),
            "Lyrics" => return self.lyrics_context(c, None, t),
            "Voice" => {
                return Err(Error::new("front.context", "\\new Voice outside a staff; put it inside \\new Staff << >>")
                    .at(place))
            }
            other => {
                return Err(Error::new(
                    "front.context",
                    format!("\\new {other} is not supported; use Staff, PianoStaff, StaffGroup or ChoirStaff"),
                )
                .at(place))
            }
        };
        let (name, short_name) = self.with_names(&c.with, &place);
        let slot = t.groups.len();
        let first = t.staves.len();
        t.groups.push(Group { kind, first, last: first, name, short_name });
        self.group_level(&c.music, t)?;
        if t.staves.len() == first {
            t.groups.remove(slot);
            self.warn("front.ignored", "an empty group is skipped", Some(&place));
        } else {
            t.groups[slot].last = t.staves.len() - 1;
        }
        Ok(())
    }

    fn staff_music(
        &mut self,
        it: &'a m::Item,
        staff: usize,
        voice: Option<&'a m::Context>,
        t: &mut Tree,
    ) -> Result<(), Error> {
        match it {
            m::Item::Ref(r) => {
                t.bindings.push(Binding {
                    name: r.name.clone(),
                    staff,
                    in_voice: voice.is_some(),
                    voice_name: voice.and_then(|v| v.name.clone()),
                });
                Ok(())
            }
            m::Item::Context(c) if c.context == "Voice" && c.keyword == m::ContextKeyword::New => {
                if voice.is_some() {
                    return Err(Error::new("front.context", "\\new Voice inside a Voice").at("\\new Voice"));
                }
                if c.with.as_ref().is_some_and(|w| w.iter().any(|i| !matches!(i, m::BlockItem::Comment(_)))) {
                    self.warn("front.with", "\\with on a Voice is ignored", Some("\\new Voice"));
                }
                self.staff_music(&c.music, staff, Some(c), t)
            }
            m::Item::Sim(g) => {
                let xs = non_comment(&g.items);
                if let [x] = xs.as_slice() {
                    return self.staff_music(x, staff, voice, t);
                }
                for x in xs {
                    match x {
                        m::Item::Context(c) if c.context == "Voice" && voice.is_none() => {
                            self.staff_music(x, staff, None, t)?
                        }
                        m::Item::Context(c) if c.context == "Lyrics" => {
                            return Err(Error::new(
                                "front.lyrics",
                                "\\new Lyrics stands after the staff, not inside it: \\new Staff << \\new Voice = \"voice\" \\name >> \\new Lyrics \\lyricsto \"voice\" \\verse",
                            )
                            .at("\\new Lyrics"))
                        }
                        _ => return Err(Error::new(
                            "front.voice",
                            "several streams on one staff need one \\new Voice = \"name\" \\name each, inside << >>",
                        )
                        .at("\\new Staff")),
                    }
                }
                Ok(())
            }
            m::Item::Seq(g) => match non_comment(&g.items).as_slice() {
                [x] => self.staff_music(x, staff, voice, t),
                _ => Err(score_music("\\clef, \\key, \\time, \\tempo or \\bar inside \\score")),
            },
            m::Item::Context(c) if c.context == "DrumVoice" => Err(drum_voice_refusal()),
            m::Item::Context(c) => Err(Error::new(
                "front.context",
                format!("\\new {} inside a staff; a staff holds \\name or \\new Voice = \"name\" \\name", c.context),
            )
            .at("\\new Staff")),
            _ => Err(score_music("music inside \\new Staff")),
        }
    }

    fn with_names(&mut self, with: &Option<Vec<m::BlockItem>>, place: &str) -> (Option<String>, Option<String>) {
        let (mut name, mut short) = (None, None);
        for it in with.iter().flatten() {
            match it {
                m::BlockItem::Assign(a) => match a.name.as_str() {
                    "instrumentName" | "shortInstrumentName" => match unquote(&a.value) {
                        Some(s) if a.name == "instrumentName" => name = Some(s),
                        Some(s) => short = Some(s),
                        None => self.warn(
                            "front.with",
                            format!("{0} is not a plain string and is skipped; write {0} = \"…\"", a.name),
                            Some(place),
                        ),
                    },
                    "midiInstrument" => {}
                    other => self.warn("front.with", format!("\\with property {other} is ignored"), Some(place)),
                },
                m::BlockItem::Comment(_) => {}
                m::BlockItem::Verbatim(v) => {
                    self.warn("front.with", format!("{} in \\with is ignored", v.lily), Some(place))
                }
                m::BlockItem::Block(b) => {
                    self.warn("front.with", format!("{} in \\with is ignored", b.head), Some(place))
                }
            }
        }
        (name, short)
    }

    // ---- lyrics ----

    /// `\new Lyrics \lyricsto "voice" \verse`, written after the staff `before` (or `None`
    /// when it does not directly follow a staff).
    fn lyrics_context(&mut self, c: &'a m::Context, before: Option<usize>, t: &mut Tree) -> Result<(), Error> {
        let place = "\\new Lyrics";
        let refuse = |msg: String| Err(Error::new("front.lyrics", msg).at(place));
        if c.keyword == m::ContextKeyword::Context {
            return refuse("write \\new Lyrics instead of \\context Lyrics".into());
        }
        if c.with.as_ref().is_some_and(|w| w.iter().any(|i| !matches!(i, m::BlockItem::Comment(_)))) {
            self.warn("front.with", "\\with on Lyrics is ignored", Some(place));
        }
        let shape = "\\new Lyrics holds \\lyricsto \"voice\" \\verse, with the syllables in verse = \\lyricmode { … }";
        let lt = match unwrap_single(&c.music) {
            m::Item::Lyricsto(lt) => lt,
            m::Item::Addlyrics(_) | m::Item::Lyrics(_) => {
                return refuse(format!("\\addlyrics and \\lyrics are not v1; {shape}"));
            }
            _ => return refuse(shape.into()),
        };
        let var = match unwrap_single(&lt.music) {
            m::Item::Ref(r) => r.name.clone(),
            m::Item::Lyrics(_) | m::Item::Seq(_) => {
                return refuse(format!("write the syllables in a variable, not inline: {shape}"));
            }
            _ => return refuse(shape.into()),
        };
        let items = match self.vars.get(var.as_str()) {
            Some(m::Item::Lyrics(l)) if l.keyword.is_none() => l.items.clone(),
            Some(_) => return refuse(format!("\\{var} is not a lyric variable; write {var} = \\lyricmode {{ … }}")),
            None => return Err(Error::new("front.undefined", format!("\\{var} is not defined")).at(place)),
        };
        let voice_name = lt.voice.clone();
        let Some(binding) = t.bindings.iter().find(|b| b.voice_name.as_deref() == Some(voice_name.as_str())) else {
            return refuse(format!(
                "\\lyricsto \"{voice_name}\" names no voice; write \\new Staff << \\new Voice = \"{voice_name}\" \\name >> before \\new Lyrics"
            ));
        };
        if before != Some(binding.staff) {
            return refuse(format!(
                "write \\new Lyrics \\lyricsto \"{voice_name}\" directly after the staff that holds \\new Voice = \"{voice_name}\""
            ));
        }
        let staff = binding.staff;
        let verse = t.lyrics.iter().filter(|l| l.staff == staff).count();
        t.lyrics.push(PendingLyrics { voice_name, var, staff, verse, items });
        Ok(())
    }

    /// Matches every lyric line's syllables to the sung notes of its voice.
    fn lyric_lines(
        &mut self,
        tree: &Tree,
        voices: &[Voice],
        plans: &[Plan],
        measures: &[ir::Measure],
    ) -> Result<Vec<LyricLine>, Error> {
        let mut lines = Vec::with_capacity(tree.lyrics.len());
        for pl in &tree.lyrics {
            let at = pl.var.as_str();
            let binding = tree
                .bindings
                .iter()
                .find(|b| b.voice_name.as_deref() == Some(pl.voice_name.as_str()))
                .ok_or_else(|| Error::new("front.lyrics", "the sung voice is gone").at(at))?;
            let voice = plans
                .iter()
                .position(|p| p.assembly == binding.name)
                .filter(|&v| voices.get(v).is_some_and(|v| !v.pedal))
                .ok_or_else(|| Error::new("front.lyrics", "lyrics need a voice with notes").at(at))?;
            let syls = self.syllable_texts(&pl.items, at)?;
            let notes = sung_notes(measures, voice).map_err(|e| e.at(at))?;
            let mut out: Vec<Syllable> = Vec::new();
            let mut next = 0usize;
            // The syllable that the notes so far belong to (an index into `out`).
            let mut current: Option<usize> = None;
            let mut unsung = 0usize;
            let mut ignore_melismata = false;
            for n in &notes {
                if !n.onset && !ignore_melismata {
                    if let Some(c) = current {
                        out[c].last = n.at;
                    }
                    continue;
                }
                // LilyPond reads settings together with the next assigned syllable.
                // This note was admitted under the old value; the new one decides
                // whether the following note may take a syllable (or a skip).
                while let Some(LyricItem::IgnoreMelismata(value)) = syls.get(next) {
                    ignore_melismata = *value;
                    next += 1;
                }
                match syls.get(next) {
                    Some(LyricItem::Text { text, hyphen, extender, stanza }) => {
                        out.push(Syllable {
                            text: text.clone(),
                            hyphen: *hyphen,
                            extender: *extender,
                            at: n.at,
                            last: n.at,
                            stanza: stanza.clone(),
                        });
                        current = Some(out.len() - 1);
                    }
                    Some(LyricItem::Skip) => {
                        if let Some(c) = current {
                            out[c].last = n.at;
                        }
                    }
                    Some(LyricItem::IgnoreMelismata(_)) => unreachable!("settings consumed above"),
                    None => {
                        unsung += 1;
                        current = None;
                    }
                }
                next += 1;
            }
            let remaining = syls.iter().skip(next).filter(|s| !matches!(s, LyricItem::IgnoreMelismata(_))).count();
            if remaining > 0 {
                self.warn(
                    "front.lyrics_count",
                    format!("{remaining} more syllables than sung notes in \\{at}; the rest is not printed"),
                    Some(at),
                );
            } else if unsung > 0 {
                self.warn("front.lyrics_count", format!("{unsung} sung notes after the end of \\{at} have no syllable"), Some(at));
            }
            if let Some(c) = self.src.as_mut() {
                let texts = syls.iter().filter(|s| matches!(s, LyricItem::Text { .. })).count();
                c.map.lyrics.push(syllable_srcs(c.index.lyric_tokens(&pl.var), texts, &out));
            }
            lines.push(LyricLine { voice, staff: pl.staff, verse: pl.verse, syllables: out });
        }
        Ok(lines)
    }

    /// The syllables, `--`, `__` and `_` of a verse.
    fn syllable_texts(&mut self, items: &[m::Syllable], at: &str) -> Result<Vec<LyricItem>, Error> {
        let mut out = Vec::new();
        let mut stanza = None;
        for it in items {
            match it {
                m::Syllable::Comment(_) => {}
                m::Syllable::Skip(_) => out.push(LyricItem::Skip),
                m::Syllable::Lily(l) => {
                    if let Some(label) = stanza_text(&l.lily) {
                        stanza = Some(label);
                        continue;
                    }
                    if let Some(value) = ignore_melismata_setting(&l.lily) {
                        out.push(LyricItem::IgnoreMelismata(value));
                        continue;
                    }
                    return Err(Error::new(
                        "front.lyrics",
                        format!("{} in a verse is not v1; a verse holds syllables, --, __ and _", l.lily.trim()),
                    )
                    .at(at))
                }
                m::Syllable::Text(t) => {
                    if t.dur.is_some() {
                        return Err(Error::new(
                            "front.lyrics",
                            format!("{} has a duration; under \\lyricsto syllables take their notes' durations", t.text),
                        )
                        .at(at));
                    }
                    let text = if t.text.starts_with('"') {
                        unquote(&t.text).ok_or_else(|| {
                            Error::new("front.lyrics", format!("{} is not a plain string", t.text)).at(at)
                        })?
                    } else {
                        t.text.replace('_', " ")
                    };
                    if text.contains('~') && text.split('~').any(|part| part.trim().is_empty()) {
                        return Err(Error::new("front.lyrics", "an elision joins nonempty words; write ~ only between them").at(at));
                    }
                    let label = if text.trim().is_empty() { None } else { stanza.take() };
                    out.push(LyricItem::Text { text, hyphen: t.hyphen.is_some(), extender: t.extender.is_some(), stanza: label });
                }
            }
        }
        if stanza.is_some() {
            return Err(Error::new("front.lyrics", "a verse label needs a nonempty syllable after it").at(at));
        }
        Ok(out)
    }

    // ---- voices and assemblies ----

    fn voices(&mut self, tree: &Tree) -> Result<(Vec<Voice>, Vec<Plan>), Error> {
        let mut found: Vec<(usize, Voice, Plan)> = Vec::new();
        let mut used: HashMap<String, String> = HashMap::new();
        for b in &tree.bindings {
            let plan = self.plan(&b.name)?;
            if let Some(prev) = used.insert(plan.stream.clone(), b.name.clone()) {
                return Err(Error::new(
                    "front.score",
                    format!(
                        "stream {} is shown twice in \\score (\\{prev} and \\{}); show each stream once",
                        plan.stream, b.name
                    ),
                ));
            }
            let order = self.score.streams.iter().position(|s| *s == plan.stream).ok_or_else(|| {
                Error::new(
                    "front.undefined",
                    format!("\\{} references bars of {}, which has none", b.name, plan.stream),
                )
                .at(b.name.as_str())
            })?;
            let spacers_only = plan.entries.iter().all(|e| {
                matches!(self.bar(&plan.stream, &e.label), Some(m::Bar::Structured(bar))
                    if bar.items.iter().all(|i| matches!(i, m::Item::Skip(_) | m::Item::Barcheck(_) | m::Item::Comment(_))))
            });
            let named_pedal = b.voice_name.as_deref() == Some("pedalControl");
            if named_pedal && !spacers_only {
                return Err(Error::new(
                    "front.pedal",
                    "the pedalControl voice holds only spacers with \\sustainOn and \\sustainOff",
                )
                .at(plan.assembly.as_str()));
            }
            let shares = tree.bindings.iter().filter(|o| o.staff == b.staff).count() > 1;
            let pedal = named_pedal || (spacers_only && !plan.has_clef && b.in_voice && shares);
            let role = if pedal { None } else { plan.role };
            found.push((order, Voice { stream: plan.stream.clone(), staff: b.staff, role, pedal }, plan));
        }
        if found.is_empty() {
            return Err(Error::new(
                "front.score",
                "\\score shows no stream; write \\new Staff \\name with an assembly name",
            ));
        }
        for staff in 0..tree.staves.len() {
            let on: Vec<_> = found.iter_mut().map(|(_, v, _)| v).filter(|v| v.staff == staff && !v.pedal).collect();
            if on.len() <= 1 {
                continue;
            }
            let explicit: HashSet<_> = on.iter().filter_map(|v| v.role).collect();
            if on.len() > 4 || (!explicit.is_empty() && explicit.len() != on.len()) {
                return Err(Error::new("front.voice_role", "use at most four voices on a staff and give each a distinct role or leave all roles implicit"));
            }
            if explicit.is_empty() {
                for (i, voice) in on.into_iter().enumerate() {
                    voice.role = Some(i as u8 + 1);
                }
            }
        }
        // Roles follow the staff's written voice order; public voice indices keep stream order.
        found.sort_by_key(|(order, _, _)| *order);
        Ok(found.into_iter().map(|(_, v, p)| (v, p)).unzip())
    }

    fn plan(&mut self, name: &str) -> Result<Plan, Error> {
        let item: &'a m::Item = *self.vars.get(name).ok_or_else(|| {
            Error::new("front.undefined", format!("\\score shows \\{name}, which is not defined")).at("\\score")
        })?;
        let not_assembly = || {
            Error::new(
                "front.assembly",
                format!("\\{name} is not an assembly; a staff shows {name} = {{ \\clef … \\{name}.1 | … }}"),
            )
            .at(name)
        };
        let m::Item::Seq(g) = item else {
            return Err(not_assembly());
        };
        let mut plan = Plan { assembly: name.to_string(), ..Plan::default() };
        let mut st = AsmState::default();
        self.asm_items(&g.items, &mut plan, &mut st)?;
        if plan.entries.is_empty() {
            return Err(not_assembly());
        }
        if let Some(m) = st.marks.first() {
            return Err(Error::new(
                "front.placement",
                format!("{} after the last bar reference stands at the start of no bar; write it before a bar reference", m.word()),
            )
            .at(name));
        }
        // Inner repeats are complete before the ones around them: order by first entry,
        // enclosing ones first.
        plan.repeats.sort_by(|a, b| a.first.cmp(&b.first).then(b.last().cmp(&a.last())));
        if let Some(last) = plan.entries.last_mut() {
            st.pending.retain(|a| {
                if matches!(a, Attr::Ottava(..)) { last.end_ottavas.push(a.clone()); false } else { true }
            });
        }
        if !st.pending.is_empty() {
            let what: Vec<&str> = st.pending.iter().map(Attr::what).collect();
            self.warn(
                "front.trailing",
                format!("{} after the last bar reference is ignored", what.join(" ")),
                Some(name),
            );
        }
        Ok(plan)
    }

    fn asm_items(&mut self, items: &'a [m::Item], p: &mut Plan, st: &mut AsmState) -> Result<(), Error> {
        for it in items {
            let place = p.assembly.clone();
            match it {
                m::Item::Comment(_) | m::Item::Barcheck(_) => {}
                m::Item::Command(c) => match voice_role(&c.name) {
                    None if matches!(c.name.as_str(), "autoBeamOff" | "autoBeamOn") => {
                        st.pending.push(Attr::AutoBeam(c.name == "autoBeamOn"));
                    }
                    Some(role) if p.entries.is_empty() => p.role = Some(role),
                    Some(_) => {
                        return Err(Error::new(
                            "front.voice",
                            format!("\\{} after the first bar reference; set the voice role once, first in the assembly", c.name),
                        )
                        .at(place))
                    }
                    None if c.name == "fine" => self.asm_bar_mark(BarMarkReq::Fine, p, st, &place)?,
                    None => self.command(&c.name, &place)?,
                },
                m::Item::Verbatim(v) if bar_mark_kind(&v.kind) => {
                    let req = self.bar_mark_req(v, &place)?;
                    self.asm_bar_mark(req, p, st, &place)?;
                }
                m::Item::BarRef(r) => {
                    if p.stream.is_empty() {
                        p.stream = r.stream.clone();
                    } else if p.stream != r.stream {
                        return Err(Error::new(
                            "front.assembly",
                            format!("\\{} references bars of {} and {}; one assembly per stream", p.assembly, p.stream, r.stream),
                        )
                        .at(place));
                    }
                    p.entries.push(Entry {
                        label: r.label.clone(),
                        attrs: std::mem::take(&mut st.pending),
                        start_marks: std::mem::take(&mut st.marks),
                        start_repeat: std::mem::take(&mut st.repeat_start),
                        ..Entry::default()
                    });
                }
                m::Item::Barline(b) => {
                    let bl = barline(&b.value, &place)?;
                    match p.entries.last_mut() {
                        Some(e) => e.end_bar = Some(bl),
                        None => self.warn("front.ignored", "\\bar before the first bar reference is ignored", Some(&place)),
                    }
                }
                m::Item::Repeat(r) => {
                    if r.kind != "volta" {
                        return Err(Error::new(
                            "front.repeat",
                            format!("\\repeat {} is not supported; write \\repeat volta 2 {{ … }} or the bars out", r.kind),
                        )
                        .at(place));
                    }
                    let times = match r.count {
                        Some(c) if (2..=999).contains(&c) => c as u32,
                        _ => {
                            return Err(Error::new(
                                "front.repeat",
                                "write how often the music is played, 2 to 999 times: \\repeat volta 2 { … }",
                            )
                            .at(place))
                        }
                    };
                    let before = p.entries.len();
                    st.repeat_start = true;
                    self.asm_body(&r.music, p, st)?;
                    if p.entries.len() == before {
                        st.repeat_start = false;
                        if r.alternatives.is_some() {
                            return Err(Error::new(
                                "front.alternative",
                                "\\alternative after an empty \\repeat; put the repeated bars in the \\repeat",
                            )
                            .at(place));
                        }
                        self.warn("front.ignored", "an empty \\repeat is ignored", Some(&place));
                        continue;
                    }
                    let body_last = p.entries.len() - 1;
                    let mut endings = Vec::new();
                    for alt in r.alternatives.iter().flatten() {
                        let b = p.entries.len();
                        self.asm_body(alt, p, st)?;
                        if p.entries.len() == b {
                            return Err(Error::new(
                                "front.alternative",
                                "an empty ending; every ending in \\alternative holds bar references: \\alternative { { \\up.7 | } { \\up.8 | } }",
                            )
                            .at(place));
                        }
                        endings.push((b, p.entries.len() - 1));
                    }
                    if endings.len() > times as usize {
                        return Err(Error::new(
                            "front.alternative",
                            format!(
                                "\\repeat volta {times} with {} endings; LilyPond drops the extra ones: write at most {times} endings, or a larger count",
                                endings.len()
                            ),
                        )
                        .at(place));
                    }
                    // The repeat sign closes the repeated music, each ending but the last, or a
                    // lone ending, which every pass plays before going back.
                    match endings.split_last() {
                        None => p.entries[body_last].end_repeat = true,
                        Some((&(_, last), [])) => p.entries[last].end_repeat = true,
                        Some((_, rest)) => {
                            for &(_, last) in rest {
                                p.entries[last].end_repeat = true;
                            }
                        }
                    }
                    p.repeats.push(PlanRepeat { first: before, body_last, times, endings });
                }
                m::Item::Seq(g) => self.asm_items(&g.items, p, st)?,
                m::Item::Ref(r) => {
                    return Err(Error::new(
                        "front.helper",
                        format!("\\{} inside an assembly; write its \\clef \\key \\time in the assembly head, not in a helper variable", r.name),
                    )
                    .at(place))
                }
                m::Item::Verbatim(v) => {
                    if let Some(a) = self.verbatim(v, &place)? {
                        st.pending.push(a);
                    }
                }
                other => match self.attr(other, &place)? {
                    Some(a) => {
                        if matches!(a, Attr::Clef(..)) {
                            p.has_clef = true;
                        }
                        st.pending.push(a);
                    }
                    None => {
                        return Err(Error::new(
                            "front.assembly",
                            "an assembly holds only bar references, | and changes at bar lines; put music in bar variables",
                        )
                        .at(place))
                    }
                },
            }
        }
        Ok(())
    }

    /// The music of a `\repeat` or of one of its endings: a braced sequence or one item.
    fn asm_body(&mut self, music: &'a m::Item, p: &mut Plan, st: &mut AsmState) -> Result<(), Error> {
        match music {
            m::Item::Seq(g) => self.asm_items(&g.items, p, st),
            other => self.asm_items(std::slice::from_ref(other), p, st),
        }
    }

    /// A bar mark of an assembly: one that stands at the end of a bar goes to the measure of the
    /// last reference, one that stands at the start of a bar waits for the next reference
    /// ([`BarMarkReq::at_end`]). Refused before the first reference (at the end of no bar) and
    /// as a second of its kind at one bar line.
    fn asm_bar_mark(
        &mut self,
        req: BarMarkReq,
        p: &mut Plan,
        st: &mut AsmState,
        place: &str,
    ) -> Result<(), Error> {
        let word = req.word();
        let twice = |list: &[BarMarkReq]| {
            req.once()
                && list
                    .iter()
                    .any(|m| std::mem::discriminant(m) == std::mem::discriminant(&req))
        };
        let list = if req.at_end() {
            let Some(e) = p.entries.last_mut() else {
                return Err(Error::new(
                    "front.placement",
                    format!("{word} stands at the end of the bar before it; write it after a bar reference"),
                )
                .at(place));
            };
            &mut e.end_marks
        } else {
            &mut st.marks
        };
        if twice(list) {
            return Err(Error::new(
                "front.mark",
                format!("two {word} at one bar line; write one"),
            )
            .at(place));
        }
        list.push(req);
        Ok(())
    }

    /// The bar mark of a level-2 placeholder of [`bar_mark_kind`].
    fn bar_mark_req(&mut self, v: &m::Verbatim, place: &str) -> Result<BarMarkReq, Error> {
        let refuse = |msg: String| Error::new("front.mark", msg).at(place);
        match v.kind.as_str() {
            "text_mark" | "jump" => {
                let end = v.lily.trim_start().starts_with("\\textEndMark");
                let word = match (v.kind.as_str(), end) {
                    ("jump", _) => "\\jump",
                    (_, true) => "\\textEndMark",
                    _ => "\\textMark",
                };
                let runs = bar_mark_text(&v.lily, word).ok_or_else(|| {
                    refuse(format!(
                        "{word} takes a string or a styled text: {word} \"…\""
                    ))
                })?;
                Ok(match word {
                    "\\jump" => BarMarkReq::Jump(italic_runs(runs)),
                    _ => BarMarkReq::Text { runs, end },
                })
            }
            kind => {
                let word = if kind == "segno" {
                    "\\segnoMark"
                } else {
                    "\\codaMark"
                };
                let n = sign_number(&v.lily).ok_or_else(|| {
                    refuse(format!("{word} takes \\default, 1 or 2: {word} \\default"))
                })?;
                Ok(if kind == "segno" {
                    BarMarkReq::Segno(n)
                } else {
                    BarMarkReq::Coda(n)
                })
            }
        }
    }

    /// A typed directive item, or `None` when `it` is not one.
    fn attr(&mut self, it: &m::Item, place: &str) -> Result<Option<Attr>, Error> {
        Ok(Some(match it {
            m::Item::Clef(c) => Attr::Clef(clef(&c.value, place)?, 0, 0),
            m::Item::Ottava(o) => {
                if !(-2..=2).contains(&o.value) {
                    return Err(Error::new("front.ottava", "\\ottava takes #-2, #-1, #0, #1 or #2").at(place));
                }
                Attr::Ottava(o.value as i8, self.src.as_ref().and_then(|s| s.index.ottava(o)), 0, 0)
            }
            m::Item::Key(k) => Attr::Key(key(k, place)?),
            m::Item::Time(t) => {
                Attr::Time(time_sig("", &t.value).ok_or_else(|| {
                    Error::new("front.time", format!("\\time {} is not supported", t.value)).at(place)
                })?)
            }
            m::Item::Tempo(t) => Attr::Tempo(tempo(t, place)?),
            m::Item::Mark(_) => Attr::Mark(MarkReq::Default),
            m::Item::Partial(p) => Attr::Partial(dur_len(&p.dur, place)?),
            m::Item::Barline(b) => Attr::Bar(barline(&b.value, place)?),
            _ => return Ok(None),
        }))
    }

    /// Level-2 placeholders: the ones v1 allows become directives, MIDI-only `\set` is skipped
    /// with a warning, everything else is refused.
    fn verbatim(&mut self, v: &m::Verbatim, place: &str) -> Result<Option<Attr>, Error> {
        match v.kind.as_str() {
            "time" | "time_grouping" => {
                let body = v.lily.trim().strip_prefix("\\time").unwrap_or("").trim();
                let parts: Vec<&str> = body.split_whitespace().collect();
                let ts = match parts.as_slice() {
                    [groups, frac] => time_sig(groups, frac),
                    [frac] => time_sig("", frac),
                    _ => None,
                };
                ts.map(|t| Some(Attr::Time(t))).ok_or_else(|| {
                    Error::new(
                        "front.time",
                        format!("{} is not supported; write \\time 3/4 or \\time 2,2,3 7/8", v.lily),
                    )
                    .at(place)
                })
            }
            "section_label" => {
                let body = v.lily.trim().strip_prefix("\\sectionLabel").unwrap_or("");
                unquote(body).filter(|s| !s.is_empty()).map(|s| Some(Attr::Mark(MarkReq::Label(s)))).ok_or_else(|| {
                    Error::new("front.mark", "\\sectionLabel takes a plain string: \\sectionLabel \"Chorus\"").at(place)
                })
            }
            "mark" => Err(Error::new(
                "front.mark",
                format!("{} is not supported; write \\mark \\default or \\sectionLabel \"…\"", v.lily),
            )
            .at(place)),
            // An assembly reads these itself ([`Front::asm_items`]): here they stand in a bar.
            kind if bar_mark_kind(kind) => Err(Error::new(
                "front.placement",
                format!("{} inside a bar; write it in the assembly, between bar references", v.lily),
            )
            .at(place)),
            "pitch_function" => {
                Err(Error::new("front.relative", format!("{} changes pitches; write absolute pitches", v.lily))
                    .at(place))
            }
            "set:midiInstrument" => {
                self.warn("front.midi", format!("{} only affects MIDI and is ignored", v.lily), Some(place));
                Ok(None)
            }
            "command:finger" | "command:rightHandFinger" => Err(Error::new(
                "front.verbatim",
                format!("{} stands before its note and is not drawn; {FINGERING_FORMS}, after the note", v.lily),
            )
            .at(place)),
            _ => Err(Error::new(
                "front.verbatim",
                format!(
                    "{} is not part of strict notation; remove it (layout is automatic) or write the v1 form",
                    v.lily
                ),
            )
            .at(place)),
        }
    }

    /// `\breathe`, `\caesura`: a [`Mark::Breath`] on the note, chord or rest written last before
    /// it in its voice of the bar (the same `<< \\ >>` voice, no `<< >>` between): the breath
    /// follows that event. Refused without one (at the bar's or a voice's start, after `<< >>`,
    /// a grace note, a spacer or a whole-bar rest, inside grace notes) and as a second breath on
    /// one event: there is nothing it would follow.
    fn breath(&mut self, place: &str, kind: BreathKind, o: &mut Out, cur: &Cur) -> Result<(), Error> {
        let word = match kind {
            BreathKind::Comma => "\\breathe",
            BreathKind::Caesura => "\\caesura",
        };
        let before = o.events.last().filter(|e| {
            cur.grace.is_none()
                && e.sub == cur.sub
                && e.grace.is_none()
                && matches!(e.kind, EventKind::Chord(_) | EventKind::Rest)
        });
        let Some(before) = before else {
            return Err(Error::new(
                "front.post",
                format!("{word} follows no note or rest of its voice in this bar; write it right after the note it ends"),
            )
            .at(place));
        };
        if before.marks.iter().any(|m| matches!(m, Mark::Breath(_))) {
            return Err(Error::new("front.post", format!("{word} after another \\breathe or \\caesura; write one of them"))
                .at(place));
        }
        let e = o.events.last_mut().expect("checked above");
        e.marks.push(Mark::Breath(kind));
        let n = e.marks.len();
        if let (Some(c), Some(s)) = (&self.src, o.srcs.last_mut()) {
            // One position per mark, the marks before it without one where none was found.
            s.marks.resize(n - 1, None);
            s.marks.push(c.index.breath_after(s.head));
        }
        Ok(())
    }

    fn command(&mut self, name: &str, place: &str) -> Result<(), Error> {
        if is_layout_only(name) {
            self.warn("front.layout", format!("\\{name} is ignored: the engraver decides layout"), Some(place));
            return Ok(());
        }
        if matches!(name, "breathe" | "caesura") {
            return Err(Error::new("front.post", format!("\\{name} outside a bar; write it in the bar, right after the note it ends"))
                .at(place));
        }
        // An assembly reads `\fine` itself ([`Front::asm_items`]): here it stands in a bar.
        if name == "fine" {
            return Err(Error::new(
                "front.placement",
                "\\fine inside a bar; write it in the assembly after the bar it ends",
            )
            .at(place));
        }
        Err(Error::new("front.command", format!("\\{name} is not supported by the engraver yet")).at(place))
    }

    // ---- measures ----

    fn measures(&mut self, tree: &Tree, voices: &[Voice], plans: &[Plan]) -> Result<Vec<ir::Measure>, Error> {
        let first = &plans[0];
        let mut labels: Vec<u32> = Vec::with_capacity(first.entries.len());
        let mut seen = HashSet::new();
        for e in &first.entries {
            let n: u32 = e.label.parse().map_err(|_| {
                Error::new(
                    "front.label",
                    format!("bar label {} is not a bar number; write {}.12", e.label, first.stream),
                )
                .at(format!("{}.{}", first.stream, e.label))
            })?;
            if !seen.insert(n) {
                return Err(Error::new(
                    "front.measures",
                    format!(
                        "\\{} references bar {} twice; reference each bar once (use \\repeat volta)",
                        first.assembly, e.label
                    ),
                )
                .at(first.assembly.as_str()));
            }
            labels.push(n);
        }
        for p in &plans[1..] {
            let a: Vec<&str> = first.entries.iter().map(|e| e.label.as_str()).collect();
            let b: Vec<&str> = p.entries.iter().map(|e| e.label.as_str()).collect();
            if a != b {
                let i = a.iter().zip(&b).position(|(x, y)| x != y).unwrap_or(a.len().min(b.len()));
                let show =
                    |p: &Plan, l: &[&str]| l.get(i).map_or("nothing".to_string(), |x| format!("{}.{x}", p.stream));
                return Err(Error::new(
                    "front.measures",
                    format!(
                        "\\{} has {} where \\{} has {} (reference {}); every assembly references the same bars in the same order",
                        p.assembly,
                        show(p, &b),
                        first.assembly,
                        show(first, &a),
                        i + 1
                    ),
                )
                .at(p.assembly.as_str()));
            }
            if p.repeats != first.repeats {
                return Err(Error::new(
                    "front.repeat",
                    format!(
                        "\\{} repeats other bars than \\{}; write the same \\repeat volta and \\alternative in every assembly",
                        p.assembly, first.assembly
                    ),
                )
                .at(p.assembly.as_str()));
            }
        }

        let nv = voices.len();
        let ns = tree.staves.len();
        let mut carry: Vec<Sets> = vec![Sets::default(); nv];
        let mut auto_beam = vec![true; nv];
        // LilyPond's defaults when nothing is set: 4/4, treble clef (percussion on a drum
        // staff), C major.
        let mut time = TimeSig { groups: vec![4], den: 4 };
        let is_drum = |st: usize| tree.staves.get(st).is_some_and(|s| s.kind == StaffKind::Drum);
        let mut clefs: Vec<Clef> =
            (0..ns).map(|st| if is_drum(st) { Clef::Percussion } else { Clef::Treble }).collect();
        let mut keys = vec![KeySig { fifths: 0 }; ns];
        let mut ottavas = vec![0i8; ns];
        let mut mark_no = 0u32;
        // The numbers of the last segno and coda signs (`\segnoMark \default` counts on from
        // the last one written, numbered or not).
        let (mut segno_no, mut coda_no) = (0u32, 0u32);
        let mut out = Vec::with_capacity(labels.len());

        for (i, &label) in labels.iter().enumerate() {
            let mut starts: Vec<Sets> = Vec::with_capacity(nv);
            let mut ends: Vec<Option<BarLine>> = Vec::with_capacity(nv);
            let mut walks: Vec<(Out, Q, String)> = Vec::with_capacity(nv);
            // Inside the bar (0 < onset < end): clefs per staff and tempos, with their voice.
            let mut mid_clefs: Vec<(Q, Frac, usize, Clef, usize, u8)> = Vec::new();
            let mut mid_ottavas: Vec<(Q, Frac, usize, i8, usize, Option<usize>)> = Vec::new();
            let mut mid_tempos: Vec<(Q, Tempo, usize)> = Vec::new();
            for v in 0..nv {
                let entry = &plans[v].entries[i];
                let place = format!("{}.{}", voices[v].stream, entry.label);
                let mut s = std::mem::take(&mut carry[v]);
                let mut entry_states = Vec::new();
                for a in &entry.attrs {
                    if matches!(a, Attr::Ottava(..) | Attr::Clef(..)) {
                        entry_states.push((Q::ZERO, a.clone()));
                    } else if let Attr::AutoBeam(on) = a {
                        auto_beam[v] = *on;
                    } else {
                        s.set(a.clone());
                    }
                }
                let drum = tree.staves.get(voices[v].staff).is_some_and(|s| s.kind == StaffKind::Drum);
                let b = BarCtx { place: &place, stream: &voices[v].stream, label, drum, home: voices[v].staff, pair: tree.pair(voices[v].staff) };
                let (mut w, end, beam_on) = self.walk_bar(&b, &entry.label, auto_beam[v])?;
                auto_beam[v] = beam_on;
                let mut end_bar = None;
                let mut next = Sets::default();
                w.attrs.splice(0..0, entry_states);
                w.attrs.extend(entry.end_ottavas.iter().cloned().map(|mut a| {
                    if let Attr::Ottava(_, _, _, before) = &mut a { *before = w.events.len(); }
                    (end, a)
                }));
                let phase = |at: Q, branch: u8, before: usize| w.events.iter().skip(before)
                    .filter(|e| e.onset == at.frac() && e.grace.is_some() && (branch == 0 || e.sub == branch))
                    .map(|e| e.grace_before).max().unwrap_or(Frac::ZERO);
                if drum && (entry.attrs.iter().chain(&entry.end_ottavas).any(|a| matches!(a, Attr::Ottava(..)))
                    || w.attrs.iter().any(|(_, a)| matches!(a, Attr::Ottava(..)))) {
                    return Err(Error::new("front.ottava", "\\ottava has no meaning on a drum staff").at(&place));
                }
                // Commands in separate simultaneous branches share their staff. Last write
                // within one branch wins, but two branches cannot set different levels.
                let mut branch_settings = std::collections::BTreeMap::new();
                for &(at, ref attr) in &w.attrs {
                    if let Attr::Ottava(level, _, branch, before) = attr {
                        if *branch != 0 { branch_settings.insert((at, std::cmp::Reverse(phase(at, *branch, *before)), *branch), *level); }
                    }
                }
                let mut previous = None;
                for ((at, grace, _), level) in branch_settings {
                    if previous.is_some_and(|(t, g, l)| t == at && g == grace && l != level) {
                        return Err(Error::new("front.ottava", "voices of one staff set different ottava levels at the same moment").at(&place));
                    }
                    previous = Some((at, grace, level));
                }
                let mut branch_clefs = std::collections::BTreeMap::new();
                for &(at, ref attr) in &w.attrs {
                    if let Attr::Clef(clef, branch, before) = attr {
                        if *branch != 0 { branch_clefs.insert((at, std::cmp::Reverse(phase(at, *branch, *before)), *branch), *clef); }
                    }
                }
                let mut previous = None;
                for ((at, grace, _), clef) in branch_clefs {
                    if previous.is_some_and(|(t, g, c)| t == at && g == grace && c != clef) {
                        return Err(Error::new("front.clef", "voices of one staff set different clefs at the same moment").at(&place));
                    }
                    previous = Some((at, grace, clef));
                }
                // Changes at onset 0 belong to this measure, changes at the bar's end to the
                // next one (a clef before a bar line is the next measure's clef).
                for (t, a) in std::mem::take(&mut w.attrs) {
                    let what = a.what();
                    match a {
                        Attr::Bar(b) if t == end => end_bar = Some(b),
                        Attr::Bar(_) => {
                            return Err(Error::new(
                                "front.placement",
                                "\\bar inside a bar; put it in the assembly after the bar reference",
                            )
                            .at(place))
                        }
                        Attr::Partial(_) if t != Q::ZERO => {
                            return Err(Error::new("front.partial", "\\partial goes in the assembly head, before bar 0").at(place))
                        }
                        Attr::Ottava(level, source, branch, before) => mid_ottavas.push((t, phase(t, branch, before), voices[v].staff, level, v, source)),
                        Attr::Clef(c, branch, before) => {
                            let grace = phase(t, branch, before);
                            if t == end && grace.is_zero() { next.set(Attr::Clef(c, branch, before)); }
                            else { mid_clefs.push((t, grace, voices[v].staff, c, v, branch)); }
                        }
                        a if t == Q::ZERO => s.set(a),
                        a if t == end => next.set(a),
                        Attr::Tempo(tp) => mid_tempos.push((t, tp, v)),
                        _ => {
                            return Err(Error::new(
                                "front.placement",
                                format!("{what} inside a bar; put it in the assembly before the bar reference"),
                            )
                            .at(place))
                        }
                    }
                }
                if entry.end_bar.is_some() {
                    end_bar = entry.end_bar;
                }
                starts.push(s);
                ends.push(end_bar);
                carry[v] = next;
                walks.push((w, end, place));
            }

            // Only a setting before every initial grace of its staff is a measure-start
            // attribute. A setting in a voice without graces occurs at the main time, after
            // another voice's grace notes, even if it is that voice's first written command.
            let mut first_grace = vec![Frac::ZERO; ns];
            for (v, (w, _, _)) in walks.iter().enumerate() {
                for e in w.events.iter().filter(|e| e.onset.is_zero()) {
                    // Those of a voice that visits the staff wait for its clef.
                    let staff = voices[v].staff;
                    first_grace[staff] = first_grace[staff].max(if e.staff.is_none() { e.grace_before } else { Frac::ZERO });
                }
            }
            let pending = std::mem::take(&mut mid_clefs);
            for (at, grace, staff, clef, v, branch) in pending {
                if at == Q::ZERO && grace == first_grace[staff] {
                    starts[v].set(Attr::Clef(clef, branch, 0));
                } else { mid_clefs.push((at, grace, staff, clef, v, branch)); }
            }
            let pending = std::mem::take(&mut mid_ottavas);
            for (at, grace, staff, level, v, source) in pending {
                if at == Q::ZERO && grace == first_grace[staff] {
                    starts[v].set(Attr::Ottava(level, source, 0, 0));
                } else { mid_ottavas.push((at, grace, staff, level, v, source)); }
            }

            // Merge across voices: equal settings agree, different ones conflict.
            let place = |v: usize| format!("{}.{}", voices[v].stream, plans[v].entries[i].label);
            let conflict = |code: &'static str, what: &str, a: usize, b: usize| {
                Error::new(
                    code,
                    format!("{} and {} set different {what}; write the same in every assembly", place(a), place(b)),
                )
                .at(place(b))
            };
            let mut m_time: Option<(TimeSig, usize)> = None;
            let mut m_tempo: Option<(Tempo, usize)> = None;
            let mut m_mark: Option<(MarkReq, usize)> = None;
            let mut m_partial: Option<(Q, usize)> = None;
            let mut m_end: Option<(BarLine, usize)> = None;
            let mut m_clef: Vec<Option<(Clef, usize)>> = vec![None; ns];
            let mut m_ottava: Vec<Option<(i8, usize)>> = vec![None; ns];
            let mut m_key: Vec<Option<(KeySig, usize)>> = vec![None; ns];
            for v in 0..nv {
                let s = &starts[v];
                merge(&mut m_time, &s.time, v, |w| conflict("front.time", "time signatures", w, v))?;
                merge(&mut m_tempo, &s.tempo, v, |w| conflict("front.tempo", "tempos", w, v))?;
                merge(&mut m_mark, &s.mark, v, |w| conflict("front.mark", "rehearsal marks", w, v))?;
                merge(&mut m_partial, &s.partial, v, |w| conflict("front.partial", "\\partial lengths", w, v))?;
                merge(&mut m_end, &ends[v], v, |w| conflict("front.barline", "bar lines", w, v))?;
                let st = voices[v].staff;
                merge(&mut m_clef[st], &s.clef, v, |w| conflict("front.clef", "clefs on one staff", w, v))?;
                merge(&mut m_ottava[st], &s.ottava, v, |w| conflict("front.ottava", "ottava levels on one staff", w, v))?;
                merge(&mut m_key[st], &s.key, v, |w| conflict("front.key", "keys on one staff", w, v))?;
            }

            let mut time_change = false;
            if let Some((t, _)) = m_time {
                time_change = i > 0 && t != time;
                time = t;
            }
            let full = time_len(&time)?;
            let length = match m_partial {
                Some((_, v)) if i > 0 => {
                    return Err(Error::new("front.partial", "\\partial only before the first bar (bar 0)").at(place(v)))
                }
                Some((p, v)) if p > full || p == Q::ZERO => {
                    return Err(Error::new(
                        "front.partial",
                        format!("\\partial {p} does not fit the measure of {full}"),
                    )
                    .at(place(v)))
                }
                Some((p, _)) => p,
                None => full,
            };

            // A drum staff: no clef but the percussion clef; a key changes nothing on it.
            let drum_clef = |v: usize| {
                Error::new("front.clef", "a drum staff takes no \\clef or \\clef percussion; drum positions do not follow a clef")
                    .at(place(v))
            };
            for st in (0..ns).filter(|&st| is_drum(st)) {
                if let Some((c, v)) = m_clef[st] {
                    if c != Clef::Percussion {
                        return Err(drum_clef(v));
                    }
                }
                if let Some((_, v)) = m_key[st].take() {
                    self.warn("front.ignored", "\\key on a drum staff is ignored: a drum staff has no key signature", Some(&place(v)));
                }
            }
            if let Some(&(_, _, _, _, v, _)) = mid_clefs.iter().find(|c| is_drum(c.2)) {
                return Err(drum_clef(v));
            }
            let mut staves = Vec::with_capacity(ns);
            for st in 0..ns {
                let mut a = StaffAttrs { clef: clefs[st], clef_change: false, key: keys[st], key_change: false, ottava: ottavas[st], ottava_change: false };
                if let Some((level, v)) = m_ottava[st] {
                    a.ottava = level;
                    a.ottava_change = true;
                    ottavas[st] = level;
                    if let (Some(source), Some(c)) = (starts[v].ottava_source, &mut self.src) {
                        c.map.ottavas.insert((label, st, None), source);
                    }
                }
                if let Some((c, _)) = m_clef[st] {
                    a.clef_change = i > 0 && c != clefs[st];
                    a.clef = c;
                    clefs[st] = c;
                }
                if let Some((k, _)) = m_key[st] {
                    a.key_change = i > 0 && k != keys[st];
                    a.key = k;
                    keys[st] = k;
                }
                staves.push(a);
            }

            // Clefs share the exact written moment, including the grace phase. Later
            // writes in one branch win; simultaneous branches and streams must agree.
            let mut latest_clefs = std::collections::BTreeMap::new();
            for (at, grace, staff, clef, voice, branch) in mid_clefs {
                latest_clefs.insert((at, std::cmp::Reverse(grace), staff, voice, branch), clef);
            }
            let mut clef_changes: Vec<ir::ClefChange> = Vec::new();
            let mut previous_clef: Option<(Q, Frac, usize, Clef, usize)> = None;
            for ((at, std::cmp::Reverse(grace), staff, voice, _), clef) in latest_clefs {
                if let Some((_, _, _, old, other)) = previous_clef.filter(|(t, g, s, _, _)| *t == at && *g == grace && *s == staff) {
                    if old != clef { return Err(conflict("front.clef", "clefs on one staff", other, voice)); }
                    continue;
                }
                previous_clef = Some((at, grace, staff, clef, voice));
                if clef != clefs[staff] {
                    clef_changes.push(ir::ClefChange { staff, onset: at.frac(), grace_before: grace, clef });
                    clefs[staff] = clef;
                }
            }
            // Later commands in one voice at a moment replace earlier ones. Equal
            // commands from different voices coalesce into one staff change.
            let mut latest = std::collections::BTreeMap::new();
            for (at, grace, staff, level, voice, source) in mid_ottavas { latest.insert((at, std::cmp::Reverse(grace), staff, voice), (level, source)); }
            let mut ottava_changes: Vec<ir::OttavaChange> = Vec::new();
            let mut previous: Option<(Q, Frac, usize, i8, usize)> = None;
            for ((at, std::cmp::Reverse(grace), staff, voice), (level, source)) in latest {
                if let Some((_, _, _, old, other)) = previous.filter(|(t, g, s, _, _)| *t == at && *g == grace && *s == staff) {
                    if old != level { return Err(conflict("front.ottava", "ottava levels on one staff", other, voice)); }
                    continue;
                }
                previous = Some((at, grace, staff, level, voice));
                {
                    // Repeating the level starts a new labelled bracket, just as changing it.
                    let index = ottava_changes.len();
                    ottava_changes.push(ir::OttavaChange { staff, onset: at.frac(), grace_before: grace, level });
                    ottavas[staff] = level;
                    if let (Some(source), Some(c)) = (source, &mut self.src) { c.map.ottavas.insert((label, staff, Some(index)), source); }
                }
            }
            mid_tempos.sort_by_key(|a| a.0);
            let mut tempo_changes: Vec<(Frac, Tempo)> = Vec::new();
            for (k, (t, tp, v)) in mid_tempos.iter().enumerate() {
                if let Some((_, other, w)) = mid_tempos[..k].iter().find(|x| x.0 == *t) {
                    if other != tp {
                        return Err(conflict("front.tempo", "tempos", *w, *v));
                    }
                    continue;
                }
                tempo_changes.push((t.frac(), tp.clone()));
            }

            // A repeat starting at the first measure prints no sign (Gould: the opening
            // repeat sign is omitted at the start of a piece).
            let rep_end = plans.iter().any(|p| p.entries[i].end_repeat);
            let rep_start = plans.iter().any(|p| p.entries.get(i + 1).is_some_and(|e| e.start_repeat));
            let bar_end = match (rep_end, rep_start) {
                (true, true) => BarLine::RepeatBoth,
                (true, false) => BarLine::RepeatEnd,
                (false, true) => BarLine::RepeatStart,
                (false, false) => m_end.map_or(BarLine::Single, |(b, _)| b),
            };

            let (bar_marks, fine) =
                self.bar_marks(plans, i, i + 1 == labels.len(), &mut segno_no, &mut coda_no)?;
            // `\fine` turns a plain or double bar line into the final one; a repeat sign stays.
            let bar_end = match bar_end {
                BarLine::Single | BarLine::Double if fine => BarLine::Final,
                other => other,
            };

            let mark = match m_mark {
                Some((MarkReq::Default, _)) => {
                    mark_no += 1;
                    Some(RehearsalMark::Number(mark_no))
                }
                Some((MarkReq::Label(s), _)) => Some(RehearsalMark::Label(s)),
                None => None,
            };

            let mut vms = Vec::with_capacity(nv);
            for (v, (w, end, place)) in walks.into_iter().enumerate() {
                if end != length {
                    return Err(Error::new(
                        "front.bar_length",
                        format!(
                            "{place} lasts {end} of a whole note, its measure {length}; every bar fills its measure (\\time, or \\partial for bar 0)"
                        ),
                    )
                    .at(place));
                }
                if let Some(c) = self.src.as_mut() {
                    let mut srcs = w.srcs;
                    for tu in &w.tuplets {
                        if let Some(first) = srcs.get_mut(tu.first) {
                            if first.tuplets.is_empty() {
                                let count = w.tuplets.iter().filter(|t| t.first == tu.first).count();
                                let offsets = c.index.tuplets_before(first.head);
                                first.tuplets = (0..count).map(|i| offsets.get(i).copied()).collect();
                            }
                        }
                    }
                    for (e, s) in w.events.iter().zip(srcs) {
                        c.map.events.insert(e.src.id(), s);
                    }
                }
                vms.push(VoiceMeasure { voice: v, events: w.events, tuplets: w.tuplets, grace_groups: w.grace_groups });
            }

            out.push(ir::Measure {
                label,
                length: length.frac(),
                time: time.clone(),
                time_change,
                staves,
                bar_end,
                tempo: m_tempo.map(|(t, _)| t),
                mark,
                bar_marks,
                clef_changes,
                ottava_changes,
                tempo_changes,
                voices: vms,
            });
        }
        for (v, s) in carry.iter().enumerate() {
            if !s.is_empty() {
                self.warn("front.trailing", "a change at the end of the last bar is ignored", Some(&voices[v].stream));
            }
        }
        Ok(out)
    }

    /// The bar marks of measure `i`, from the first stream's assembly (another assembly writes
    /// none at that bar line or the same ones), and whether a `\fine` ends it. A `\fine` on the
    /// `last` measure prints no text: at the written end of the music it is the final bar line
    /// alone (LilyPond, Notation Reference, "Al-fine repeats"). Segno and coda signs are counted
    /// in source order: `\default` is one more than the sign before, a number is itself; the
    /// count is how many signs stand side by side, at most two.
    fn bar_marks(
        &self,
        plans: &[Plan],
        i: usize,
        last: bool,
        segno_no: &mut u32,
        coda_no: &mut u32,
    ) -> Result<(Vec<BarMark>, bool), Error> {
        let e0 = &plans[0].entries[i];
        let place = |p: &Plan| format!("{}.{}", p.stream, p.entries[i].label);
        for p in &plans[1..] {
            let e = &p.entries[i];
            let differs = |a: &[BarMarkReq], b: &[BarMarkReq]| !b.is_empty() && a != b;
            if differs(&e0.start_marks, &e.start_marks) || differs(&e0.end_marks, &e.end_marks) {
                return Err(Error::new(
                    "front.mark",
                    format!(
                        "{} and {} write different marks at one bar line; write them in the first stream's assembly",
                        place(&plans[0]),
                        place(p)
                    ),
                )
                .at(place(p)));
            }
        }
        let starts = e0.start_marks.iter().map(|r| (r, BarMarkEdge::Start));
        let ends = e0.end_marks.iter().map(|r| (r, BarMarkEdge::End));
        let mut out = Vec::new();
        let mut fine = false;
        for (req, edge) in starts.chain(ends) {
            let text =
                |runs: Vec<TextRun>, align: BarMarkAlign, side: BarMarkSide, size: f32| BarMark {
                    content: BarMarkContent::Text(runs),
                    edge,
                    align,
                    side,
                    size,
                };
            let mark = match req {
                BarMarkReq::Text { runs, end: false } => text(
                    runs.clone(),
                    BarMarkAlign::Left,
                    BarMarkSide::Above,
                    TEXT_MARK_SIZE,
                ),
                BarMarkReq::Text { runs, end: true } => text(
                    runs.clone(),
                    BarMarkAlign::Right,
                    BarMarkSide::Above,
                    TEXT_MARK_SIZE,
                ),
                BarMarkReq::Jump(runs) => {
                    text(runs.clone(), BarMarkAlign::Right, BarMarkSide::Below, 1.0)
                }
                BarMarkReq::Fine => {
                    fine = true;
                    if last {
                        continue;
                    }
                    let runs = vec![TextRun {
                        text: "Fine".to_string(),
                        style: TextStyle::Italic,
                    }];
                    text(runs, BarMarkAlign::Right, BarMarkSide::Below, 1.0)
                }
                BarMarkReq::Segno(n) | BarMarkReq::Coda(n) => {
                    let segno = matches!(req, BarMarkReq::Segno(_));
                    let counter = if segno { &mut *segno_no } else { &mut *coda_no };
                    let count = n.unwrap_or(*counter + 1);
                    if count > 2 {
                        return Err(Error::new(
                            "front.mark",
                            format!("a third {}; a piece has at most two, write the words as text after that", req.word()),
                        )
                        .at(place(&plans[0])));
                    }
                    *counter = count;
                    let code = if segno {
                        crate::smufl::SEGNO
                    } else {
                        crate::smufl::CODA
                    };
                    BarMark {
                        content: BarMarkContent::Glyph {
                            code,
                            count: count as u8,
                        },
                        edge,
                        align: BarMarkAlign::Center,
                        side: BarMarkSide::Above,
                        size: 1.0,
                    }
                }
            };
            out.push(mark);
        }
        Ok((out, fine))
    }

    fn unreferenced(&mut self, voices: &[Voice], plans: &[Plan]) {
        let score = self.score;
        let shown: HashSet<&str> = voices.iter().map(|v| v.stream.as_str()).collect();
        for s in &score.streams {
            if !shown.contains(s.as_str()) {
                self.warn(
                    "front.unreferenced",
                    format!("stream {s} has bars but no staff in \\score shows it"),
                    Some(s),
                );
            }
        }
        for (v, p) in voices.iter().zip(plans) {
            let used: HashSet<&str> = p.entries.iter().map(|e| e.label.as_str()).collect();
            let unused: Vec<String> = score
                .measures
                .iter()
                .filter(|meas| meas.bars.contains_key(&v.stream) && !used.contains(meas.label.as_str()))
                .map(|meas| format!("{}.{}", v.stream, meas.label))
                .collect();
            if !unused.is_empty() {
                self.warn(
                    "front.unreferenced",
                    format!("{} not referenced by \\{} and not engraved", unused.join(", "), p.assembly),
                    Some(&p.assembly),
                );
            }
        }
    }

    // ---- bars ----

    fn walk_bar(&mut self, b: &BarCtx, label_text: &str, auto_beam: bool) -> Result<(Out, Q, bool), Error> {
        let place = b.place;
        let bar = self.bar(b.stream, label_text).ok_or_else(|| {
            Error::new("front.undefined", format!("{place} is referenced but not defined; write {place} = {{ … }}"))
                .at(place)
        })?;
        let items: &[m::Item] = match bar {
            m::Bar::Structured(b) => &b.items,
            m::Bar::TextOnly(c) => match self.drum_text.get(&(b.stream.to_string(), label_text.to_string())).copied() {
                Some(items) if plain_drum_bar(items) => items,
                _ => {
                    return Err(Error::new(
                        "front.text_only",
                        format!("{place} cannot be read ({}); rewrite the bar in strict notation", c.reason),
                    )
                    .at(place))
                }
            },
        };
        let mut o = Out::default();
        let mut cur = Cur {
            onset: Q::ZERO, scale: Q::ONE, sub: 0, staff: None, grace: None,
            auto_beam, beam_open: None, next_beam: None, last_beam_explicit: false, tuplet_depth: 0,
        };
        self.bar_items(b, &mut o, items, &mut cur)?;
        beam_closed(&cur, b.place)?;
        if cur.staff.is_some() {
            return Err(Error::new("front.staff_change", "the bar ends on the other staff; end it with \\change Staff back to its own").at(b.place));
        }
        // During the walk grace_before stores the exact scaled written length. Accumulate
        // backwards to the main onset, separately per inline voice and rhythmic position.
        let mut grace_times = std::collections::BTreeMap::new();
        for e in o.events.iter_mut().rev().filter(|e| e.grace.is_some()) {
            let time = grace_times.entry((e.onset, e.sub)).or_insert(Frac::ZERO);
            *time = time.checked_add(e.grace_before).ok_or_else(|| Error::new("front.duration", "grace duration is too large").at(b.place))?;
            e.grace_before = *time;
        }
        Ok((o, cur.onset, cur.auto_beam))
    }

    fn bar_items(&mut self, b: &BarCtx, o: &mut Out, items: &[m::Item], cur: &mut Cur) -> Result<(), Error> {
        for it in items {
            self.bar_item(b, o, it, cur)?;
        }
        Ok(())
    }

    fn bar_item(&mut self, b: &BarCtx, o: &mut Out, it: &m::Item, cur: &mut Cur) -> Result<(), Error> {
        let place = b.place;
        let refuse = |code: &'static str, msg: &str| Err(Error::new(code, msg.to_string()).at(place));
        let unscaled = "*n/d is only for R and s; write the plain duration";
        match it {
            m::Item::Comment(_) | m::Item::Barcheck(_) => Ok(()),
            m::Item::Note(_) | m::Item::Chord(_) => {
                cur.next_beam = beam_post(event_posts(it), place)?;
                let (dur, kind, marks, src) = self.sounding(place, it, b.drum)?;
                if dur.scale.is_some() {
                    return refuse("front.scale", unscaled);
                }
                push_written(b, o, cur, written(dur, place)?, kind, marks, src)
            }
            m::Item::Rest(r) => {
                cur.next_beam = beam_post(r.post.as_deref().unwrap_or(&[]), place)?;
                if r.dur.scale.is_some() {
                    return refuse("front.scale", unscaled);
                }
                let rest_at = r.position.as_ref().map(|p| pitch(p, place)).transpose()?;
                let mut marks = Vec::new();
                let mut tie = None;
                let head = self.head_of(r);
                let mut ps = self.post_src(head, PostsAt::Event);
                self.posts(place, r.post.as_deref().unwrap_or(&[]), PostsOn::Rest, &mut marks, &mut tie, &mut ps)?;
                let wr = written(&r.dur, place)?;
                let src = EventSrc { head, heads: Vec::new(), marks: ps.marks, ties: Vec::new(), tuplets: Vec::new() };
                push_written(b, o, cur, wr, EventKind::Rest, marks, src)?;
                o.events.last_mut().expect("push_written appended the rest").rest_at = rest_at;
                Ok(())
            }
            m::Item::Mrest(s) | m::Item::Skip(s) => {
                cur.next_beam = beam_post(s.post.as_deref().unwrap_or(&[]), place)?;
                let kind = if matches!(it, m::Item::Mrest(_)) { EventKind::MeasureRest } else { EventKind::Spacer };
                let mut marks = Vec::new();
                let mut tie = None;
                let head = self.head_of(s);
                let mut ps = self.post_src(head, PostsAt::Event);
                self.posts(place, s.post.as_deref().unwrap_or(&[]), PostsOn::Silent, &mut marks, &mut tie, &mut ps)?;
                let wr = written(&s.dur, place)?;
                let len = dur_len(&s.dur, place)?;
                let src = EventSrc { head, heads: Vec::new(), marks: ps.marks, ties: Vec::new(), tuplets: Vec::new() };
                push_event(b, o, cur, wr, len, kind, marks, src)
            }
            m::Item::Tuplet(t) => {
                if t.span.is_some() {
                    return refuse(
                        "front.tuplet",
                        "\\tuplet with a span (\\tuplet 3/2 4 { … }); write one \\tuplet 3/2 { … } per group",
                    );
                }
                let [actual, normal] = t.ratio;
                let slot = o.tuplets.len();
                let first = o.events.len();
                o.tuplets.push(TupletSpan { first, last: first, actual: actual.get(), normal: normal.get() });
                let saved = cur.scale;
                cur.tuplet_depth += 1;
                cur.scale = cur.scale.mul(Q::new(i128::from(normal.get()), i128::from(actual.get()))?)?;
                self.bar_items(b, o, &t.items, cur)?;
                cur.scale = saved;
                cur.tuplet_depth -= 1;
                if o.events.len() == first {
                    o.tuplets.remove(slot);
                } else {
                    o.tuplets[slot].last = o.events.len() - 1;
                }
                if let Some(posts) = t.post.as_deref().filter(|p| !p.is_empty()) {
                    // LilyPond 2.26 adds post-events written after a \tuplet group to the group's
                    // last note, chord or rest (measured with \displayMusic), so a slur or
                    // dynamic there belongs to that event.
                    if !ends_in_event(&t.items) || o.events.len() == first {
                        return refuse("front.post", "a post-event after a \\tuplet group that does not end in a note; attach it to a note inside");
                    }
                    let mut marks = Vec::new();
                    let mut tie = None;
                    // The group's closing `}` is not located: these marks have no positions.
                    let mut ps = PostSrc::default();
                    let on = match o.events.last().map(|e| &e.kind) {
                        Some(EventKind::Rest) => PostsOn::Rest,
                        Some(EventKind::Chord(_)) => PostsOn::Event,
                        _ => PostsOn::Silent,
                    };
                    self.posts(place, posts, on, &mut marks, &mut tie, &mut ps)?;
                    let last = o.events.last_mut().expect("the group holds events");
                    if let Some(mark) = beam_post(posts, place)? {
                        apply_beam(place, cur, last, Some(mark))?;
                    }
                    last.marks.extend(marks);
                    if let (Some(side), EventKind::Chord(heads)) = (tie, &mut last.kind) {
                        tie_chord(heads, side);
                    }
                    if let Some(s) = o.srcs.last_mut() {
                        s.marks.extend(ps.marks);
                    }
                }
                Ok(())
            }
            m::Item::Grace(g) => {
                if cur.grace.is_some() {
                    return refuse("front.grace", "grace notes inside grace notes");
                }
                let kind = match g.kind {
                    m::GraceKind::Grace => GraceKind::Grace,
                    m::GraceKind::Acciaccatura => GraceKind::Acciaccatura,
                    m::GraceKind::Appoggiatura => GraceKind::Appoggiatura,
                    m::GraceKind::SlashedGrace => GraceKind::Slashed,
                };
                // Grace notes take no time: they get the onset of the note they lead to.
                let mut inner = Cur {
                    grace: Some(kind), auto_beam: true, beam_open: None, next_beam: None, ..*cur
                };
                let first = o.events.len();
                self.bar_items(b, o, &g.items, &mut inner)?;
                beam_closed(&inner, place)?;
                if o.events.len() > first {
                    o.grace_groups.push(GraceGroup { first, last: o.events.len() - 1 });
                }
                Ok(())
            }
            m::Item::AfterGrace(_) => {
                refuse("front.grace", "\\afterGrace is not engraved yet; write \\grace { … } before the next note")
            }
            m::Item::Sim(g) => self.polyphony(b, o, &g.items, cur),
            m::Item::Seq(g) => self.bar_items(b, o, &g.items, cur),
            m::Item::VoiceSep(_) => refuse("front.poly", "\\\\ outside << >>"),
            m::Item::Verbatim(v) => {
                if let Some(a) = self.verbatim(v, place)? {
                    o.attrs.push((cur.onset, a));
                }
                Ok(())
            }
            m::Item::Command(c) if matches!(c.name.as_str(), "breathe" | "caesura") => {
                let kind = if c.name == "caesura" { BreathKind::Caesura } else { BreathKind::Comma };
                self.breath(place, kind, o, cur)
            }
            m::Item::Command(c) if matches!(c.name.as_str(), "autoBeamOff" | "autoBeamOn") => {
                if cur.sub != 0 || cur.grace.is_some() || cur.tuplet_depth != 0 {
                    return refuse("front.placement", "\\autoBeamOff and \\autoBeamOn belong at the top level of a bar or in the assembly");
                }
                cur.auto_beam = c.name == "autoBeamOn";
                Ok(())
            }
            m::Item::Command(c) => self.command(&c.name, place),
            m::Item::Ottava(_) => {
                if b.drum { return refuse("front.ottava", "\\ottava has no meaning on a drum staff"); }
                if let Some(mut a) = self.attr(it, place)? {
                    if let Attr::Ottava(_, _, branch, before) = &mut a { *branch = cur.sub; *before = o.events.len(); }
                    o.attrs.push((cur.onset, a));
                }
                Ok(())
            }
            m::Item::Change(c) => {
                let to = b.pair.iter().find(|(name, _)| c.context == "Staff" && *name == c.to);
                let Some(&(_, staff)) = to.filter(|_| cur.grace.is_none()) else {
                    return refuse("front.staff_change", "\\change Staff names the other staff of its piano staff, outside grace notes");
                };
                cur.staff = Some(staff).filter(|s| *s != b.home);
                Ok(())
            }
            m::Item::Transposition(_) => refuse(
                "front.transposition",
                "\\transposition: write sounding pitch; transposed display is an app setting",
            ),
            m::Item::Repeat(r) if r.kind == "tremolo" => self.tremolo(b, o, r, cur),
            m::Item::Repeat(_) => refuse("front.repeat", "repeats inside a bar; put \\repeat volta in the assemblies"),
            m::Item::BarRef(_) | m::Item::Ref(_) => {
                refuse("front.bar", "a variable reference inside a bar; write the music in the bar")
            }
            m::Item::Context(_)
            | m::Item::Lyrics(_)
            | m::Item::Lyricsto(_)
            | m::Item::Addlyrics(_)
            | m::Item::Mode(_) => refuse("front.bar", "contexts, lyrics and modes do not belong in a bar"),
            other => match self.attr(other, place)? {
                Some(mut a) => {
                    if let Attr::Clef(_, branch, before) = &mut a { *branch = cur.sub; *before = o.events.len(); }
                    o.attrs.push((cur.onset, a));
                    Ok(())
                }
                None => refuse("front.bar", "this item does not belong in a bar"),
            },
        }
    }

    fn polyphony(&mut self, b: &BarCtx, o: &mut Out, items: &[m::Item], cur: &mut Cur) -> Result<(), Error> {
        let refuse = |msg: &str| Err(Error::new("front.poly", msg.to_string()).at(b.place));
        if cur.sub != 0 {
            return refuse("<< \\\\ >> inside another << \\\\ >>; write all voices in one");
        }
        if cur.grace.is_some() {
            return refuse("<< >> inside grace notes");
        }
        beam_closed(cur, b.place)?;
        let items = non_comment(items);
        if !items.iter().any(|i| matches!(i, m::Item::VoiceSep(_))) {
            return refuse("<< >> in a bar without \\\\; write << { … } \\\\ { … } >>");
        }
        let branches: Vec<&[&m::Item]> = items.split(|i| matches!(i, m::Item::VoiceSep(_))).collect();
        if !(2..=4).contains(&branches.len()) {
            return refuse("<< \\\\ >> holds two to four voices");
        }
        // Each branch starts where the << starts; the bar continues after the longest one.
        let start = cur.onset;
        let mut end = start;
        for (k, branch) in branches.iter().enumerate() {
            let [x] = branch else {
                return refuse("each voice in << \\\\ >> is one { … } block");
            };
            let mut c = Cur { onset: start, sub: k as u8 + 1, ..*cur };
            match x {
                m::Item::Seq(g) => self.bar_items(b, o, &g.items, &mut c)?,
                one => self.bar_item(b, o, one, &mut c)?,
            }
            beam_closed(&c, b.place)?;
            end = end.max(c.onset);
        }
        cur.onset = end;
        Ok(())
    }

    /// `\repeat tremolo 4 { c'16 e'16 }`: each of the two notes shows the whole length and
    /// sounds for half of it (Gould, "Tremolos").
    /// With one note it is a single-note tremolo, the same as `c'4:16`.
    fn tremolo(&mut self, b: &BarCtx, o: &mut Out, r: &m::Repeat, cur: &mut Cur) -> Result<(), Error> {
        let place = b.place;
        let refuse = |msg: String| {
            Err(Error::new("front.tremolo", format!("{msg}; write \\repeat tremolo 4 {{ c'16 e'16 }} or c'4:16"))
                .at(place))
        };
        if cur.grace.is_some() {
            return refuse("a tremolo inside grace notes".into());
        }
        beam_closed(cur, place)?;
        let items: Vec<&m::Item> = match r.music.as_ref() {
            m::Item::Seq(g) => {
                g.items.iter().filter(|i| !matches!(i, m::Item::Comment(_) | m::Item::Barcheck(_))).collect()
            }
            one => vec![one],
        };
        let plain = |i: &&m::Item| match i {
            m::Item::Note(n) => n.tremolo.is_none(),
            m::Item::Chord(c) => c.tremolo.is_none(),
            _ => false,
        };
        if !(1..=2).contains(&items.len()) || !items.iter().all(plain) {
            return refuse("\\repeat tremolo holds one or two notes or chords without :n".into());
        }
        let Some(count) = r.count.filter(|c| (1..=1024).contains(c)) else {
            return refuse("\\repeat tremolo needs a count from 1 to 1024".into());
        };
        let mut parts = Vec::with_capacity(items.len());
        for it in &items {
            if matches!(beam_post(event_posts(it), place)?, Some(BeamMark::Start | BeamMark::End)) {
                return Err(Error::new("front.beam", "manual brackets do not belong inside \\repeat tremolo").at(place));
            }
            parts.push(self.sounding(place, it, b.drum)?);
        }
        let inner = written(parts[0].0, place)?;
        for (d, ..) in &parts {
            if d.scale.is_some() || written(d, place)? != inner || inner.dots != 0 || inner.base < 3 {
                return refuse("the tremolo notes share one undotted value of an eighth or shorter".into());
            }
        }
        let share = written_len(inner)?.mul(Q::new(i128::from(count), 1)?)?;
        let total = share.mul(Q::new(parts.len() as i128, 1)?)?;
        let Some(shown) = (-1..=7_i8)
            .flat_map(|base| (0..=3_u8).map(move |dots| Written { base, dots }))
            .find(|w| written_len(*w).is_ok_and(|l| l == total))
        else {
            return refuse(format!("the tremolo lasts {total} of a whole note, which no single note value shows"));
        };
        let value = 1_u32 << inner.base;
        let n = parts.len();
        let repeat = self.src.as_ref().and_then(|c| c.index.repeat_before(parts.first().and_then(|p| p.3.head)));
        for (k, (_, kind, mut marks, mut src)) in parts.into_iter().enumerate() {
            cur.next_beam = beam_post(event_posts(items[k]), place)?;
            let mark = match (n, k) {
                (1, _) => Mark::Tremolo { division: value },
                (_, k) => Mark::TremoloPair { division: value, start: k == 0 },
            };
            marks.insert(0, mark);
            src.marks.insert(0, repeat);
            push_event(b, o, cur, shown, share, kind, marks, src)?;
        }
        Ok(())
    }

    /// Duration, heads and marks of a note or chord (`it` is one of the two) on a drum staff
    /// (`drum`) or a pitched one. A `:n` tremolo comes first among the marks, then the drums'
    /// technique signs ([`drum_scripts`]), then the written post-events.
    fn sounding<'i>(
        &mut self,
        place: &str,
        it: &'i m::Item,
        drum: bool,
    ) -> Result<(&'i m::Duration, EventKind, Vec<Mark>, EventSrc), Error> {
        let refuse = |code: &'static str, msg: &str| Err(Error::new(code, msg.to_string()).at(place));
        let tremolo = |t: u32| Mark::Tremolo { division: t };
        let mut marks = Vec::new();
        let mut src = EventSrc::default();
        match it {
            m::Item::Note(n) => {
                marks.extend(n.tremolo.map(tremolo));
                src.head = self.head_of(n);
                if n.tremolo.is_some() {
                    src.marks.push(self.src.as_ref().and_then(|c| c.index.tremolo_colon(src.head, PostsAt::Event)));
                }
                let mut tie = None;
                let mut ps = self.post_src(src.head, PostsAt::Event);
                self.posts(place, n.post.as_deref().unwrap_or(&[]), PostsOn::Event, &mut marks, &mut tie, &mut ps)?;
                src.marks.extend(ps.marks);
                src.heads = vec![src.head];
                src.ties = vec![ps.tie];
                let sound = sound(n.pitch.as_ref(), n.drum.as_deref(), drum, place)?;
                let head = Head { sound, accidental: accidental(n.accidental), tie: tie.is_some(), tie_side: tie.unwrap_or(Side::Auto) };
                let added = drum_scripts(&[head], &mut marks);
                src.marks.splice(added.start..added.start, added.map(|_| None));
                Ok((&n.dur, EventKind::Chord(vec![head]), marks, src))
            }
            m::Item::Chord(c) => {
                if c.notes.is_empty() {
                    return refuse("front.chord", "an empty chord <>; write its notes");
                }
                marks.extend(c.tremolo.map(tremolo));
                if c.tremolo.is_some() {
                    let first = c.notes.first().and_then(|n| self.head_of(n));
                    src.marks.push(self.src.as_ref().and_then(|c| c.index.tremolo_colon(first, PostsAt::Chord)));
                }
                let mut heads = Vec::with_capacity(c.notes.len());
                for n in &c.notes {
                    if n.pre.as_ref().is_some_and(|x| !x.is_empty()) {
                        return refuse(
                            "front.verbatim",
                            "\\tweak or other commands inside a chord are not part of strict notation; remove them",
                        );
                    }
                    let mut tie = None;
                    let at = self.head_of(n);
                    let mut ps = self.post_src(at, PostsAt::Member);
                    let on = PostsOn::Member(heads.len() as u16);
                    self.posts(place, n.post.as_deref().unwrap_or(&[]), on, &mut marks, &mut tie, &mut ps)?;
                    src.marks.extend(ps.marks);
                    src.heads.push(at);
                    src.ties.push(ps.tie);
                    let sound = sound(n.pitch.as_ref(), n.drum.as_deref(), drum, place)?;
                    heads.push(Head { sound, accidental: accidental(n.accidental), tie: tie.is_some(), tie_side: tie.unwrap_or(Side::Auto) });
                }
                src.head = src.heads.first().copied().flatten();
                let mut tie = None;
                let mut ps = self.post_src(src.head, PostsAt::Chord);
                self.posts(place, c.post.as_deref().unwrap_or(&[]), PostsOn::Event, &mut marks, &mut tie, &mut ps)?;
                src.marks.extend(ps.marks);
                if let Some(side) = tie {
                    tie_chord(&mut heads, side);
                    src.ties.iter_mut().for_each(|t| *t = t.or(ps.tie));
                }
                let added = drum_scripts(&heads, &mut marks);
                src.marks.splice(added.start..added.start, added.map(|_| None));
                Ok((&c.dur, EventKind::Chord(heads), marks, src))
            }
            _ => refuse("front.bar", "expected a note or chord"),
        }
    }

    /// Marks and the tie of one post-event list standing on `on`; `src` gets the source position
    /// of each mark pushed and of the tie, when its `units` match the list.
    fn posts(
        &mut self,
        place: &str,
        posts: &[m::Post],
        on: PostsOn,
        marks: &mut Vec<Mark>,
        tie: &mut Option<Side>,
        src: &mut PostSrc,
    ) -> Result<(), Error> {
        let units = src.units.take().filter(|u| u.len() == posts.len());
        let refuse = |code: &'static str, msg: String| Err(Error::new(code, msg).at(place));
        let head = match on {
            PostsOn::Member(k) => Some(k),
            PostsOn::Event | PostsOn::Rest | PostsOn::Silent => None,
        };
        let drawn = on != PostsOn::Silent;
        // `\cresc`, `\dim`, `\decresc` arrive as hairpin values and become text spans.
        let spelled = |name: &str| Mark::TextSpan {
            kind: match name {
                "cresc" => TextSpanKind::Cresc,
                "dim" => TextSpanKind::Dim,
                _ => TextSpanKind::Decresc,
            },
        };
        for (j, p) in posts.iter().enumerate() {
            let before = marks.len();
            let at = units.as_ref().map(|u| u[j]);
            match p {
                m::Post::Tie { dir } => {
                    *tie = Some(side(*dir));
                    src.tie = at;
                }
                m::Post::Slur { value, dir } => {
                    if *value == m::SlurSide::Close && dir.is_some() {
                        return refuse("front.post", "put the forced slur side on its opening ( or \\(, not its closing sign".into());
                    }
                    marks.push(match value {
                        m::SlurSide::Open => Mark::SlurStart { side: side(*dir) },
                        m::SlurSide::Close => Mark::SlurEnd,
                    });
                }
                m::Post::PhrasingSlur { value, dir } => {
                    if *value == m::SlurSide::Close && dir.is_some() {
                        return refuse("front.post", "put the forced phrasing-slur side on its opening \\(, not its closing sign".into());
                    }
                    marks.push(match value {
                        m::SlurSide::Open => Mark::PhrasingStart { side: side(*dir) },
                        m::SlurSide::Close => Mark::PhrasingEnd,
                    });
                }
                m::Post::Beam { .. } if head.is_some() => {
                    return refuse("front.beam", "attach [ ] to the whole chord, after its duration".into())
                }
                m::Post::Beam { .. } => {}
                m::Post::Dynamic { dir: Some(_), .. } | m::Post::Hairpin { dir: Some(_), .. } => {
                    return refuse("front.post", "write dynamics and hairpins without ^ or _".into());
                }
                m::Post::Dynamic { value, .. } => {
                    if !crate::layout::marks::dynamic_names().contains(&value.as_str()) {
                        return refuse("front.post", format!("\\{value} is not engraved; write one of the dynamics of Ariolos notation"));
                    }
                    marks.push(Mark::Dynamic(value.clone()));
                }
                m::Post::Hairpin { value, .. } => match value.as_str() {
                    "cresc" | "dim" | "decresc" => marks.push(spelled(value)),
                    v => {
                        marks.push(match v {
                            "<" | "cr" => Mark::HairpinStart { crescendo: true },
                            ">" | "decr" => Mark::HairpinStart { crescendo: false },
                            // LilyPond reads each of the five end words as `\!`.
                            "!" | "endcr" | "enddecr" | "endcresc" | "enddim" | "enddecresc" => Mark::HairpinEnd,
                            other => {
                                return refuse(
                                    "front.post",
                                    format!("\\{other} is not supported; write \\< \\> or \\!"),
                                )
                            }
                        });
                    }
                },
                m::Post::Articulation { name, dir } if is_script(name) => {
                    marks.push(Mark::Articulation { name: name.clone(), side: side(*dir) })
                }
                m::Post::Articulation { name, .. } => {
                    return refuse("front.post", format!("\\{name} is not engraved; remove it or write one of the scripts of Ariolos notation"))
                }
                m::Post::Command { name, dir } => match name.as_str() {
                    "sustainOn" => marks.push(Mark::SustainOn),
                    "sustainOff" => marks.push(Mark::SustainOff),
                    "arpeggio" => marks.push(Mark::Arpeggio),
                    "startTrillSpan" | "stopTrillSpan" if matches!(on, PostsOn::Silent | PostsOn::Rest) || head.is_some() =>
                        return refuse("front.post", format!("attach \\{name} to a whole note or chord")),
                    "startTrillSpan" => marks.push(Mark::TrillStart { side: side(*dir) }),
                    "stopTrillSpan" => marks.push(Mark::TrillEnd),
                    "glissando" if on == PostsOn::Event => marks.push(Mark::Glissando),
                    "glissando" => return refuse("music.spanner", "write \\glissando after a single note".into()),
                    "repeatTie" | "laissezVibrer" if matches!(on, PostsOn::Silent | PostsOn::Rest) =>
                        return refuse("front.post", format!("attach \\{name} to a note or chord")),
                    "repeatTie" => marks.push(Mark::RepeatTie { side: side(*dir), head }),
                    "laissezVibrer" => marks.push(Mark::LaissezVibrer { side: side(*dir), head }),
                    n if is_script(n) => {
                        marks.push(Mark::Articulation { name: n.to_string(), side: side(*dir) })
                    }
                    "noBeam" if head.is_some() => return refuse("front.beam", "attach \\noBeam to the whole chord, after its duration".into()),
                    "noBeam" => {}
                    "cresc" | "dim" | "decresc" if dir.is_some() =>
                        return refuse("front.post", "write a crescendo or diminuendo without ^ or _".into()),
                    "cresc" | "dim" | "decresc" => marks.push(spelled(name)),
                    other => return refuse("front.post", format!("\\{other} is not engraved yet; remove it")),
                },
                m::Post::Fingering { value, dir } => match value {
                    m::FingeringValue::Number(n) if drawn && (0..=9).contains(n) => {
                        marks.push(Mark::Fingering { fingers: vec![*n as u8], side: side(*dir), head })
                    }
                    _ => return refuse("front.fingering", format!("this fingering is not drawn; {FINGERING_FORMS}")),
                },
                m::Post::StringNumber { .. } => {
                    return refuse("front.post", "string numbers (\\1) are not engraved yet; remove them".into())
                }
                m::Post::Text { text, dir } => marks.push(Mark::Text {
                    runs: vec![TextRun { text: text.clone(), style: TextStyle::Regular }],
                    side: side(*dir),
                }),
                m::Post::Markup { lily, dir } => match markup_text(lily) {
                    Some(runs) => marks.push(Mark::Text { runs, side: side(*dir) }),
                    None => {
                        return refuse(
                            "front.markup",
                            format!("{lily} is not supported; write ^\"text\" or _\\markup {{ \\italic \"dolce\" }}"),
                        )
                    }
                },
                m::Post::Verbatim { lily } => match finger_post(lily).filter(|_| drawn) {
                    Some(f) => marks.push(Mark::Fingering { fingers: f.fingers, side: side(f.dir), head }),
                    None if is_finger_function(lily) => {
                        return refuse("front.verbatim", format!("{lily} is not drawn; {FINGERING_FORMS}, or remove it"))
                    }
                    None => return refuse("front.verbatim", format!("{lily} is not part of strict notation; remove it")),
                },
            }
            src.marks.resize(src.marks.len() + (marks.len() - before), at);
        }
        Ok(())
    }

}

/// The repeats of the first assembly (every assembly has the same, [`Front::measures`]) in
/// measure indices, which are its entry indices. Endings are numbered as LilyPond numbers
/// them: with `n` passes and `k` endings, the first is played on passes 1 to `n - k + 1`, each
/// later one on one pass.
fn repeats(plan: &Plan) -> Vec<ir::Repeat> {
    plan.repeats
        .iter()
        .map(|r| {
            let k = r.endings.len() as u32;
            let shared = r.times.saturating_sub(k) + 1;
            let endings = r
                .endings
                .iter()
                .enumerate()
                .map(|(i, &(first, last))| {
                    let passes = if i == 0 { (1..=shared).collect() } else { vec![shared + i as u32] };
                    ir::Ending { first, last, passes }
                })
                .collect();
            ir::Repeat { first: r.first, body_last: r.body_last, times: r.times, endings }
        })
        .collect()
}

/// The music of a `\new` context or of `\lyricsto` without `{ }` around a single item.
fn unwrap_single(it: &m::Item) -> &m::Item {
    match it {
        m::Item::Seq(g) | m::Item::Sim(g) => match non_comment(&g.items).as_slice() {
            [x] => unwrap_single(x),
            _ => it,
        },
        _ => it,
    }
}

/// A plain verse label, including the optional Lyrics context prefix.
fn stanza_text(lily: &str) -> Option<String> {
    use ariolos_lex::Kind;
    let tokens: Vec<_> = ariolos_lex::tokenize(lily).into_iter().filter(|t| !t.kind.is_comment()).collect();
    if tokens.first()?.text != "\\set" {
        return None;
    }
    let eq = tokens.iter().position(|t| t.kind == Kind::Equals)?;
    let name: String = tokens[1..eq].iter().map(|t| t.text.as_str()).collect();
    if !matches!(name.as_str(), "stanza" | "Lyrics.stanza") || tokens.len() != eq + 2 {
        return None;
    }
    unquote(&tokens[eq + 1].text)
}

/// The verse's melisma switch, with an optional Lyrics context prefix.
fn ignore_melismata_setting(lily: &str) -> Option<bool> {
    use ariolos_lex::Kind;
    let tokens: Vec<_> = ariolos_lex::tokenize(lily).into_iter().filter(|t| !t.kind.is_comment()).collect();
    let property = |end: usize| {
        let name: String = tokens[1..end].iter().map(|t| t.text.as_str()).collect();
        matches!(name.as_str(), "ignoreMelismata" | "Lyrics.ignoreMelismata")
    };
    match tokens.first()?.text.as_str() {
        "\\set" => {
            let eq = tokens.iter().position(|t| t.kind == Kind::Equals)?;
            if !property(eq) || tokens.len() != eq + 2 {
                return None;
            }
            match tokens[eq + 1].text.as_str() {
                "##t" => Some(true),
                "##f" => Some(false),
                _ => None,
            }
        }
        "\\unset" if property(tokens.len()) => Some(false),
        _ => None,
    }
}

/// An item of a verse after reading.
#[derive(Debug, Clone, PartialEq)]
enum LyricItem {
    Text { text: String, hyphen: bool, extender: bool, stanza: Option<String> },
    /// `_`: a sung note without a syllable.
    Skip,
    /// A verse setting read with the next assigned syllable (or skip).
    IgnoreMelismata(bool),
}

/// A note of a sung voice: where it is, and whether it starts a syllable (`onset`) or
/// continues one (a tie, slur or manual beam after its first note).
#[derive(Debug, Clone, Copy)]
struct SungNote {
    at: EventRef,
    onset: bool,
}

/// The notes of `voice` in time order, as LilyPond's `\lyricsto` sees them: rests, spacers and
/// grace notes are left out; a note continues the syllable before it while a tie into it or a
/// slur over it is open (`tieMelismaBusy`, `slurMelismaBusy`), or `beam_holds` is set by a
/// manual beam opened with automatic beaming off. Rests and spacers end a tie but not a slur.
fn sung_notes(measures: &[ir::Measure], voice: usize) -> Result<Vec<SungNote>, Error> {
    let mut out = Vec::new();
    let mut tied = false;
    let mut slur = 0i32;
    for (k, m) in measures.iter().enumerate() {
        let Some(slot) = m.voices.iter().position(|vm| vm.voice == voice) else { continue };
        let vm = &m.voices[slot];
        if vm.events.iter().any(|e| e.sub > 0) {
            return Err(Error::new(
                "front.lyrics",
                format!("bar {} of the sung voice splits into << \\\\ >> voices; lyrics follow one voice", m.label),
            ));
        }
        for (i, e) in vm.events.iter().enumerate() {
            if e.grace.is_some() {
                continue;
            }
            match &e.kind {
                EventKind::Chord(heads) => {
                    let cont = tied || slur > 0 || e.beam_holds;
                    out.push(SungNote { at: EventRef { measure: k, voice: slot, event: i }, onset: !cont });
                    tied = heads.iter().any(|h| h.tie);
                    for mk in &e.marks {
                        match mk {
                            Mark::SlurStart { .. } => slur += 1,
                            Mark::SlurEnd => slur = (slur - 1).max(0),
                            _ => {}
                        }
                    }
                }
                EventKind::Rest | EventKind::MeasureRest | EventKind::Spacer => tied = false,
            }
        }
    }
    Ok(out)
}

/// Positions of the first `n` syllables of a verse from its tokens, when the tokens hold as many
/// syllables as the verse (`texts`); else none.
fn syllable_srcs(tokens: Option<Vec<(LyricTok, usize)>>, texts: usize, syllables: &[Syllable]) -> Vec<SyllableSrc> {
    let mut out = vec![SyllableSrc::default(); syllables.len()];
    let Some(tokens) = tokens else { return out };
    if tokens.iter().filter(|(k, _)| *k == LyricTok::Text).count() != texts {
        return out;
    }
    let mut k: Option<usize> = None;
    let mut stanza = None;
    for (kind, at) in tokens {
        match kind {
            LyricTok::Text => k = Some(k.map_or(0, |k| k + 1)),
            LyricTok::Stanza => {
                stanza = Some(at);
                continue;
            }
            LyricTok::Skip => {}
            LyricTok::Hyphen | LyricTok::Extender => {
                if let Some(s) = k.and_then(|k| out.get_mut(k)) {
                    let slot = if kind == LyricTok::Hyphen { &mut s.hyphen } else { &mut s.extender };
                    slot.get_or_insert(at);
                }
                continue;
            }
        }
        if let (LyricTok::Text, Some(s)) = (kind, k.and_then(|k| out.get_mut(k))) {
            s.text = Some(at);
            if k.is_some_and(|k| syllables[k].stanza.is_some()) {
                s.stanza = stanza.take();
            }
        }
    }
    out
}

/// The last item of a group is a note, chord, rest or spacer, possibly inside nested `{ }` or
/// `\tuplet`.
fn ends_in_event(items: &[m::Item]) -> bool {
    match items.iter().rev().find(|i| !matches!(i, m::Item::Comment(_) | m::Item::Barcheck(_))) {
        Some(m::Item::Note(_) | m::Item::Chord(_) | m::Item::Rest(_) | m::Item::Skip(_) | m::Item::Mrest(_)) => true,
        Some(m::Item::Tuplet(t)) => ends_in_event(&t.items),
        Some(m::Item::Seq(g)) => ends_in_event(&g.items),
        _ => false,
    }
}

/// Appends an event of written length `wr` (tuplet scaling from `cur`).
#[allow(clippy::too_many_arguments)]
fn event_posts(it: &m::Item) -> &[m::Post] {
    match it {
        m::Item::Note(n) => n.post.as_deref().unwrap_or(&[]),
        m::Item::Chord(c) => c.post.as_deref().unwrap_or(&[]),
        _ => &[],
    }
}

fn beam_post(posts: &[m::Post], place: &str) -> Result<Option<BeamMark>, Error> {
    let mut mark = None;
    for p in posts {
        let next = match p {
            m::Post::Beam { value: m::BeamSide::Open } => BeamMark::Start,
            m::Post::Beam { value: m::BeamSide::Close } => BeamMark::End,
            m::Post::Command { name, .. } if name == "noBeam" => BeamMark::Off,
            _ => continue,
        };
        if mark.replace(next).is_some() {
            return Err(Error::new("front.beam", "write only one of [, ] or \\noBeam on each note").at(place));
        }
    }
    Ok(mark)
}

fn beam_closed(cur: &Cur, place: &str) -> Result<(), Error> {
    if cur.beam_open.is_some() {
        Err(Error::new("front.beam", "close the manual beam with ] inside the same bar, voice branch and grace block").at(place))
    } else {
        Ok(())
    }
}

/// The opening note captures the lyrics behaviour. A later auto-beam toggle does not
/// change that group; the closing note still continues the syllable.
fn apply_beam(place: &str, cur: &mut Cur, event: &mut Event, mark: Option<BeamMark>) -> Result<(), Error> {
    let fail = |msg: &str| Error::new("front.beam", msg.to_string()).at(place);
    if mark.is_some() && cur.last_beam_explicit {
        return Err(fail("write only one of [, ] or \\noBeam on each note"));
    }
    let short_note = matches!(&event.kind, EventKind::Chord(h) if !h.is_empty()) && event.written.base >= 3;
    if (cur.beam_open.is_some() || matches!(mark, Some(BeamMark::Start | BeamMark::End))) && !short_note {
        return Err(fail("a manual beam contains only notes or chords of an eighth or shorter"));
    }
    event.beam_holds = event.grace.is_none() && cur.beam_open.unwrap_or(false);
    match mark {
        Some(BeamMark::Start) => {
            if cur.beam_open.is_some() {
                return Err(fail("a manual beam is already open; close it with ] before another ["));
            }
            cur.beam_open = Some(!cur.auto_beam);
        }
        Some(BeamMark::End) => {
            cur.beam_open.take().ok_or_else(|| fail("a closing ] needs an earlier [ in the same bar and voice"))?;
        }
        Some(BeamMark::Off) if cur.beam_open.is_some() => {
            return Err(fail("\\noBeam cannot stand inside a manual beam"));
        }
        _ => {}
    }
    event.beam = mark.or_else(|| (short_note && !cur.auto_beam && cur.beam_open.is_none()).then_some(BeamMark::Off));
    cur.last_beam_explicit = mark.is_some();
    Ok(())
}

fn push_written(
    b: &BarCtx,
    o: &mut Out,
    cur: &mut Cur,
    wr: Written,
    kind: EventKind,
    marks: Vec<Mark>,
    src: EventSrc,
) -> Result<(), Error> {
    push_event(b, o, cur, wr, written_len(wr)?, kind, marks, src)
}

/// Appends an event of unscaled length `len` and advances the cursor; grace notes take no time.
#[allow(clippy::too_many_arguments)]
fn push_event(
    b: &BarCtx,
    o: &mut Out,
    cur: &mut Cur,
    wr: Written,
    len: Q,
    kind: EventKind,
    marks: Vec<Mark>,
    src: EventSrc,
) -> Result<(), Error> {
    let dur = if cur.grace.is_some() { Q::ZERO } else { len.mul(cur.scale)? };
    let mut event = Event {
        onset: cur.onset.frac(),
        grace_before: if cur.grace.is_some() { len.mul(cur.scale)?.frac() } else { Frac::ZERO },
        dur: dur.frac(),
        written: wr,
        kind,
        rest_at: None,
        staff: cur.staff,
        sub: cur.sub,
        grace: cur.grace,
        marks,
        beam: None,
        beam_holds: false,
        part_label: None,
        src: SrcRef { stream: b.stream.to_string(), label: b.label, index: o.index },
    };
    let beam = cur.next_beam.take();
    cur.last_beam_explicit = false;
    apply_beam(b.place, cur, &mut event, beam)?;
    o.events.push(event);
    o.srcs.push(src);
    o.index += 1;
    cur.onset = cur.onset.add(dur)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markup_forms() {
        let runs = |lily: &str| markup_text(lily).map(|r| r.into_iter().map(|r| (r.text, r.style)).collect::<Vec<_>>());
        let one = |t: &str, s: TextStyle| Some(vec![(t.to_string(), s)]);
        use TextStyle::{Bold, BoldItalic, Italic, Regular};
        assert_eq!(runs("\\markup { \\italic \"dolce\" }"), one("dolce", Italic));
        assert_eq!(runs("\\markup{ \\italic \"sempre p\" }"), one("sempre p", Italic));
        assert_eq!(runs("\\markup \\italic \"m.s.\""), one("m.s.", Italic));
        assert_eq!(runs("\\markup { \"plain\" }"), one("plain", Regular));
        assert_eq!(runs("\\markup plain"), one("plain", Regular));
        assert_eq!(runs("\\markup { poco a poco }"), one("poco a poco", Regular));
        assert_eq!(runs("\\markup { \\bold \"Refrain\" }"), one("Refrain", Bold));
        assert_eq!(runs("\\markup \\bold \\italic \"x\""), one("x", BoldItalic));
        assert_eq!(runs("\\markup { \\italic \\bold { a b } }"), one("a b", BoldItalic));
        assert_eq!(runs("\\markup { \\italic \\italic x }"), one("x", Italic));
        // Comments print nothing; a `%` inside a word is text.
        assert_eq!(runs("\\markup { \\bold%{ x %} \"a\" }"), one("a", Bold));
        assert_eq!(runs("\\markup { a %{ b } %} c }"), one("a c", Regular));
        assert_eq!(runs("\\markup { a % b }\n c }"), one("a c", Regular));
        assert_eq!(runs("\\markup { 100% }"), one("100%", Regular));
        assert_eq!(runs("\\markup { a %{ b }"), None);
        // A style takes the next item only; neighbouring items of one style join.
        assert_eq!(
            runs("\\markup { \\italic \"a\" \"b\" c }"),
            Some(vec![("a".into(), Italic), ("b c".into(), Regular)])
        );
        assert_eq!(runs("\\markup { \\italic a \\italic b }"), one("a b", Italic));
        assert_eq!(
            runs("\\markup { \\bold { Solo \\italic dolce } e }"),
            Some(vec![("Solo".into(), Bold), ("dolce".into(), BoldItalic), ("e".into(), Regular)])
        );
        assert_eq!(runs("\\markup \\line { \\bold a b }"), Some(vec![("a".into(), Bold), ("b".into(), Regular)]));
        assert_eq!(runs("\\markup { \\italic \\line { molto { espr. } } }"), one("molto espr.", Italic));
        // An empty string is no item: the text still starts at its note.
        assert_eq!(runs("\\markup { \\italic \"\" \"x\" }"), one("x", Regular));
        assert_eq!(runs("\\markup { \\bold \"\" \"Solo\" }"), one("Solo", Regular));
        assert_eq!(runs("\\markup { \\italic { \"x\" \"\" } }"), one("x", Italic));
        assert_eq!(runs("\\markup { \"a\" \\italic \"\" \"b\" }"), one("a b", Regular));
        // Without braces `\markup` takes one item.
        assert_eq!(runs("\\markup \"a\" \"b\""), None);
        assert_eq!(runs("\\markup \\italic a b"), None);
        for refused in [
            "\\markup { \\column { \"I\" } }",
            "\\markup { \\small \"x\" }",
            "\\markup \\line \"x\"",
            "\\markup { \\italic }",
            "\\markup { \"x\" } }",
            "\\markup { { \"x\" }",
            "\\markup { }",
            "\\markup { \"\" }",
            "\\markup { \\italic \"\" }",
            "\\markup { \\italic \"\" \" \" }",
            "\\markup",
        ] {
            assert_eq!(runs(refused), None, "{refused}");
        }
    }

    #[test]
    fn rational_and_written_lengths() {
        assert_eq!(written_len(Written { base: 2, dots: 1 }).unwrap(), Q::new(3, 8).unwrap());
        assert_eq!(written_len(Written { base: -1, dots: 0 }).unwrap(), Q::new(2, 1).unwrap());
        assert_eq!(Q::new(1, 3).unwrap().add(Q::new(1, 6).unwrap()).unwrap().to_string(), "1/2");
        assert!(Q::new(1, 3).unwrap() < Q::new(1, 2).unwrap());
    }

    #[test]
    fn time_signatures() {
        assert_eq!(time_sig("", "3/4"), Some(TimeSig { groups: vec![3], den: 4 }));
        assert_eq!(time_sig("2,2,3", "7/8"), Some(TimeSig { groups: vec![2, 2, 3], den: 8 }));
        assert_eq!(time_sig("2,2", "7/8"), None);
        assert_eq!(time_sig("", "3/3"), None);
    }

    #[test]
    fn unquoting() {
        assert_eq!(unquote("\"Esc \\\"q\\\" x\""), Some("Esc \"q\" x".into()));
        assert_eq!(unquote("##f"), None);
        assert_eq!(unquote("\\markup { \\bold \"Y\" }"), None);
    }

    fn unique(names: &[&str]) -> bool {
        names.iter().collect::<HashSet<_>>().len() == names.len()
    }

    fn key_of(step: m::Step, halves: i8, mode: &str) -> m::Key {
        let alter = m::Alter::from_halves(halves).unwrap();
        m::Key { tonic: m::Pitch { step, alter, octave: None }, mode: mode.into() }
    }

    #[test]
    fn exported_lists_are_what_the_front_reads() {
        assert!(unique(clef_names()) && clef_names().iter().all(|n| clef(n, "").is_ok()));
        assert!(clef("treble^15", "").is_err());
        assert!(unique(layout_names()) && layout_names().iter().all(|n| is_layout_only(n)));
        // The names the gate lets through as layout only are skipped here too.
        for n in ["tiny", "teeny", "small", "normalsize", "large", "huge", "showStaffSwitch", "hideStaffSwitch"] {
            assert!(is_layout_only(n), "{n}");
        }
        for n in ["dotsUp", "dotsDown", "dotsNeutral", "textSpannerUp", "textSpannerDown", "textSpannerNeutral"] {
            assert!(is_layout_only(n), "{n}");
        }
        assert!(!is_layout_only("arpeggioUp"));
        assert!(unique(drum_names()) && drum_names().iter().all(|n| Drum::from_name(n).is_some()));
        assert_eq!(drum_names().len(), 2 * Drum::ALL.len());
        assert!(unique(mode_names()));
        for mode in mode_names() {
            let k = key_of(m::Step::C, 0, mode);
            assert_eq!(key(&k, "").ok().map(|s| i32::from(s.fifths)), key_fifths(&k), "{mode}");
        }
        assert!(key(&key_of(m::Step::C, 0, "blues"), "").is_err());
        // The scripts it reads are the ones drawn; `\sforzato` is no LilyPond script.
        assert!(crate::script_names().iter().all(|n| is_script(n)));
        for n in ["sforzato", "lheel", "ictus", "bachschleifer"] {
            assert!(!is_script(n), "{n}");
        }
    }

    #[test]
    fn key_fifths_counts_as_the_front_does() {
        assert_eq!(key_fifths(&key_of(m::Step::D, 0, "dorian")), Some(0));
        assert_eq!(key_fifths(&key_of(m::Step::C, 2, "major")), Some(7));
        assert_eq!(key_fifths(&key_of(m::Step::G, 2, "major")), Some(8));
        assert_eq!(key_fifths(&key_of(m::Step::F, -2, "minor")), Some(-11));
        assert!(key(&key_of(m::Step::G, 2, "major"), "").is_err());
        assert_eq!(key_fifths(&key_of(m::Step::C, 1, "major")), None);
        assert_eq!(key_fifths(&key_of(m::Step::C, 0, "blues")), None);
    }

    #[test]
    fn drum_bars_read_as_the_front_reads_them() {
        let piece = |bar: &str| {
            format!(
                "\\version \"2.26.0\"\n\\language \"english\"\n\\header {{ title = \"D\" tagline = ##f }}\n\
                 dr.1 = {bar}\ndrumsPart = {{ \\time 4/4 \\dr.1 | }}\n\
                 \\score {{ \\new DrumStaff \\drumsPart \\layout {{}} \\midi {{}} }}\n"
            )
        };
        let two = "\\drummode { << { hh8 hh8 hh8 hh8 hh8 hh8 hh8 hh8 } \\\\ { bd4 sn4 bd4 sn4 } >> }";
        let nested = "\\drummode { << { << { hh4 } \\\\ { cymc4 } >> hh2. } \\\\ { bd4 sn4 bd4 sn4 } >> }";
        assert!(drum_bar_readable(two) && build(&piece(two)).is_ok());
        assert!(!drum_bar_readable(nested));
        assert_eq!(build(&piece(nested)).map(|_| ()).map_err(|e| e.code), Err("front.text_only"));
        assert!(!drum_bar_readable("<< { c'4 } \\\\ { e4 } >>"));
    }
}
