//! T3, score tree: the `\score` music as contexts that show assemblies, every
//! assembly a plain `{ }` of bar references.
//!
//! - Helpers that take no time (`globalMusic = { \key d \major \time 4/4 \tempo … }`,
//!   `\global`) are written out where they are used: in the `\score` music
//!   (`{ \globalMusic \part }`, `<< \global \part >>`), in assemblies and in bars. Their
//!   commands land where the transform `heads` finds them. Comments and `|` inside a helper are
//!   left out of the copies; a helper's own comments stay at its place as top-level comments
//!   (in the file head they stay head comments). The definition goes once nothing
//!   refers to it any more.
//! - A pickup helper (`\partial 4 \vcPickup |`, `vcPickup = { c4\mp }`) becomes bar `0` of its
//!   assembly's stream: the `\partial` stands before it in the assembly (or opens the helper)
//!   and has the helper's length, and no bar `0` of that stream exists. In the file head the
//!   comment lines directly above it (no blank line between) become bar `0`'s comments.
//! - A `\drummode` assembly (`cymbals = \drummode { \cymbals.1 | … }`) loses the `\drummode`:
//!   each of its bars is drum music itself (`cymbals.1 = \drummode { … }`) or holds no notes.
//!
//! - Music outside bar variables (a shown variable of music, music written in a staff or voice
//!   context of the `\score`) is cut into bars on the original's grid by
//!   [`bars`](crate::transforms::bars), after the helpers and pickups above; bar references
//!   written in a context get an assembly there too.
//!
//! What is left of music outside bar variables is refused (`inline`). Contexts the front does
//! not draw (ChordNames, FiguredBass, Dynamics …) stay; the strict check refuses them
//! (`staff.context`). A `\change Staff` stays too, also from a helper; `staves` places it.
//!
//! Report: `ly.inlined` (detail the helper, once per use), `ly.pickup` (bar `0`, detail the
//! helper), `ly.drummode` (detail the assembly); `bars` has its own codes.
//! Refusals: `context` (`\context` music, forbidden in strict notation), `inline` (music outside
//! bar variables that `bars` leaves), `helper` (a variable this transform cannot write out: one
//! that refers to itself, refers to assemblies or is defined twice; also left in a bar), `pickup`
//! (a pickup helper that cannot become bar `0`), `drummode` (a `\drummode` assembly with bars in
//! note mode); and the refusals of `bars`.
//!
//! The functions marked `pub(crate)` are shared with `bars`, `unfold` and `heads`: they read
//! the same `\score` tree and assemblies.

use std::collections::{BTreeMap, HashMap, HashSet};

use ariolos_musicxml::q::Q;
use ariolos_score::model::{
    Bar, BarRef, Base, DrumMode, Duration, Group, Item, Measure, ModeKind, ScoreEntry, ScoreItems,
    StructuredBar, Top, TopAssign,
};
use ariolos_score::Score;

use crate::ir::Doc;
use crate::report::Issue;
use crate::LyError;

/// How deep helpers may refer to helpers before the import gives up.
const MAX_HELPER_DEPTH: usize = 16;

/// See the module documentation.
pub fn apply(doc: &mut Doc<'_>) -> Result<(), LyError> {
    if score_block(&doc.score).is_none() {
        return Ok(());
    }
    check_contexts(doc)?;
    unwrap_drummode(doc)?;
    inline_helpers(doc)?;
    pickups(doc)?;
    crate::transforms::bars::apply(doc)?;
    check_music(doc)?;
    Ok(())
}

// ---- shared reading of the model ----------------------------------------------------------

/// The single `\score` block (the read stage and the guard leave exactly one or none).
pub(crate) fn score_block(score: &Score) -> Option<&ScoreItems> {
    score.head.iter().chain(&score.tail).find_map(|t| match t {
        Top::Score(s) => Some(s),
        _ => None,
    })
}

pub(crate) fn score_block_mut(score: &mut Score) -> Option<&mut ScoreItems> {
    score
        .head
        .iter_mut()
        .chain(score.tail.iter_mut())
        .find_map(|t| match t {
            Top::Score(s) => Some(s),
            _ => None,
        })
}

/// The music entries of `\score` (not its blocks).
pub(crate) fn score_music_mut(s: &mut ScoreItems) -> impl Iterator<Item = &mut Item> {
    s.items.iter_mut().filter_map(|e| match e {
        ScoreEntry::Item(it) => Some(it),
        ScoreEntry::Block(_) => None,
    })
}

pub(crate) fn score_music(s: &ScoreItems) -> impl Iterator<Item = &Item> {
    s.items.iter().filter_map(|e| match e {
        ScoreEntry::Item(it) => Some(it),
        ScoreEntry::Block(_) => None,
    })
}

/// The top-level assignments, head then tail.
pub(crate) fn assigns(score: &Score) -> impl Iterator<Item = &TopAssign> {
    score
        .head
        .iter()
        .chain(&score.tail)
        .filter_map(|t| match t {
            Top::Assign(a) => Some(a),
            _ => None,
        })
}

pub(crate) fn assigns_mut(score: &mut Score) -> impl Iterator<Item = &mut TopAssign> {
    score
        .head
        .iter_mut()
        .chain(score.tail.iter_mut())
        .filter_map(|t| match t {
            Top::Assign(a) => Some(a),
            _ => None,
        })
}

/// The definition of variable `name`.
pub(crate) fn assign<'a>(score: &'a Score, name: &str) -> Option<&'a TopAssign> {
    assigns(score).find(|a| a.name == name)
}

pub(crate) fn assign_mut<'a>(score: &'a mut Score, name: &str) -> Option<&'a mut TopAssign> {
    assigns_mut(score).find(|a| a.name == name)
}

/// Calls `f` on `it` and every item inside it, parents first.
pub(crate) fn walk<'a>(it: &'a Item, f: &mut dyn FnMut(&'a Item)) {
    f(it);
    match it {
        Item::Seq(g) | Item::Sim(g) => g.items.iter().for_each(|x| walk(x, f)),
        Item::Tuplet(t) => t.items.iter().for_each(|x| walk(x, f)),
        Item::Grace(g) => g.items.iter().for_each(|x| walk(x, f)),
        Item::AfterGrace(a) => {
            walk(&a.main, f);
            a.items.iter().for_each(|x| walk(x, f));
        }
        Item::Context(c) => walk(&c.music, f),
        Item::Repeat(r) => {
            walk(&r.music, f);
            r.alternatives.iter().flatten().for_each(|x| walk(x, f));
        }
        Item::Lyricsto(l) => walk(&l.music, f),
        Item::Addlyrics(l) => walk(&l.music, f),
        Item::Mode(m) => walk(&m.music, f),
        _ => {}
    }
}

/// Whether `it` holds a bar reference.
pub(crate) fn has_bar_refs(it: &Item) -> bool {
    let mut found = false;
    walk(it, &mut |x| found |= matches!(x, Item::BarRef(_)));
    found
}

/// The variable `value` is an assembly: bar references in a `{ }` (also inside a `\drummode`,
/// which this transform removes).
pub(crate) fn is_assembly(value: &Item) -> bool {
    let inner = match value {
        Item::Mode(m) => &*m.music,
        other => other,
    };
    matches!(inner, Item::Seq(_)) && has_bar_refs(inner)
}

/// The names of the assemblies the `\score` shows, in score order, each once.
pub(crate) fn shown_assemblies(score: &Score) -> Vec<String> {
    let Some(block) = score_block(score) else {
        return Vec::new();
    };
    let mut out: Vec<String> = Vec::new();
    for music in score_music(block) {
        walk(music, &mut |x| {
            if let Item::Ref(r) = x {
                let shown = assign(score, &r.name).is_some_and(|a| is_assembly(&a.value));
                if shown && !out.contains(&r.name) {
                    out.push(r.name.clone());
                }
            }
        });
    }
    out
}

/// The bar of `stream` in the measure labelled `label`.
pub(crate) fn bar<'a>(score: &'a Score, stream: &str, label: &str) -> Option<&'a Bar> {
    measure_index(&score.measures, label).and_then(|k| score.measures[k].bars.get(stream))
}

/// The measure labelled `label` (labels are unique: the parser refuses a bar defined twice).
/// Labels usually count up by one from the first: that place is tried first, so a lookup per
/// bar reference stays linear in the piece.
pub(crate) fn measure_index(
    measures: &[ariolos_score::model::Measure],
    label: &str,
) -> Option<usize> {
    let number = |l: &str| l.parse::<usize>().ok();
    let first = measures.first().and_then(|m| number(&m.label));
    if let (Some(first), Some(n)) = (first, number(label)) {
        let guess = n.checked_sub(first);
        if let Some(k) = guess.filter(|&k| measures.get(k).is_some_and(|m| m.label == label)) {
            return Some(k);
        }
    }
    measures.iter().position(|m| m.label == label)
}

/// Code tokens of `source` (comments left out).
fn code_tokens(source: &str) -> Vec<ariolos_lex::Token> {
    ariolos_lex::tokenize(source)
        .into_iter()
        .filter(|t| {
            !matches!(
                t.kind,
                ariolos_lex::Kind::LineComment | ariolos_lex::Kind::BlockComment
            )
        })
        .collect()
}

/// The line of the definition `name = …` in the source, if it is there.
pub(crate) fn def_line(doc: &Doc<'_>, name: &str) -> Option<u32> {
    let toks = code_tokens(doc.source);
    toks.windows(2)
        .find(|w| w[0].text == name && w[1].kind == ariolos_lex::Kind::Equals)
        .map(|w| doc.line_at(w[0].start))
}

/// The line of the first reference `\name` in the source, if it is there.
pub(crate) fn ref_line(doc: &Doc<'_>, name: &str) -> Option<u32> {
    let want = format!("\\{name}");
    code_tokens(doc.source)
        .iter()
        .find(|t| t.text == want)
        .map(|t| doc.line_at(t.start))
}

/// An issue placed at variable `name` (its definition's line).
pub(crate) fn at_var(doc: &Doc<'_>, code: &str, name: &str) -> Issue {
    let issue = Issue::new(code).at(name);
    match def_line(doc, name).or_else(|| ref_line(doc, name)) {
        Some(line) => issue.line(line),
        None => issue,
    }
}

/// Length in whole notes of a duration.
pub(crate) fn dur_len(d: &Duration) -> Option<Q> {
    let mut v = match d.base {
        Base::Fraction(n) => Q::new(1, i128::from(n)).ok()?,
        Base::Breve => Q::int(2),
        Base::Longa => Q::int(4),
        Base::Maxima => Q::int(8),
    };
    let dots = u32::from(d.dots.map_or(0, |x| x.get()));
    if dots > 0 {
        let num = (1_i128 << (dots + 1)) - 1;
        v = v.mul(Q::new(num, 1_i128 << dots).ok()?).ok()?;
    }
    if let Some([n, m]) = d.scale {
        v = v
            .mul(Q::new(i128::from(n.get()), i128::from(m.get())).ok()?)
            .ok()?;
    }
    Some(v)
}

/// Whether grace notes start the music of `items`, before anything that takes time. LilyPond
/// plays and draws them before a command written at that moment in another voice, and moves
/// a command written directly before them in the same voice to their time: a command placed
/// in front of them no longer means what it did at the main moment.
pub(crate) fn starts_with_grace(items: &[Item]) -> bool {
    grace_first(items) == Some(true)
}

/// How much grace time the grace notes that start `items` take, when they stand at the top or
/// in `{ }` (their notes' lengths summed); `None` when nothing starts with grace notes or they
/// stand in a tuplet, `<< >>` or another shape whose grace time is not simply that sum.
pub(crate) fn lead_grace_len(items: &[Item]) -> Option<Q> {
    /// `Some(true)` when timed music was reached.
    fn lead(items: &[Item], acc: &mut Q) -> Option<bool> {
        for it in items {
            match it {
                Item::Grace(g) => {
                    let mut l = Q::ZERO;
                    for x in &g.items {
                        l = l.add(len(x)?).ok()?;
                    }
                    *acc = acc.add(l).ok()?;
                }
                Item::Seq(g) => {
                    if lead(&g.items, acc)? {
                        return Some(true);
                    }
                }
                Item::Sim(_)
                | Item::Tuplet(_)
                | Item::Repeat(_)
                | Item::Context(_)
                | Item::Mode(_)
                | Item::Ref(_)
                | Item::BarRef(_) => return None,
                x => match len(x)? {
                    l if l == Q::ZERO => {}
                    _ => return Some(true),
                },
            }
        }
        Some(false)
    }
    let mut acc = Q::ZERO;
    lead(items, &mut acc)?;
    (acc > Q::ZERO).then_some(acc)
}

/// `Some(true)`: grace notes come first; `Some(false)`: something that takes time; `None`:
/// only items that take no time.
fn grace_first(items: &[Item]) -> Option<bool> {
    for it in items {
        let here = match it {
            Item::Grace(_) => Some(true),
            // grace notes may open a tuplet; `\afterGrace` starts with its main note
            Item::Seq(g) => grace_first(&g.items),
            Item::Tuplet(t) => grace_first(&t.items),
            Item::Sim(g) => {
                let branches: Vec<Option<bool>> = g
                    .items
                    .iter()
                    .map(|x| grace_first(std::slice::from_ref(x)))
                    .collect();
                if branches.contains(&Some(true)) {
                    Some(true)
                } else if branches.contains(&Some(false)) {
                    Some(false)
                } else {
                    None
                }
            }
            Item::Repeat(r) if r.kind != "tremolo" => grace_first(std::slice::from_ref(&r.music)),
            Item::Context(c) => grace_first(std::slice::from_ref(&c.music)),
            Item::Mode(m) => grace_first(std::slice::from_ref(&m.music)),
            Item::Ref(_) | Item::BarRef(_) => Some(false),
            x => match len(x) {
                Some(l) if l == Q::ZERO => None,
                _ => Some(false),
            },
        };
        if here.is_some() {
            return here;
        }
    }
    None
}

/// Musical length of an item in whole notes, as the printer counts it (grace notes, commands
/// and a volta repeat take none, nor does `<>`, which LilyPond times as no moment either);
/// `None` on overflow.
pub(crate) fn len(it: &Item) -> Option<Q> {
    let sum = |items: &[Item]| -> Option<Q> {
        let mut t = Q::ZERO;
        for x in items {
            t = t.add(len(x)?).ok()?;
        }
        Some(t)
    };
    match it {
        Item::Note(n) => dur_len(&n.dur),
        Item::Rest(r) => dur_len(&r.dur),
        Item::Mrest(r) | Item::Skip(r) => dur_len(&r.dur),
        // `<>` only carries post-events to a moment.
        Item::Chord(c) if c.notes.is_empty() => Some(Q::ZERO),
        Item::Chord(c) => dur_len(&c.dur),
        Item::Tuplet(t) => {
            let ratio = Q::new(i128::from(t.ratio[1].get()), i128::from(t.ratio[0].get())).ok()?;
            sum(&t.items)?.mul(ratio).ok()
        }
        Item::AfterGrace(a) => len(&a.main),
        Item::Repeat(r) if r.kind == "tremolo" => {
            len(&r.music)?.mul(Q::int(r.count.unwrap_or(1))).ok()
        }
        Item::Seq(g) => sum(&g.items),
        Item::Sim(g) => {
            let mut longest = Q::ZERO;
            for x in &g.items {
                longest = longest.max(len(x)?);
            }
            Some(longest)
        }
        _ => Some(Q::ZERO),
    }
}

/// Items that sound or take time: what makes a variable music rather than a helper.
pub(crate) fn is_music(it: &Item) -> bool {
    matches!(
        it,
        Item::Note(_)
            | Item::Rest(_)
            | Item::Mrest(_)
            | Item::Skip(_)
            | Item::Chord(_)
            | Item::Tuplet(_)
            | Item::Grace(_)
            | Item::AfterGrace(_)
    )
}

/// Whether `it` holds music (notes, rests, spacers, tuplets, grace notes) anywhere.
pub(crate) fn holds_music(it: &Item) -> bool {
    let mut found = false;
    walk(it, &mut |x| found |= is_music(x));
    found
}

// ---- contexts ------------------------------------------------------------------------------

/// Refuses `\context` music (forbidden) in `\score`, assemblies and bars. Contexts the front
/// does not draw (ChordNames, FiguredBass, Dynamics …) and `\change Staff` stay: the strict
/// check refuses them.
fn check_contexts(doc: &Doc<'_>) -> Result<(), LyError> {
    let mut refused: Vec<Issue> = Vec::new();
    let mut look = |it: &Item, place: Option<&str>| {
        walk(it, &mut |x| {
            if let Item::Context(c) = x {
                if c.keyword == ariolos_score::model::ContextKeyword::Context {
                    refused.push(Issue::new("context").at(place.unwrap_or(&c.context)));
                }
            }
        });
    };
    if let Some(block) = score_block(&doc.score) {
        for music in score_music(block) {
            look(music, None);
        }
    }
    for a in assigns(&doc.score) {
        if is_assembly(&a.value) {
            look(&a.value, Some(&a.name));
        }
    }
    for m in &doc.score.measures {
        for (stream, b) in &m.bars {
            if let Bar::Structured(b) = b {
                let place = format!("{stream}.{}", m.label);
                for x in &b.items {
                    look(x, Some(&place));
                }
            }
        }
    }
    if refused.is_empty() {
        Ok(())
    } else {
        refused.dedup();
        Err(refused.into())
    }
}

// ---- \drummode assemblies ------------------------------------------------------------------

/// Whether a bar reads the same inside and outside `\drummode`: drum music itself, or no notes.
fn drum_safe(b: &Bar) -> bool {
    match b {
        Bar::Structured(s) => {
            s.mode.is_some()
                || !s.items.iter().any(|x| {
                    let mut notes = false;
                    walk(x, &mut |y| {
                        notes |= matches!(y, Item::Note(_) | Item::Chord(_));
                    });
                    notes
                })
        }
        Bar::TextOnly(c) => c.lily.trim_start().starts_with("\\drummode"),
    }
}

fn unwrap_drummode(doc: &mut Doc<'_>) -> Result<(), LyError> {
    let names: Vec<String> = assigns(&doc.score)
        .filter(|a| {
            matches!(&a.value, Item::Mode(m) if m.mode == ModeKind::Drummode && has_bar_refs(&m.music))
        })
        .map(|a| a.name.clone())
        .collect();
    for name in names {
        let a = assign(&doc.score, &name).expect("listed above");
        let mut refs = Vec::new();
        walk(&a.value, &mut |x| {
            if let Item::BarRef(r) = x {
                refs.push(r.clone());
            }
        });
        for r in &refs {
            if bar(&doc.score, &r.stream, &r.label).is_some_and(|b| !drum_safe(b)) {
                return Err(at_var(doc, "drummode", &name).into());
            }
        }
        let a = assign_mut(&mut doc.score, &name).expect("listed above");
        let Item::Mode(m) = std::mem::replace(&mut a.value, Item::Seq(Group { items: vec![] }))
        else {
            unreachable!("filtered on Item::Mode");
        };
        a.value = match *m.music {
            Item::Seq(g) => Item::Seq(g),
            other => Item::Seq(Group { items: vec![other] }),
        };
        doc.report.add("ly.drummode", None, Some(&name));
    }
    Ok(())
}

// ---- helpers that take no time -------------------------------------------------------------

/// Items a helper that takes no time may hold.
fn zero_length_item(it: &Item) -> bool {
    match it {
        Item::Clef(_)
        | Item::Key(_)
        | Item::Time(_)
        | Item::Tempo(_)
        | Item::Partial(_)
        | Item::Barline(_)
        | Item::Mark(_)
        | Item::Command(_)
        | Item::Transposition(_)
        | Item::Ottava(_)
        | Item::Change(_)
        | Item::Comment(_)
        | Item::Barcheck(_) => true,
        Item::Verbatim(v) => !matches!(v.kind.as_str(), "other" | "value" | "pitch_function"),
        _ => false,
    }
}

/// The helpers that take no time: name -> body, nested helpers written out, comments and `|`
/// left out. A helper that cannot be written out (it refers to itself, or deeper than
/// [`MAX_HELPER_DEPTH`]) is not listed.
fn zero_length_helpers(score: &Score) -> HashMap<String, Vec<Item>> {
    let defs: HashMap<&str, &Item> = assigns(score)
        .filter(|a| !is_assembly(&a.value))
        .map(|a| (a.name.as_str(), &a.value))
        .collect();
    // Twice-defined variables are not helpers: which definition a use sees is not ours to
    // decide.
    let mut seen = HashSet::new();
    let twice: HashSet<&str> = assigns(score)
        .filter(|a| !seen.insert(a.name.as_str()))
        .map(|a| a.name.as_str())
        .collect();

    fn body(
        it: &Item,
        defs: &HashMap<&str, &Item>,
        twice: &HashSet<&str>,
        depth: usize,
        out: &mut Vec<Item>,
    ) -> bool {
        if depth > MAX_HELPER_DEPTH {
            return false;
        }
        match it {
            Item::Seq(g) => g.items.iter().all(|x| body(x, defs, twice, depth, out)),
            Item::Sim(g) => {
                // Simultaneous commands at time 0: kept as one simultaneous group.
                let mut inner = Vec::new();
                for x in &g.items {
                    let mut one = Vec::new();
                    if !body(x, defs, twice, depth, &mut one) {
                        return false;
                    }
                    match one.len() {
                        0 => {}
                        1 => inner.push(one.pop().expect("one item")),
                        _ => inner.push(Item::Seq(Group { items: one })),
                    }
                }
                if !inner.is_empty() {
                    out.push(Item::Sim(Group { items: inner }));
                }
                true
            }
            Item::Ref(r) => match defs.get(r.name.as_str()) {
                Some(v) if !twice.contains(r.name.as_str()) => body(v, defs, twice, depth + 1, out),
                _ => false,
            },
            Item::Comment(_) | Item::Barcheck(_) => true,
            x if zero_length_item(x) => {
                out.push(x.clone());
                true
            }
            _ => false,
        }
    }

    let mut out = HashMap::new();
    for (name, value) in &defs {
        if twice.contains(name) {
            continue;
        }
        let mut items = Vec::new();
        if body(value, &defs, &twice, 0, &mut items) {
            out.insert((*name).to_string(), items);
        }
    }
    out
}

/// Writes out helper references in a list of items; a reference in a sequence is replaced
/// by the helper's items, elsewhere by a `{ }` of them.
fn inline_list(items: &mut Vec<Item>, h: &HashMap<String, Vec<Item>>, used: &mut Vec<String>) {
    let mut out = Vec::with_capacity(items.len());
    for mut x in items.drain(..) {
        if let Item::Ref(r) = &x {
            if let Some(body) = h.get(&r.name) {
                used.push(r.name.clone());
                out.extend(body.iter().cloned());
                continue;
            }
        }
        inline_item(&mut x, h, used);
        out.push(x);
    }
    *items = out;
}

fn inline_item(it: &mut Item, h: &HashMap<String, Vec<Item>>, used: &mut Vec<String>) {
    match it {
        Item::Ref(r) => {
            if let Some(body) = h.get(&r.name) {
                used.push(r.name.clone());
                *it = Item::Seq(Group {
                    items: body.clone(),
                });
            }
        }
        Item::Seq(g) => inline_list(&mut g.items, h, used),
        Item::Sim(g) => g.items.iter_mut().for_each(|x| inline_item(x, h, used)),
        Item::Tuplet(t) => inline_list(&mut t.items, h, used),
        Item::Grace(g) => inline_list(&mut g.items, h, used),
        Item::AfterGrace(a) => {
            inline_item(&mut a.main, h, used);
            inline_list(&mut a.items, h, used);
        }
        Item::Context(c) => inline_item(&mut c.music, h, used),
        Item::Repeat(r) => {
            inline_item(&mut r.music, h, used);
            r.alternatives
                .iter_mut()
                .flatten()
                .for_each(|x| inline_item(x, h, used));
        }
        Item::Mode(m) => inline_item(&mut m.music, h, used),
        _ => {}
    }
}

/// How often each variable is referenced in the music of the whole file.
fn reference_counts(score: &Score) -> HashMap<String, usize> {
    let mut counts: HashMap<String, usize> = HashMap::new();
    let mut count = |it: &Item| {
        walk(it, &mut |x| {
            if let Item::Ref(r) = x {
                *counts.entry(r.name.clone()).or_default() += 1;
            }
        })
    };
    for t in score.head.iter().chain(&score.tail) {
        match t {
            Top::Assign(a) => count(&a.value),
            Top::Score(s) => score_music(s).for_each(&mut count),
            Top::Expr(e) => count(&e.value),
            Top::Comment(_) | Top::Block(_) => {}
        }
    }
    for m in &score.measures {
        for b in m.bars.values() {
            if let Bar::Structured(b) = b {
                b.items.iter().for_each(&mut count);
            }
        }
    }
    counts
}

/// Removes the definitions of `names` that nothing refers to any more; a definition's own
/// comments stay at its place as top-level comments.
fn drop_unused(score: &mut Score, names: &[String]) {
    let counts = reference_counts(score);
    let gone = |n: &str| names.iter().any(|x| x == n) && counts.get(n).copied().unwrap_or(0) == 0;
    for list in [&mut score.head, &mut score.tail] {
        let mut out = Vec::with_capacity(list.len());
        for t in list.drain(..) {
            match t {
                Top::Assign(a) if gone(&a.name) => {
                    walk(&a.value, &mut |x| {
                        if let Item::Comment(c) = x {
                            out.push(Top::Comment(c.clone()));
                        }
                    });
                }
                other => out.push(other),
            }
        }
        *list = out;
    }
}

fn inline_helpers(doc: &mut Doc<'_>) -> Result<(), LyError> {
    let helpers = zero_length_helpers(&doc.score);
    if helpers.is_empty() {
        return Ok(());
    }
    let mut used: Vec<String> = Vec::new();
    if let Some(block) = score_block_mut(&mut doc.score) {
        for music in score_music_mut(block) {
            inline_item(music, &helpers, &mut used);
        }
    }
    // Every other variable too: a pickup helper may open with `\global`.
    for a in assigns_mut(&mut doc.score) {
        if !helpers.contains_key(&a.name) {
            inline_item(&mut a.value, &helpers, &mut used);
        }
    }
    for m in &mut doc.score.measures {
        for b in m.bars.values_mut() {
            if let Bar::Structured(b) = b {
                inline_list(&mut b.items, &helpers, &mut used);
            }
        }
    }
    for name in &used {
        doc.report.add("ly.inlined", None, Some(name));
    }
    let names: Vec<String> = helpers.into_keys().collect();
    drop_unused(&mut doc.score, &names);
    Ok(())
}

// ---- pickup helpers ------------------------------------------------------------------------

/// One pickup helper to turn into bar `0`.
struct Pickup {
    assembly: String,
    /// Index of the reference in the assembly's top-level items.
    index: usize,
    stream: String,
    helper: String,
    bar: StructuredBar,
}

/// The first bar reference in written order.
fn first_bar_ref(it: &Item) -> Option<BarRef> {
    let mut found = None;
    walk(it, &mut |x| {
        if found.is_none() {
            if let Item::BarRef(r) = x {
                found = Some(r.clone());
            }
        }
    });
    found
}

/// The pickup of assembly `a`, if it has one: a reference to a music variable before its first
/// bar reference.
fn pickup_of(doc: &Doc<'_>, a: &TopAssign) -> Result<Option<Pickup>, LyError> {
    let Item::Seq(g) = &a.value else {
        return Ok(None);
    };
    let first = g
        .items
        .iter()
        .position(|x| matches!(x, Item::BarRef(_) | Item::Repeat(_)))
        .unwrap_or(g.items.len());
    let candidates: Vec<(usize, &str)> = g.items[..first]
        .iter()
        .enumerate()
        .filter_map(|(i, x)| match x {
            Item::Ref(r) => assign(&doc.score, &r.name)
                .filter(|h| !is_assembly(&h.value) && holds_music(&h.value))
                .map(|_| (i, r.name.as_str())),
            _ => None,
        })
        .collect();
    let [(index, helper)] = candidates.as_slice() else {
        return match candidates.first() {
            None => Ok(None),
            Some((_, h)) => Err(at_var(doc, "pickup", h).into()),
        };
    };
    let refuse = || -> LyError { at_var(doc, "pickup", helper).into() };
    let value = &assign(&doc.score, helper).expect("found above").value;
    let (items, mode) = match value {
        Item::Seq(g) => (g.items.clone(), None),
        Item::Mode(m) if m.mode == ModeKind::Drummode => match &*m.music {
            Item::Seq(g) => (g.items.clone(), Some(DrumMode)),
            _ => return Err(refuse()),
        },
        _ => return Err(refuse()),
    };
    // Bar music only: no references, contexts or bar references inside.
    let mut plain = true;
    for x in &items {
        walk(x, &mut |y| {
            plain &= !matches!(
                y,
                Item::Ref(_) | Item::BarRef(_) | Item::Context(_) | Item::Repeat(_)
            ) || matches!(y, Item::Repeat(r) if r.kind == "tremolo");
        });
    }
    if !plain {
        return Err(refuse());
    }
    // The `\partial` before the reference in the assembly, else the helper's first item.
    let partial = g.items[..*index]
        .iter()
        .rev()
        .find_map(|x| match x {
            Item::Partial(p) => Some(p.dur),
            _ => None,
        })
        .or_else(|| {
            items
                .iter()
                .find(|x| !matches!(x, Item::Comment(_)))
                .and_then(|x| match x {
                    Item::Partial(p) => Some(p.dur),
                    _ => None,
                })
        });
    let length = items.iter().try_fold(Q::ZERO, |t, x| t.add(len(x)?).ok());
    match (partial.and_then(|d| dur_len(&d)), length) {
        (Some(p), Some(l)) if p == l && !l.is_zero() => {}
        _ => return Err(refuse()),
    }
    let Some(first_ref) = first_bar_ref(&a.value) else {
        return Err(refuse());
    };
    if bar(&doc.score, &first_ref.stream, "0").is_some() {
        return Err(refuse());
    }
    // The helper's own line comments become bar `0`'s (`pickups` puts the run above the
    // helper before them); its block comments stay where the helper was.
    let own: Vec<String> = items
        .iter()
        .filter_map(|x| match x {
            Item::Comment(c) if c.block.is_none() => Some(c.text.clone()),
            _ => None,
        })
        .collect();
    let items: Vec<Item> = items
        .into_iter()
        .filter(|x| !matches!(x, Item::Comment(_) | Item::Barcheck(_)))
        .collect();
    Ok(Some(Pickup {
        assembly: a.name.clone(),
        index: *index,
        stream: first_ref.stream,
        helper: (*helper).to_string(),
        bar: StructuredBar {
            comments: (!own.is_empty()).then_some(own),
            trailing_comment: None,
            mode,
            items,
        },
    }))
}

fn pickups(doc: &mut Doc<'_>) -> Result<(), LyError> {
    let mut found = Vec::new();
    for a in assigns(&doc.score) {
        if is_assembly(&a.value) {
            if let Some(p) = pickup_of(doc, a)? {
                found.push(p);
            }
        }
    }
    if found.is_empty() {
        return Ok(());
    }
    // Bar 0 opens the piece: a measure `0` elsewhere is not a pickup.
    if let Some(k) = doc.score.measures.iter().position(|m| m.label == "0") {
        if k != 0 {
            return Err(at_var(doc, "pickup", &found[0].helper).into());
        }
    } else {
        doc.score.measures.insert(
            0,
            Measure {
                label: "0".to_string(),
                bars: BTreeMap::new(),
            },
        );
    }
    let mut helpers = Vec::new();
    for p in found {
        if doc.score.measures[0].bars.contains_key(&p.stream) {
            return Err(at_var(doc, "pickup", &p.helper).into());
        }
        // The comment lines directly above a helper go with it to bar `0` (in the file head
        // or after the bars), as the parser reads the run above a bar variable,
        // before the helper's own comments; the rest stays.
        let mut bar = p.bar;
        for list in [&mut doc.score.head, &mut doc.score.tail] {
            let Some(k) = list
                .iter()
                .position(|t| matches!(t, Top::Assign(a) if a.name == p.helper))
            else {
                continue;
            };
            let n = crate::transforms::comments::run_above(doc.source, &list[..k], &p.helper);
            let mut lines: Vec<String> = list
                .drain(k - n..k)
                .filter_map(|t| match t {
                    Top::Comment(c) => Some(c.text),
                    _ => None,
                })
                .collect();
            if !lines.is_empty() {
                lines.extend(bar.comments.take().unwrap_or_default());
                bar.comments = Some(lines);
            }
            break;
        }
        doc.score.measures[0]
            .bars
            .insert(p.stream.clone(), Bar::Structured(bar));
        if !doc.score.streams.contains(&p.stream) {
            doc.score.streams.push(p.stream.clone());
        }
        let a = assign_mut(&mut doc.score, &p.assembly).expect("found above");
        let Item::Seq(g) = &mut a.value else {
            unreachable!("pickup_of reads a sequence");
        };
        g.items[p.index] = Item::BarRef(BarRef {
            stream: p.stream,
            label: "0".to_string(),
        });
        doc.report.add("ly.pickup", Some("0"), Some(&p.helper));
        helpers.push(p.helper);
    }
    // Bar `0` holds the helpers' line comments now.
    for t in doc.score.head.iter_mut().chain(doc.score.tail.iter_mut()) {
        if let Top::Assign(a) = t {
            if helpers.contains(&a.name) {
                if let Item::Seq(g) = &mut a.value {
                    g.items
                        .retain(|x| !matches!(x, Item::Comment(c) if c.block.is_none()));
                }
            }
        }
    }
    drop_unused(&mut doc.score, &helpers);
    Ok(())
}

// ---- what is left ---------------------------------------------------------------------------

/// Refuses music outside bar variables and references this transform could not write out, in
/// `\score` and in the assemblies it shows.
fn check_music(doc: &Doc<'_>) -> Result<(), LyError> {
    let score = &doc.score;
    let mut refused: Vec<Issue> = Vec::new();
    let variable = |name: &str, refused: &mut Vec<Issue>| match assign(score, name) {
        // Undefined: the strict check names it.
        None => {}
        Some(a) if is_assembly(&a.value) || matches!(a.value, Item::Lyrics(_)) => {}
        Some(a) => {
            let code = if holds_music(&a.value) {
                "inline"
            } else {
                "helper"
            };
            refused.push(at_var(doc, code, name));
        }
    };
    if let Some(block) = score_block(score) {
        for music in score_music(block) {
            let mut inline = false;
            let mut refs = Vec::new();
            fn look<'a>(it: &'a Item, inline: &mut bool, refs: &mut Vec<&'a str>) {
                match it {
                    Item::Ref(r) => refs.push(&r.name),
                    // Lyrics are the transform `parts`'s.
                    Item::Lyricsto(_) | Item::Addlyrics(_) | Item::Lyrics(_) => {}
                    Item::Seq(g) | Item::Sim(g) => {
                        g.items.iter().for_each(|x| look(x, inline, refs))
                    }
                    Item::Context(c) => look(&c.music, inline, refs),
                    x if is_music(x) || matches!(x, Item::Repeat(_) | Item::BarRef(_)) => {
                        *inline = true
                    }
                    _ => {}
                }
            }
            look(music, &mut inline, &mut refs);
            if inline {
                refused.push(Issue::new("inline").at("\\score"));
            }
            for name in refs {
                variable(name, &mut refused);
            }
        }
    }
    for name in shown_assemblies(score) {
        let a = assign(score, &name).expect("shown assemblies are defined");
        let mut inline = false;
        let mut refs = Vec::new();
        walk(&a.value, &mut |x| match x {
            Item::Ref(r) => refs.push(r.name.clone()),
            x if is_music(x) => inline = true,
            _ => {}
        });
        if inline {
            refused.push(at_var(doc, "inline", &name));
        }
        for r in refs {
            if assign(score, &r).is_some_and(|v| is_assembly(&v.value)) {
                refused.push(at_var(doc, "helper", &name));
            } else {
                variable(&r, &mut refused);
            }
        }
    }
    // A reference left in a bar: a variable this transform could not write out.
    for m in &score.measures {
        for (stream, b) in &m.bars {
            let Bar::Structured(b) = b else { continue };
            let mut found = false;
            for x in &b.items {
                walk(x, &mut |y| found |= matches!(y, Item::Ref(_)));
            }
            if found {
                refused.push(Issue::new("helper").at(&format!("{stream}.{}", m.label)));
            }
        }
    }
    if refused.is_empty() {
        Ok(())
    } else {
        refused.dedup();
        Err(refused.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths_follow_the_printer() {
        let d = |base, dots| Duration {
            base: Base::Fraction(base),
            dots: ariolos_score::model::Dots::new(dots),
            scale: None,
        };
        assert_eq!(dur_len(&d(4, 0)), Q::new(1, 4).ok());
        assert_eq!(dur_len(&d(4, 1)), Q::new(3, 8).ok());
        assert_eq!(dur_len(&d(2, 2)), Q::new(7, 8).ok());
    }
}
