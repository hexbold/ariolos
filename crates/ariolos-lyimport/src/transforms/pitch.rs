//! T4, pitch: `\transpose a b { … }` becomes the transposed music.
//!
//! Input: the model as read keeps `\transpose` as a `Verbatim { kind: "pitch_function" }`
//! whose text is in the source's note names ([`Doc::names`](crate::ir::Doc)), followed by its
//! music as the next item. That music's notes, chords, pitched rests and `\key` tonics are
//! respelled by the interval as LilyPond does it (the steps and the semitones of `b - a` are
//! added; spelled, never enharmonic); drum notes are untouched. Bar references inside the
//! music (`\transpose g af { \mel.13 | \mel.14 | }` in an assembly) transpose the bars they
//! name, so each of those bars must be used only there: `unfold` runs first and gives a bar
//! used again its own copy. The verbatim item goes, and a `{ }` music is written into the
//! list around it.
//!
//! `\transposition p` at the start of a staff (in its `\score` music, an assembly head or before
//! the first note of a stream's first bar) is written out as sounding pitch, first of all: every
//! note, chord and `\key` tonic of the bars, assemblies and `\score` music the staff shows moves by
//! `p - c'` (pitched rests by the clef's octave only, so they keep their place on the staff) and
//! the `\transposition` goes. An octave down (contrabass, guitar: `\transposition c`) gives the
//! clefs the octave mark, `\clef bass` (or `F`) to `\clef "bass_8"`, `treble` (`G`, `G2`, `violin`)
//! to `"treble_8"`, and a staff without a clef gets `\clef "treble_8"`: staff positions stay. Any
//! other interval keeps the clefs: the staff is then at concert pitch, as LilyPond plays it (its
//! MIDI also writes the sounding key). `\transposition c'` changes nothing and goes, wherever it
//! is.
//!
//! Report: `ly.transposed` (bars, detail the interval such as `g>af`), `ly.sounding` (bars,
//! details the `\transposition` pitch as english name and octave number such as `c3` or
//! `bf3`, `\clef` when the clefs changed, then the streams).
//! Refusals (`transposition`): a result beyond double accidentals (LilyPond would respell
//! it), quarter tones, a pitch function other than `\transpose`, music that refers to a
//! variable or holds a pitch this transform cannot read (another pitch function,
//! `\transposition`, chord or figure mode), a transposed bar that is also used elsewhere; for
//! `\transposition`: one later in the music (an instrument change), two different ones, an
//! octave up or several octaves, a clef without a v1 octave form (`alto`, `tenor`, `"bass_8"`
//! an octave further), another interval with no `\key` before the first note (the concert
//! key is then unwritten, LilyPond's MIDI has none), a drum staff, a stream or assembly another
//! staff shows too, a staff with a `\transpose`, chord or figure mode (the two together are not
//! verified).

use std::collections::HashMap;

use ariolos_score::model::{Alter, Bar, BarRef, Item, Pitch, Step};
use ariolos_score::NoteNames;

use crate::ir::Doc;
use crate::report::{Issue, Sounding};
use crate::transforms::visit::{self, Place};
use crate::LyError;

/// An interval as LilyPond adds it: diatonic steps and semitones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Interval {
    steps: i32,
    semitones: i32,
}

fn step_index(s: Step) -> i32 {
    match s {
        Step::C => 0,
        Step::D => 1,
        Step::E => 2,
        Step::F => 3,
        Step::G => 4,
        Step::A => 5,
        Step::B => 6,
    }
}

fn step_of(k: i32) -> Step {
    [
        Step::C,
        Step::D,
        Step::E,
        Step::F,
        Step::G,
        Step::A,
        Step::B,
    ][k.rem_euclid(7) as usize]
}

/// Semitones of the natural step above C.
fn natural(k: i32) -> i32 {
    [0, 2, 4, 5, 7, 9, 11][k.rem_euclid(7) as usize]
}

/// A pitch argument of `\transpose` (`g`, `af'`, `bf,,`) in `names`: absolute steps and
/// semitones from C0 (LilyPond's octave of a bare name is the one below middle C).
fn argument(word: &str, names: NoteNames) -> Option<(i32, i32)> {
    let name = word.trim_end_matches(['\'', ',']);
    let marks = &word[name.len()..];
    let up = marks.chars().filter(|&c| c == '\'').count() as i32;
    let down = marks.chars().filter(|&c| c == ',').count() as i32;
    let (step, quarter) = names.pitch(name)?;
    if quarter % 2 != 0 {
        return None;
    }
    let octave = 3 + up - down;
    let k = step_index(step);
    Some((
        octave * 7 + k,
        octave * 12 + natural(k) + i32::from(quarter / 2),
    ))
}

/// The interval of `\transpose from to`, and its report detail (`g>af`).
fn interval(lily: &str, names: NoteNames) -> Option<(Interval, String)> {
    let mut words = lily.split_whitespace();
    if words.next()? != "\\transpose" {
        return None;
    }
    let (a, b) = (words.next()?, words.next()?);
    if words.next().is_some() {
        return None;
    }
    let (from, to) = (argument(a, names)?, argument(b, names)?);
    let iv = Interval {
        steps: to.0 - from.0,
        semitones: to.1 - from.1,
    };
    let english = |w: &str| -> Option<String> {
        let name = w.trim_end_matches(['\'', ',']);
        let (step, quarter) = names.pitch(name)?;
        let alter = Alter::from_halves(quarter)?;
        Some(ariolos_score::vocab::pitch_name(step, alter))
    };
    let detail = format!("{}>{}", english(a)?, english(b)?);
    Some((iv, detail))
}

/// `p` moved by `iv`; `None` beyond double accidentals or for a quarter tone. A pitch without
/// octave (a key tonic) keeps none.
fn moved(p: &Pitch, iv: Interval) -> Option<Pitch> {
    if p.alter.halves() % 2 != 0 {
        return None;
    }
    let octave = i32::from(p.octave.unwrap_or(0));
    let k = step_index(p.step);
    let steps = octave * 7 + k + iv.steps;
    let semis = octave * 12 + natural(k) + i32::from(p.alter.halves() / 2) + iv.semitones;
    let new_octave = steps.div_euclid(7);
    let new_k = steps.rem_euclid(7);
    let alter = semis - (new_octave * 12 + natural(new_k));
    if !(-2..=2).contains(&alter) {
        return None;
    }
    let octave = match p.octave {
        Some(_) => Some(i8::try_from(new_octave).ok()?),
        None => None,
    };
    Some(Pitch {
        step: step_of(new_k),
        alter: Alter::from_halves(i8::try_from(alter * 2).ok()?)?,
        octave,
    })
}

/// Why music cannot be transposed here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stop {
    Pitch,
    Reference,
}

/// How a transposition moves the pitches: notes, chords and key tonics by `notes`, the
/// position of a pitched rest by `rests` (for `\transpose` the same; for sounding pitch only
/// the clef's octave, so the rest keeps its place on the staff).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Shift {
    notes: Interval,
    rests: Interval,
}

impl From<Interval> for Shift {
    fn from(iv: Interval) -> Shift {
        Shift {
            notes: iv,
            rests: iv,
        }
    }
}

/// Transposes every pitch in `it` in place and collects its bar references.
fn transpose_item(it: &mut Item, iv: Shift, refs: &mut Vec<BarRef>) -> Result<(), Stop> {
    let mv = |p: &mut Pitch| -> Result<(), Stop> {
        *p = moved(p, iv.notes).ok_or(Stop::Pitch)?;
        Ok(())
    };
    match it {
        Item::Note(n) => {
            if let Some(p) = n.pitch.as_mut() {
                mv(p)?;
            }
        }
        Item::Rest(r) => {
            if let Some(p) = r.position.as_mut() {
                *p = moved(p, iv.rests).ok_or(Stop::Pitch)?;
            }
        }
        Item::Chord(c) => {
            for n in &mut c.notes {
                if let Some(p) = n.pitch.as_mut() {
                    mv(p)?;
                }
            }
        }
        Item::Key(k) => mv(&mut k.tonic)?,
        Item::Tuplet(t) => transpose_list(&mut t.items, iv, refs)?,
        Item::Grace(g) => transpose_list(&mut g.items, iv, refs)?,
        Item::AfterGrace(a) => {
            transpose_item(&mut a.main, iv, refs)?;
            transpose_list(&mut a.items, iv, refs)?;
        }
        Item::Seq(g) | Item::Sim(g) => transpose_list(&mut g.items, iv, refs)?,
        Item::Context(c) => transpose_item(&mut c.music, iv, refs)?,
        Item::Repeat(r) => {
            transpose_item(&mut r.music, iv, refs)?;
            for alt in r.alternatives.iter_mut().flatten() {
                transpose_item(alt, iv, refs)?;
            }
        }
        Item::Mode(m) => transpose_item(&mut m.music, iv, refs)?,
        Item::BarRef(r) => refs.push(r.clone()),
        Item::Ref(_) | Item::Lyricsto(_) | Item::Addlyrics(_) | Item::Transposition(_) => {
            return Err(Stop::Reference);
        }
        Item::Verbatim(v) => {
            if matches!(
                v.kind.as_str(),
                "pitch_function" | "transposition" | "chord" | "figure"
            ) {
                return Err(Stop::Pitch);
            }
        }
        _ => {}
    }
    Ok(())
}

fn transpose_list(items: &mut [Item], iv: Shift, refs: &mut Vec<BarRef>) -> Result<(), Stop> {
    items
        .iter_mut()
        .try_for_each(|it| transpose_item(it, iv, refs))
}

/// One `\transpose` found and written out.
struct Done {
    place: Place,
    detail: String,
    refs: Vec<BarRef>,
    iv: Interval,
}

// ---- \transposition: sounding pitch ------------------------------------------------------------

/// Staff contexts whose `\transposition` this step writes out (a drum staff is refused).
const STAVES: &[&str] = &["Staff", "RhythmicStaff", "TabStaff", "DrumStaff"];

/// Deepest variable nesting followed.
const MAX_DEPTH: usize = 16;

/// What a staff of the `\score` shows and how its music starts.
#[derive(Debug, Default)]
struct StaffMusic {
    drum: bool,
    /// The `\transposition`s before its first note (in its `\score` music, an assembly head,
    /// its first bar).
    at_start: Vec<Pitch>,
    /// Every `\transposition` it shows.
    all: usize,
    /// Whether a `\clef` comes before its first note.
    clef_at_start: bool,
    /// Whether a `\key` comes before its first note.
    key_at_start: bool,
    /// A `\transpose` (a pitch function) or chord and figure mode in its music.
    pitch_function: bool,
    streams: Vec<String>,
    vars: Vec<String>,
}

/// The interval from `c'` to `p`; `None` for a quarter tone.
fn from_middle_c(p: &Pitch) -> Option<Interval> {
    if p.alter.halves() % 2 != 0 {
        return None;
    }
    let octave = i32::from(p.octave.unwrap_or(0));
    let k = step_index(p.step);
    Some(Interval {
        steps: octave * 7 + k - 28,
        semitones: octave * 12 + natural(k) + i32::from(p.alter.halves() / 2) - 48,
    })
}

/// The whole octaves of `iv`, when it is whole octaves.
fn octaves(iv: Interval) -> Option<i32> {
    (iv.steps % 7 == 0 && iv.semitones == iv.steps / 7 * 12).then_some(iv.steps / 7)
}

/// The report detail of a `\transposition` pitch: english name and octave number (`bf3`; `'`
/// and `,` are not allowed in a detail).
fn pitch_detail(p: &Pitch) -> String {
    let octave = i32::from(p.octave.unwrap_or(0));
    format!(
        "{}{octave}",
        ariolos_score::vocab::pitch_name(p.step, p.alter)
    )
}

struct Lookup<'a> {
    vars: HashMap<&'a str, &'a Item>,
    bars: HashMap<(&'a str, &'a str), &'a [Item]>,
}

impl<'a> Lookup<'a> {
    fn new(score: &'a ariolos_score::Score) -> Lookup<'a> {
        let vars = crate::transforms::tree::assigns(score)
            .map(|a| (a.name.as_str(), &a.value))
            .collect();
        let mut bars = HashMap::new();
        for m in &score.measures {
            for (stream, b) in &m.bars {
                if let Bar::Structured(b) = b {
                    bars.insert((stream.as_str(), m.label.as_str()), b.items.as_slice());
                }
            }
        }
        Lookup { vars, bars }
    }
}

/// Whether `it` takes time (a note, a rest, music).
fn timed(it: &Item) -> bool {
    !matches!(
        it,
        Item::Comment(_)
            | Item::Clef(_)
            | Item::Key(_)
            | Item::Time(_)
            | Item::Tempo(_)
            | Item::Partial(_)
            | Item::Barline(_)
            | Item::Barcheck(_)
            | Item::Mark(_)
            | Item::Command(_)
            | Item::Transposition(_)
            | Item::Ottava(_)
    ) && !matches!(it, Item::Verbatim(v) if v.kind != "pitch_function")
}

/// Reads the start of a staff's music: the `\transposition`s and whether a `\clef` comes before
/// the first note, through assemblies into the first bar. `false` once music has started.
fn start_scan(it: &Item, look: &Lookup<'_>, sm: &mut StaffMusic, depth: usize) -> bool {
    if depth > MAX_DEPTH {
        return false;
    }
    match it {
        Item::Transposition(t) => {
            sm.at_start.push(t.pitch);
            true
        }
        Item::Clef(_) => {
            sm.clef_at_start = true;
            true
        }
        Item::Key(_) => {
            sm.key_at_start = true;
            true
        }
        Item::Seq(g) => g.items.iter().all(|x| start_scan(x, look, sm, depth + 1)),
        Item::Sim(g) => {
            let mut all = true;
            for x in &g.items {
                all &= start_scan(x, look, sm, depth + 1);
            }
            all
        }
        Item::Context(c) => start_scan(&c.music, look, sm, depth + 1),
        Item::Ref(r) => match look.vars.get(r.name.as_str()) {
            Some(v) => start_scan(v, look, sm, depth + 1),
            None => false,
        },
        Item::BarRef(r) => {
            if let Some(items) = look.bars.get(&(r.stream.as_str(), r.label.as_str())) {
                for x in items.iter() {
                    if timed(x) {
                        break;
                    }
                    start_scan(x, look, sm, depth + 1);
                }
            }
            false
        }
        other => !timed(other),
    }
}

/// Collects what a staff's music shows: streams, variables, every `\transposition`, pitch
/// functions; each variable and bar once.
fn region(it: &Item, look: &Lookup<'_>, sm: &mut StaffMusic, depth: usize) {
    if depth > MAX_DEPTH {
        return;
    }
    crate::transforms::tree::walk(it, &mut |x| match x {
        Item::Transposition(_) => sm.all += 1,
        Item::Verbatim(v) if matches!(v.kind.as_str(), "pitch_function" | "chord" | "figure") => {
            sm.pitch_function = true;
        }
        Item::Ref(r) => {
            if let Some(v) = look.vars.get(r.name.as_str()) {
                if !sm.vars.contains(&r.name) {
                    sm.vars.push(r.name.clone());
                    region(v, look, sm, depth + 1);
                }
            }
        }
        Item::BarRef(r) if !sm.streams.contains(&r.stream) => {
            sm.streams.push(r.stream.clone());
        }
        _ => {}
    });
}

/// Every staff of the `\score` music in order, with what it shows.
fn staves(score: &ariolos_score::Score) -> Vec<StaffMusic> {
    let look = Lookup::new(score);
    let mut out = Vec::new();
    let Some(s) = crate::transforms::tree::score_block(score) else {
        return out;
    };
    for it in crate::transforms::tree::score_music(s) {
        each_staff(it, &mut |c| {
            let mut sm = StaffMusic {
                drum: c.context == "DrumStaff",
                ..StaffMusic::default()
            };
            start_scan(&c.music, &look, &mut sm, 0);
            region(&c.music, &look, &mut sm, 0);
            // The bars of the streams it shows.
            for m in &score.measures {
                for stream in &sm.streams.clone() {
                    if let Some(Bar::Structured(b)) = m.bars.get(stream) {
                        for x in &b.items {
                            crate::transforms::tree::walk(x, &mut |y| match y {
                                Item::Transposition(_) => sm.all += 1,
                                Item::Verbatim(v)
                                    if matches!(
                                        v.kind.as_str(),
                                        "pitch_function" | "chord" | "figure"
                                    ) =>
                                {
                                    sm.pitch_function = true;
                                }
                                _ => {}
                            });
                        }
                    }
                }
            }
            out.push(sm);
        });
    }
    out
}

/// Calls `f` on each staff context in `it`, in order (a staff inside a staff is not looked for).
fn each_staff<'a>(it: &'a Item, f: &mut dyn FnMut(&'a ariolos_score::model::Context)) {
    match it {
        Item::Context(c) if STAVES.contains(&c.context.as_str()) => f(c),
        Item::Context(c) => each_staff(&c.music, f),
        Item::Seq(g) | Item::Sim(g) => g.items.iter().for_each(|x| each_staff(x, f)),
        _ => {}
    }
}

fn each_staff_mut(it: &mut Item, f: &mut dyn FnMut(&mut ariolos_score::model::Context)) {
    match it {
        Item::Context(c) if STAVES.contains(&c.context.as_str()) => f(c),
        Item::Context(c) => each_staff_mut(&mut c.music, f),
        Item::Seq(g) | Item::Sim(g) => g.items.iter_mut().for_each(|x| each_staff_mut(x, f)),
        _ => {}
    }
}

/// How one staff is written at sounding pitch.
#[derive(Debug, Clone)]
struct Plan {
    shift: Shift,
    /// The octave clef for an octave transposition (`_8`); `None`: clefs stay.
    octave_clef: bool,
    /// Add `\clef "treble_8"` at the start (no clef before the first note).
    add_clef: bool,
    detail: String,
}

/// `item` without `\transposition`s, with `keys` its key tonics moved by the plan's interval,
/// with `octave_clef` its clefs given the octave mark below; `Err` for a clef without a v1
/// octave form.
fn heads_item(it: &mut Item, plan: &Plan, keys: bool) -> Result<(), Stop> {
    let mut bad = false;
    visit::lists_in(it, &mut |l| bad |= heads_list(l, plan, keys).is_err());
    let mut one = vec![std::mem::replace(
        it,
        Item::Seq(ariolos_score::model::Group { items: Vec::new() }),
    )];
    bad |= heads_list(&mut one, plan, keys).is_err();
    *it = one.pop().expect("one item");
    if bad {
        Err(Stop::Pitch)
    } else {
        Ok(())
    }
}

fn heads_list(items: &mut Vec<Item>, plan: &Plan, keys: bool) -> Result<(), Stop> {
    items.retain(|x| !matches!(x, Item::Transposition(_)));
    for x in items.iter_mut() {
        match x {
            Item::Key(k) if keys => {
                k.tonic = moved(&k.tonic, plan.shift.notes).ok_or(Stop::Pitch)?
            }
            Item::Clef(c) if plan.octave_clef => {
                // LilyPond's other names of the two clefs print the same.
                c.value = match c.value.trim_matches('"') {
                    "treble" | "violin" | "G" | "G2" => "treble_8".to_string(),
                    "bass" | "F" => "bass_8".to_string(),
                    _ => return Err(Stop::Pitch),
                };
            }
            _ => {}
        }
    }
    Ok(())
}

/// Writes every staff that starts with a `\transposition` other than `c'` at sounding pitch:
/// its bars' notes, chords and key tonics move by the interval (pitched rests by the clef's
/// octave only), its `\transposition` goes; for an octave down its clefs get the octave mark
/// (`\clef "bass_8"`, `"treble_8"`, the latter added where no clef is written), for another
/// interval they stay (a concert-pitch score). Refused (`transposition`): a
/// transposition later in the music or two different ones, an octave up or several octaves,
/// a clef without a v1 octave form, a drum staff, a stream another staff shows too, music
/// with a pitch function, chord or figure mode, a result beyond double accidentals.
fn sounding(doc: &mut Doc<'_>) -> Result<(), LyError> {
    let list = staves(&doc.score);
    // Comment lines that speak of the written octave or `\transposition` (at most three).
    let stale: Vec<String> = ariolos_lex::tokenize(doc.source)
        .iter()
        .filter(|t| {
            matches!(
                t.kind,
                ariolos_lex::Kind::LineComment | ariolos_lex::Kind::BlockComment
            )
        })
        .filter(|t| {
            let lower = t.text.to_lowercase();
            [
                "\\transposition",
                "8va",
                "octave above",
                "octave higher",
                "written an octave",
            ]
            .iter()
            .any(|w| lower.contains(w))
        })
        .take(3)
        .map(|t| format!("comment:{}", doc.line_at(t.start)))
        .collect();
    let mut plans: Vec<Option<Plan>> = Vec::new();
    let mut refused: Vec<Issue> = Vec::new();
    for sm in &list {
        let first = sm.at_start.first();
        let unison = first
            .is_some_and(|p| from_middle_c(p).is_some_and(|iv| iv.steps == 0 && iv.semitones == 0));
        let Some(p) = first.filter(|_| !unison) else {
            plans.push(None);
            continue;
        };
        let at = sm
            .streams
            .first()
            .cloned()
            .unwrap_or_else(|| "\\score".to_string());
        let iv = from_middle_c(p);
        let same = sm.at_start.iter().all(|q| q == p) && sm.all == sm.at_start.len();
        let octave = iv.and_then(octaves);
        let ok = iv.is_some()
            && same
            && !sm.drum
            && !sm.pitch_function
            && !sm.streams.is_empty()
            && matches!(octave, None | Some(-1))
            // At concert pitch an unwritten key is no longer C major: LilyPond writes no key
            // where the result would need one.
            && (octave.is_some() || sm.key_at_start);
        let Some(iv) = iv.filter(|_| ok) else {
            refused.push(Issue::new("transposition").at(&at));
            plans.push(None);
            continue;
        };
        let rests = Interval {
            steps: 7 * octave.unwrap_or(0),
            semitones: 12 * octave.unwrap_or(0),
        };
        plans.push(Some(Plan {
            shift: Shift { notes: iv, rests },
            octave_clef: octave.is_some(),
            add_clef: octave.is_some() && !sm.clef_at_start,
            detail: pitch_detail(p),
        }));
    }
    // A stream is written at sounding pitch only for the one staff that shows it.
    for (k, sm) in list.iter().enumerate() {
        if plans[k].is_none() {
            continue;
        }
        let shared = list.iter().enumerate().any(|(j, other)| {
            j != k
                && (other.streams.iter().any(|s| sm.streams.contains(s))
                    || other.vars.iter().any(|v| sm.vars.contains(v)))
        });
        if shared {
            refused.push(Issue::new("transposition").at(&sm.streams[0]));
        }
    }
    if !refused.is_empty() {
        refused.dedup();
        return Err(refused.into());
    }
    if plans.iter().all(Option::is_none) {
        return Ok(());
    }
    let at = |sm: &StaffMusic| sm.streams[0].clone();
    // The `\score` music of each staff.
    let mut k = 0;
    let mut bad: Option<String> = None;
    if let Some(s) = crate::transforms::tree::score_block_mut(&mut doc.score) {
        for it in crate::transforms::tree::score_music_mut(s) {
            each_staff_mut(it, &mut |c| {
                if let Some(plan) = &plans[k] {
                    if heads_item(&mut c.music, plan, true).is_err() {
                        bad = Some(at(&list[k]));
                    }
                    // `{ \transposition bf \clarinet }` leaves `{ \clarinet }`.
                    if let Item::Seq(g) = &mut *c.music {
                        if g.items.len() == 1 && matches!(g.items[0], Item::Ref(_)) {
                            *c.music = g.items.pop().expect("one item");
                        }
                    }
                    if plan.add_clef {
                        let clef = Item::Clef(ariolos_score::model::Clef {
                            value: "treble_8".to_string(),
                        });
                        match &mut *c.music {
                            Item::Seq(g) => g.items.insert(0, clef),
                            other => {
                                let music = std::mem::replace(
                                    other,
                                    Item::Seq(ariolos_score::model::Group { items: Vec::new() }),
                                );
                                *other = Item::Seq(ariolos_score::model::Group {
                                    items: vec![clef, music],
                                });
                            }
                        }
                    }
                }
                k += 1;
            });
        }
    }
    // Its assemblies and bars.
    for (sm, plan) in list.iter().zip(&plans) {
        let Some(plan) = plan else { continue };
        for name in &sm.vars {
            if let Some(a) = crate::transforms::tree::assign_mut(&mut doc.score, name) {
                if heads_item(&mut a.value, plan, true).is_err() {
                    bad = Some(at(sm));
                }
            }
        }
        let mut bars: Vec<String> = Vec::new();
        for m in &mut doc.score.measures {
            for stream in &sm.streams {
                let Some(Bar::Structured(b)) = m.bars.get_mut(stream) else {
                    continue;
                };
                let mut wrapped = Item::Seq(ariolos_score::model::Group {
                    items: std::mem::take(&mut b.items),
                });
                let mut refs = Vec::new();
                // The key tonics move with the notes (`transpose_item`).
                let ok = heads_item(&mut wrapped, plan, false).is_ok()
                    && transpose_item(&mut wrapped, plan.shift, &mut refs).is_ok()
                    && refs.is_empty();
                if let Item::Seq(g) = wrapped {
                    b.items = g.items;
                }
                if !ok {
                    bad = Some(format!("{stream}.{}", m.label));
                }
                if !bars.contains(&m.label) {
                    bars.push(m.label.clone());
                }
            }
        }
        let mut details: Vec<&str> = sm.streams.iter().map(String::as_str).collect();
        details.insert(0, &plan.detail);
        if plan.octave_clef {
            details.insert(1, "\\clef");
        }
        // Comments that may describe the old written octave stay as written: the report
        // names their lines (`comment:24`).
        details.extend(stale.iter().map(String::as_str));
        let bars: Vec<&str> = bars.iter().map(String::as_str).collect();
        doc.report.add_details("ly.sounding", &bars, &details);
        doc.report.sounding(Sounding {
            streams: sm.streams.clone(),
        });
    }
    if let Some(at) = bad {
        return Err(Issue::new("transposition").at(&at).into());
    }
    Ok(())
}

/// See the module documentation.
pub fn apply(doc: &mut Doc<'_>) -> Result<(), LyError> {
    sounding(doc)?;
    let names = doc.names;
    let mut done: Vec<Done> = Vec::new();
    let mut refused: Vec<Issue> = Vec::new();
    visit::all_lists(&mut doc.score, &mut |place, items| {
        let mut i = 0;
        while i < items.len() {
            match &items[i] {
                Item::Verbatim(v) if v.kind == "pitch_function" => {
                    let Some((iv, detail)) = interval(&v.lily, names) else {
                        refused.push(Issue::new("transposition").at(&place.at()));
                        i += 1;
                        continue;
                    };
                    if i + 1 >= items.len() {
                        refused.push(Issue::new("transposition").at(&place.at()));
                        i += 1;
                        continue;
                    }
                    let mut refs = Vec::new();
                    if transpose_item(&mut items[i + 1], iv.into(), &mut refs).is_err() {
                        refused.push(Issue::new("transposition").at(&place.at()));
                        i += 1;
                        continue;
                    }
                    items.remove(i);
                    if let Item::Seq(g) = &mut items[i] {
                        let inner = std::mem::take(&mut g.items);
                        let n = inner.len();
                        items.splice(i..=i, inner);
                        i += n;
                    } else {
                        i += 1;
                    }
                    done.push(Done {
                        place: place.clone(),
                        detail,
                        refs,
                        iv,
                    });
                }
                Item::Transposition(t) => {
                    let unison = t.pitch.step == Step::C
                        && t.pitch.alter.halves() == 0
                        && t.pitch.octave == Some(4);
                    if unison {
                        items.remove(i);
                        done.push(Done {
                            place: place.clone(),
                            detail: "\\transposition".to_string(),
                            refs: Vec::new(),
                            iv: Interval {
                                steps: 0,
                                semitones: 0,
                            },
                        });
                    } else {
                        refused.push(Issue::new("transposition").at(&place.at()));
                        i += 1;
                    }
                }
                Item::Verbatim(v) if v.kind == "transposition" => {
                    refused.push(Issue::new("transposition").at(&place.at()));
                    i += 1;
                }
                _ => i += 1,
            }
        }
    });
    if !refused.is_empty() {
        refused.dedup();
        return Err(refused.into());
    }
    if done.is_empty() {
        return Ok(());
    }
    // The bars named inside transposed music: each used once in the whole file.
    let uses = bar_uses(&doc.score);
    for d in &done {
        for r in &d.refs {
            let at = format!("{}.{}", r.stream, r.label);
            if uses.get(&(r.stream.clone(), r.label.clone())).copied() != Some(1) {
                return Err(Issue::new("transposition").at(&at).into());
            }
            let bar = crate::transforms::tree::measure_index(&doc.score.measures, &r.label)
                .and_then(|k| doc.score.measures[k].bars.get_mut(&r.stream));
            let Some(Bar::Structured(b)) = bar else {
                return Err(Issue::new("transposition").at(&at).into());
            };
            let mut inner = Vec::new();
            if transpose_list(&mut b.items, d.iv.into(), &mut inner).is_err() || !inner.is_empty() {
                return Err(Issue::new("transposition").at(&at).into());
            }
        }
        let bars: Vec<&str> = match d.place.bar() {
            Some(b) => vec![b],
            None => d.refs.iter().map(|r| r.label.as_str()).collect(),
        };
        if bars.is_empty() {
            doc.report.add("ly.transposed", None, Some(&d.detail));
        }
        for b in bars {
            doc.report.add("ly.transposed", Some(b), Some(&d.detail));
        }
    }
    Ok(())
}

/// How often each bar is referenced anywhere in the file.
fn bar_uses(score: &ariolos_score::Score) -> HashMap<(String, String), usize> {
    let mut uses = HashMap::new();
    let mut count = |it: &Item| {
        crate::transforms::tree::walk(it, &mut |x| {
            if let Item::BarRef(r) = x {
                *uses.entry((r.stream.clone(), r.label.clone())).or_default() += 1;
            }
        });
    };
    for t in score.head.iter().chain(&score.tail) {
        match t {
            ariolos_score::model::Top::Assign(a) => count(&a.value),
            ariolos_score::model::Top::Score(s) => {
                crate::transforms::tree::score_music(s).for_each(&mut count)
            }
            _ => {}
        }
    }
    uses
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(step: Step, alter: i8, octave: i8) -> Pitch {
        Pitch {
            step,
            alter: Alter::from_halves(alter * 2).unwrap(),
            octave: Some(octave),
        }
    }

    #[test]
    fn transposition_is_spelled() {
        let (iv, detail) = interval("\\transpose g af", NoteNames::English).unwrap();
        assert_eq!(detail, "g>af");
        // a minor second up: b -> c, e -> f, fs -> g, g -> af
        assert_eq!(moved(&p(Step::B, 0, 4), iv), Some(p(Step::C, 0, 5)));
        assert_eq!(moved(&p(Step::E, 0, 4), iv), Some(p(Step::F, 0, 4)));
        assert_eq!(moved(&p(Step::F, 1, 4), iv), Some(p(Step::G, 0, 4)));
        assert_eq!(moved(&p(Step::G, 0, 3), iv), Some(p(Step::A, -1, 3)));
        // beyond a double flat
        assert_eq!(moved(&p(Step::C, -2, 4), iv), None);
        // deutsch names, down an octave and a third
        let (iv, detail) = interval("\\transpose c' a,", NoteNames::Deutsch).unwrap();
        assert_eq!(detail, "c>a");
        assert_eq!(moved(&p(Step::C, 0, 4), iv), Some(p(Step::A, 0, 2)));
        let (iv, _) = interval("\\transpose c es", NoteNames::Deutsch).unwrap();
        assert_eq!(moved(&p(Step::A, 0, 4), iv), Some(p(Step::C, 0, 5)));
        assert!(interval("\\relative c'", NoteNames::English).is_none());
    }

    /// A strict-shaped piece: bars `cb.1`, `cb.2`, the assembly head `head`, and the staff's
    /// `\score` music `music` around `\contrabass`.
    fn piece(bar1: &str, bar2: &str, head: &str, music: &str) -> String {
        format!(
            "\\version \"2.26.0\"\n\\language \"english\"\n\\header {{ title = \"T\" tagline = ##f }}\n\
             cb.1 = {{ {bar1} }}\ncb.2 = {{ {bar2} }}\n\
             contrabass = {{ {head} \\cb.1 | \\cb.2 | \\bar \"|.\" }}\n\
             \\score {{\n  \\new Staff \\with {{ midiInstrument = \"contrabass\" }} {music}\n  \\layout {{}}\n  \\midi {{}}\n}}\n"
        )
    }

    fn import(src: &str) -> Result<crate::LyImport, Vec<String>> {
        match crate::import_ly(src, &crate::Options::default()) {
            Ok(r) => Ok(r),
            Err(LyError::Refused(v)) => Err(v.into_iter().map(|i| i.code).collect()),
            Err(e) => panic!("{e:?}"),
        }
    }

    const HEAD: &str = "\\clef bass \\key c \\major \\time 4/4";

    #[test]
    fn a_transposition_at_the_start_is_written_at_sounding_pitch() {
        for (what, src, bar1, clef) in [
            (
                "in the \\score music",
                piece("c1", "d1", HEAD, "{ \\transposition c \\contrabass }"),
                "c,1",
                "\\clef \"bass_8\"",
            ),
            (
                "in the first bar",
                piece("\\transposition c c1", "d1", HEAD, "\\contrabass"),
                "c,1",
                "\\clef \"bass_8\"",
            ),
            (
                "another name of the clef",
                piece(
                    "c1",
                    "d1",
                    "\\clef F \\key c \\major \\time 4/4",
                    "{ \\transposition c \\contrabass }",
                ),
                "c,1",
                "\\clef \"bass_8\"",
            ),
            (
                "a clarinet in A, concert pitch",
                piece(
                    "c''1",
                    "d''1",
                    "\\clef treble \\key c \\major \\time 4/4",
                    "{ \\transposition a \\contrabass }",
                ),
                "a'1",
                "\\clef treble \\key a \\major",
            ),
        ] {
            let got = import(&src).unwrap_or_else(|e| panic!("{what}: {e:?}"));
            assert!(
                got.text.contains(&format!("cb.1 = {{ {bar1} }}")),
                "{what}: {}",
                got.text
            );
            assert!(got.text.contains(clef), "{what}: {}", got.text);
            assert!(!got.text.contains("\\transposition"), "{what}");
            assert!(got.report.iter().any(|e| e.code == "ly.sounding"), "{what}");
        }
    }

    #[test]
    fn a_transposition_that_cannot_be_written_out_is_refused() {
        // The contrabass assembly shown by a cello staff too.
        let shared = piece("c1", "d1", HEAD, "{ \\transposition c \\contrabass }")
            .replacen("\\new Staff", "<< \\new Staff", 1)
            .replacen(
                "  \\layout",
                "  \\new Staff \\with { midiInstrument = \"cello\" } \\contrabass >>\n  \\layout",
                1,
            );
        for (what, src) in [
            (
                "an instrument change",
                piece(
                    "c1",
                    "\\transposition bf d1",
                    HEAD,
                    "{ \\transposition c \\contrabass }",
                ),
            ),
            (
                "only later",
                piece("c1", "\\transposition c d1", HEAD, "\\contrabass"),
            ),
            (
                "an octave up",
                piece("c1", "d1", HEAD, "{ \\transposition c'' \\contrabass }"),
            ),
            (
                "two octaves down",
                piece("c1", "d1", HEAD, "{ \\transposition c, \\contrabass }"),
            ),
            (
                "a clef without a v1 octave form",
                piece(
                    "c1",
                    "d1",
                    "\\clef alto \\key c \\major \\time 4/4",
                    "{ \\transposition c \\contrabass }",
                ),
            ),
            ("an assembly another staff shows", shared.clone()),
            (
                "a \\transpose in the staff",
                piece(
                    "c1",
                    "d1",
                    HEAD,
                    "{ \\transposition c \\transpose c d \\contrabass }",
                ),
            ),
            (
                "another interval without a written key",
                piece(
                    "c1",
                    "d1",
                    "\\clef bass \\time 4/4",
                    "{ \\transposition bf \\contrabass }",
                ),
            ),
        ] {
            assert_eq!(
                import(&src).err(),
                Some(vec!["transposition".to_string()]),
                "{what}"
            );
        }
        // The refusal is the transposition's: without it the shared assembly is refused only
        // later, by `heads` (`asm.streams`).
        let plain = shared.replace("{ \\transposition c \\contrabass }", "\\contrabass");
        assert_eq!(import(&plain).err(), Some(vec!["asm.streams".to_string()]));
    }
}
