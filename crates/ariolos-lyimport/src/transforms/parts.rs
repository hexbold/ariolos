//! T8, parts: names and instruments into `\with`, lyrics into lyric variables.
//!
//! - `\set Staff.instrumentName`, `shortInstrumentName` and `midiInstrument` at the start of a
//!   staff (first in its `\score` music, or before the first bar reference of an assembly it
//!   shows) move into the staff's `\with`, where LilyPond reads the same initial value.
//! - Keyboard (`PianoStaff`, `GrandStaff`): the inner staves' `midiInstrument` moves to the
//!   keyboard when every inner staff plays the same one (LilyPond's MIDI reads it there for
//!   the staves inside; a staff without one plays `"acoustic grand"`, the default); names on
//!   one inner staff move to the keyboard when it has none (`ly.piano_name`: LilyPond printed
//!   it beside that staff, now it stands at the brace).
//! - A pitched part without `midiInstrument` gets `"acoustic grand"`: LilyPond's default
//!   program, so the program stays the same. LilyPond's instrument equalizer reads the
//!   nearest `instrumentName` (the staff's, else the keyboard's, else that of a group's
//!   `\with` around it) when no `midiInstrument` is set: when that is one of its names
//!   (`"flute"`, `"violin"`, ... exactly so), LilyPond's velocities of the part move, ours do
//!   not (`ly.midi_equalizer` besides; not for a name only the printed one of a printed and a
//!   played `\score` had, which LilyPond's MIDI never read). On a `DrumStaff` every `midiInstrument` goes: the
//!   default kit's names (`"drums"`, `"standard kit"`, `"standard drums"`, `ly.drums_midi`)
//!   as the default; another of LilyPond's kits (`"room kit"`, `"jazz kit"`, ...: the
//!   values of `OTHER_KIT_NAMES`, exactly so), which LilyPond plays on the drum channel, becomes
//!   the standard kit our tools play (`ly.drums_kit`); any other name too (`ly.drums_midi`; also a
//!   kit name in other case, `"Room Kit"`, which LilyPond plays melodically): our tools play
//!   every drum staff with its kit on the drum channel, LilyPond plays one that names another
//!   instrument on a melodic channel (as a piano, for a name it does not know), so the result
//!   plays in LilyPond as our tools play it. A pitched staff or keyboard that names
//!   a kit is refused (`inst.gm`): LilyPond plays its notes as drums. A kit name in other
//!   case LilyPond plays as that kit's program on a melodic channel: `"Drums"` (program 0) is
//!   the piano (`ly.midi_unknown`), another (`"Room Kit"`, a celesta) is refused (`inst.gm`).
//! - A pitched part's `midiInstrument` that is no exact General MIDI name: one that differs
//!   only in case is lowercased (`ly.midi_name`: LilyPond plays `"Violin"` as `"violin"`; its
//!   instrument equalizer reads only the lowercase name, so LilyPond's velocities of that part
//!   may move, ours do not). A name LilyPond does not know becomes `"acoustic grand"`, the
//!   piano LilyPond and our tools play for it (`ly.midi_unknown`), unless it names one of
//!   LilyPond's drums (`"bass drum"`, `"snare drum"`, `"crash cymbals"`:
//!   `ariolos_musicxml::instrument_drum`) and the staff shows one assembly whose notes all have
//!   one pitch: then the staff becomes a `DrumStaff` of that drum (`ly.drum_part`). Its bars
//!   become `\drummode` bars with the drum for every note, its `\clef` and `\key` go (also
//!   from its assembly), its `midiInstrument` goes; the meaning check lets that part be drums
//!   and its notes that drum, keeping their rhythm, articulations and dynamics.
//! - Lyrics: inline lyrics (`\new Lyrics \lyricsto "mel" { Eve -- ning … }`) become a lyric
//!   variable (`melWords = \lyricmode { … }`) that the `\lyricsto` refers to; it goes before
//!   the first assembly and the comments directly above it. `music \addlyrics L` after a staff
//!   of one voice (one assembly, or one `\new Voice`) names that voice (after its assembly)
//!   and becomes `\new Lyrics \lyricsto "voice" L` after the staff, as LilyPond reads it
//!   (`ly.addlyrics`; inline syllables become a lyric variable, `ly.lyrics`). A variable that
//!   only names a lyric variable (`altoWords = \sopranoWords`) is replaced by that variable
//!   where the `\score` uses it (`ly.lyrics_alias`); `file` then drops it, comments kept.
//!
//! Report: `ly.with` (details the property moved into a `\with`), `ly.piano_name` (details the
//! property), `ly.midi_default` (details
//! the stream of the part given `"acoustic grand"`), `ly.midi_equalizer`, `ly.midi_name`,
//! `ly.midi_unknown`, `ly.drums_midi`, `ly.drums_kit` (details the streams), `ly.drum_part` (bars, details the streams and the
//! drum), `ly.lyrics` (details the new variable), `ly.addlyrics` (details the voice),
//! `ly.lyrics_alias` (details the alias).
//! Refusals: `piano.midi` (inner staves with different instruments), `piano.name` (names on
//! the keyboard and an inner staff, or on two inner staves), `part.conflict` (a staff whose
//! `\with` and `\set` give different values), `part.markup` (a name or instrument that is not
//! a plain string), `staff.kind` (a `TabStaff` or an ancient-notation staff: not in strict
//! notation, and LilyPond's default instrument there is not `"acoustic grand"`), `inst.gm` (a
//! pitched staff or keyboard that names a drum kit),
//! `set.midpiece` (one of these properties set later than the start, or for another context),
//! `lyrics.inline` (inline lyrics this transform cannot read, and a `Lyrics` context without
//! `\lyricsto`, timed by its syllables' durations), `lyrics.addlyrics` (`\addlyrics` after
//! music of several voices, also a staff whose assembly has a bar of `<< \\ >>` voices, or no
//! staff: LilyPond chooses the voice).

use std::collections::{HashMap, HashSet};

use ariolos_score::model::{
    Bar, BlockAssign, BlockItem, Context, ContextKeyword, DrumMode, Group, Item, LyricsKeyword,
    Pitch, ScoreEntry, Step, Top, TopAssign,
};
use ariolos_score::printer::quote;

use crate::ir::Doc;
use crate::report::{DrumPart, Issue};
use crate::transforms::file::string_text;
use crate::transforms::tree::{is_assembly, score_block_mut, walk};
use crate::transforms::visit::{self, Place};
use crate::LyError;

/// The `\with` properties of a part, in the order they are written.
const PROPS: [&str; 3] = ["instrumentName", "shortInstrumentName", "midiInstrument"];

/// LilyPond's default `midiInstrument` (of `Staff`, `RhythmicStaff` and the keyboards).
const DEFAULT_MIDI: &str = "acoustic grand";

/// A drum kit a `midiInstrument` value names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kit {
    /// The kit a drum staff plays without `midiInstrument`.
    Standard,
    Other,
}

/// The `midiInstrument` values LilyPond reads as the standard drum kit.
const STANDARD_KIT_NAMES: &[&str] = &["drums", "standard drums", "standard kit"];

/// The `midiInstrument` values LilyPond reads as another drum kit.
const OTHER_KIT_NAMES: &[&str] = &[
    "brush drums",
    "brush kit",
    "classical drums",
    "cm-64 drums",
    "cm-64 kit",
    "electronic drums",
    "electronic kit",
    "jazz drums",
    "jazz kit",
    "mt-32 drums",
    "mt-32 kit",
    "orchestra drums",
    "orchestra kit",
    "power drums",
    "power kit",
    "rock drums",
    "room drums",
    "room kit",
    "sfx drums",
    "sfx kit",
    "tr-808 drums",
    "tr-808 kit",
];

/// The kit `name` names as written. LilyPond compares the value exactly (the names are
/// lowercase) and plays a staff that names a kit on the drum channel, whatever the staff.
fn kit(name: &str) -> Option<Kit> {
    if STANDARD_KIT_NAMES.contains(&name) {
        Some(Kit::Standard)
    } else if OTHER_KIT_NAMES.contains(&name) {
        Some(Kit::Other)
    } else {
        None
    }
}

/// The kit `name` names in other case (`"Drums"`, `"Room Kit"`). LilyPond reads such a value
/// as no kit: it plays the kit's number as a program on a melodic channel, which is the piano
/// (program 0) for the standard kit and another instrument for every other kit.
fn kit_in_other_case(name: &str) -> Option<Kit> {
    let lower = name.to_ascii_lowercase();
    if lower == name {
        None
    } else {
        kit(&lower)
    }
}

/// The `instrumentName` values LilyPond's default instrument equalizer knows. For a staff
/// without `midiInstrument` LilyPond looks the staff's name up as written and, for one of
/// these, scales the velocities of that part. The import only recognises the names, for the
/// `ly.midi_equalizer` notice; it reads and applies no volume range.
const EQUALIZER_NAMES: &[&str] = &[
    "bassoon",
    "cello",
    "clarinet",
    "contrabass",
    "flute",
    "french horn",
    "oboe",
    "timpani",
    "trumpet",
    "viola",
    "violin",
];

/// How a pitched part's `midiInstrument` is written in strict notation: as it is (an exact
/// General MIDI name), lowercased (`"Violin"`, which LilyPond plays as `"violin"`), or as
/// `"acoustic grand"` (a name LilyPond does not know: it plays a piano and warns).
enum Gm {
    Exact,
    Lower(String),
    Unknown,
}

fn gm(name: &str) -> Gm {
    match ariolos_musicxml::gm_name(name) {
        Some(lower) if lower == name => Gm::Exact,
        Some(lower) => Gm::Lower(lower),
        None => Gm::Unknown,
    }
}

/// A pitched staff that plays one drum (`ly.drum_part`): the assemblies it shows, their
/// streams, the drum, the MIDI key of the pitch its notes had.
struct DrumPlan {
    assemblies: Vec<String>,
    streams: Vec<String>,
    drum: &'static str,
    key: u8,
}

/// The MIDI key of a pitch (`c'` is 60).
fn midi_key(p: &Pitch) -> Option<u8> {
    let step: i32 = match p.step {
        Step::C => 0,
        Step::D => 2,
        Step::E => 4,
        Step::F => 5,
        Step::G => 7,
        Step::A => 9,
        Step::B => 11,
    };
    let halves = i32::from(p.alter.halves());
    if halves % 2 != 0 {
        return None;
    }
    let octave = i32::from(p.octave.unwrap_or(3));
    u8::try_from(12 * (octave + 1) + step + halves / 2)
        .ok()
        .filter(|k| *k < 128)
}

/// The one pitch of every note in `items` (with what it holds), when they are only notes of
/// that pitch, rests without a position, spacers, groups, tuplets, grace notes and commands
/// a drum staff takes or drops (`\clef`, `\key`); `Err` for anything else.
fn one_pitch(items: &[Item], found: &mut Option<Pitch>) -> Result<(), ()> {
    for it in items {
        match it {
            Item::Note(n) => match (&n.pitch, &n.drum) {
                (Some(p), None) if found.as_ref().is_none_or(|f| f == p) => {
                    *found = Some(*p);
                }
                _ => return Err(()),
            },
            Item::Rest(r) if r.position.is_none() => {}
            Item::Mrest(_) | Item::Skip(_) => {}
            Item::Seq(g) | Item::Sim(g) => one_pitch(&g.items, found)?,
            Item::Tuplet(t) => one_pitch(&t.items, found)?,
            Item::Grace(g) => one_pitch(&g.items, found)?,
            Item::Clef(_)
            | Item::Key(_)
            | Item::Time(_)
            | Item::Tempo(_)
            | Item::Partial(_)
            | Item::Barline(_)
            | Item::Barcheck(_)
            | Item::VoiceSep(_)
            | Item::Mark(_)
            | Item::Comment(_)
            | Item::BarRef(_) => {}
            _ => return Err(()),
        }
    }
    Ok(())
}

/// Notes of a pitch become the drum `drum`; `\clef` and `\key` go (a drum staff has
/// neither).
fn to_drum(items: &mut Vec<Item>, drum: &str) {
    items.retain(|it| !matches!(it, Item::Clef(_) | Item::Key(_)));
    for it in items.iter_mut() {
        match it {
            Item::Note(n) => {
                n.pitch = None;
                n.accidental = None;
                n.drum = Some(drum.to_string());
            }
            Item::Seq(g) | Item::Sim(g) => to_drum(&mut g.items, drum),
            Item::Tuplet(t) => to_drum(&mut t.items, drum),
            Item::Grace(g) => to_drum(&mut g.items, drum),
            _ => {}
        }
    }
}

/// Staff contexts strict notation does not have: tablature and the ancient-notation staves.
pub(crate) const OTHER_STAVES: &[&str] = &[
    "TabStaff",
    "VaticanaStaff",
    "GregorianTranscriptionStaff",
    "KievanStaff",
    "MensuralStaff",
    "PetrucciStaff",
];

/// The three properties of one staff, as plain text (no quotes), and the comments that stood
/// directly before the `\set`s taken for them (they go into the `\with` with them; not
/// compared).
#[derive(Debug, Clone, Default)]
struct Props {
    values: [Option<String>; 3],
    notes: Vec<ariolos_score::model::Comment>,
}

impl PartialEq for Props {
    fn eq(&self, other: &Props) -> bool {
        self.values == other.values
    }
}

impl Eq for Props {}

impl Props {
    fn get(&self, k: usize) -> Option<&str> {
        self.values[k].as_deref()
    }

    /// Adds `value` for property `k`; a different value already there is a conflict.
    fn put(&mut self, k: usize, value: String) -> Result<(), ()> {
        match &self.values[k] {
            Some(v) if *v != value => Err(()),
            _ => {
                self.values[k] = Some(value);
                Ok(())
            }
        }
    }

    fn merge(&mut self, other: Props) -> Result<(), ()> {
        self.notes.extend(other.notes);
        for (k, v) in other.values.into_iter().enumerate() {
            if let Some(v) = v {
                self.put(k, v)?;
            }
        }
        Ok(())
    }
}

/// A plain one-line string literal's text, its escapes read as LilyPond reads them
/// ([`string_text`]), or `None` (markup, Scheme, a number).
fn plain(value: &str) -> Option<String> {
    let v = value.trim();
    let inner = v.strip_prefix('"')?.strip_suffix('"')?;
    string_text(inner, false)
}

/// `\set Staff.midiInstrument = "x"` as (context, property index, value text). `None` when
/// the verbatim item sets none of the three properties.
fn read_set(lily: &str) -> Option<(Option<String>, usize, Option<String>)> {
    let rest = lily.trim().strip_prefix("\\set")?.trim_start();
    let (target, value) = rest.split_once('=')?;
    let target = target.trim();
    let (ctx, prop) = match target.split_once('.') {
        Some((c, p)) => (Some(c.to_string()), p),
        None => (None, target),
    };
    let k = PROPS.iter().position(|p| *p == prop)?;
    Some((ctx, k, plain(value)))
}

/// Takes the initial `\set`s of the three properties out of the front of `items` (before the
/// first item that takes time or holds music).
fn take_initial_sets(items: &mut Vec<Item>, place: &str) -> Result<Props, Issue> {
    let mut props = Props::default();
    let mut i = 0;
    while i < items.len() {
        match &items[i] {
            Item::Verbatim(v) if v.kind.starts_with("set:") => {
                if let Some((ctx, k, value)) = read_set(&v.lily) {
                    if ctx.as_deref() != Some("Staff") {
                        return Err(Issue::new("set.midpiece").at(place));
                    }
                    let value = value.ok_or_else(|| Issue::new("part.markup").at(place))?;
                    props
                        .put(k, value)
                        .map_err(|()| Issue::new("part.conflict").at(place))?;
                    items.remove(i);
                    // The comment that ended its line (`line_comments` put it before it)
                    // goes with it.
                    if i > 0 && matches!(&items[i - 1], Item::Comment(c) if c.block.is_none()) {
                        if let Item::Comment(c) = items.remove(i - 1) {
                            props.notes.push(c);
                        }
                        i -= 1;
                    }
                    continue;
                }
                i += 1;
            }
            Item::Comment(_)
            | Item::Clef(_)
            | Item::Key(_)
            | Item::Time(_)
            | Item::Tempo(_)
            | Item::Partial(_)
            | Item::Barline(_)
            | Item::Mark(_)
            | Item::Command(_)
            | Item::Verbatim(_) => i += 1,
            _ => break,
        }
    }
    Ok(props)
}

/// Takes the three properties out of a `\with`; the rest stays.
fn take_with(with: &mut Option<Vec<BlockItem>>, place: &str) -> Result<Props, Issue> {
    let mut props = Props::default();
    let Some(items) = with.as_mut() else {
        return Ok(props);
    };
    let mut kept = Vec::with_capacity(items.len());
    for it in items.drain(..) {
        match &it {
            BlockItem::Assign(a) => match PROPS.iter().position(|p| *p == a.name) {
                Some(k) => {
                    let value =
                        plain(&a.value).ok_or_else(|| Issue::new("part.markup").at(place))?;
                    props
                        .put(k, value)
                        .map_err(|()| Issue::new("part.conflict").at(place))?;
                }
                None => kept.push(it),
            },
            _ => kept.push(it),
        }
    }
    *items = kept;
    Ok(props)
}

/// Writes `props` into a `\with`, before anything else in it, in the order of [`PROPS`].
fn put_with(with: &mut Option<Vec<BlockItem>>, props: &Props) {
    // A `\with`'s own comments before its settings stay first.
    let mut rest = with.take().unwrap_or_default();
    let lead = rest
        .iter()
        .position(|b| !matches!(b, BlockItem::Comment(_)))
        .unwrap_or(rest.len());
    let mut out: Vec<BlockItem> = rest.drain(..lead).collect();
    out.extend(props.notes.iter().cloned().map(BlockItem::Comment));
    for (k, name) in PROPS.iter().enumerate() {
        if let Some(v) = props.get(k) {
            out.push(BlockItem::Assign(BlockAssign {
                name: (*name).to_string(),
                value: quote(v),
            }));
        }
    }
    out.extend(rest);
    *with = (!out.is_empty()).then_some(out);
}

/// The first variable a context's music refers to (its place in refusals).
fn first_name(it: &Item) -> String {
    let mut found = None;
    walk(it, &mut |x| {
        if found.is_none() {
            if let Item::Ref(r) = x {
                found = Some(r.name.clone());
            }
        }
    });
    found.unwrap_or_else(|| "\\score".to_string())
}

/// The variables referred to under `it`.
fn names_under(it: &Item) -> Vec<String> {
    let mut out = Vec::new();
    walk(it, &mut |x| {
        if let Item::Ref(r) = x {
            out.push(r.name.clone());
        }
    });
    out
}

struct Walk<'a> {
    /// Initial `\set`s taken out of each assembly.
    asm_props: HashMap<String, Props>,
    /// Each shown assembly's streams, and the one pitch of all their notes when they have
    /// one ([`one_pitch`]).
    asm_streams: HashMap<String, (Vec<String>, Option<Pitch>)>,
    /// Pitched staves written as drums, done after the walk.
    drums: Vec<DrumPlan>,
    report: &'a mut crate::report::Report,
    /// Inline lyrics turned into variables: (name, value).
    lyrics: Vec<TopAssign>,
    /// What the walk refused, a part at a time.
    refused: Vec<Issue>,
    taken: Vec<String>,
    /// The `instrumentName` of the nearest group around the walk's place (`StaffGroup`,
    /// `ChoirStaff`, …), which LilyPond's instrument equalizer reads for a staff without one.
    group_name: Option<String>,
    /// Instrument names only a printed `\score` merged with a played one had
    /// ([`crate::ir::Doc::print_names`]).
    print_names: Vec<String>,
}

impl Walk<'_> {
    /// The three properties of a staff context: its `\with`, and the initial `\set`s of its
    /// own music and of the assemblies it shows (the second value), taken out of all three
    /// places.
    fn staff_props(&mut self, c: &mut Context) -> Result<(Props, Props), Issue> {
        let place = first_name(&c.music);
        let with = take_with(&mut c.with, &place)?;
        let mut sets = match &mut *c.music {
            Item::Seq(g) => take_initial_sets(&mut g.items, &place)?,
            _ => Props::default(),
        };
        // A staff block left with one reference or context loses its braces (as in `heads`).
        if sets != Props::default() {
            if let Item::Seq(g) = &mut *c.music {
                if let [one @ (Item::Ref(_) | Item::Context(_))] = g.items.as_mut_slice() {
                    let one = std::mem::replace(one, Item::Seq(Group { items: Vec::new() }));
                    *c.music = one;
                }
            }
        }
        for name in names_under(&c.music) {
            if let Some(p) = self.asm_props.remove(&name) {
                sets.merge(p)
                    .map_err(|()| Issue::new("part.conflict").at(&name))?;
            }
        }
        Ok((with, sets))
    }

    /// Reports the properties `sets` moved into a `\with`.
    fn moved(&mut self, sets: &Props) {
        for (k, name) in PROPS.iter().enumerate() {
            if sets.get(k).is_some() {
                self.report.add("ly.with", None, Some(name));
            }
        }
    }

    fn item(&mut self, it: &mut Item) -> Result<(), Issue> {
        match it {
            Item::Seq(g) | Item::Sim(g) => {
                for x in &mut g.items {
                    self.item(x)?;
                }
            }
            Item::Context(c) => {
                // One refusal per part; the walk goes on to the next part.
                if let Err(issue) = self.context(c) {
                    self.refused.push(issue);
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn context(&mut self, c: &mut Context) -> Result<(), Issue> {
        match c.context.as_str() {
            "PianoStaff" | "GrandStaff" => self.keyboard(c),
            "Staff" | "RhythmicStaff" | "DrumStaff" => self.part(c),
            // Not in strict notation. A tablature staff also has its own default
            // instrument ("acoustic guitar (nylon)", LilyPond's `performer-init.ly`), which our
            // tools do not know, so the sound check could not catch a wrong one.
            name if OTHER_STAVES.contains(&name) => {
                Err(Issue::new("staff.kind").at(&first_name(&c.music)))
            }
            "Lyrics" => self.lyrics(c),
            // A group: the staves inside read its `instrumentName` where they have none.
            _ => {
                let own = c.with.iter().flatten().find_map(|b| match b {
                    BlockItem::Assign(a) if a.name == "instrumentName" => plain(&a.value),
                    _ => None,
                });
                let outer = own.map(|n| self.group_name.replace(n));
                let done = self.item(&mut c.music);
                if let Some(outer) = outer {
                    self.group_name = outer;
                }
                done
            }
        }
    }

    /// A staff that is a part of its own.
    fn part(&mut self, c: &mut Context) -> Result<(), Issue> {
        let original = c.with.clone();
        let place = first_name(&c.music);
        let (mut props, sets) = self.staff_props(c)?;
        let mut changed = sets != Props::default();
        props
            .merge(sets.clone())
            .map_err(|()| Issue::new("part.conflict").at(&place))?;
        let drum = c.context == "DrumStaff";
        let streams = self.streams_under(&c.music);
        let shown: Vec<&str> = streams.iter().map(String::as_str).collect();
        match props.get(2).map(str::to_string) {
            // The default kit: the drum staff plays the same without it.
            Some(name) if drum && kit(&name) == Some(Kit::Standard) => {
                props.values[2] = None;
                changed = true;
                self.report.add_details("ly.drums_midi", &[], &shown);
            }
            // Another of LilyPond's kits: LilyPond plays the drum staff with that kit, our
            // tools with the standard kit, as they play the result.
            Some(name) if drum && kit(&name).is_some() => {
                props.values[2] = None;
                changed = true;
                self.report.add_details("ly.drums_kit", &[], &shown);
                for stream in &streams {
                    self.report.drum_program_removed(stream);
                }
            }
            // Our tools play every drum staff on the drum channel with its kit; LilyPond plays
            // one that names another instrument on a melodic channel (as a piano, for a name
            // it does not know).
            Some(_) if drum => {
                props.values[2] = None;
                changed = true;
                self.report.add_details("ly.drums_midi", &[], &shown);
                for stream in &streams {
                    self.report.drum_program_removed(stream);
                }
            }
            // A pitched staff that names a drum kit: LilyPond plays its notes as drums on the
            // drum channel, which strict notation cannot say for a staff of pitches. A kit
            // name in other case it plays as that kit's program on a melodic channel: program
            // 0 is the piano (below, as an unknown name); another has no name to write here.
            Some(name) if kit(&name).is_some() || kit_in_other_case(&name) == Some(Kit::Other) => {
                return Err(Issue::new("inst.gm").at(&place));
            }
            None if !drum => {
                props.values[2] = Some(DEFAULT_MIDI.to_string());
                changed = true;
                self.report.add("ly.midi_default", None, Some(&place));
                // LilyPond's equalizer reads the nearest `instrumentName` up the contexts.
                let name = props
                    .get(0)
                    .map(str::to_string)
                    .or_else(|| self.group_name.clone());
                self.equalizer(name.as_deref(), &shown);
            }
            Some(name) if !drum => match gm(&name) {
                Gm::Exact => {}
                Gm::Lower(lower) => {
                    props.values[2] = Some(lower);
                    changed = true;
                    self.midi_name(&c.music);
                }
                Gm::Unknown => {
                    changed = true;
                    let plan = if kit_in_other_case(&name).is_some() {
                        None
                    } else {
                        self.drum_plan(c, &name)
                    };
                    match plan {
                        Some(plan) => {
                            props.values[2] = None;
                            c.context = "DrumStaff".to_string();
                            self.drums.push(plan);
                        }
                        None => {
                            props.values[2] = Some(DEFAULT_MIDI.to_string());
                            self.report.add("ly.midi_unknown", None, Some(&place));
                        }
                    }
                }
            },
            _ => {}
        }
        if changed {
            put_with(&mut c.with, &props);
            self.moved(&sets);
        } else {
            c.with = original;
        }
        // Voices inside may hold lyrics contexts or more staves, walked as they are.
        self.item(&mut c.music)
    }

    /// A part given `"acoustic grand"` whose `instrumentName` LilyPond's instrument equalizer
    /// read in its place (`ly.midi_equalizer`, details the streams): LilyPond's velocities of
    /// that part move, ours do not.
    fn equalizer(&mut self, name: Option<&str>, streams: &[&str]) {
        // A name only a printed `\score` had, merged with the played one (`guard`): LilyPond's
        // MIDI came from the played score, which did not read it.
        let printed_only = name.is_some_and(|n| self.print_names.iter().any(|p| p == n));
        if !printed_only && name.is_some_and(|n| EQUALIZER_NAMES.contains(&n.trim_matches('"'))) {
            self.report.add_details("ly.midi_equalizer", &[], streams);
        }
    }

    /// Reports a `midiInstrument` lowercased (`ly.midi_name`), details the part's streams.
    fn midi_name(&mut self, music: &Item) {
        let streams = self.streams_under(music);
        let shown: Vec<&str> = streams.iter().map(String::as_str).collect();
        self.report.add_details("ly.midi_name", &[], &shown);
    }

    /// The streams of the assemblies under `it`.
    fn streams_under(&self, it: &Item) -> Vec<String> {
        names_under(it)
            .iter()
            .filter_map(|n| self.asm_streams.get(n))
            .flat_map(|(streams, _)| streams.iter().cloned())
            .collect()
    }

    /// A staff named `name` (no General MIDI name) that is one of LilyPond's drums, whose
    /// music is one assembly reference and whose notes all have one pitch: it plays that drum.
    fn drum_plan(&self, c: &Context, name: &str) -> Option<DrumPlan> {
        let drum = ariolos_musicxml::instrument_drum(name)?;
        let asm = match &*c.music {
            Item::Ref(r) => r.name.clone(),
            Item::Seq(g) => match g.items.as_slice() {
                [Item::Ref(r)] => r.name.clone(),
                _ => return None,
            },
            _ => return None,
        };
        let (streams, pitch) = self.asm_streams.get(&asm)?;
        let key = midi_key(pitch.as_ref()?)?;
        Some(DrumPlan {
            assemblies: vec![asm],
            streams: streams.clone(),
            drum,
            key,
        })
    }

    fn keyboard(&mut self, c: &mut Context) -> Result<(), Issue> {
        let original = c.with.clone();
        let place = first_name(&c.music);
        let mut props = take_with(&mut c.with, &place)?;
        let mut sets = Props::default();
        if let Item::Seq(g) = &mut *c.music {
            sets = take_initial_sets(&mut g.items, &place)?;
        }
        let mut changed = sets != Props::default();
        self.moved(&sets);
        props
            .merge(sets)
            .map_err(|()| Issue::new("part.conflict").at(&place))?;
        let keyboard_named = props.get(0).is_some();
        let mut inner: Vec<Props> = Vec::new();
        self.inner_staves(&mut c.music, &mut inner)?;
        // The comments of the inner staves' `\set`s go to the keyboard with their values.
        for p in &inner {
            props.notes.extend(p.notes.iter().cloned());
        }
        // The inner staves' own names, which LilyPond's equalizer reads there.
        let original_names: Vec<Option<String>> =
            inner.iter().map(|p| p.get(0).map(str::to_string)).collect();
        for (k, name) in PROPS.iter().enumerate() {
            if inner.iter().any(|p| p.get(k).is_some()) {
                changed = true;
                self.report.add("ly.with", None, Some(name));
            }
        }
        // Names: on the keyboard, or on exactly one inner staff.
        for (k, prop) in PROPS.iter().enumerate().take(2) {
            let on_inner: Vec<&str> = inner.iter().filter_map(|p| p.get(k)).collect();
            match (props.get(k), on_inner.as_slice()) {
                (_, []) => {}
                // LilyPond printed it beside that staff; on the keyboard it stands at the
                // brace, for the whole instrument.
                (None, [one]) => {
                    props.values[k] = Some((*one).to_string());
                    self.report.add("ly.piano_name", None, Some(prop));
                }
                _ => return Err(Issue::new("piano.name").at(&place)),
            }
        }
        // The instrument every inner staff plays: its own, else the keyboard's, else the
        // default.
        let own = props.get(2).map(str::to_string);
        let mut played: Option<String> = None;
        for p in &inner {
            let v = p
                .get(2)
                .map(str::to_string)
                .or_else(|| own.clone())
                .unwrap_or_else(|| DEFAULT_MIDI.to_string());
            match &played {
                Some(x) if *x != v => return Err(Issue::new("piano.midi").at(&place)),
                _ => played = Some(v),
            }
        }
        let given = own.is_some() || inner.iter().any(|p| p.get(2).is_some());
        if !given {
            self.report.add("ly.midi_default", None, Some(&place));
            let streams = self.streams_under(&c.music);
            let shown: Vec<&str> = streams.iter().map(String::as_str).collect();
            let names: Vec<Option<&str>> = std::iter::once(props.get(0))
                .chain(original_names.iter().map(|n| n.as_deref()))
                .collect();
            for name in names {
                self.equalizer(name, &shown);
            }
            // An inner staff without a name of its own, on a keyboard without one, reads the
            // name of the group around the keyboard.
            if !keyboard_named && original_names.iter().any(Option::is_none) {
                let group = self.group_name.clone();
                self.equalizer(group.as_deref(), &shown);
            }
        }
        let mut midi = played.or(own).unwrap_or_else(|| DEFAULT_MIDI.to_string());
        if kit(&midi).is_some() || kit_in_other_case(&midi) == Some(Kit::Other) {
            return Err(Issue::new("inst.gm").at(&place));
        }
        match gm(&midi) {
            Gm::Exact => {}
            Gm::Lower(lower) => {
                midi = lower;
                self.midi_name(&c.music);
            }
            Gm::Unknown => {
                midi = DEFAULT_MIDI.to_string();
                self.report.add("ly.midi_unknown", None, Some(&place));
            }
        }
        props.values[2] = Some(midi);
        let mut as_read = original.clone();
        changed |= take_with(&mut as_read, &place)? != props;
        if changed {
            put_with(&mut c.with, &props);
        } else {
            c.with = original;
        }
        Ok(())
    }

    /// The staves inside a keyboard: their properties are taken out (the keyboard gets them).
    fn inner_staves(&mut self, it: &mut Item, out: &mut Vec<Props>) -> Result<(), Issue> {
        match it {
            Item::Seq(g) | Item::Sim(g) => {
                for x in &mut g.items {
                    self.inner_staves(x, out)?;
                }
            }
            Item::Context(c) if matches!(c.context.as_str(), "Staff" | "RhythmicStaff") => {
                let place = first_name(&c.music);
                let original = c.with.clone();
                let (mut p, sets) = self.staff_props(c)?;
                p.merge(sets)
                    .map_err(|()| Issue::new("part.conflict").at(&place))?;
                if p == Props::default() {
                    c.with = original;
                } else if c.with.as_ref().is_some_and(Vec::is_empty) {
                    c.with = None;
                }
                out.push(p);
                self.item(&mut c.music)?;
            }
            Item::Context(c) => self.context(c)?,
            _ => {}
        }
        Ok(())
    }

    /// `\new Lyrics \lyricsto "voice" { inline }` -> a lyric variable.
    fn lyrics(&mut self, c: &mut Context) -> Result<(), Issue> {
        // Lyrics timed by their own durations, without `\lyricsto`: strict notation has none.
        let Item::Lyricsto(l) = &mut *c.music else {
            return Err(Issue::new("lyrics.inline").at("\\score"));
        };
        let Item::Seq(g) = &*l.music else {
            return Ok(());
        };
        let place = l.voice.clone();
        // `{ \verseOne }` refers to a lyric variable already.
        if g.items.iter().any(|x| matches!(x, Item::Ref(_))) {
            return Ok(());
        }
        let mut words: Vec<&str> = Vec::new();
        for x in &g.items {
            match x {
                // Words and quoted syllables, read as music text by the parser.
                Item::Verbatim(v) if matches!(v.kind.as_str(), "other" | "value") => {
                    words.push(&v.lily)
                }
                _ => return Err(Issue::new("lyrics.inline").at(&place)),
            }
        }
        if words.is_empty() {
            return Ok(());
        }
        let stem: String = if !place.is_empty() && place.bytes().all(|b| b.is_ascii_alphabetic()) {
            format!("{place}Words")
        } else {
            "words".to_string()
        };
        let mut name = stem.clone();
        let mut suffix = b'A';
        while self.taken.contains(&name) {
            if suffix > b'Z' {
                return Err(Issue::new("lyrics.inline").at(&place));
            }
            name = format!("{stem}{}", suffix as char);
            suffix += 1;
        }
        let src = format!(
            "\\version \"2.26.0\"\n\\language \"english\"\n{name} = \\lyricmode {{ {} }}\n",
            words.join(" ")
        );
        let parsed = ariolos_score::parse_detailed(&src)
            .map_err(|_| Issue::new("lyrics.inline").at(&place))?;
        let value = parsed
            .score
            .head
            .iter()
            .chain(&parsed.score.tail)
            .find_map(|t| match t {
                Top::Assign(a) if a.name == name && matches!(a.value, Item::Lyrics(_)) => {
                    Some(a.value.clone())
                }
                _ => None,
            })
            .filter(|_| parsed.findings.is_empty())
            .ok_or_else(|| Issue::new("lyrics.inline").at(&place))?;
        self.taken.push(name.clone());
        *l.music = Item::Ref(ariolos_score::model::Ref { name: name.clone() });
        self.report.add("ly.lyrics", None, Some(&name));
        self.lyrics.push(TopAssign { name, value });
        Ok(())
    }
}

/// A variable that only names a lyric variable (`altoWords = \sopranoWords`, also through
/// others) is replaced by that variable where the `\score` uses it (`ly.lyrics_alias`); the
/// transform `file` then drops it as unused, its comments kept.
fn lyric_aliases(doc: &mut Doc<'_>) {
    let values: HashMap<String, Item> = crate::transforms::tree::assigns(&doc.score)
        .map(|a| (a.name.clone(), a.value.clone()))
        .collect();
    // LilyPond copies the value an alias names at the alias's assignment: a name assigned
    // twice on the chain may have had another value then, so such an alias stays.
    let mut assigned: HashMap<String, usize> = HashMap::new();
    for a in crate::transforms::tree::assigns(&doc.score) {
        *assigned.entry(a.name.clone()).or_default() += 1;
    }
    let target = |name: &str| -> Option<String> {
        let mut at = name.to_string();
        for _ in 0..16 {
            if assigned.get(&at).is_some_and(|n| *n > 1) {
                return None;
            }
            match values.get(&at)? {
                Item::Ref(r) => at = r.name.clone(),
                Item::Lyrics(l) if l.keyword.is_none() && at != name => return Some(at),
                _ => return None,
            }
        }
        None
    };
    let aliases: HashMap<String, String> = values
        .keys()
        .filter_map(|n| Some((n.clone(), target(n)?)))
        .collect();
    if aliases.is_empty() {
        return;
    }
    let mut used: Vec<String> = Vec::new();
    if let Some(block) = score_block_mut(&mut doc.score) {
        for e in &mut block.items {
            if let ScoreEntry::Item(it) = e {
                rename_refs(it, &aliases, &mut used);
            }
        }
    }
    for name in used {
        doc.report.add("ly.lyrics_alias", None, Some(&name));
    }
}

/// The references to an alias under `it` renamed to the variable it names.
fn rename_refs(it: &mut Item, aliases: &HashMap<String, String>, used: &mut Vec<String>) {
    match it {
        Item::Ref(r) => {
            if let Some(to) = aliases.get(&r.name) {
                if !used.contains(&r.name) {
                    used.push(r.name.clone());
                }
                r.name = to.clone();
            }
        }
        Item::Seq(g) | Item::Sim(g) => {
            for x in &mut g.items {
                rename_refs(x, aliases, used);
            }
        }
        Item::Context(c) => rename_refs(&mut c.music, aliases, used),
        Item::Lyricsto(l) => rename_refs(&mut l.music, aliases, used),
        Item::Addlyrics(a) => rename_refs(&mut a.music, aliases, used),
        _ => {}
    }
}

/// The lyrics of `\addlyrics`: a lyric variable's reference, or inline syllables.
fn addlyrics_music(it: &Item) -> Option<Item> {
    match it {
        Item::Addlyrics(a) => Some((*a.music).clone()),
        Item::Lyrics(l) if l.keyword == Some(LyricsKeyword::Addlyrics) => {
            Some(Item::Lyrics(ariolos_score::model::Lyrics {
                keyword: None,
                items: l.items.clone(),
            }))
        }
        _ => None,
    }
}

/// A name for something new from `stem`, with `A`, `B` … appended while `taken` has it.
fn fresh(stem: &str, taken: &[String]) -> Option<String> {
    let mut name = stem.to_string();
    let mut suffix = b'A';
    while taken.contains(&name) {
        if suffix > b'Z' {
            return None;
        }
        name = format!("{stem}{}", suffix as char);
        suffix += 1;
    }
    Some(name)
}

/// The Voice of a staff's music for `\addlyrics`: one assembly reference (put into a new
/// Voice named after it), or one Voice (named if it is not). `None` for music of several
/// voices, whose lyrics LilyPond aligns otherwise.
fn lyric_voice(c: &mut Context, voices: &mut Vec<String>) -> Option<String> {
    fn one_voice(it: &mut Item) -> Option<&mut Context> {
        match it {
            Item::Context(v) if v.context == "Voice" => Some(v),
            Item::Sim(g) | Item::Seq(g) => match g.items.as_mut_slice() {
                [one] => one_voice(one),
                _ => None,
            },
            _ => None,
        }
    }
    let stem = |music: &Item| match music {
        Item::Ref(r) if r.name.bytes().all(|b| b.is_ascii_alphabetic()) => r.name.clone(),
        _ => "melody".to_string(),
    };
    if let Item::Ref(_) = &*c.music {
        let name = fresh(&stem(&c.music), voices)?;
        let music = std::mem::replace(&mut *c.music, Item::Seq(Group { items: Vec::new() }));
        *c.music = Item::Sim(Group {
            items: vec![Item::Context(Context {
                keyword: ContextKeyword::New,
                context: "Voice".to_string(),
                name: Some(name.clone()),
                with: None,
                music: Box::new(music),
            })],
        });
        voices.push(name.clone());
        return Some(name);
    }
    let v = one_voice(&mut c.music)?;
    if let Some(name) = &v.name {
        return Some(name.clone());
    }
    let name = fresh(&stem(&v.music), voices)?;
    v.name = Some(name.clone());
    voices.push(name.clone());
    Some(name)
}

/// Whether a bar the assembly `value` references holds `<< \\ >>` voices.
fn splits(score: &ariolos_score::Score, value: &Item) -> bool {
    let mut found = false;
    walk(value, &mut |x| {
        let Item::BarRef(r) = x else { return };
        if let Some(Bar::Structured(b)) = crate::transforms::tree::bar(score, &r.stream, &r.label) {
            for y in &b.items {
                walk(y, &mut |z| {
                    if let Item::Sim(g) = z {
                        found |= g.items.iter().any(|v| matches!(v, Item::VoiceSep(_)));
                    }
                });
            }
        }
    });
    found
}

/// Whether `it` refers to one of `names`.
fn shows_any(it: &Item, names: &HashSet<String>) -> bool {
    let mut found = false;
    walk(it, &mut |x| {
        found |= matches!(x, Item::Ref(r) if names.contains(&r.name))
    });
    found
}

/// Calls `f` on every list of the `\score` music inside `it` (not inside staves), with
/// whether it is sequential.
fn score_lists(it: &mut Item, f: &mut dyn FnMut(&mut Vec<Item>, bool)) {
    match it {
        Item::Seq(g) | Item::Sim(g) => {
            for x in &mut g.items {
                score_lists(x, f);
            }
            let seq = matches!(it, Item::Seq(_));
            if let Item::Seq(g) | Item::Sim(g) = it {
                f(&mut g.items, seq);
            }
        }
        Item::Context(c) if !matches!(c.context.as_str(), "Staff" | "DrumStaff" | "Voice") => {
            score_lists(&mut c.music, f)
        }
        _ => {}
    }
}

/// `\new Staff music \addlyrics L …` in the `\score`: the staff's one voice gets a name and
/// each `\addlyrics` becomes `\new Lyrics \lyricsto "name" L` after the staff, as LilyPond
/// reads it (`ly.addlyrics`, details the voice); inline syllables become a lyric variable
/// (`ly.lyrics`). The new lyric variables are returned. Refused (`lyrics.addlyrics`): lyrics
/// after anything but a staff of one voice.
fn addlyrics(doc: &mut Doc<'_>, taken: &mut Vec<String>) -> Result<Vec<TopAssign>, Issue> {
    // Assemblies with a bar of `<< \\ >>` voices: `\addlyrics` follows the whole staff there,
    // a `\lyricsto` would follow one voice.
    let split: HashSet<String> = doc
        .score
        .head
        .iter()
        .chain(&doc.score.tail)
        .filter_map(|t| match t {
            Top::Assign(a) if is_assembly(&a.value) && splits(&doc.score, &a.value) => {
                Some(a.name.clone())
            }
            _ => None,
        })
        .collect();
    let mut voices: Vec<String> = Vec::new();
    if let Some(block) = crate::transforms::tree::score_block(&doc.score) {
        for m in crate::transforms::tree::score_music(block) {
            walk(m, &mut |x| {
                if let Item::Context(c) = x {
                    if let Some(n) = &c.name {
                        voices.push(n.clone());
                    }
                }
            });
        }
    }
    let mut out: Vec<TopAssign> = Vec::new();
    let mut done: Vec<String> = Vec::new();
    // Where lyrics were found that cannot be placed (the variable they follow, if any).
    let mut failed: Option<String> = None;
    // One list: `wrap` when it is sequential (or the score's), where the staff and its lyrics
    // become one `<< >>`.
    let mut list = |items: &mut Vec<Item>, wrap: bool| {
        let mut i = 0;
        while i < items.len() {
            let n = items[i + 1..]
                .iter()
                .take_while(|x| addlyrics_music(x).is_some())
                .count();
            if addlyrics_music(&items[i]).is_some() {
                failed.get_or_insert_with(|| "\\score".to_string());
            }
            if n == 0 {
                i += 1;
                continue;
            }
            let voice = match &mut items[i] {
                Item::Context(c) if c.context == "Staff" && !shows_any(&c.music, &split) => {
                    lyric_voice(c, &mut voices)
                }
                _ => None,
            };
            let Some(voice) = voice else {
                failed.get_or_insert_with(|| first_name(&items[i]));
                i += 1 + n;
                continue;
            };
            let mut lyrics: Vec<Item> = Vec::new();
            for a in items.drain(i + 1..i + 1 + n) {
                let mut music = addlyrics_music(&a).expect("counted");
                if let Item::Lyrics(_) = music {
                    let Some(name) = fresh(&format!("{voice}Words"), taken) else {
                        failed.get_or_insert_with(|| voice.clone());
                        continue;
                    };
                    taken.push(name.clone());
                    out.push(TopAssign {
                        name: name.clone(),
                        value: music,
                    });
                    doc.report.add("ly.lyrics", None, Some(&name));
                    music = Item::Ref(ariolos_score::model::Ref { name });
                }
                lyrics.push(Item::Context(Context {
                    keyword: ContextKeyword::New,
                    context: "Lyrics".to_string(),
                    name: None,
                    with: None,
                    music: Box::new(Item::Lyricsto(ariolos_score::model::Lyricsto {
                        voice: voice.clone(),
                        music: Box::new(music),
                    })),
                }));
            }
            done.push(voice);
            let k = lyrics.len();
            if wrap {
                let staff = items.remove(i);
                items.insert(
                    i,
                    Item::Sim(Group {
                        items: std::iter::once(staff).chain(lyrics).collect(),
                    }),
                );
                i += 1;
            } else {
                items.splice(i + 1..i + 1, lyrics);
                i += 1 + k;
            }
        }
    };
    if let Some(block) = score_block_mut(&mut doc.score) {
        let mut music: Vec<Item> = Vec::new();
        let mut blocks: Vec<ScoreEntry> = Vec::new();
        for e in block.items.drain(..) {
            match e {
                ScoreEntry::Item(it) => music.push(it),
                b => blocks.push(b),
            }
        }
        for it in &mut music {
            score_lists(it, &mut list);
        }
        list(&mut music, true);
        block.items = music
            .into_iter()
            .map(ScoreEntry::Item)
            .chain(blocks)
            .collect();
    }
    for v in done {
        doc.report.add("ly.addlyrics", None, Some(&v));
    }
    if let Some(at) = failed {
        return Err(Issue::new("lyrics.addlyrics").at(&at));
    }
    Ok(out)
}

/// Writes a [`DrumPlan`]'s bars as drum music and takes `\clef` and `\key` out of its
/// assemblies (the staff became a `DrumStaff` in the walk).
fn write_drums(doc: &mut Doc<'_>, plan: DrumPlan) {
    let mut bars: Vec<String> = Vec::new();
    for m in &mut doc.score.measures {
        for st in &plan.streams {
            if let Some(Bar::Structured(b)) = m.bars.get_mut(st) {
                b.mode = Some(DrumMode);
                to_drum(&mut b.items, plan.drum);
                bars.push(m.label.clone());
            }
        }
    }
    for name in &plan.assemblies {
        if let Some(a) = crate::transforms::tree::assign_mut(&mut doc.score, name) {
            if let Item::Seq(g) = &mut a.value {
                to_drum(&mut g.items, plan.drum);
            }
        }
    }
    let bars: Vec<&str> = bars.iter().map(String::as_str).collect();
    let details: Vec<&str> = plan
        .streams
        .iter()
        .map(String::as_str)
        .chain([plan.drum])
        .collect();
    doc.report.add_details("ly.drum_part", &bars, &details);
    doc.report.drum_part(DrumPart {
        streams: plan.streams,
        pitch: plan.key,
        drum: plan.drum.to_string(),
    });
}

/// See the module documentation.
pub fn apply(doc: &mut Doc<'_>) -> Result<(), LyError> {
    if crate::transforms::tree::score_block(&doc.score).is_none() {
        return Ok(());
    }
    lyric_aliases(doc);
    let mut taken: Vec<String> = crate::transforms::tree::assigns(&doc.score)
        .map(|a| a.name.clone())
        .chain(doc.score.streams.iter().cloned())
        .collect();
    let mut new_lyrics = addlyrics(doc, &mut taken)?;
    // The initial `\set`s of every assembly the `\score` shows.
    let mut asm_props: HashMap<String, Props> = HashMap::new();
    let names = crate::transforms::tree::shown_assemblies(&doc.score);
    for name in &names {
        let a = crate::transforms::tree::assign_mut(&mut doc.score, name).expect("listed");
        if let Item::Seq(g) = &mut a.value {
            let p = take_initial_sets(&mut g.items, name)?;
            if p != Props::default() {
                asm_props.insert(name.clone(), p);
            }
        }
    }
    let mut asm_streams: HashMap<String, (Vec<String>, Option<Pitch>)> = HashMap::new();
    for name in &names {
        let Some(a) = crate::transforms::tree::assign(&doc.score, name) else {
            continue;
        };
        let mut streams: Vec<String> = Vec::new();
        walk(&a.value, &mut |x| {
            if let Item::BarRef(b) = x {
                if !streams.contains(&b.stream) {
                    streams.push(b.stream.clone());
                }
            }
        });
        let mut pitch: Option<Pitch> = None;
        let mut ok = one_pitch(std::slice::from_ref(&a.value), &mut pitch).is_ok();
        for m in &doc.score.measures {
            for st in &streams {
                match m.bars.get(st) {
                    Some(Bar::Structured(b)) if b.mode.is_none() => {
                        ok &= one_pitch(&b.items, &mut pitch).is_ok();
                    }
                    Some(_) => ok = false,
                    None => {}
                }
            }
        }
        asm_streams.insert(name.clone(), (streams, pitch.filter(|_| ok)));
    }
    let mut walker = Walk {
        asm_props,
        asm_streams,
        drums: Vec::new(),
        report: &mut doc.report,
        lyrics: Vec::new(),
        taken,
        refused: Vec::new(),
        group_name: None,
        print_names: doc.print_names.clone(),
    };
    let block = score_block_mut(&mut doc.score).expect("checked above");
    for e in &mut block.items {
        if let ScoreEntry::Item(it) = e {
            walker.item(it)?;
        }
    }
    if !walker.refused.is_empty() {
        return Err(std::mem::take(&mut walker.refused).into());
    }
    new_lyrics.append(&mut walker.lyrics);
    let lyrics = new_lyrics;
    let drums = std::mem::take(&mut walker.drums);
    // Sets taken from assemblies no staff shows would be lost: refuse instead.
    if let Some(name) = walker.asm_props.keys().next() {
        return Err(Issue::new("set.midpiece").at(name).into());
    }
    for plan in drums {
        write_drums(doc, plan);
    }
    // Lyric variables go before the assemblies (the transform `file` orders the tail), and
    // before the comments directly above the first one (its banner stays with it).
    let mut at = doc
        .score
        .tail
        .iter()
        .position(|t| {
            matches!(t, Top::Assign(a) if is_assembly(&a.value)) || matches!(t, Top::Score(_))
        })
        .unwrap_or(doc.score.tail.len());
    while at > 0 && matches!(doc.score.tail[at - 1], Top::Comment(_)) {
        at -= 1;
    }
    for (k, a) in lyrics.into_iter().enumerate() {
        doc.score.tail.insert(at + k, Top::Assign(a));
    }
    // What is left of the three properties is set later in the piece.
    let mut refused: Vec<Issue> = Vec::new();
    visit::all_lists(
        &mut doc.score,
        &mut |place: &Place, items: &mut Vec<Item>| {
            for it in items.iter() {
                if let Item::Verbatim(v) = it {
                    if v.kind.starts_with("set:") && read_set(&v.lily).is_some() {
                        refused.push(Issue::new("set.midpiece").at(&place.at()));
                    }
                }
            }
        },
    );
    if !refused.is_empty() {
        refused.dedup();
        return Err(refused.into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sets_and_strings_are_read() {
        assert_eq!(
            read_set("\\set Staff.midiInstrument = \"acoustic grand\""),
            Some((Some("Staff".into()), 2, Some("acoustic grand".into())))
        );
        assert_eq!(
            read_set("\\set Staff.instrumentName = \\markup { \\bold \"V\" }"),
            Some((Some("Staff".into()), 0, None))
        );
        assert_eq!(read_set("\\set Score.currentBarNumber = #5"), None);
        assert_eq!(plain("\"a \\\"b\\\"\""), Some("a \"b\"".into()));
        assert_eq!(plain("\"Vln\\nI\""), Some("Vln\nI".into()));
        assert_eq!(plain("\"P\\tQ\""), Some("P\tQ".into()));
        assert_eq!(plain("##f"), None);
    }

    fn music(src: &str) -> Vec<Item> {
        let text = format!("\\version \"2.26.0\"\n\\language \"english\"\nm.1 = {{ {src} }}\n");
        let score = ariolos_score::parse(&text).unwrap();
        match &score.measures[0].bars["m"] {
            Bar::Structured(b) => b.items.clone(),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_drum_staff_needs_one_pitch_and_nothing_else() {
        let mut p = None;
        assert!(one_pitch(
            &music("d4\\pp r4 d8-> d8~ d4 \\tuplet 3/2 { d8 d8 d8 }"),
            &mut p
        )
        .is_ok());
        assert_eq!(p.and_then(|p| midi_key(&p)), Some(50));
        for other in ["d4 e4", "<d f>4", "a4\\rest", "d4 \\ottava #1 d4"] {
            assert!(one_pitch(&music(other), &mut None).is_err(), "{other}");
        }
        let mut items = music("\\clef bass d4 r4 d2");
        to_drum(&mut items, "bassdrum");
        assert!(!items.iter().any(|i| matches!(i, Item::Clef(_))));
        assert!(
            matches!(&items[0], Item::Note(n) if n.drum.as_deref() == Some("bassdrum") && n.pitch.is_none())
        );
    }

    #[test]
    fn instrument_names_are_kept_lowercased_or_replaced() {
        assert!(matches!(gm("violin"), Gm::Exact));
        assert!(matches!(gm("Violin"), Gm::Lower(l) if l == "violin"));
        assert!(matches!(gm("bass drum"), Gm::Unknown));
        assert_eq!(
            midi_key(&Pitch {
                step: Step::C,
                alter: ariolos_score::model::Alter::from_halves(0).unwrap(),
                octave: Some(4)
            }),
            Some(60)
        );
        assert_eq!(
            fresh("melody", &["melody".into(), "melodyA".into()]).as_deref(),
            Some("melodyB")
        );
    }
}
