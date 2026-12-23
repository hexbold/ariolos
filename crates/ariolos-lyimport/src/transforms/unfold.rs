//! T5 and the relabelling part of T6: every bar reference of an assembly names a
//! fresh bar of one measure, and the measures are labelled in order.
//!
//! - `\repeat unfold n { … }` of bar references is written out.
//! - When the assemblies the `\score` shows do not all reference the same bar labels in the
//!   same order, numbered `0` (a pickup) or `1`, then by one, with the bars in that order and
//!   none left over, every stream is relabelled by position: `0` (a pickup) or `1`, then `2`, … A bar referenced again becomes
//!   a fresh copy (its comments, above, inside and after it, stay with its first use); a bar
//!   variable of several measures is cut at the original's bar lines (the measure grid of
//!   `Doc::original`) into one bar per measure (`Doc::pieces`), not a whole-bar rest of
//!   several measures when the file compresses empty measures (`cross_bar`: LilyPond prints
//!   one numbered rest, strict notation one rest per bar); bars nothing references are
//!   dropped and listed, their comments kept on bars
//!   that stay (`comments::rehome_comments`). The label of each bar's first use goes into
//!   `Doc::first_uses`, by which `comments` reads bar numbers in comments.
//! - Only bars that exist as variables are relabelled: `tree` (its `bars`) has cut music outside
//!   bar variables into bars already.
//!
//! Relabelling keeps the meaning by construction: position `k` of every assembly still plays
//! the same music, and the measure grid comes from the original.
//!
//! Report: `ly.unfolded` (a repeat written out, or a bar used again: bars the new labels,
//! details `stream.old`), `ly.relabelled` (bars the new labels, details `stream.old>new`),
//! `ly.multibar` (a bar variable cut into bars: details `stream.old`), `ly.voices_split` (a
//! voice group `<< \\ >>` of a multi-bar variable cut at bar lines into one group per bar:
//! bars the new label where it starts, details `stream.old`), `ly.unused_removed` (details
//! `stream.label` of dropped bars).
//! Refusals: `repeat.kind` (a `\repeat` in an assembly other than volta or unfold; an unfold
//! with endings or more than 999 times), `asm.coverage` (assemblies with different measure
//! counts), `asm.streams` (an assembly referencing bars of several streams, or a stream shown
//! by two assemblies), `asm.undefined` (a reference to a bar that does not exist),
//! `bar_length` (a multi-bar variable whose music cannot be cut into its measures), `cross_bar`
//! (a note, chord or tuplet across a bar line inside a multi-bar variable, a voice that cannot
//! be cut there), `barcheck` (a bar check inside a multi-bar variable off its bar lines).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::num::NonZeroU32;

use ariolos_musicxml::q::Q;
use ariolos_score::model::{
    Bar, BarRef, Base, Dots, Duration, Group, Item, Measure, Spacing, StructuredBar,
};

use crate::ir::Doc;
use crate::report::Issue;
use crate::transforms::tree::{
    assign, assign_mut, at_var, bar, dur_len, len, score_block, score_music, shown_assemblies, walk,
};
use crate::LyError;

/// Most times a `\repeat unfold` is written out.
const MAX_UNFOLD: i64 = 999;

/// Most items the `\score` may hold with every `\repeat unfold` written out and every
/// variable and bar reference replaced by its music: nested repeats and references multiply
/// (`\repeat unfold 999 { \repeat unfold 992 { c'16 } }` is a million notes in 70 bytes),
/// and the original's interpretation, the cut and the checks all write them out.
pub(crate) const MAX_WRITTEN: u64 = 200_000;

/// The repeat factor of a duration (`1*50000` is 50 000; `2*3/4` rounds up), less one: the
/// items it adds when cut into bars.
fn scaled(d: &Duration) -> u64 {
    d.scale.map_or(0, |[n, m]| {
        u64::from(n.get())
            .div_ceil(u64::from(m.get()))
            .saturating_sub(1)
    })
}

/// How many items the `\score` music of `score` holds written out (see [`MAX_WRITTEN`]),
/// saturating; references deeper than 32 count as one item, a duration with a repeat factor
/// (`R1*50000`, `s1*N`) as that many, a chord as one per head.
pub(crate) fn written_size(score: &ariolos_score::Score) -> u64 {
    struct Sizer<'a> {
        defs: HashMap<&'a str, &'a Item>,
        bars: HashMap<(&'a str, &'a str), &'a [Item]>,
        memo: HashMap<String, u64>,
    }
    impl Sizer<'_> {
        fn list(&mut self, items: &[Item], depth: usize) -> u64 {
            items
                .iter()
                .fold(0u64, |t, x| t.saturating_add(self.item(x, depth)))
        }
        fn named(&mut self, key: String, depth: usize, music: Option<&[Item]>) -> u64 {
            if let Some(&n) = self.memo.get(&key) {
                return n;
            }
            let n = match music {
                Some(items) if depth < 32 => self.list(items, depth + 1),
                _ => 1,
            };
            self.memo.insert(key, n);
            n
        }
        fn item(&mut self, it: &Item, depth: usize) -> u64 {
            let one = std::slice::from_ref;
            1u64.saturating_add(match it {
                Item::Repeat(r) => {
                    let body = self.item(&r.music, depth);
                    let alts = r
                        .alternatives
                        .iter()
                        .flatten()
                        .fold(0u64, |t, a| t.saturating_add(self.item(a, depth)));
                    let times = if r.kind == "unfold" {
                        u64::try_from(r.count.unwrap_or(1)).unwrap_or(1)
                    } else {
                        1
                    };
                    body.saturating_mul(times).saturating_add(alts)
                }
                Item::Seq(g) | Item::Sim(g) => self.list(&g.items, depth),
                Item::Tuplet(t) => self.list(&t.items, depth),
                Item::Grace(g) => self.list(&g.items, depth),
                Item::AfterGrace(a) => self
                    .item(&a.main, depth)
                    .saturating_add(self.list(&a.items, depth)),
                Item::Context(c) => self.item(&c.music, depth),
                Item::Mode(m) => self.item(&m.music, depth),
                Item::Ref(r) => {
                    let music = self.defs.get(r.name.as_str()).copied().map(one);
                    self.named(r.name.clone(), depth, music)
                }
                Item::BarRef(r) => {
                    let music = self
                        .bars
                        .get(&(r.stream.as_str(), r.label.as_str()))
                        .copied();
                    self.named(format!("{}.{}", r.stream, r.label), depth, music)
                }
                // `R1*50000` is one item that becomes 50 000 bars, a chord one event per head.
                Item::Mrest(s) | Item::Skip(s) => scaled(&s.dur),
                Item::Rest(r) => scaled(&r.dur),
                Item::Note(n) => scaled(&n.dur),
                Item::Chord(c) => {
                    let heads = u64::try_from(c.notes.len()).unwrap_or(u64::MAX);
                    scaled(&c.dur)
                        .saturating_add(1)
                        .saturating_mul(heads.max(1))
                }
                _ => 0,
            })
        }
    }
    let mut sizer = Sizer {
        defs: crate::transforms::tree::assigns(score)
            .map(|a| (a.name.as_str(), &a.value))
            .collect(),
        bars: score
            .measures
            .iter()
            .flat_map(|m| {
                m.bars.iter().filter_map(|(stream, b)| match b {
                    Bar::Structured(b) => Some(((stream.as_str(), m.label.as_str()), &b.items[..])),
                    Bar::TextOnly(_) => None,
                })
            })
            .collect(),
        memo: HashMap::new(),
    };
    let Some(block) = score_block(score) else {
        return 0;
    };
    score_music(block).fold(0u64, |t, m| t.saturating_add(sizer.item(m, 0)))
}

/// The file asks LilyPond to compress empty measures (`\compressEmptyMeasures`,
/// `\compressMMRests`, `skipBars`): a whole-bar rest of several measures then prints as one
/// numbered rest, which strict notation (one rest per bar) cannot write.
pub(crate) fn compresses(source: &str) -> bool {
    ariolos_lex::tokenize(source).iter().any(|t| {
        matches!(
            t.text.as_str(),
            "\\compressEmptyMeasures" | "\\compressMMRests" | "skipBars"
        )
    })
}

/// `cut` split a whole-bar rest: the pieces hold more of them than `items`.
pub(crate) fn rests_split(items: &[Item], pieces: &[Vec<Item>]) -> bool {
    let count = |list: &[Item]| {
        let mut n = 0usize;
        for x in list {
            walk(x, &mut |y| n += usize::from(matches!(y, Item::Mrest(_))));
        }
        n
    };
    pieces.iter().map(|p| count(p)).sum::<usize>() > count(items)
}

/// See the module documentation.
pub fn apply(doc: &mut Doc<'_>) -> Result<(), LyError> {
    let names = shown_assemblies(&doc.score);
    if names.is_empty() {
        return Ok(());
    }
    for name in &names {
        unfold_repeats(doc, name)?;
    }
    let seqs = sequences(doc, &names)?;
    let cuts = multibar_cuts(doc, &seqs);
    let first = u64::from(!opens_with_pickup(doc, &names, &seqs));
    let keep = cuts.iter().all(|c| c.iter().all(Vec::is_empty))
        && labels_kept(&seqs, first)
        && measures_match(doc, &seqs);
    if keep {
        return Ok(());
    }
    relabel(doc, &names, &seqs, &cuts)
}

// ---- \repeat unfold ------------------------------------------------------------------------

/// Writes out `\repeat unfold` of bar references in assembly `name`; refuses other repeat kinds
/// in it.
fn unfold_repeats(doc: &mut Doc<'_>, name: &str) -> Result<(), LyError> {
    fn list(items: &mut Vec<Item>, count: &mut usize) -> Result<(), &'static str> {
        let mut out = Vec::with_capacity(items.len());
        for mut x in items.drain(..) {
            match &mut x {
                Item::Repeat(r) if r.kind == "unfold" => {
                    let n = r.count.unwrap_or(0);
                    if !(1..=MAX_UNFOLD).contains(&n) || r.alternatives.is_some() {
                        return Err("repeat.kind");
                    }
                    let mut body = match &*r.music {
                        Item::Seq(g) => g.items.clone(),
                        other => vec![other.clone()],
                    };
                    list(&mut body, count)?;
                    for _ in 0..n {
                        out.extend(body.iter().cloned());
                    }
                    *count += 1;
                    continue;
                }
                Item::Repeat(r) if r.kind == "volta" => {
                    one(&mut r.music, count)?;
                    for alt in r.alternatives.iter_mut().flatten() {
                        one(alt, count)?;
                    }
                }
                Item::Repeat(_) => return Err("repeat.kind"),
                Item::Seq(g) => list(&mut g.items, count)?,
                _ => {}
            }
            out.push(x);
        }
        *items = out;
        Ok(())
    }
    fn one(it: &mut Item, count: &mut usize) -> Result<(), &'static str> {
        match it {
            Item::Seq(g) => list(&mut g.items, count),
            Item::Repeat(_) => {
                let mut v = vec![std::mem::replace(it, Item::Seq(Group { items: vec![] }))];
                list(&mut v, count)?;
                *it = if v.len() == 1 {
                    v.pop().expect("one item")
                } else {
                    Item::Seq(Group { items: v })
                };
                Ok(())
            }
            _ => Ok(()),
        }
    }
    let mut count = 0usize;
    let a = assign_mut(&mut doc.score, name).expect("shown assemblies are defined");
    let result = one(&mut a.value, &mut count);
    if let Err(code) = result {
        return Err(at_var(doc, code, name).into());
    }
    for _ in 0..count {
        doc.report.add("ly.unfolded", None, Some(name));
    }
    Ok(())
}

// ---- reading the assemblies ----------------------------------------------------------------

/// The bar references of an item in written order.
pub(crate) fn bar_refs(it: &Item) -> Vec<BarRef> {
    let mut out = Vec::new();
    walk(it, &mut |x| {
        if let Item::BarRef(r) = x {
            out.push(r.clone());
        }
    });
    out
}

/// Each shown assembly's references; refuses mixed streams, a stream shown twice and
/// references to missing bars.
fn sequences(doc: &Doc<'_>, names: &[String]) -> Result<Vec<Vec<BarRef>>, LyError> {
    let mut seqs = Vec::with_capacity(names.len());
    let mut owner: HashMap<String, &str> = HashMap::new();
    let mut refused = Vec::new();
    for name in names {
        let a = assign(&doc.score, name).expect("shown assemblies are defined");
        let refs = bar_refs(&a.value);
        let stream = refs.first().map(|r| r.stream.clone()).unwrap_or_default();
        if refs.iter().any(|r| r.stream != stream) || owner.insert(stream.clone(), name).is_some() {
            refused.push(at_var(doc, "asm.streams", name));
        }
        for r in &refs {
            if bar(&doc.score, &r.stream, &r.label).is_none() {
                refused.push(Issue::new("asm.undefined").at(&format!("{}.{}", r.stream, r.label)));
            }
        }
        seqs.push(refs);
    }
    if refused.is_empty() {
        Ok(seqs)
    } else {
        refused.dedup();
        Err(refused.into())
    }
}

fn decimal(label: &str) -> Option<u64> {
    if label.is_empty() || !label.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if label.len() > 1 && label.starts_with('0') {
        return None;
    }
    label.parse().ok()
}

/// The source labels stay: every assembly references the same labels in the same order, and
/// they run `first`, `first + 1`, … (`first` is `0` with a pickup, else `1`;
/// `bar.labels`).
fn labels_kept(seqs: &[Vec<BarRef>], first: u64) -> bool {
    let Some(head) = seqs.first() else {
        return true;
    };
    let labels: Vec<&str> = head.iter().map(|r| r.label.as_str()).collect();
    let same = seqs.iter().all(|s| {
        s.iter()
            .map(|r| r.label.as_str())
            .eq(labels.iter().copied())
    });
    let counted = labels
        .iter()
        .zip(first..)
        .all(|(l, n)| decimal(l) == Some(n));
    same && counted
}

/// The model holds exactly the referenced bars, measures in reference order.
fn measures_match(doc: &Doc<'_>, seqs: &[Vec<BarRef>]) -> bool {
    let Some(head) = seqs.first() else {
        return true;
    };
    let labels: Vec<&str> = doc
        .score
        .measures
        .iter()
        .map(|m| m.label.as_str())
        .collect();
    if !labels
        .iter()
        .copied()
        .eq(head.iter().map(|r| r.label.as_str()))
    {
        return false;
    }
    let referenced: HashSet<(&str, &str)> = seqs
        .iter()
        .flatten()
        .map(|r| (r.stream.as_str(), r.label.as_str()))
        .collect();
    doc.score.measures.iter().all(|m| {
        m.bars
            .keys()
            .all(|s| referenced.contains(&(s.as_str(), m.label.as_str())))
    })
}

// ---- multi-bar variables -------------------------------------------------------------------

/// The cut offsets inside each referenced bar (empty: the bar is one measure), per assembly
/// and reference, from the original's measure grid. Where the grid does not fit the bars (our
/// tools cannot read the original, or a bar starts off its bar lines) no bar is cut: the
/// strict check then judges the bar lengths.
fn multibar_cuts(doc: &Doc<'_>, seqs: &[Vec<BarRef>]) -> Vec<Vec<Vec<Q>>> {
    let none: Vec<Vec<Vec<Q>>> = seqs.iter().map(|s| vec![Vec::new(); s.len()]).collect();
    let Ok(original) = doc.original() else {
        return none;
    };
    let grid: Vec<(Q, Q)> = original.measures.iter().map(|m| (m.start, m.end)).collect();
    let mut out = Vec::with_capacity(seqs.len());
    for refs in seqs {
        let mut per = Vec::with_capacity(refs.len());
        let mut t = Q::ZERO;
        for r in refs {
            let i = grid.partition_point(|(s, _)| *s < t);
            if grid.get(i).is_none_or(|(s, _)| *s != t) {
                return none;
            }
            let length = match bar(&doc.score, &r.stream, &r.label) {
                Some(Bar::Structured(b)) => b
                    .items
                    .iter()
                    .try_fold(Q::ZERO, |acc, x| acc.add(len(x)?).ok()),
                // A text-only drum bar: its music is not in the model; one measure.
                _ => grid[i].1.sub(grid[i].0).ok(),
            };
            let Some(end) = length.and_then(|l| t.add(l).ok()) else {
                return none;
            };
            let mut cuts = Vec::new();
            let mut j = i;
            while grid[j].1 < end {
                let Ok(at) = grid[j].1.sub(t) else {
                    return none;
                };
                cuts.push(at);
                j += 1;
                if j == grid.len() {
                    return none;
                }
            }
            if !cuts.is_empty() && grid[j].1 != end {
                return none;
            }
            per.push(cuts);
            t = end;
        }
        out.push(per);
    }
    out
}

/// The written duration of `length` whole notes: a plain or dotted value, else a whole note
/// scaled (`R1*5/4`).
pub(crate) fn duration_of(length: Q) -> Option<Duration> {
    for base in [1u8, 2, 4, 8, 16, 32, 64, 128] {
        for dots in 0u8..=3 {
            let d = Duration {
                base: Base::Fraction(base),
                dots: Dots::new(dots),
                scale: None,
            };
            if dur_len(&d) == Some(length) {
                return Some(d);
            }
        }
    }
    let n = u32::try_from(length.num()).ok().and_then(NonZeroU32::new)?;
    let d = u32::try_from(length.den()).ok().and_then(NonZeroU32::new)?;
    Some(Duration {
        base: Base::Fraction(1),
        dots: None,
        scale: Some([n, d]),
    })
}

/// Cuts a bar's items at `cuts` (offsets in whole notes) into one item list per measure.
/// Items that take no time go with the item after them. Across a cut, a whole-bar rest is
/// split, and so is a spacer (its post-events stay on the first part, at the same moment); a
/// voice group `<< { } \\ { } >>` is cut voice by voice into one group per measure (`split`
/// gets the index of the piece each such group starts in; `\\` keeps the voices in the same
/// Voice contexts from group to group, so ties and slurs still connect); a `\tuplet` with a
/// span is cut only where its groups meet, which keeps every bracket; the music of a
/// `\transpose` is cut into one transposed piece per measure. Anything else across a cut is
/// refused (`cross_bar`), also a voice that has nothing in one of the measures its group
/// spans, and `<< >>` without `\\`.
pub(crate) fn cut(
    items: &[Item],
    cuts: &[Q],
    split: &mut Vec<usize>,
) -> Result<Vec<Vec<Item>>, &'static str> {
    let mut pieces: Vec<Vec<Item>> = vec![Vec::new()];
    let mut pending: Vec<Item> = Vec::new();
    let mut t = Q::ZERO;
    let mut k = 0usize; // the next cut
    for x in items {
        let l = len(x).ok_or("bar_length")?;
        // A breath mark or caesura ends the note before it: it stays in that note's bar.
        let ends_note = match x {
            Item::Command(c) => matches!(c.name.as_str(), "breathe" | "caesura"),
            Item::Verbatim(v) => v.lily.trim_start().starts_with("\\textEndMark"),
            _ => false,
        };
        let last = pieces.last_mut().expect("one piece at least");
        if ends_note && pending.is_empty() && !last.is_empty() {
            last.push(x.clone());
            continue;
        }
        if l.is_zero() {
            pending.push(x.clone());
            continue;
        }
        // Start a new piece when `t` reached the next cut.
        while k < cuts.len() && t == cuts[k] {
            pieces.push(Vec::new());
            k += 1;
        }
        let end = t.add(l).map_err(|_| "bar_length")?;
        let crosses = k < cuts.len() && end > cuts[k];
        if !crosses {
            let piece = pieces.last_mut().expect("one piece at least");
            piece.append(&mut pending);
            piece.push(x.clone());
            t = end;
            continue;
        }
        // The cuts inside `x`, from its start.
        let mut inner = Vec::new();
        for c in cuts[k..].iter().take_while(|c| **c < end) {
            inner.push(c.sub(t).map_err(|_| "bar_length")?);
        }
        let parts = split_item(x, l, &inner, pending.last())?;
        if matches!(x, Item::Sim(_)) && parts.len() > 1 {
            split.push(pieces.len() - 1);
        }
        for (j, part) in parts.into_iter().enumerate() {
            if j > 0 {
                pieces.push(Vec::new());
                k += 1;
            }
            let piece = pieces.last_mut().expect("one piece at least");
            piece.append(&mut pending);
            piece.extend(part);
        }
        t = end;
    }
    while k < cuts.len() && t == cuts[k] {
        pieces.push(Vec::new());
        k += 1;
    }
    pieces
        .last_mut()
        .expect("one piece at least")
        .append(&mut pending);
    if pieces.len() != cuts.len() + 1 || pieces.iter().any(Vec::is_empty) {
        return Err("bar_length");
    }
    Ok(pieces)
}

/// `x` (of length `total`) cut at `inner` (offsets from its start, each inside it): one item
/// list per part. `before` is the item before `x`: a `\transpose` whose music `x` is.
fn split_item(
    x: &Item,
    total: Q,
    inner: &[Q],
    before: Option<&Item>,
) -> Result<Vec<Vec<Item>>, &'static str> {
    match x {
        Item::Mrest(s) | Item::Skip(s) if s.post.is_none() || matches!(x, Item::Skip(_)) => {
            let mut out = Vec::with_capacity(inner.len() + 1);
            let mut from = Q::ZERO;
            for to in inner.iter().copied().chain([total]) {
                let dur =
                    duration_of(to.sub(from).map_err(|_| "bar_length")?).ok_or("bar_length")?;
                let post = if out.is_empty() { s.post.clone() } else { None };
                let part = Spacing { dur, post };
                out.push(vec![match x {
                    Item::Mrest(_) => Item::Mrest(part),
                    _ => Item::Skip(part),
                }]);
                from = to;
            }
            Ok(out)
        }
        // Only voices `\\` separates: members of `<< >>` without it share one Voice, and a
        // bar holding such a group is not strict notation.
        Item::Sim(g) if g.items.iter().any(|v| matches!(v, Item::VoiceSep(_))) => {
            split_voices(g, inner)
        }
        Item::Tuplet(tu) if tu.span.is_some() && tu.post.is_none() => {
            let span = tu.span.as_ref().and_then(dur_len).ok_or("cross_bar")?;
            // Written lengths inside a `n/m` tuplet are `n/m` times the sounding ones.
            let scale = Q::new(i128::from(tu.ratio[0].get()), i128::from(tu.ratio[1].get()))
                .map_err(|_| "cross_bar")?;
            let mut written = Vec::with_capacity(inner.len());
            for c in inner {
                let groups = c.div(span).map_err(|_| "cross_bar")?;
                if groups.den() != 1 {
                    return Err("cross_bar");
                }
                written.push(c.mul(scale).map_err(|_| "cross_bar")?);
            }
            let parts = cut(&tu.items, &written, &mut Vec::new()).map_err(|_| "cross_bar")?;
            Ok(parts
                .into_iter()
                .map(|items| {
                    vec![Item::Tuplet(ariolos_score::model::Tuplet {
                        ratio: tu.ratio,
                        span: tu.span,
                        items,
                        post: None,
                    })]
                })
                .collect())
        }
        Item::Seq(g) if matches!(before, Some(Item::Verbatim(v)) if v.kind == "pitch_function") => {
            let function = before.expect("matched above");
            let parts = cut(&g.items, inner, &mut Vec::new()).map_err(|_| "cross_bar")?;
            Ok(parts
                .into_iter()
                .enumerate()
                .map(|(j, items)| {
                    let music = Item::Seq(Group { items });
                    // The first part follows the `\transpose` already there.
                    if j == 0 {
                        vec![music]
                    } else {
                        vec![function.clone(), music]
                    }
                })
                .collect())
        }
        _ => Err("cross_bar"),
    }
}

/// A voice group cut voice by voice at `inner`: one group per part, the voices in their
/// places, `\\` kept.
fn split_voices(g: &Group, inner: &[Q]) -> Result<Vec<Vec<Item>>, &'static str> {
    let mut voices: Vec<Option<(bool, Vec<Vec<Item>>)>> = Vec::with_capacity(g.items.len());
    for v in &g.items {
        voices.push(match v {
            Item::VoiceSep(_) => None,
            Item::Seq(s) => Some((
                true,
                cut(&s.items, inner, &mut Vec::new()).map_err(|_| "cross_bar")?,
            )),
            other => Some((
                false,
                cut(std::slice::from_ref(other), inner, &mut Vec::new())
                    .map_err(|_| "cross_bar")?,
            )),
        });
    }
    Ok((0..=inner.len())
        .map(|j| {
            let items = voices
                .iter()
                .map(|v| match v {
                    None => Item::VoiceSep(ariolos_score::model::Bare {}),
                    Some((false, p)) if p[j].len() == 1 => p[j][0].clone(),
                    Some((_, p)) => Item::Seq(Group {
                        items: p[j].clone(),
                    }),
                })
                .collect();
            vec![Item::Sim(Group { items })]
        })
        .collect())
}

// ---- relabelling ---------------------------------------------------------------------------

/// Whether the piece opens with a pickup: a `\partial` in the `\score` music or before the
/// first bar reference of an assembly, or opening the first bar.
fn opens_with_pickup(doc: &Doc<'_>, names: &[String], seqs: &[Vec<BarRef>]) -> bool {
    let mut found = false;
    if let Some(block) = score_block(&doc.score) {
        for music in score_music(block) {
            walk(music, &mut |x| found |= matches!(x, Item::Partial(_)));
        }
    }
    for (name, refs) in names.iter().zip(seqs) {
        let a = assign(&doc.score, name).expect("shown assemblies are defined");
        let mut before = true;
        walk(&a.value, &mut |x| {
            if matches!(x, Item::BarRef(_)) {
                before = false;
            }
            found |= before && matches!(x, Item::Partial(_));
        });
        if let Some(Bar::Structured(b)) = refs
            .first()
            .and_then(|r| bar(&doc.score, &r.stream, &r.label))
        {
            found |= b
                .items
                .iter()
                .take_while(|x| len(x).is_some_and(|l| l.is_zero()))
                .any(|x| matches!(x, Item::Partial(_)));
        }
    }
    found
}

/// Replaces each bar reference of `it`, in written order, by the references `next()` gives.
fn rewrite_refs(it: &mut Item, next: &mut dyn FnMut() -> Vec<BarRef>) {
    fn list(items: &mut Vec<Item>, next: &mut dyn FnMut() -> Vec<BarRef>) {
        let mut out = Vec::with_capacity(items.len());
        for mut x in items.drain(..) {
            if let Item::BarRef(_) = x {
                out.extend(next().into_iter().map(Item::BarRef));
                continue;
            }
            one(&mut x, next);
            out.push(x);
        }
        *items = out;
    }
    fn one(it: &mut Item, next: &mut dyn FnMut() -> Vec<BarRef>) {
        match it {
            Item::BarRef(_) => {
                let mut v = next();
                *it = if v.len() == 1 {
                    Item::BarRef(v.pop().expect("one reference"))
                } else {
                    Item::Seq(Group {
                        items: v.into_iter().map(Item::BarRef).collect(),
                    })
                };
            }
            Item::Seq(g) => list(&mut g.items, next),
            Item::Repeat(r) => {
                one(&mut r.music, next);
                for alt in r.alternatives.iter_mut().flatten() {
                    one(alt, next);
                }
            }
            _ => {}
        }
    }
    one(it, next);
}

fn relabel(
    doc: &mut Doc<'_>,
    names: &[String],
    seqs: &[Vec<BarRef>],
    cuts: &[Vec<Vec<Q>>],
) -> Result<(), LyError> {
    // Measures per assembly after cutting.
    let counts: Vec<usize> = cuts
        .iter()
        .map(|per| per.iter().map(|c| c.len() + 1).sum())
        .collect();
    let n = counts[0];
    if let Some(k) = counts.iter().position(|&c| c != n) {
        return Err(at_var(doc, "asm.coverage", &names[k]).into());
    }
    let base = usize::from(!opens_with_pickup(doc, names, seqs));
    let label = |k: usize| (k + base).to_string();

    // Bars nothing references give their comments to bars that stay, before the rows copy
    // the bars.
    let referenced: HashSet<(String, String)> = seqs
        .iter()
        .flatten()
        .map(|r| (r.stream.clone(), r.label.clone()))
        .collect();
    let left = crate::transforms::comments::rehome_comments(
        &mut doc.score.measures,
        &doc.score.streams,
        &|stream, label| referenced.contains(&(stream.to_string(), label.to_string())),
    );
    crate::transforms::comments::keep_after_measures(&mut doc.score.tail, left);

    // The pieces of every assembly, in order: (source label, piece index, pieces of that
    // bar, the piece or the whole bar).
    let mut rows: Vec<Vec<(String, usize, usize, Bar)>> = Vec::with_capacity(names.len());
    // A whole-bar rest of several measures under `\compressEmptyMeasures` is not cut.
    let compressed = compresses(doc.source);
    // Voice groups cut at a bar line: (stream, source label, the piece each starts in).
    let mut splits: Vec<(String, String, usize)> = Vec::new();
    for (refs, per) in seqs.iter().zip(cuts) {
        let mut row = Vec::with_capacity(n);
        for (r, c) in refs.iter().zip(per) {
            let source = bar(&doc.score, &r.stream, &r.label).expect("checked in sequences");
            if c.is_empty() {
                row.push((r.label.clone(), 0, 1, source.clone()));
                continue;
            }
            let at = format!("{}.{}", r.stream, r.label);
            let Bar::Structured(b) = source else {
                return Err(Issue::new("cross_bar").at(&at).into());
            };
            let mut lines = vec![Q::ZERO];
            lines.extend(c.iter().copied());
            if let Some(end) = b
                .items
                .iter()
                .try_fold(Q::ZERO, |acc, x| acc.add(len(x)?).ok())
            {
                lines.push(end);
            }
            if !crate::transforms::bars::barchecks_on_lines(&b.items, Q::ZERO, &lines) {
                return Err(Issue::new("barcheck").at(&at).into());
            }
            let mut split = Vec::new();
            let pieces = cut(&b.items, c, &mut split).map_err(|code| Issue::new(code).at(&at))?;
            if compressed && rests_split(&b.items, &pieces) {
                return Err(Issue::new("cross_bar").at(&at).into());
            }
            let total = pieces.len();
            for piece in split {
                splits.push((r.stream.clone(), r.label.clone(), piece));
            }
            for (i, items) in pieces.into_iter().enumerate() {
                row.push((
                    r.label.clone(),
                    i,
                    total,
                    Bar::Structured(StructuredBar {
                        comments: if i == 0 { b.comments.clone() } else { None },
                        trailing_comment: if i == 0 {
                            b.trailing_comment.clone()
                        } else {
                            None
                        },
                        mode: b.mode,
                        items,
                    }),
                ));
            }
        }
        rows.push(row);
    }

    // The new measures; a bar used again keeps its comments only at its first use.
    let streams: Vec<String> = seqs
        .iter()
        .map(|s| s.first().map(|r| r.stream.clone()).unwrap_or_default())
        .collect();
    let mut measures: Vec<Measure> = (0..n)
        .map(|k| Measure {
            label: label(k),
            bars: BTreeMap::new(),
        })
        .collect();
    let mut used: HashSet<(String, String)> = HashSet::new();
    // Every piece placed so far: a piece placed again is a copy, without comments (they stay
    // at the first use: above the bar, inside its braces, after it).
    let mut placed: HashSet<(String, String, usize)> = HashSet::new();
    for (row, stream) in rows.into_iter().zip(&streams) {
        for (k, (old, piece, total, mut b)) in row.into_iter().enumerate() {
            let new = label(k);
            used.insert((stream.clone(), old.clone()));
            let copy = !placed.insert((stream.clone(), old.clone(), piece));
            let again = copy && piece == 0;
            if copy {
                match &mut b {
                    Bar::Structured(s) => {
                        s.comments = None;
                        s.trailing_comment = None;
                        crate::transforms::visit::lists(&mut s.items, &mut |l| {
                            l.retain(|x| !matches!(x, Item::Comment(_)));
                        });
                    }
                    Bar::TextOnly(c) => {
                        c.comments = None;
                        c.trailing_comment = None;
                    }
                }
            }
            if again {
                doc.report
                    .add("ly.unfolded", Some(&new), Some(&format!("{stream}.{old}")));
            }
            if piece == 0 && total > 1 {
                doc.report
                    .add("ly.multibar", Some(&new), Some(&format!("{stream}.{old}")));
                doc.pieces.insert((stream.clone(), old.clone()), total);
            }
            if piece == 0 && !again {
                doc.first_uses
                    .insert((stream.clone(), old.clone()), new.clone());
            }
            let groups = splits
                .iter()
                .filter(|(s, l, p)| s == stream && *l == old && *p == piece)
                .count();
            if !again || piece > 0 {
                for _ in 0..groups {
                    doc.report.add(
                        "ly.voices_split",
                        Some(&new),
                        Some(&format!("{stream}.{old}")),
                    );
                }
            }
            if old != new {
                doc.report.add(
                    "ly.relabelled",
                    Some(&new),
                    Some(&format!("{stream}.{old}>{new}")),
                );
            }
            measures[k].bars.insert(stream.clone(), b);
        }
    }

    // Bars nothing references any more.
    for m in &doc.score.measures {
        for stream in m.bars.keys() {
            if !used.contains(&(stream.clone(), m.label.clone())) {
                doc.report.add(
                    "ly.unused_removed",
                    None,
                    Some(&format!("{stream}.{}", m.label)),
                );
            }
        }
    }
    doc.score.measures = measures;
    doc.score.streams.retain(|s| streams.contains(s));

    // The assemblies reference the new labels.
    for ((name, refs), per) in names.iter().zip(seqs).zip(cuts) {
        let mut k = 0usize;
        let mut slots = refs
            .iter()
            .zip(per)
            .map(|(r, c)| (r.stream.clone(), c.len() + 1));
        let a = assign_mut(&mut doc.score, name).expect("shown assemblies are defined");
        rewrite_refs(&mut a.value, &mut || {
            let (stream, pieces) = slots.next().expect("one slot per reference");
            let out = (0..pieces)
                .map(|i| BarRef {
                    stream: stream.clone(),
                    label: label(k + i),
                })
                .collect();
            k += pieces;
            out
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ariolos_score::model::{Note, Pitch, Rest};

    fn q(n: i128, d: i128) -> Q {
        Q::new(n, d).unwrap()
    }

    fn quarter() -> Item {
        Item::Rest(Rest {
            dur: Duration::plain(4),
            position: None,
            post: None,
        })
    }

    #[test]
    fn durations_are_plain_dotted_or_scaled() {
        assert_eq!(
            duration_of(q(3, 4)).map(|d| dur_len(&d)),
            Some(Some(q(3, 4)))
        );
        assert_eq!(duration_of(q(1, 1)).unwrap().base, Base::Fraction(1));
        let five = duration_of(q(5, 4)).unwrap();
        assert_eq!(dur_len(&five), Some(q(5, 4)));
        assert!(five.scale.is_some());
    }

    #[test]
    fn cutting_keeps_items_and_splits_whole_rests() {
        let items = vec![
            quarter(),
            quarter(),
            quarter(),
            quarter(),
            quarter(),
            quarter(),
        ];
        let pieces = cut(&items, &[q(3, 4)], &mut Vec::new()).unwrap();
        assert_eq!(pieces.iter().map(Vec::len).collect::<Vec<_>>(), [3, 3]);
        let rest = Item::Mrest(Spacing {
            dur: Duration {
                base: Base::Fraction(1),
                dots: None,
                scale: NonZeroU32::new(2)
                    .zip(NonZeroU32::new(1))
                    .map(|(a, b)| [a, b]),
            },
            post: None,
        });
        let pieces = cut(&[rest], &[q(1, 1)], &mut Vec::new()).unwrap();
        assert_eq!(pieces.len(), 2);
        assert!(matches!(&pieces[1][0], Item::Mrest(s) if s.dur == Duration::plain(1)));
        let half = Item::Note(Note {
            pitch: Some(Pitch {
                step: ariolos_score::model::Step::C,
                alter: ariolos_score::model::Alter::from_halves(0).unwrap(),
                octave: Some(4),
            }),
            drum: None,
            accidental: None,
            dur: Duration::plain(2),
            tremolo: None,
            post: None,
        });
        assert_eq!(
            cut(&[quarter(), half, quarter()], &[q(1, 2)], &mut Vec::new()),
            Err("cross_bar")
        );
    }

    #[test]
    fn labels_stay_only_when_unique_rising_and_shared() {
        let r = |l: &str| BarRef {
            stream: "a".into(),
            label: l.into(),
        };
        assert!(labels_kept(&[vec![r("0"), r("1"), r("2")]], 0));
        assert!(!labels_kept(&[vec![r("0"), r("1"), r("2")]], 1));
        assert!(labels_kept(
            &[vec![r("1"), r("2")], vec![r("1"), r("2")]],
            1
        ));
        assert!(!labels_kept(&[vec![r("1"), r("3")]], 1));
        assert!(!labels_kept(&[vec![r("1"), r("1")]], 1));
        assert!(!labels_kept(&[vec![r("2"), r("1")]], 1));
        assert!(!labels_kept(&[vec![r("i"), r("ii")]], 1));
        assert!(!labels_kept(
            &[vec![r("1"), r("2")], vec![r("1"), r("3")]],
            1
        ));
        assert!(!labels_kept(&[vec![r("01"), r("2")]], 1));
    }
}
