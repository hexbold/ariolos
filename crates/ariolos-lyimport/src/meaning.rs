//! The meaning check ("Same meaning" and "Same sound"): the gate of every import that changed
//! the text. The original and the result are read only by the engine
//! (`ariolos_musicxml::interpret_source`, `ariolos_midi::render_source_with`); LilyPond is a
//! cross-check in the tests, never here.
//!
//! **Notation** compares the two interpretations:
//! - the measure grid (number, start, end, meter, pickup offset, meter changes inside), the
//!   time signatures, partials, bar lines, repeats and endings, segno repeats, `\volta` music,
//!   percent repeats, cadenzas and beaming rules (each as a set over time: every assembly
//!   restating `\time` is one change);
//! - the parts in order (name, short name, General MIDI program with none as 1, drum flag,
//!   staff count, instrument changes) and the groups;
//! - the staves by (part index, staff number): clefs, keys and transpositions as (time,
//!   value) lists without repeats at one time, drum flag, staff lines;
//! - the events of each staff as a sorted multiset: onset, grace (slash, after, steal, place
//!   in its grace run), kind, sounding and written length, tuplets (ratio and where the
//!   bracket starts), per head step, alter, octave, accidental mark, resolved tie start and
//!   stop, fingerings with their forced side, parentheses, drum and note head; marks; slur
//!   ends; lyrics (verse, text, syllabic, extender, stanza, side); stem; manual beams and
//!   auto-beaming; tremolo. Voice ids, names, numbers, hints and source offsets are not part
//!   of it. Spacers count only through their directions, and whole-bar rests are cut at the
//!   bar lines (`R1*3` is three `R1`);
//! - the directions of each staff (from notes, spacers and the staff's own list) as a
//!   multiset of (time, kind, placement), and the score-wide ones (tempo, rehearsal marks,
//!   segno, coda, form marks: LilyPond prints them once for the score) as a set;
//! - chord symbols and figured bass per staff.
//!
//! **Sound** renders both with `Options::reference()` and with the default (expressive)
//! options and compares the files with [`crate::smf::compare`], then the bar maps.
//!
//! Only these differences are allowed, each only with its entry in the report:
//! - `\mark "text"` and `\sectionLabel "text"` at the same time (`ly.section_label`); with
//!   `ly.mark_markup`, a bold rehearsal mark of the text of a label that lost its `\bold`
//!   ([`Report::unbolded_labels`], one per label);
//! - where a direction command was removed ([`Report::removed_directions`]): stems after a
//!   `\stem…` command or a local voice switch, the placement of directions after a
//!   `\dynamic…` or `\textSpanner…`
//!   command, each only in the staves that show the command's streams and from the bar where
//!   it acted (a removed `\dynamicDown` in one staff does not excuse a stem anywhere, nor a
//!   placement in another staff);
//! - bar numbers (`ly.layout_removed` with a detail naming `currentBarNumber`). Our tools do
//!   not read `currentBarNumber`, so this never applies;
//! - per crescendo text written as `\cresc` ([`Report::cresc_texts`], `ly.text_cresc`), in the
//!   staves that show its stream: one dash start added where both sides show the command's
//!   word with the same placement in the text's bar, one dash end added (the result's next)
//!   in the ending's bar where both sides have a dynamic or a hairpin or dash start, and an
//!   upright word printed in italic. Our player plays the word as a crescendo already, so the
//!   sound is compared as it is;
//! - the staves that show streams written at sounding pitch ([`Report::sounding_streams`],
//!   `ly.sounding`): the original's are read at sounding pitch (heads plus the transposition
//!   in force, keys moved by it, its transpositions left out; for whole octaves the clefs,
//!   unwritten treble included, and pitched rests moved by them). Sound is compared as it
//!   is: our player plays the original at sounding pitch;
//! - the bars whose slurs were written as LilyPond engraves them ([`Report::slur_bars`],
//!   `ly.slur_removed`, `ly.slur_order`), in the staves that show their stream: there the slur
//!   marks of both sides are compared as LilyPond engraves them
//!   (`interpret_source_engraved_slurs`: a `(` or `)` it ignores is left out), and the
//!   `slur_open` / `slur_close` flags, which follow every written `(` and `)`, are not (the
//!   melismas they hold are compared in the lyrics). A printed slur lost or added is still a
//!   difference, and so is a mark it ignores anywhere else;
//! - the drum parts whose `midiInstrument` went ([`Report::drum_programs_removed`],
//!   `ly.drums_midi`): their program (our tools play a drum part with its kit whatever it
//!   names);
//! - a pitched staff written as drums ([`Report::drum_parts`], `ly.drum_part`; one staff, the
//!   whole part): its part's drum flag and program, its clefs and keys, and its heads, where
//!   every original head of the recorded pitch and every result head of the recorded drum is
//!   that drum (ties, fingerings and everything else of the event compared). In the sound, its
//!   track's notes may play the drum's key on the drum channel instead of the pitch's, its
//!   setup at tick 0 (program, controllers, key signature) may differ, the other parts'
//!   melodic channels may be renumbered in order and port events go; the timing and
//!   velocity of every note stay compared.
//!
//! Any other difference is refused as `meaning.notation` or `meaning.sound`, placed at the
//! first one: `at` is `stream.label:bN` (the bar holding the differing event, `N` the beat by
//! the meter, as `%@allow` counts beats) or `mL:bN` (measure label `L`) when no bar holds it;
//! `line` is the line in the original when the event comes from it.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use ariolos_midi::Options as MidiOptions;
use ariolos_musicxml::measures::Measure;
use ariolos_musicxml::q::Q;
use ariolos_musicxml::timeline::{
    Anchor, DirEv, DirKind, EvKind, Event, Interval, Mark, Staff, Timeline, Transp,
};
use ariolos_musicxml::{interpret_source, interpret_source_engraved_slurs, Interpreted};
use ariolos_score::model::{Item, ScoreEntry, Top};
use ariolos_score::Score;
use serde_json::Value;

use crate::ir::Doc;
use crate::report::{Issue, Report};
use crate::LyError;

/// Compares `text`, the converted file, with `doc.source`, the original, under the changes in
/// `doc.report`.
pub fn check(doc: &Doc<'_>, text: &str) -> Result<(), LyError> {
    let original = doc.original()?;
    compare_with(doc.source, original, text, &doc.report).map_err(LyError::from)
}

/// Compares two texts (the original first) under `report`. `Err` is the refusal:
/// `meaning.notation`, `meaning.sound`, or `unverifiable` when our tools cannot read one.
pub fn compare(original: &str, result: &str, report: &Report) -> Result<(), Issue> {
    let it = interpret_source(original).map_err(|_| Issue::new("unverifiable"))?;
    compare_with(original, &it, result, report)
}

fn compare_with(
    original: &str,
    a: &Interpreted,
    result: &str,
    report: &Report,
) -> Result<(), Issue> {
    let b = interpret_source(result).map_err(|_| Issue::new("unverifiable"))?;
    let sides = [Side::new(original, a), Side::new(result, &b)];
    let allow = Allow::new(report, &sides[1]);
    // With slurs excused somewhere: both sides' slurs as LilyPond engraves them.
    let engraved = if allow.slurs.is_empty() {
        [None, None]
    } else {
        [engraved_slurs(&sides[0]), engraved_slurs(&sides[1])]
    };
    if let Some(found) = notation(&sides, &allow, &engraved) {
        return Err(place(Issue::new("meaning.notation"), &found, &sides));
    }
    if let Some(found) = sound(&sides, &allow)? {
        return Err(place(Issue::new("meaning.sound"), &found, &sides));
    }
    Ok(())
}

// ---- allowed differences ------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
struct Allow {
    section_label: bool,
    /// Texts of section labels that lost their `\bold` (`ly.mark_markup`), one per label.
    unbolded: Vec<String>,
    bar_numbers: bool,
    /// Where stems may differ, and where the placement of directions may.
    stems: Vec<Excuse>,
    placement: Vec<Excuse>,
    /// The crescendo texts written as commands (`ly.text_cresc`).
    dashes: Vec<Dash>,
    /// The staves written at sounding pitch (`ly.sounding`): the original's are read at
    /// sounding pitch.
    sounding: BTreeSet<(usize, u32)>,
    /// The bars whose slurs compare as LilyPond engraves them (`ly.slur_removed`,
    /// `ly.slur_order`).
    slurs: Vec<SlurExcuse>,
    /// Drum parts whose `midiInstrument` went (`ly.drums_midi`), by part index: their program
    /// is not compared (our tools play a drum part with its kit whatever it names).
    drum_programs: BTreeSet<usize>,
    /// Pitched staves written as drums (`ly.drum_part`).
    drums: Vec<DrumExcuse>,
}

/// A bar whose slurs compare as engraved: the staves that show its stream, [start, end).
type SlurExcuse = (BTreeSet<(usize, u32)>, Q, Q);

/// A pitched staff written as a drum staff: the staff, its part, the MIDI key of the pitch
/// its notes had, the drum they are now.
#[derive(Debug, Clone)]
struct DrumExcuse {
    staff: (usize, u32),
    key: u8,
    drum: String,
}

/// A crescendo text written as `\cresc`: the staves that show its stream, its bar and the bar
/// of its ending as [start, end) in the result, and whether its word was upright.
#[derive(Debug, Clone)]
struct Dash {
    staves: BTreeSet<(usize, u32)>,
    text: (Q, Q),
    end: (Q, Q),
    italic: bool,
}

/// Staves (part index, staff number) and the time from which a removed command acted.
#[derive(Debug, Clone)]
struct Excuse {
    staves: BTreeSet<(usize, u32)>,
    from: Q,
}

impl Allow {
    /// The allowances of `report`; the places of removed direction commands are read in
    /// `result`, whose streams and labels they name.
    fn new(report: &Report, result: &Side<'_>) -> Allow {
        let mut allow = Allow {
            section_label: report.has("ly.section_label"),
            ..Allow::default()
        };
        if report.has("ly.mark_markup") {
            allow.unbolded = report.unbolded_labels().to_vec();
        }
        for e in report.entries() {
            if e.code == "ly.layout_removed"
                && e.details.iter().any(|d| d.contains("currentBarNumber"))
            {
                allow.bar_numbers = true;
            }
        }
        for r in report.removed_directions() {
            let name = r.command.trim_start_matches('\\');
            let list = if crate::transforms::layout::sets_stem(name) {
                &mut allow.stems
            } else if name.starts_with("dynamic") || name.starts_with("textSpanner") {
                &mut allow.placement
            } else {
                continue;
            };
            let staves = result.staves_showing(&r.streams);
            let from = match &r.from {
                None => Some(Q::ZERO),
                Some(label) => (0..result.it.measures.len())
                    .find(|&k| result.label(k) == Some(label.as_str()))
                    .map(|k| result.it.measures[k].start),
            };
            // A place the result does not have excuses nothing.
            if let (Some(from), false) = (from, staves.is_empty()) {
                list.push(Excuse { staves, from });
            }
        }
        if report.has("ly.sounding") {
            for r in report.sounding_streams() {
                allow.sounding.extend(result.staves_showing(&r.streams));
            }
        }
        if report.has("ly.drums_midi") {
            let streams = report.drum_programs_removed();
            allow.drum_programs = result.staves_showing(streams).iter().map(|k| k.0).collect();
        }
        if report.has("ly.drum_part") {
            for d in report.drum_parts() {
                let staves = result.staves_showing(&d.streams);
                // One staff, the whole part: a part of other staves keeps its drum flag.
                let [staff] = staves.into_iter().collect::<Vec<_>>()[..] else {
                    continue;
                };
                let whole = result.staff_key.iter().filter(|k| k.0 == staff.0).count() == 1;
                if whole {
                    allow.drums.push(DrumExcuse {
                        staff,
                        key: d.pitch,
                        drum: d.drum.clone(),
                    });
                }
            }
        }
        if report.has("ly.slur_removed") || report.has("ly.slur_order") {
            for b in report.slur_bars() {
                let staves = result.staves_showing(std::slice::from_ref(&b.stream));
                let bar = (0..result.it.measures.len())
                    .find(|&k| result.label(k) == Some(b.label.as_str()))
                    .map(|k| &result.it.measures[k]);
                if let (Some(m), false) = (bar, staves.is_empty()) {
                    allow.slurs.push((staves, m.start, m.end));
                }
            }
        }
        if report.has("ly.text_cresc") {
            for c in report.cresc_texts() {
                let staves = result.staves_showing(std::slice::from_ref(&c.stream));
                let bar = |label: &str| {
                    (0..result.it.measures.len())
                        .find(|&k| result.label(k) == Some(label))
                        .map(|k| (result.it.measures[k].start, result.it.measures[k].end))
                };
                if let (Some(text), Some(end), false) =
                    (bar(&c.label), bar(&c.until), staves.is_empty())
                {
                    allow.dashes.push(Dash {
                        staves,
                        text,
                        end,
                        italic: c.italic,
                    });
                }
            }
        }
        allow
    }

    fn excused(list: &[Excuse], key: (usize, u32), t: Q) -> bool {
        list.iter().any(|e| t >= e.from && e.staves.contains(&key))
    }

    /// Whether the stem of an event of staff `key` at `t` is left out of the comparison.
    fn stem_free(&self, key: (usize, u32), t: Q) -> bool {
        Allow::excused(&self.stems, key, t)
    }

    /// Whether the placement of a direction of staff `key` at `t` is left out.
    fn placement_free(&self, key: (usize, u32), t: Q) -> bool {
        Allow::excused(&self.placement, key, t)
    }

    /// The drum a staff was written as (`ly.drum_part`).
    fn drum_staff(&self, key: (usize, u32)) -> Option<&DrumExcuse> {
        self.drums.iter().find(|d| d.staff == key)
    }

    /// Whether the slurs of an event of staff `key` at `t` compare as engraved.
    fn slurs_engraved(&self, key: (usize, u32), t: Q) -> bool {
        self.slurs
            .iter()
            .any(|(staves, from, to)| t >= *from && t < *to && staves.contains(&key))
    }
}

/// `s` read again with its slurs as LilyPond engraves them, when that reading has the same
/// voices and events (it always should; else no slur is excused).
fn engraved_slurs(s: &Side<'_>) -> Option<Interpreted> {
    let e = interpret_source_engraved_slurs(s.text).ok()?;
    let (x, y) = (&s.tl().voices, &e.timeline.voices);
    let same = x.len() == y.len()
        && x.iter().zip(y).all(|(a, b)| {
            a.events.len() == b.events.len()
                && a.events
                    .iter()
                    .zip(&b.events)
                    .all(|(p, q)| p.onset == q.onset)
        });
    same.then_some(e)
}

// ---- one side ------------------------------------------------------------------------------------

/// One of the two texts and what is read from it.
struct Side<'a> {
    text: &'a str,
    it: &'a Interpreted,
    /// Staff id -> (part index, staff number).
    staff_key: Vec<(usize, u32)>,
    /// Staff id -> the streams shown in it, with the Voice id they are shown in; empty when
    /// the `\score` walk and the interpretation disagree on the staves.
    streams: Vec<Vec<(Option<String>, String)>>,
}

impl<'a> Side<'a> {
    fn new(text: &'a str, it: &'a Interpreted) -> Side<'a> {
        let staff_key = it
            .timeline
            .staves
            .iter()
            .map(|s| (s.part, s.number))
            .collect();
        let mut streams = staff_streams(&it.score);
        if streams.len() != it.timeline.staves.len() {
            streams.clear();
        }
        Side {
            text,
            it,
            staff_key,
            streams,
        }
    }

    /// The staves (part index, staff number) that show any of `streams`.
    fn staves_showing(&self, streams: &[String]) -> BTreeSet<(usize, u32)> {
        self.streams
            .iter()
            .enumerate()
            .filter(|(_, shown)| shown.iter().any(|(_, s)| streams.contains(s)))
            .filter_map(|(id, _)| self.staff_key.get(id).copied())
            .collect()
    }

    /// The bar label of measure `k`, when the bars and the measure grid agree.
    fn label(&self, k: usize) -> Option<&str> {
        let ms = &self.it.score.measures;
        (ms.len() == self.it.measures.len())
            .then(|| ms.get(k).map(|m| m.label.as_str()))
            .flatten()
    }

    fn tl(&self) -> &Timeline {
        &self.it.timeline
    }
}

/// The first difference found: the side the differing item is in (true: the original),
/// where in time, in which staff (part index, staff number) and Voice.
#[derive(Debug, Clone, Default)]
struct Found {
    original: bool,
    at: Option<Q>,
    staff: Option<(usize, u32)>,
    voice: Option<String>,
}

impl Found {
    fn at(t: Q) -> Found {
        Found {
            original: true,
            at: Some(t),
            ..Found::default()
        }
    }
}

// ---- notation ------------------------------------------------------------------------------------

/// An element of a compared multiset: time, description, and the Voice id it is in.
type Elem = (Q, String, Option<String>);

fn count(v: &[Elem]) -> BTreeMap<(Q, &str), usize> {
    let mut m: BTreeMap<(Q, &str), usize> = BTreeMap::new();
    for (t, s, _) in v {
        *m.entry((*t, s.as_str())).or_default() += 1;
    }
    m
}

/// The first difference of two multisets: the earliest element in one and not the other,
/// with whether it is in `a` (at equal times `a`'s, the original's, whose line is useful).
fn first_diff(a: &[Elem], b: &[Elem]) -> Option<(Elem, bool)> {
    let (ca, cb) = (count(a), count(b));
    let mut best: Option<(Elem, bool)> = None;
    for (side, other, list, in_a) in [(&ca, &cb, a, true), (&cb, &ca, b, false)] {
        for ((t, s), n) in side {
            if other.get(&(*t, *s)).copied().unwrap_or(0) == *n {
                continue;
            }
            let Some(e) = list.iter().find(|(lt, ls, _)| lt == t && ls == s).cloned() else {
                continue;
            };
            if best.as_ref().is_none_or(|(b, _)| e.0 < b.0) {
                best = Some((e, in_a));
            }
            break;
        }
    }
    best
}

fn diff_sets(a: Vec<Elem>, b: Vec<Elem>) -> Option<Found> {
    first_diff(&a, &b).map(|((t, _, voice), original)| Found {
        original,
        at: Some(t),
        staff: None,
        voice,
    })
}

fn notation(
    sides: &[Side<'_>; 2],
    allow: &Allow,
    engraved: &[Option<Interpreted>; 2],
) -> Option<Found> {
    let [a, b] = sides;
    if let Some(f) = grid(&a.it.measures, &b.it.measures, allow) {
        return Some(f);
    }
    if let Some(f) = timing(a.tl(), b.tl()) {
        return Some(f);
    }
    if parts(a.tl(), allow) != parts(b.tl(), allow) || groups(a.tl()) != groups(b.tl()) {
        return Some(Found::at(Q::ZERO));
    }
    let staves_a: BTreeSet<(usize, u32)> = a.staff_key.iter().copied().collect();
    let staves_b: BTreeSet<(usize, u32)> = b.staff_key.iter().copied().collect();
    if staves_a != staves_b || a.staff_key.len() != b.staff_key.len() {
        return Some(Found::at(Q::ZERO));
    }
    for key in &staves_a {
        let sounding = allow.sounding.contains(key);
        let drum = allow.drum_staff(*key).is_some();
        let (sa, sb) = (
            staff_attrs(a, *key, sounding, drum),
            staff_attrs(b, *key, false, drum),
        );
        if let Some(mut f) = diff_sets(sa, sb) {
            f.staff = Some(*key);
            return Some(f);
        }
    }
    let ms = &a.it.measures;
    let (ea, eb) = (
        events(a, ms, allow, true, engraved[0].as_ref()),
        events(b, ms, allow, false, engraved[1].as_ref()),
    );
    let (da, db) = (directions(a, allow), directions(b, allow));
    let (da, db) = section_labels(da, db, allow);
    let (da, db) = cresc_dashes(da, db, allow);
    for key in &staves_a {
        for (x, y) in [(&ea, &eb), (&da, &db)] {
            let none = Vec::new();
            let xa = x.staves.get(key).cloned().unwrap_or_default();
            let yb = y.staves.get(key).unwrap_or(&none).clone();
            if let Some(mut f) = diff_sets(xa, yb) {
                f.staff = Some(*key);
                return Some(f);
            }
        }
    }
    let dedup = |v: &[Elem]| {
        let mut s: Vec<Elem> = Vec::new();
        for e in v {
            if !s.iter().any(|x| x.0 == e.0 && x.1 == e.1) {
                s.push(e.clone());
            }
        }
        s
    };
    if let Some(f) = diff_sets(dedup(&da.score), dedup(&db.score)) {
        return Some(f);
    }
    if let Some(f) = diff_sets(harmony(a), harmony(b)) {
        return Some(f);
    }
    None
}

/// The measure grids.
fn grid(a: &[Measure], b: &[Measure], allow: &Allow) -> Option<Found> {
    let key = |m: &Measure| {
        format!(
            "{:?}|{:?}|{}|{}/{}|{:?}|{:?}|{:?}",
            m.start,
            m.end,
            m.implicit,
            m.time.num,
            m.time.den,
            m.pos_offset,
            m.mid_times
                .iter()
                .map(|(t, s)| (*t, s.num, s.den))
                .collect::<Vec<_>>(),
            m.cadenzas,
        )
    };
    for k in 0..a.len().max(b.len()) {
        match (a.get(k), b.get(k)) {
            (Some(x), Some(y)) => {
                if key(x) != key(y) || (!allow.bar_numbers && x.number != y.number) {
                    return Some(Found::at(x.start.min(y.start)));
                }
            }
            (Some(x), None) | (None, Some(x)) => return Some(Found::at(x.start)),
            (None, None) => {}
        }
    }
    None
}

/// Score-wide timing as sets over time.
fn timing(a: &Timeline, b: &Timeline) -> Option<Found> {
    let lists = |tl: &Timeline| -> Vec<Vec<Elem>> {
        let e = |t: Q, s: String| (t, s, None);
        // An unwritten meter is LilyPond's 4/4 (`\time 4/4` at the start prints the same).
        let implicit = (!tl.times.iter().any(|(t, _, _)| *t == Q::ZERO))
            .then(|| e(Q::ZERO, "4/4/false".to_string()));
        vec![
            implicit
                .into_iter()
                .chain(
                    tl.times
                        .iter()
                        .map(|(t, _, s)| e(*t, format!("{}/{}/{}", s.num, s.den, s.numeric))),
                )
                .collect(),
            tl.partials
                .iter()
                .map(|(t, l)| e(*t, format!("{l:?}")))
                .collect(),
            tl.barlines.iter().map(|(t, s)| e(*t, s.clone())).collect(),
            tl.repeats
                .iter()
                .map(|(t, _, r)| e(*t, format!("{r:?}")))
                .collect(),
            tl.segno_repeats
                .iter()
                .map(|(t, _, r)| e(*t, format!("{r:?}")))
                .collect(),
            tl.volta_music
                .iter()
                .map(|(f, to, v)| e(*f, format!("{to:?}{v:?}")))
                .collect(),
            tl.cadenza_marks
                .iter()
                .map(|(t, on)| e(*t, on.to_string()))
                .collect(),
            tl.beat_rules
                .iter()
                .map(|(t, _, r)| e(*t, format!("{r:?}")))
                .collect(),
            vec![e(Q::ZERO, format!("unfolded {}", tl.unfolded))],
        ]
    };
    let set = |v: Vec<Elem>| {
        let mut out: Vec<Elem> = Vec::new();
        for x in v {
            if !out.iter().any(|y| y.0 == x.0 && y.1 == x.1) {
                out.push(x);
            }
        }
        out
    };
    for (x, y) in lists(a).into_iter().zip(lists(b)) {
        if let Some(f) = diff_sets(set(x), set(y)) {
            return Some(f);
        }
    }
    // Percent repeats, by staff.
    let pct = |tl: &Timeline| {
        let mut v: Vec<String> = tl
            .percents
            .iter()
            .map(|p| {
                let s = &tl.staves[p.staff];
                format!(
                    "{} {} {:?} {:?} {} {:?}",
                    s.part, s.number, p.start, p.len, p.count, p.beams
                )
            })
            .collect();
        v.sort();
        v
    };
    if pct(a) != pct(b) {
        return Some(Found::at(Q::ZERO));
    }
    None
}

/// The parts as compared. A drum part whose `midiInstrument` went (`ly.drums_midi`) leaves
/// its program out; a staff written as drums (`ly.drum_part`) its program and drum flag.
fn parts(tl: &Timeline, allow: &Allow) -> Vec<String> {
    tl.parts
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let drum_part = allow.drums.iter().any(|d| d.staff.0 == i);
            let free = drum_part || (p.drum && allow.drum_programs.contains(&i));
            let program = |m: &Option<String>| {
                if free {
                    return 0;
                }
                m.as_deref()
                    .and_then(ariolos_musicxml::gm_program)
                    .unwrap_or(1)
            };
            let changes: Vec<String> = p
                .changes
                .iter()
                .map(|c| format!("{:?} {:?} {:?} {}", c.at, c.name, c.abbr, program(&c.midi)))
                .collect();
            format!(
                "{:?}|{:?}|{}|{}|{}|{:?}",
                p.name,
                p.abbr,
                program(&p.midi),
                p.drum && !drum_part,
                p.staves.len(),
                changes
            )
        })
        .collect()
}

fn groups(tl: &Timeline) -> Vec<String> {
    tl.groups
        .iter()
        .map(|g| {
            format!(
                "{} {} {} {} {:?} {:?}",
                g.first, g.end, g.symbol, g.barline, g.name, g.abbr
            )
        })
        .collect()
}

/// The transposition in force on `st` at `t`.
fn transposition_at(st: &Staff, t: Q) -> Option<Transp> {
    st.transpositions
        .iter()
        .filter(|(x, _, _)| *x <= t)
        .max_by_key(|(x, seq, _)| (*x, *seq))
        .map(|(_, _, tr)| *tr)
}

/// The interval a transposition adds to the written pitch.
fn transposition_interval(tr: Transp) -> Interval {
    Interval {
        steps: tr.diatonic + 7 * tr.octave,
        halves: 2 * (tr.chromatic + 12 * tr.octave),
    }
}

/// The whole octaves of a transposition of whole octaves (0 for any other).
fn transposition_octaves(tr: Transp) -> i32 {
    if tr.diatonic == 0 && tr.chromatic == 0 {
        tr.octave
    } else {
        0
    }
}

/// A staff's clefs, keys and transpositions (time, value), a value restated at one time
/// counted once; drum flag and staff lines at time 0. With `sounding` (an original staff the
/// result writes at sounding pitch, `ly.sounding`) as it reads at sounding pitch: keys moved
/// by the transposition in force (the fifths `7 * chromatic - 12 * diatonic`), clefs an
/// octave mark further for a transposition of whole octaves, no transpositions. With `drum` (a
/// staff written as drums, `ly.drum_part`) without its drum flag, clefs and keys.
fn staff_attrs(s: &Side<'_>, key: (usize, u32), sounding: bool, drum: bool) -> Vec<Elem> {
    let mut out: Vec<Elem> = Vec::new();
    let mut add = |t: Q, v: String| {
        if !out.iter().any(|e| e.0 == t && e.1 == v) {
            out.push((t, v, None));
        }
    };
    for (id, st) in s.tl().staves.iter().enumerate() {
        if s.staff_key[id] != key {
            continue;
        }
        if drum {
            add(Q::ZERO, format!("staff {:?} {}", st.lines, st.clef_hidden));
            for (t, _, x) in &st.transpositions {
                add(*t, format!("transposition {x:?}"));
            }
            continue;
        }
        add(
            Q::ZERO,
            format!("staff {} {:?} {}", st.drum, st.lines, st.clef_hidden),
        );
        // LilyPond's defaults where nothing is written at the start: a staff starts in the
        // treble clef and C major, so `\clef treble` and `\key c \major` written there
        // (the transform `heads` writes them for strict assembly heads) print the same.
        let tr = |t: Q| transposition_at(st, t).filter(|_| sounding);
        let octave = |t: Q| tr(t).map_or(0, transposition_octaves);
        let fifths = |t: Q| tr(t).map_or(0, |x| 7 * x.chromatic - 12 * x.diatonic);
        if !st.drum && !st.clefs.iter().any(|(t, _, _)| *t == Q::ZERO) {
            let treble = ariolos_musicxml::timeline::Clef {
                sign: "G",
                line: Some(2),
                octave: octave(Q::ZERO),
            };
            add(Q::ZERO, format!("clef {treble:?}"));
        }
        for (t, seq, c) in &st.clefs {
            let mut c = c.clone();
            c.octave += octave(*t);
            let mut desc = format!("clef {c:?}");
            // The initial clef may also be the implicit treble clef above.
            let staff = (*t != Q::ZERO).then_some(id);
            grace_position(s.tl(), staff, *seq, *t, &mut desc);
            add(*t, desc);
        }
        if !st.drum && !st.keys.iter().any(|(t, _, _)| *t == Q::ZERO) {
            add(Q::ZERO, format!("key {} major", fifths(Q::ZERO)));
        }
        for (t, _, k) in &st.keys {
            add(*t, format!("key {} {}", k.fifths + fifths(*t), k.mode));
        }
        for (t, _, x) in &st.transpositions {
            if !sounding {
                add(*t, format!("transposition {x:?}"));
            }
        }
    }
    out
}

/// Elements by staff key, and the score-wide ones.
#[derive(Default)]
struct ByStaff {
    /// Ordered, so that an excuse that pairs elements across staves picks the same staff on
    /// every run.
    staves: BTreeMap<(usize, u32), Vec<Elem>>,
    score: Vec<Elem>,
}

/// The events of each staff; with `original`, the staves the result writes at sounding pitch
/// (`ly.sounding`) read at sounding pitch: heads moved by the transposition at their onset,
/// pitched rests by its whole octaves (the clef's octave mark). Where the slurs compare as
/// engraved (`Allow::slurs_engraved`), an event's slur marks are those of `engraved`, the
/// same event read with the slurs as LilyPond engraves them.
fn events(
    s: &Side<'_>,
    grid: &[Measure],
    allow: &Allow,
    original: bool,
    engraved: Option<&Interpreted>,
) -> ByStaff {
    let tl = s.tl();
    let mut out = ByStaff::default();
    // Where each tuplet bracket starts.
    let mut tuplet_start: HashMap<usize, Q> = HashMap::new();
    for v in &tl.voices {
        for ev in &v.events {
            for t in &ev.tuplets {
                let e = tuplet_start.entry(t.id).or_insert(ev.onset);
                *e = (*e).min(ev.onset);
            }
        }
    }
    for (vi, v) in tl.voices.iter().enumerate() {
        let mut grace_run = 0usize;
        let mut last_grace_onset: Option<Q> = None;
        for (ei, ev) in v.events.iter().enumerate() {
            let grace_index = if ev.grace.is_some() {
                if last_grace_onset == Some(ev.onset) {
                    grace_run += 1;
                } else {
                    grace_run = 0;
                }
                last_grace_onset = Some(ev.onset);
                grace_run
            } else {
                last_grace_onset = None;
                0
            };
            if matches!(ev.kind, EvKind::Skip) {
                continue;
            }
            let Some(&key) = s.staff_key.get(ev.staff) else {
                continue;
            };
            let src = v.name.clone();
            let stem_free = allow.stem_free(key, ev.onset);
            let shift = tl
                .staves
                .get(ev.staff)
                .filter(|_| original && allow.sounding.contains(&key))
                .and_then(|st| transposition_at(st, ev.onset));
            let slurs = engraved
                .filter(|_| allow.slurs_engraved(key, ev.onset))
                .map(|e| e.timeline.voices[vi].events[ei].marks.as_slice());
            let drum = allow.drum_staff(key).map(|d| (d, original));
            let desc = event_key(
                ev,
                grace_index,
                &tuplet_start,
                stem_free,
                v.null,
                shift,
                slurs,
                drum,
            );
            let list = out.staves.entry(key).or_default();
            // A whole-bar rest over several bars is one per bar.
            if matches!(ev.kind, EvKind::Rest { measure: true, .. }) {
                for (t, len) in split_at_bars(ev.onset, ev.dur, grid) {
                    list.push((t, format!("{desc}|{len:?}"), src.clone()));
                }
            } else {
                list.push((ev.onset, format!("{desc}|{:?}", ev.dur), src));
            }
        }
    }
    out
}

/// `[onset, onset + dur)` cut at the bar lines of `grid`.
fn split_at_bars(onset: Q, dur: Q, grid: &[Measure]) -> Vec<(Q, Q)> {
    let Ok(end) = onset.add(dur) else {
        return vec![(onset, dur)];
    };
    let mut out = Vec::new();
    let mut t = onset;
    // The grid is in time order: start at the first measure that ends after the onset.
    let first = grid.partition_point(|m| m.end <= t);
    for m in &grid[first..] {
        if m.start >= end {
            break;
        }
        if m.end <= t {
            continue;
        }
        let stop = m.end.min(end);
        let Ok(len) = stop.sub(t) else { break };
        out.push((t, len));
        t = stop;
    }
    if t < end {
        if let Ok(len) = end.sub(t) {
            out.push((t, len));
        }
    }
    out
}

/// The compared description of an event. With `slurs` (the marks of the event as engraved),
/// its slur marks are those, and `slur_open` / `slur_close` (which follow every written
/// `(` and `)`) are left out: their one notation effect, the melismas, is in the lyrics.
/// With `drum` (a staff written as drums, and whether this is the original): a head of the
/// original's pitch, or of the result's drum, is that drum, whatever its pitch, accidental and
/// note head.
#[allow(clippy::too_many_arguments)]
fn event_key(
    ev: &Event,
    grace_index: usize,
    tuplet_start: &HashMap<usize, Q>,
    stem_free: bool,
    null: bool,
    sounding: Option<Transp>,
    slurs: Option<&[Mark]>,
    drum: Option<(&DrumExcuse, bool)>,
) -> String {
    let kind = match &ev.kind {
        EvKind::Note(heads) => {
            let mut hs: Vec<String> = heads
                .iter()
                .map(|h| {
                    let as_drum = drum.filter(|(d, original)| match (original, h.drum) {
                        (true, None) => midi_key(h.pitch) == Some(d.key),
                        (false, Some((name, _, _))) => name == d.drum,
                        _ => false,
                    });
                    if let Some((d, _)) = as_drum {
                        return format!(
                            "drum {} {}{} {:?} {} {:?} {:?}",
                            d.drum,
                            u8::from(h.tie_start),
                            u8::from(h.tie_stop),
                            h.fingerings,
                            h.parenthesized,
                            h.repeat_tie.then_some(h.repeat_tie_dir),
                            h.let_ring.then_some(h.let_ring_dir),
                        );
                    }
                    // At sounding pitch; a drum note's pitch is only its place on the staff.
                    let pitch = match sounding {
                        Some(tr) if h.drum.is_none() => h
                            .pitch
                            .transposed(transposition_interval(tr))
                            .unwrap_or(h.pitch),
                        _ => h.pitch,
                    };
                    format!(
                        "{} {} {} {:?} {}{} {:?} {} {:?} {:?} {} {} {:?} {:?}",
                        pitch.step,
                        pitch.alter,
                        pitch.octave,
                        h.accidental,
                        u8::from(h.tie_start),
                        u8::from(h.tie_stop),
                        h.fingerings,
                        h.parenthesized,
                        h.drum.map(|d| d.0),
                        h.notehead,
                        h.harmonic,
                        h.hide_accidental,
                        h.repeat_tie.then_some(h.repeat_tie_dir),
                        h.let_ring.then_some(h.let_ring_dir),
                    )
                })
                .collect();
            hs.sort();
            format!("note {hs:?}")
        }
        EvKind::Rest { pos, measure } => {
            let octaves = sounding.map_or(0, transposition_octaves);
            let pos = pos.map(|p| {
                p.transposed(Interval {
                    steps: 7 * octaves,
                    halves: 24 * octaves,
                })
                .unwrap_or(p)
            });
            format!("rest {pos:?} {measure}")
        }
        EvKind::Skip => "skip".to_string(),
    };
    let grace = ev.grace.map(|g| {
        format!(
            "{} {:?} {} {grace_index}",
            g.slash, g.steal_previous, g.after
        )
    });
    let written = ev.written.map(|w| format!("{} {}", w.ty.name(), w.dots));
    let tuplets: Vec<String> = ev
        .tuplets
        .iter()
        .map(|t| format!("{}/{}@{:?}", t.actual, t.normal, tuplet_start.get(&t.id)))
        .collect();
    let is_slur = |m: &&Mark| matches!(m, Mark::Slur(..));
    let slur_marks: Vec<&Mark> = match slurs {
        Some(engraved) => engraved.iter().filter(is_slur).collect(),
        None => ev.marks.iter().filter(is_slur).collect(),
    };
    let trill = ev
        .marks
        .contains(&Mark::TrillSpan(ariolos_musicxml::timeline::Side::Start));
    let mut marks: Vec<String> = ev
        .marks
        .iter()
        // The span owns its sign. A neighbouring trill adds no second sign.
        .filter(|m| !is_slur(m) && !(trill && matches!(m, Mark::Ornament("trill-mark"))))
        .chain(slur_marks)
        .map(|m| match m {
            // Slur numbers are a voice's own counter.
            Mark::Slur(side, _) => format!("Slur({side:?})"),
            other => format!("{other:?}"),
        })
        .collect();
    marks.sort();
    if trill {
        marks.push(format!(
            "TrillDirection({:?})",
            match ev.trill_dir {
                Some(ariolos_score::model::Dir::Down) => "below",
                _ => "above",
            }
        ));
    }
    let slur_flags = match slurs {
        Some(_) => "- -".to_string(),
        None => format!("{} {}", ev.slur_open, ev.slur_close),
    };
    let mut lyrics: Vec<String> = ev
        .lyrics
        .iter()
        .map(|l| {
            let text: String = l.text.iter().map(|r| format!("{r:?}")).collect();
            format!(
                "{} {text} {} {} {:?} {}",
                l.verse, l.syllabic, l.extend, l.name, l.above
            )
        })
        .collect();
    lyrics.sort();
    let stem = if stem_free { None } else { ev.stem };
    format!(
        "{kind}|{grace:?}|{written:?}|{tuplets:?}|{marks:?}|{slur_flags} {:?}|{lyrics:?}|{stem:?}|{:?} {}|{:?}|{:?}|{} {null}",
        ev.grace_slur,
        ev.manual_beam,
        ev.auto_beam,
        ev.tremolo_beams,
        ev.turn_at,
        ev.melisma,
    )
}

/// The MIDI key of a pitch (`c'` is 60).
fn midi_key(p: ariolos_musicxml::timeline::SPitch) -> Option<u8> {
    const STEPS: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];
    let step = STEPS.get(usize::from(p.step))?;
    let alter = i32::from(p.alter);
    if alter % 2 != 0 {
        return None;
    }
    u8::try_from(12 * (i32::from(p.octave) + 1) + step + alter / 2)
        .ok()
        .filter(|k| *k < 128)
}

/// Directions LilyPond prints once for the whole score.
fn score_level(k: &DirKind) -> bool {
    matches!(
        k,
        DirKind::Tempo { .. }
            | DirKind::MetricRelation(..)
            | DirKind::Rehearsal { .. }
            | DirKind::MarkAuto(_)
            | DirKind::Segno
            | DirKind::Coda
            | DirKind::Signs { .. }
            | DirKind::Form { .. }
    )
}

fn dir_desc(d: &DirEv, placement_free: bool, after: bool) -> String {
    let placement = if placement_free { None } else { d.placement };
    format!("{:?}|{placement:?}|{after}", d.kind)
}

/// A change before, between or after grace heads differs in notation even when
/// their sounding beat and the MIDI pitches agree. The number is local to this beat.
fn grace_position(tl: &Timeline, staff: Option<usize>, seq: usize, at: Q, desc: &mut String) {
    use std::fmt::Write;
    let count = tl.previous_graces(seq, at);
    if count > 0 {
        let _ = write!(desc, "|after grace {count}");
    }
    // A clef or ottava can also be *before* all the graces in its voice.
    // In parallel voices the groups can start at different written times.
    if let Some(staff) = staff {
        if let Ok(remaining) = tl.staff_command_grace_time(seq, staff, at) {
            if remaining != Q::ZERO {
                let _ = write!(desc, "|grace time {remaining:?}");
            }
        }
    }
}

fn directions(s: &Side<'_>, allow: &Allow) -> ByStaff {
    let tl = s.tl();
    let mut out = ByStaff::default();
    let put = |staff: usize,
               voice: Option<String>,
               t: Q,
               d: &DirEv,
               after: bool,
               seq: Option<usize>,
               out: &mut ByStaff| {
        if score_level(&d.kind) {
            out.score.push((t, format!("{:?}", d.kind), None));
            return;
        }
        if let Some(&key) = s.staff_key.get(staff) {
            let free = allow.placement_free(key, t);
            let mut desc = dir_desc(d, free, after);
            if let Some(seq) = seq {
                let staff = matches!(d.kind, DirKind::OctaveShift(..)).then_some(staff);
                grace_position(tl, staff, seq, t, &mut desc);
            }
            out.staves.entry(key).or_default().push((t, desc, voice));
        }
    };
    for v in &tl.voices {
        for ev in &v.events {
            for d in &ev.dirs {
                put(ev.staff, v.name.clone(), ev.onset, d, false, None, &mut out);
            }
            for d in &ev.dirs_after {
                put(ev.staff, v.name.clone(), ev.onset, d, true, None, &mut out);
            }
        }
    }
    for p in &tl.parts {
        for td in &p.dirs {
            let Anchor::Time { staff, voice, at } = td.anchor;
            let name = voice
                .and_then(|v| tl.voices.get(v))
                .and_then(|v| v.name.clone());
            put(staff, name, at, &td.dir, false, Some(td.seq), &mut out);
        }
    }
    out
}

/// With `ly.section_label`: an original `\mark "text"` and a result `\sectionLabel "text"` at
/// the same time are the same element; with `ly.mark_markup`, also an original bold mark
/// whose label lost its `\bold` (one per label the report lists with that text).
fn section_labels(mut a: ByStaff, mut b: ByStaff, allow: &Allow) -> (ByStaff, ByStaff) {
    if !allow.section_label {
        return (a, b);
    }
    let mut unbolded = allow.unbolded.clone();
    let marks: Vec<(Q, String)> = a
        .score
        .iter()
        .filter_map(|(t, d, _)| {
            d.strip_prefix("Rehearsal { text: ")
                .map(|_| (*t, d.clone()))
        })
        .collect();
    for (t, desc) in marks {
        // The text as Debug of a String, from `Rehearsal { text: "…", bold: false }`.
        let rest = desc.strip_prefix("Rehearsal { text: ");
        let plain = rest.and_then(|r| r.strip_suffix(", bold: false }"));
        let bold = rest
            .and_then(|r| r.strip_suffix(", bold: true }"))
            .filter(|text| unbolded.iter().any(|u| format!("{u:?}") == *text));
        let Some(text) = plain.or(bold) else {
            continue;
        };
        let words = format!("Words([TextRun {{ text: {text}, italic: false, bold: false }}])|");
        let matches =
            |(lt, ld, _): &Elem| *lt == t && ld.starts_with(&words) && ld.ends_with("|false");
        // Only words the result has more often than the original in that staff stand for the
        // mark: the same text written as words on both sides is no label.
        let hit = b.staves.iter_mut().find_map(|(key, list)| {
            let had = a
                .staves
                .get(key)
                .map_or(0, |l| l.iter().filter(|e| matches(e)).count());
            if list.iter().filter(|e| matches(e)).count() <= had {
                return None;
            }
            let i = list.iter().position(&matches)?;
            Some(list.remove(i))
        });
        if hit.is_some() {
            if let Some(i) = a
                .score
                .iter()
                .position(|(lt, ld, _)| *lt == t && *ld == desc)
            {
                a.score.remove(i);
            }
            if plain.is_none() {
                if let Some(k) = unbolded.iter().position(|u| format!("{u:?}") == text) {
                    unbolded.remove(k);
                }
            }
        }
    }
    (a, b)
}

/// With `ly.text_cresc`: per crescendo text written as `\cresc`, the result may add one dash
/// start where both sides show the command's word with the same placement in the text's bar,
/// and one dash end, the result's next one after it, in the ending's bar where both sides
/// have a real ending (a dynamic, a hairpin or dash start); an upright word may print in
/// italic. Only in the staves that show the text's stream, nothing else.
fn cresc_dashes(mut a: ByStaff, mut b: ByStaff, allow: &Allow) -> (ByStaff, ByStaff) {
    for d in &allow.dashes {
        for key in &d.staves {
            let (Some(xa), Some(yb)) = (a.staves.get_mut(key), b.staves.get_mut(key)) else {
                continue;
            };
            if excuse_dashes(xa, yb, d) {
                break;
            }
        }
    }
    (a, b)
}

/// How often (`t`, `desc`) is in `v`.
fn occurs(v: &[Elem], t: Q, desc: &str) -> usize {
    v.iter().filter(|(u, s, _)| *u == t && s == desc).count()
}

fn excuse_dashes(xa: &mut [Elem], yb: &mut Vec<Elem>, d: &Dash) -> bool {
    let mut starts: Vec<(Q, String)> = yb
        .iter()
        .filter(|(t, s, _)| s.starts_with("Dashes(Start)|") && *t >= d.text.0 && *t < d.text.1)
        .map(|(t, s, _)| (*t, s.clone()))
        .collect();
    starts.sort();
    starts.dedup();
    for (t, start) in starts {
        if occurs(yb, t, &start) <= occurs(xa, t, &start) {
            continue;
        }
        // "Dashes(Start)|<placement>|false": the word has the same placement.
        let Some(place) = start
            .strip_prefix("Dashes(Start)|")
            .and_then(|r| r.strip_suffix("|false"))
        else {
            continue;
        };
        let word = |w: &str, italic: bool| {
            format!(
                "Words([TextRun {{ text: {w:?}, italic: {italic}, bold: false }}])|{place}|false"
            )
        };
        let Some(w) = ["cresc.", "dim.", "decresc."]
            .into_iter()
            .find(|w| occurs(yb, t, &word(w, true)) > 0)
        else {
            continue;
        };
        let (was, now) = (word(w, !d.italic), word(w, true));
        if occurs(xa, t, &was) == 0 || occurs(yb, t, &now) == 0 {
            continue;
        }
        let stop = "Dashes(Stop)|None|false";
        let Some(t2) = yb
            .iter()
            .filter(|(u, s, _)| *u > t && s.starts_with("Dashes(Stop)|"))
            .map(|(u, _, _)| *u)
            .min()
        else {
            continue;
        };
        let in_end = t2 >= d.end.0 && t2 < d.end.1;
        let ending = |v: &[Elem]| {
            v.iter().any(|(u, s, _)| {
                *u == t2
                    && (s.starts_with("Dynamic(")
                        || s.starts_with("Wedge { ty: \"crescendo\"")
                        || s.starts_with("Wedge { ty: \"diminuendo\"")
                        || s.starts_with("Dashes(Start)|"))
            })
        };
        if !in_end || occurs(yb, t2, stop) <= occurs(xa, t2, stop) || !ending(xa) || !ending(yb) {
            continue;
        }
        for (u, s) in [(t, start.as_str()), (t2, stop)] {
            if let Some(i) = yb.iter().position(|(x, y, _)| *x == u && y == s) {
                yb.remove(i);
            }
        }
        if d.italic {
            if let Some(e) = xa.iter_mut().find(|(x, y, _)| *x == t && *y == was) {
                e.1 = now;
            }
        }
        return true;
    }
    false
}

fn harmony(s: &Side<'_>) -> Vec<Elem> {
    let tl = s.tl();
    let key = |staff: usize| s.staff_key.get(staff).copied();
    let mut out: Vec<Elem> = tl
        .harmonies
        .iter()
        .map(|h| {
            (
                h.at,
                format!("{:?} {:?} {}", key(h.staff), h.harmony, h.print),
                None,
            )
        })
        .collect();
    out.extend(tl.figures.iter().map(|f| {
        (
            f.at,
            format!("{:?} {:?} {:?}", key(f.staff), f.dur, f.figures),
            None,
        )
    }));
    out
}

// ---- sound -----------------------------------------------------------------------------------------

/// Renders both sides with the reference and the expressive reading and compares the files
/// and bar maps. `Err` when a side does not render (`unverifiable`). With staves written as
/// drums (`ly.drum_part`) the files are compared as [`drum_sound`] makes them.
fn sound(sides: &[Side<'_>; 2], allow: &Allow) -> Result<Option<Found>, Issue> {
    let [a, b] = sides;
    let drums = drum_tracks(b, allow);
    for (expressive, opts) in [
        (false, MidiOptions::reference()),
        (true, MidiOptions::default()),
    ] {
        let ra = ariolos_midi::render_source_with(a.text, &opts)
            .map_err(|_| Issue::new("unverifiable"))?;
        let rb = ariolos_midi::render_source_with(b.text, &opts)
            .map_err(|_| Issue::new("unverifiable"))?;
        let (ma, mb) = if drums.is_empty() {
            (ra.midi.clone(), rb.midi.clone())
        } else {
            match (
                drum_sound(&ra.midi, &drums, true),
                drum_sound(&rb.midi, &drums, false),
            ) {
                (Some(x), Some(y)) => (x, y),
                _ => (ra.midi.clone(), rb.midi.clone()),
            }
        };
        // Where slurs compare as LilyPond engraves them, our expressive player still reads
        // the written ones (a `(` it ignores is a legato to the end): from the first such bar
        // on, those staves' note lengths may differ there, nothing else.
        let legato = if expressive {
            slur_windows(b, &rb.bar_map, allow)
        } else {
            Vec::new()
        };
        let free =
            |track: usize, tick: u64| legato.iter().any(|&(t, from)| t == track && tick >= from);
        if let Some(d) = crate::smf::compare_with(&ma, &mb, &free) {
            return Ok(Some(tick_place(b, &rb.bar_map, d.track, d.tick)));
        }
        if ra.bar_map != rb.bar_map {
            let bars = |v: &Value| v["bars"].as_array().cloned().unwrap_or_default();
            let (ba, bb) = (bars(&ra.bar_map), bars(&rb.bar_map));
            let k = ba.iter().zip(&bb).position(|(x, y)| x != y).unwrap_or(0);
            let tick = ba.get(k).and_then(|x| x["tick"].as_u64()).unwrap_or(0);
            return Ok(Some(tick_place(b, &rb.bar_map, 0, tick)));
        }
    }
    Ok(None)
}

/// A MIDI track of a staff written as drums: its index (track 0 is the conductor track, then
/// one per staff in score order), the key the original's notes play, the drum's key.
type DrumTrack = (usize, u8, u8);

/// The tracks of the staves written as drums (`ly.drum_part`), read in the result `s`.
fn drum_tracks(s: &Side<'_>, allow: &Allow) -> Vec<DrumTrack> {
    let tl = s.tl();
    let order: Vec<usize> = tl
        .parts
        .iter()
        .flat_map(|p| p.staves.iter().copied())
        .collect();
    let mut out = Vec::new();
    for d in &allow.drums {
        let Some(k) = order
            .iter()
            .position(|&id| s.staff_key.get(id) == Some(&d.staff))
        else {
            continue;
        };
        // The drum's key, from a note of it (a drum General MIDI lacks plays nothing).
        let key = tl.voices.iter().flat_map(|v| &v.events).find_map(|ev| {
            let EvKind::Note(heads) = &ev.kind else {
                return None;
            };
            heads.iter().find_map(|h| match h.drum {
                Some((name, key, _)) if name == d.drum => key,
                _ => None,
            })
        });
        if let Some(key) = key {
            out.push((k + 1, d.key, key));
        }
    }
    out
}

/// One decoded MIDI event: its tick and its bytes, status byte first.
type MidiEv = (u64, Vec<u8>);

/// The header chunk and the tracks of a standard MIDI file with only `MTrk` chunks.
fn midi_events(d: &[u8]) -> Option<(Vec<u8>, Vec<Vec<MidiEv>>)> {
    fn be32(d: &[u8], at: usize) -> Option<usize> {
        let b = d.get(at..at + 4)?;
        Some(u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize)
    }
    fn vlq(d: &[u8], i: &mut usize) -> Option<u64> {
        let mut v = 0u64;
        for _ in 0..4 {
            let b = *d.get(*i)?;
            *i += 1;
            v = (v << 7) | u64::from(b & 0x7f);
            if b & 0x80 == 0 {
                return Some(v);
            }
        }
        None
    }
    if d.get(0..4)? != b"MThd" {
        return None;
    }
    let mut at = 8usize.checked_add(be32(d, 4)?)?;
    let head = d.get(..at)?.to_vec();
    let mut tracks = Vec::new();
    while at < d.len() {
        if d.get(at..at + 4)? != b"MTrk" {
            return None;
        }
        let len = be32(d, at + 4)?;
        let body = d.get(at + 8..(at + 8).checked_add(len)?)?;
        at += 8 + len;
        let (mut i, mut tick, mut running) = (0usize, 0u64, 0u8);
        let mut evs = Vec::new();
        while i < body.len() {
            tick = tick.checked_add(vlq(body, &mut i)?)?;
            let first = *body.get(i)?;
            let status = if first & 0x80 != 0 {
                i += 1;
                first
            } else {
                running
            };
            let mut bytes = vec![status];
            match status {
                0xff => {
                    bytes.push(*body.get(i)?);
                    i += 1;
                    let n = usize::try_from(vlq(body, &mut i)?).ok()?;
                    bytes.extend_from_slice(body.get(i..i.checked_add(n)?)?);
                    i += n;
                }
                0xf0 | 0xf7 => {
                    let n = usize::try_from(vlq(body, &mut i)?).ok()?;
                    bytes.extend_from_slice(body.get(i..i.checked_add(n)?)?);
                    i += n;
                }
                s if s & 0x80 != 0 => {
                    running = s;
                    let n = if matches!(s & 0xf0, 0xc0 | 0xd0) {
                        1
                    } else {
                        2
                    };
                    bytes.extend_from_slice(body.get(i..i + n)?);
                    i += n;
                }
                _ => return None,
            }
            evs.push((tick, bytes));
        }
        tracks.push(evs);
    }
    Some((head, tracks))
}

/// A standard MIDI file of `head` and `tracks` ([`midi_events`]).
fn midi_file(head: &[u8], tracks: &[Vec<MidiEv>]) -> Vec<u8> {
    fn vlq(mut v: u64, out: &mut Vec<u8>) {
        let mut b = vec![(v & 0x7f) as u8];
        v >>= 7;
        while v > 0 {
            b.push((v & 0x7f) as u8 | 0x80);
            v >>= 7;
        }
        out.extend(b.iter().rev());
    }
    let mut out = head.to_vec();
    for t in tracks {
        let mut body = Vec::new();
        let mut last = 0u64;
        for (tick, bytes) in t {
            vlq(tick - last, &mut body);
            last = *tick;
            body.push(bytes[0]);
            match bytes[0] {
                0xff => {
                    body.push(bytes[1]);
                    vlq((bytes.len() - 2) as u64, &mut body);
                    body.extend_from_slice(&bytes[2..]);
                }
                0xf0 | 0xf7 => {
                    vlq((bytes.len() - 1) as u64, &mut body);
                    body.extend_from_slice(&bytes[1..]);
                }
                _ => body.extend_from_slice(&bytes[1..]),
            }
        }
        out.extend_from_slice(b"MTrk");
        out.extend_from_slice(&(body.len() as u32).to_be_bytes());
        out.extend(body);
    }
    out
}

/// The drum channel (10, zero-based 9).
const DRUM_CHANNEL: u8 = 9;

/// `ly.drum_part`: a MIDI file as compared when staves were written as drums. Our renderer
/// plays a drum staff on the drum channel and gives the melodic channels to the other parts
/// in order, so: port events go; melodic channels are renamed in order of first use; in each
/// drum track the notes (all of the original's key, or all of the drum's on the drum channel)
/// become the drum's key on the drum channel, and its setup at tick 0 (program, controllers,
/// key signature) goes. The timing and velocity of every note stay compared. `None` when a
/// drum track holds other notes (the files are then compared as they are).
fn drum_sound(d: &[u8], drums: &[DrumTrack], original: bool) -> Option<Vec<u8>> {
    let (head, mut tracks) = midi_events(d)?;
    let mut names: HashMap<u8, u8> = HashMap::new();
    let mut next = 0u8;
    for (k, t) in tracks.iter_mut().enumerate() {
        t.retain(|(_, b)| !(b[0] == 0xff && b.get(1) == Some(&0x21)));
        if let Some(&(_, from, to)) = drums.iter().find(|x| x.0 == k) {
            t.retain(|(tick, b)| {
                let setup = matches!(b[0] & 0xf0, 0xb0 | 0xc0) && b[0] < 0xf0
                    || (b[0] == 0xff && b.get(1) == Some(&0x59));
                !(*tick == 0 && setup)
            });
            for (_, b) in t.iter_mut() {
                if !matches!(b[0] & 0xf0, 0x80 | 0x90) || b[0] >= 0xf0 {
                    continue;
                }
                let (ch, key) = (b[0] & 0x0f, b[1]);
                let fits = if original {
                    key == from
                } else {
                    key == to && ch == DRUM_CHANNEL
                };
                if !fits {
                    return None;
                }
                b[0] = (b[0] & 0xf0) | DRUM_CHANNEL;
                b[1] = to;
            }
            continue;
        }
        for (_, b) in t.iter_mut() {
            if b[0] >= 0xf0 || b[0] < 0x80 {
                continue;
            }
            let ch = b[0] & 0x0f;
            if ch == DRUM_CHANNEL {
                continue;
            }
            let to = *names.entry(ch).or_insert_with(|| {
                let n = next;
                next += if next + 1 == DRUM_CHANNEL { 2 } else { 1 };
                n
            });
            b[0] = (b[0] & 0xf0) | to;
        }
    }
    Some(midi_file(&head, &tracks))
}

/// A MIDI track and tick as a staff and a score time: track 0 is the conductor track, then one
/// track per staff in score order; the bar map's played bars give the measure.
/// The (track, first tick) of each staff with bars whose slurs compare as engraved
/// (`Allow::slurs`), from the first such bar as the result's MIDI plays it.
fn slur_windows(s: &Side<'_>, bar_map: &Value, allow: &Allow) -> Vec<(usize, u64)> {
    let tl = s.tl();
    let bars = bar_map["bars"].as_array().cloned().unwrap_or_default();
    let mut out: Vec<(usize, u64)> = Vec::new();
    let staves: Vec<usize> = tl
        .parts
        .iter()
        .flat_map(|p| p.staves.iter().copied())
        .collect();
    for (staves_excused, from, _) in &allow.slurs {
        let Some(k) = s.it.measures.iter().position(|m| m.start == *from) else {
            continue;
        };
        let Some(tick) = bars
            .iter()
            .find(|b| b["measure"].as_u64() == u64::try_from(k).ok())
            .and_then(|b| b["tick"].as_u64())
        else {
            continue;
        };
        for (i, &id) in staves.iter().enumerate() {
            if s.staff_key
                .get(id)
                .is_some_and(|key| staves_excused.contains(key))
            {
                let track = i + 1;
                match out.iter_mut().find(|(t, _)| *t == track) {
                    Some(w) => w.1 = w.1.min(tick),
                    None => out.push((track, tick)),
                }
            }
        }
    }
    out
}

fn tick_place(s: &Side<'_>, bar_map: &Value, track: usize, tick: u64) -> Found {
    let tl = s.tl();
    let staff = tl
        .parts
        .iter()
        .flat_map(|p| p.staves.iter())
        .nth(track.wrapping_sub(1))
        .and_then(|&id| s.staff_key.get(id).copied());
    let bars = bar_map["bars"].as_array().cloned().unwrap_or_default();
    let bar = bars
        .iter()
        .rev()
        .find(|b| b["tick"].as_u64().is_some_and(|t| t <= tick));
    let at = bar.and_then(|b| {
        let k = usize::try_from(b["measure"].as_u64()?).ok()?;
        let m = s.it.measures.get(k)?;
        let ppq = u64::from(ariolos_midi::PPQ);
        let into = tick.saturating_sub(b["tick"].as_u64()?);
        let off = Q::new(i128::from(into), i128::from(ppq) * 4).ok()?;
        m.start.add(off).ok().map(|t| t.min(m.end))
    });
    Found {
        original: false,
        at,
        staff,
        voice: None,
    }
}

// ---- places ----------------------------------------------------------------------------------------

/// The refusal placed at `found`: `stream.label:bN` (or `mL:bN` when no stream is known) in
/// the names of the side the differing item is in, and the original's line of that bar.
fn place(issue: Issue, found: &Found, sides: &[Side<'_>; 2]) -> Issue {
    let side = &sides[usize::from(!found.original)];
    let (at, line) = locate_in(side, found.staff, found.voice.as_deref(), found.at);
    let mut issue = match at {
        Some(at) => issue.at(&at),
        None => issue,
    };
    if let (Some(line), true) = (line, found.original) {
        issue = issue.line(line);
    }
    issue
}

/// Where an event of `it` (the interpretation of `text`) is written: `stream.label:bN` and
/// the line of that bar, found from its staff, Voice id and time (our interpretation keeps
/// no source offsets).
pub(crate) fn locate(
    text: &str,
    it: &Interpreted,
    staff: usize,
    voice: Option<&str>,
    t: Q,
) -> (Option<String>, Option<u32>) {
    let side = Side::new(text, it);
    let key = side.staff_key.get(staff).copied();
    locate_in(&side, key, voice, Some(t))
}

fn locate_in(
    side: &Side<'_>,
    staff: Option<(usize, u32)>,
    voice: Option<&str>,
    t: Option<Q>,
) -> (Option<String>, Option<u32>) {
    let measures = &side.it.measures;
    let k = t
        .map(|t| ariolos_musicxml::measures::find(measures, t))
        .filter(|k| *k < measures.len());
    let beat = t.zip(k).and_then(|(t, k)| beat_of(&measures[k], t));
    let stream = staff.and_then(|key| {
        let id = side.staff_key.iter().position(|x| *x == key)?;
        let shown = side.streams.get(id)?;
        let by_voice = shown
            .iter()
            .find(|(v, _)| v.is_some() && v.as_deref() == voice)
            .or(shown.first())?;
        Some(by_voice.1.clone())
    });
    let label = k.map(|k| {
        side.label(k)
            .map_or_else(|| measures[k].number.to_string(), str::to_string)
    });
    let (bar, line) = match (stream, label) {
        (Some(stream), Some(label)) => {
            let bar = format!("{stream}.{label}");
            let line = crate::strict::bar_lines(side.text).get(&bar).copied();
            (bar, line)
        }
        (None, Some(label)) => (format!("m{label}"), None),
        _ => return (None, None),
    };
    let at = match beat {
        Some(b) => format!("{bar}:b{b}"),
        None => bar,
    };
    (Some(at), line)
}

/// Per `\new Staff` (and drum, rhythmic, tab staff) of the score, in order: the streams it
/// shows, through assemblies and the helpers around them, with the Voice id they are in.
fn staff_streams(score: &Score) -> Vec<Vec<(Option<String>, String)>> {
    let vars: HashMap<&str, &Item> = score
        .head
        .iter()
        .chain(&score.tail)
        .filter_map(|t| match t {
            Top::Assign(a) => Some((a.name.as_str(), &a.value)),
            _ => None,
        })
        .collect();
    let mut out = Vec::new();
    for top in score.head.iter().chain(&score.tail) {
        let Top::Score(s) = top else { continue };
        for e in &s.items {
            if let ScoreEntry::Item(it) = e {
                walk_tree(it, None, None, &vars, &mut out, 0);
            }
        }
    }
    out
}

fn walk_tree(
    it: &Item,
    voice: Option<&str>,
    staff: Option<usize>,
    vars: &HashMap<&str, &Item>,
    out: &mut Vec<Vec<(Option<String>, String)>>,
    depth: usize,
) {
    if depth > 32 {
        return;
    }
    match it {
        Item::Context(c) => match c.context.as_str() {
            "Staff" | "DrumStaff" | "RhythmicStaff" | "TabStaff" => {
                out.push(Vec::new());
                let k = out.len() - 1;
                walk_tree(&c.music, voice, Some(k), vars, out, depth + 1);
            }
            "Voice" | "DrumVoice" => {
                walk_tree(&c.music, c.name.as_deref(), staff, vars, out, depth + 1);
            }
            "Lyrics" | "ChordNames" | "FiguredBass" | "Dynamics" => {}
            _ => walk_tree(&c.music, voice, staff, vars, out, depth + 1),
        },
        Item::Sim(g) | Item::Seq(g) => {
            for x in &g.items {
                walk_tree(x, voice, staff, vars, out, depth + 1);
            }
        }
        Item::Mode(m) => walk_tree(&m.music, voice, staff, vars, out, depth + 1),
        Item::Repeat(r) => walk_tree(&r.music, voice, staff, vars, out, depth + 1),
        Item::BarRef(b) => {
            if let Some(k) = staff {
                let entry = (voice.map(str::to_string), b.stream.clone());
                if !out[k].contains(&entry) {
                    out[k].push(entry);
                }
            }
        }
        Item::Ref(r) => {
            if let Some(v) = vars.get(r.name.as_str()) {
                walk_tree(v, voice, staff, vars, out, depth + 1);
            }
        }
        _ => {}
    }
}

/// The 1-based beat of time `t` in measure `m`: simple meters count the denominator, compound
/// meters (6/8, 9/8, 12/8, 6/4, 6/16 ...) the dotted value; 3/8 counts dotted quarters too.
/// In a pickup the beats count as in a full bar ending at the bar line.
fn beat_of(m: &Measure, t: Q) -> Option<i128> {
    let sig = m.sig_at(t);
    let pos = m.position(t).ok()?;
    let (num, den) = (i128::from(sig.num), i128::from(sig.den));
    let compound = num % 3 == 0 && (num > 3 || den >= 8);
    let unit = if compound {
        Q::new(3, den).ok()?
    } else {
        Q::new(1, den).ok()?
    };
    Some(pos.floor_div(unit).ok()? + 1)
}
