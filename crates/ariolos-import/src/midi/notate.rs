//! S12, rhythm notation.
//!
//! Input: the notes of one voice of one staff (sounding onsets and ends, exact rationals in
//! whole notes) and the bars. Output, per bar, the [`Piece`]s the builder's events are made
//! of: the sounding onset and length, the written value, the tuplet, and which notes sound in
//! the piece (`emit` sets the ties from that). The builder's `split_value` never runs for these
//! events: every piece carries its written value.
//!
//! 1. **Segments.** A voice is cut at every bar line, at every onset and end of its notes and
//!    at the ends of the spans where it writes rests: each segment sounds one set of notes (a
//!    chord, a held note tied on), or is a rest, or is a gap the builder fills with skips
//!    (voice 2 outside its rest spans).
//! 2. **Meter tree** from the grouping table ([`GROUPINGS`], after Gould's conventions,
//!    "Behind Bars" 2011): a bar splits into groups of
//!    beats (4/4 into halves, 12/8 into dotted halves, 5/4 into 3 + 2, 7/4 into 4 + 3), groups
//!    into beats (a quarter in 2/4, 3/4, 4/4; a dotted quarter in 6/8, 9/8, 12/8; a half in 2/2;
//!    5/8 as 3 + 2 or 2 + 3 and 7/8 as 2 + 2 + 3, 3 + 2 + 2 or 2 + 3 + 2 eighths, chosen per bar
//!    by the onsets on the beats, the first on a tie), beats into their units (the eighths of a
//!    compound beat) and then into halves. Any other n/d is n beats of 1/d. A pickup bar is the
//!    end of a full bar; a short last bar its start; an irregular inner bar uses the meter the
//!    builder prints for it.
//! 3. **Tuplets.** A segment end that is no point of the tree (not a dyadic position down to a
//!    128th) needs a tuplet: a node of the tree around it on whose a-part grid every segment
//!    end inside the node lies, a from 3 to 31 (the smallest whose ends lie on whole tuplet
//!    units, else the smallest that fits; even sizes only within a beat: six sixteenths in a
//!    beat are 6:4), at
//!    least a sixteenth long, or, for triplets, two consecutive beats that are no node (quarter
//!    triplets on beats 2 and 3 of 4/4). Preferred, in order: a node whose ends all lie on whole tuplet
//!    units and that no segment crosses (quarter triplets over a half), one whose ends lie on
//!    whole units (eighth triplets on a beat, the last tied on), one no segment crosses, any;
//!    within a class the node holding most of the bar's tuplet ends, then the smallest. A
//!    segment crossing its edges is split and tied. The ratio is a:n, n the largest power of two below a (3:2, 5:4, 7:4, 9:8, 11:8); in
//!    a dotted node the largest three times a power of two (5:3, 7:6). No nested tuplets. A bar
//!    where no tuplet fits keeps its lengths without written values (the builder then writes
//!    each in a tuplet of its own odd denominator, or as a spacer, `duration_scaled`: strict
//!    notation writes no `*n/d` on a note).
//! 4. **Values**, per segment, from the left: the longest piece that is one value. One value
//!    is: a node; a dotted node from its start within its parent (a dotted quarter on beat 1
//!    or 3 of 4/4, on beat 1 or 2 of 3/4, not on beat 2 of 4/4: the half bar stays visible),
//!    never finer than the segment's ends; double dots only from a beat; in a node of three or more
//!    children (3/4, a compound beat, 7/8, a tuplet), consecutive whole children (a half on beat
//!    2 of 3/4, a quarter in a beat of 6/8); a dotted value up to the end of the beat (`c16
//!    c8.`, the second half of a duplet in 6/8). A segment that is exactly a syncopation Gould
//!    allows is one value: eighth-quarter-eighth within a beat pair in 2/4 and 4/4,
//!    quarter-half-quarter in 4/4, sixteenth-eighth-sixteenth within a beat.
//! 5. **Rests** are stricter: no syncopated rests, no dotted rest across a beat in simple meter
//!    and dotted rests only from the start of their parent, no rest over several children of a
//!    node except at the start of a compound beat (a quarter rest in 6/8) and in a tuplet; so a
//!    half rest only on beats 1 or 3 of 4/4, two quarter rests for two beats of 3/4. An empty bar
//!    of voice 1 is `R` (`emit`).
//!
//! Graces (written sixteenth, eighth from a realised eighth of a quarter, slashed below
//! `Params::grace_slash_ms`) and beams (automatic) are `emit`'s. Every decision is exact
//! rational arithmetic with fixed tie-breaks.

use std::collections::BTreeSet;

use ariolos_score::model::Base;

use super::model::{Bar, Meter};
use crate::num::Q;
use crate::types::Written;

// ---------------------------------------------------------------------------------------
// The grouping table

/// How one time signature groups its bar: the beats in units of the denominator, and how many
/// beats each group of the bar holds (one group: the bar's children are the beats).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Grouping {
    pub beats: &'static [u8],
    pub groups: &'static [u8],
}

const fn gr(beats: &'static [u8], groups: &'static [u8]) -> Grouping {
    Grouping { beats, groups }
}

/// The grouping table (after Gould's conventions): (numerator, smallest denominator,
/// largest denominator, alternatives in order of preference). A time signature outside it is
/// n beats of 1/d.
pub const GROUPINGS: &[(u8, u8, u8, &[Grouping])] = &[
    (2, 1, 64, &[gr(&[1, 1], &[2])]),
    (3, 1, 4, &[gr(&[1, 1, 1], &[3])]),
    (3, 8, 64, &[gr(&[3], &[1])]),
    (4, 1, 4, &[gr(&[1, 1, 1, 1], &[2, 2])]),
    (4, 8, 64, &[gr(&[2, 2], &[2])]),
    (5, 1, 4, &[gr(&[1, 1, 1, 1, 1], &[3, 2])]),
    (5, 8, 64, &[gr(&[3, 2], &[2]), gr(&[2, 3], &[2])]),
    (6, 1, 64, &[gr(&[3, 3], &[2])]),
    (7, 1, 4, &[gr(&[1, 1, 1, 1, 1, 1, 1], &[4, 3])]),
    (
        7,
        8,
        64,
        &[
            gr(&[2, 2, 3], &[3]),
            gr(&[3, 2, 2], &[3]),
            gr(&[2, 3, 2], &[3]),
        ],
    ),
    (9, 1, 64, &[gr(&[3, 3, 3], &[3])]),
    (12, 1, 64, &[gr(&[3, 3, 3, 3], &[2, 2])]),
];

const ONES: [u8; 32] = [1; 32];
const COUNTS: [u8; 33] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25,
    26, 27, 28, 29, 30, 31, 32,
];

/// The groupings of a time signature, preferred first.
pub fn groupings(m: Meter) -> Vec<Grouping> {
    for &(num, lo, hi, alts) in GROUPINGS {
        if num == m.num && (lo..=hi).contains(&m.den) {
            return alts.to_vec();
        }
    }
    let n = usize::from(m.num.clamp(1, 32));
    vec![gr(&ONES[..n], &COUNTS[n..=n])]
}

// ---------------------------------------------------------------------------------------
// Written values

/// Shortest written value (a 128th).
const FINEST: i128 = 128;
/// The finest node of a tree.
const MIN_NODE: i128 = 1024;
/// The `id` of a candidate tuplet span of two beats that is no node of the tree.
const SPAN: usize = usize::MAX;
/// The smallest tuplet node: a sixteenth.
const MIN_TUPLET: i128 = 16;
/// Tuplet sizes tried, smallest first, up to the largest division S3 and S8 use (32 per
/// quarter). An even size is a smaller one with shorter values (6:4 is 3:2 in sixteenths):
/// it is taken only within a beat and where the smaller one does not end its notes on whole
/// units, so six sixteenths in a beat are a sextuplet, not two triplets.
const TUPLETS: [i128; 19] = [
    3, 5, 6, 7, 9, 10, 11, 12, 13, 14, 15, 17, 19, 21, 23, 25, 27, 29, 31,
];

fn is_pow2(x: i128) -> bool {
    x > 0 && x & (x - 1) == 0
}

/// A plain value (no dots): 1/128 .. a whole note (the builder writes longer values itself,
/// so a breve is two tied whole notes here).
fn base_of(v: Q) -> Option<Base> {
    if v.numer() == 1 && is_pow2(v.denom()) && v.denom() <= FINEST {
        return Some(Base::Fraction(v.denom() as u8));
    }
    None
}

/// The written value of a length: plain, dotted or double dotted.
pub(crate) fn single(len: Q) -> Option<Written> {
    if len <= Q::ZERO {
        return None;
    }
    for dots in 0u32..=2 {
        let p = 1i128 << dots;
        let base = len * Q::new(p, 2 * p - 1);
        if let Some(b) = base_of(base) {
            return Some(Written { base: b, dots });
        }
    }
    None
}

fn dots_of(len: Q) -> Option<u32> {
    single(len).map(|w| w.dots)
}

/// A position on the tree's dyadic grid (down to a 128th).
fn regular(p: Q) -> bool {
    is_pow2(p.denom()) && p.denom() <= FINEST
}

fn floor(x: Q) -> i128 {
    x.numer().div_euclid(x.denom())
}

// ---------------------------------------------------------------------------------------
// The meter tree

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Level {
    Root,
    Group,
    Beat,
    Sub,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Node {
    start: Q,
    len: Q,
    level: Level,
    /// Group or beat index.
    id: usize,
    /// Units of a beat (its children when more than one).
    units: u8,
}

impl Node {
    fn end(&self) -> Q {
        self.start + self.len
    }
}

/// One bar's (or one tuplet's) tree, in its own coordinates from 0.
#[derive(Debug, Clone)]
struct Tree {
    len: Q,
    /// (start, length, units) per beat.
    beats: Vec<(Q, Q, u8)>,
    /// (start, length, first beat, beats) per group.
    groups: Vec<(Q, Q, usize, usize)>,
    /// The meter of the beat-pair syncopations (simple 2/4 and 4/4 only).
    sync: Option<Meter>,
    /// A tuplet's tree: rests may span several of its children.
    tuplet: bool,
}

/// One step of a path from the root: the node, its children, the child holding the point.
type Step = (Node, Vec<Node>, Option<usize>);

impl Tree {
    fn of(m: Meter, g: &Grouping) -> Tree {
        let unit = Q::new(1, i128::from(m.den.max(1)));
        let mut beats = Vec::with_capacity(g.beats.len());
        let mut t = Q::ZERO;
        for &u in g.beats {
            let len = unit * Q::int(i128::from(u));
            beats.push((t, len, u));
            t += len;
        }
        let mut groups = Vec::with_capacity(g.groups.len());
        let mut first = 0usize;
        for &n in g.groups {
            let n = usize::from(n).min(beats.len().saturating_sub(first));
            if n == 0 {
                continue;
            }
            let len = beats[first..first + n]
                .iter()
                .fold(Q::ZERO, |acc, b| acc + b.1);
            groups.push((beats[first].0, len, first, n));
            first += n;
        }
        let simple = g.beats.iter().all(|&u| u == 1);
        let sync = (simple && m.den == 4 && matches!(m.num, 2 | 4)).then_some(m);
        Tree {
            len: t,
            beats,
            groups,
            sync,
            tuplet: false,
        }
    }

    /// The tree inside a tuplet of `a` parts written as `unit` values.
    fn tuplet(a: i128, unit: Q) -> Tree {
        let beats: Vec<(Q, Q, u8)> = (0..a).map(|k| (unit * Q::int(k), unit, 1)).collect();
        let n = beats.len();
        Tree {
            len: unit * Q::int(a),
            beats,
            groups: vec![(Q::ZERO, unit * Q::int(a), 0, n)],
            sync: None,
            tuplet: true,
        }
    }

    fn root(&self) -> Node {
        Node {
            start: Q::ZERO,
            len: self.len,
            level: Level::Root,
            id: 0,
            units: 0,
        }
    }

    fn beat_node(&self, i: usize) -> Node {
        let (start, len, units) = self.beats[i];
        Node {
            start,
            len,
            level: Level::Beat,
            id: i,
            units,
        }
    }

    fn kids(&self, n: &Node) -> Vec<Node> {
        let sub = |start: Q, len: Q| Node {
            start,
            len,
            level: Level::Sub,
            id: 0,
            units: 1,
        };
        match n.level {
            Level::Root if self.groups.len() > 1 => self
                .groups
                .iter()
                .enumerate()
                .map(|(i, g)| Node {
                    start: g.0,
                    len: g.1,
                    level: Level::Group,
                    id: i,
                    units: 0,
                })
                .collect(),
            Level::Root => (0..self.beats.len()).map(|i| self.beat_node(i)).collect(),
            Level::Group => {
                let (_, _, first, count) = self.groups[n.id];
                (first..first + count).map(|i| self.beat_node(i)).collect()
            }
            Level::Beat if n.units > 1 => {
                let u = i128::from(n.units);
                let part = n.len / Q::int(u);
                (0..u)
                    .map(|k| sub(n.start + part * Q::int(k), part))
                    .collect()
            }
            Level::Beat | Level::Sub => {
                let half = n.len / Q::int(2);
                if half < Q::new(1, MIN_NODE) {
                    return Vec::new();
                }
                vec![sub(n.start, half), sub(n.start + half, half)]
            }
        }
    }

    /// The nodes containing `x` (start <= x < end) from the root down.
    fn path(&self, x: Q) -> Vec<Step> {
        let mut out = Vec::new();
        let mut node = self.root();
        loop {
            let kids = self.kids(&node);
            let k = kids.iter().position(|c| c.start <= x && x < c.end());
            out.push((node, kids, k));
            match k {
                Some(i) => node = out.last().expect("pushed").1[i],
                None => break,
            }
        }
        out
    }

    /// The longest piece from `x` (at most to `b`) that is one value (module comment, 4, 5).
    fn longest(&self, x: Q, b: Q, rest: bool) -> Option<Q> {
        let path = self.path(x);
        let mut best: Option<Q> = None;
        // a dotted end must not be finer than the span's own ends (no 256ths from 128ths)
        let fine = x.denom().max(b.denom());
        let mut take = |e: Q, dots_max: u32| {
            let dotted = dots_max > 0 && dots_of(e - x).is_some_and(|d| d > 0);
            if e > x
                && e <= b
                && dots_of(e - x).is_some_and(|d| d <= dots_max)
                && !(dotted && e.denom() > fine)
                && best.is_none_or(|v| e > v)
            {
                best = Some(e);
            }
        };
        let beat = path.iter().find(|s| s.0.level == Level::Beat).map(|s| s.0);
        for d in 0..path.len() {
            let node = path[d].0;
            if node.start != x {
                continue;
            }
            // (i) the node
            take(node.end(), 2);
            let Some((parent, siblings, Some(idx))) = d.checked_sub(1).map(|p| path[p].clone())
            else {
                continue;
            };
            let compound_parent = parent.level == Level::Beat && parent.units > 1;
            // (ii) dotted within the parent
            let limit = parent.end();
            let simple_beat = node.level <= Level::Beat && node.units <= 1 && !self.tuplet;
            if !rest || (!simple_beat && idx == 0) {
                let e = x + node.len * Q::new(3, 2);
                if e <= limit {
                    take(e, 1);
                }
            }
            // (iii) double dots only from a beat (notes)
            if node.level <= Level::Beat && !rest {
                let e = x + node.len * Q::new(7, 4);
                if e <= parent.end() {
                    take(e, 2);
                }
            }
            // (iv) consecutive whole children of a node of three or more
            let merge = siblings.len() >= 3
                && (!rest
                    || (self.tuplet && parent.level == Level::Root)
                    || (compound_parent && idx == 0));
            if merge {
                for s in &siblings[idx + 1..] {
                    take(s.end(), 2);
                }
            }
        }
        // (v) a dotted value up to the end of the beat (notes)
        if let Some(bt) = beat {
            if !rest && x > bt.start {
                take(bt.end(), 1);
            }
        }
        best
    }

    /// A segment that is exactly a syncopation Gould allows (notes only).
    fn syncopation(&self, a: Q, b: Q) -> bool {
        // sixteenth-eighth-sixteenth within a simple beat
        if let Some((s, len, _)) = self
            .beats
            .iter()
            .copied()
            .find(|&(s, len, u)| u == 1 && s <= a && b <= s + len)
        {
            if a - s == len / Q::int(4) && b - a == len / Q::int(2) && !self.tuplet {
                return true;
            }
        }
        let Some(m) = self.sync else {
            return false;
        };
        let q = Q::new(1, 4);
        if b - a == q {
            // eighth-quarter-eighth within a beat pair: the bar of 2/4, a half of 4/4
            let pair = Q::new(1, 2);
            if a - pair * Q::int(floor(a / pair)) == Q::new(1, 8) {
                return true;
            }
        }
        m.num == 4 && a == q && b == Q::new(3, 4)
    }

    /// The values of `[a, b)` (tree coordinates): (start, written length) pieces, or `None`
    /// when the span reaches no tree point.
    fn write(&self, a: Q, b: Q, rest: bool) -> Option<Vec<(Q, Q)>> {
        if !rest && self.syncopation(a, b) && single(b - a).is_some() {
            return Some(vec![(a, b - a)]);
        }
        let mut out = Vec::new();
        let mut x = a;
        while x < b {
            let e = self.longest(x, b, rest)?;
            out.push((x, e - x));
            x = e;
        }
        Some(out)
    }

    /// The nodes strictly around `p` (start < p < end) of at least a sixteenth, smallest first.
    fn around(&self, p: Q) -> Vec<Node> {
        let mut v: Vec<Node> = self
            .path(p)
            .into_iter()
            .map(|(n, _, _)| n)
            .filter(|n| n.start < p && p < n.end() && n.len >= Q::new(1, MIN_TUPLET))
            .collect();
        v.reverse();
        // two consecutive simple beats that are no node (beats 2 and 3 of 4/4: quarter
        // triplets across the half bar); only for triplets ([`SPAN`])
        if !self.tuplet {
            for w in self.beats.windows(2) {
                let (start, end) = (w[0].0, w[1].0 + w[1].1);
                let len = end - start;
                let known = v.iter().any(|x| x.start == start && x.len == len);
                if w[0].2 == 1 && w[1].2 == 1 && start < p && p < end && !known {
                    v.push(Node {
                        start,
                        len,
                        level: Level::Group,
                        id: SPAN,
                        units: 0,
                    });
                }
            }
        }
        v
    }
}

// ---------------------------------------------------------------------------------------
// Tuplets

/// A tuplet over the node `[start, start + len)` of the bar's tree: `a` parts in the time of
/// `n`, written in `unit` values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Tup {
    start: Q,
    len: Q,
    a: i128,
    n: i128,
    unit: Q,
}

impl Tup {
    fn new(node: &Node, a: i128) -> Tup {
        // a dotted node: the largest 3 * 2^j below a; else the largest power of two
        let mut n = if dots_of(node.len) == Some(1) { 3 } else { 1 };
        while n * 2 < a {
            n *= 2;
        }
        Tup {
            start: node.start,
            len: node.len,
            a,
            n,
            unit: node.len / Q::int(n),
        }
    }

    fn end(&self) -> Q {
        self.start + self.len
    }

    /// Written position of a sounding position inside the tuplet.
    fn written(&self, p: Q) -> Q {
        (p - self.start) * Q::new(self.a, self.n)
    }

    fn holds(&self, p: Q) -> bool {
        regular(self.written(p))
    }

    /// On a whole tuplet unit.
    fn on_unit(&self, p: Q) -> bool {
        (self.written(p) / self.unit).denom() == 1
    }
}

/// The tuplets of a bar (module comment, 3): `None` when some point fits none.
fn tuplets(tree: &Tree, points: &BTreeSet<Q>, segs: &[(Q, Q)]) -> Option<Vec<Tup>> {
    let mut chosen: Vec<Tup> = Vec::new();
    for &p in points.iter().filter(|p| !regular(**p)) {
        if let Some(t) = chosen.iter().find(|t| t.start < p && p < t.end()) {
            if t.holds(p) {
                continue;
            }
            return None;
        }
        // (class, irregular points not covered, length): class 0 whole units and clean, 1
        // whole units, 2 clean, 3 any
        let irregular: Vec<Q> = points.iter().copied().filter(|q| !regular(*q)).collect();
        let mut best: Option<((u8, usize, Q), Tup)> = None;
        for node in tree.around(p) {
            let (s, e) = (node.start, node.end());
            if chosen.iter().any(|t| t.start < e && s < t.end()) {
                continue;
            }
            let inside: Vec<Q> = points.range(s..=e).copied().collect();
            let fits: Vec<Tup> = TUPLETS
                .iter()
                .map(|&a| Tup::new(&node, a))
                // even sizes only within a beat (two triplets over a half stay two); a span
                // of two beats only for triplets
                .filter(|t| t.a % 2 == 1 || node.level >= Level::Beat)
                .filter(|t| node.id != SPAN || t.a == 3)
                .filter(|t| {
                    t.n < t.a && single(t.unit).is_some() && inside.iter().all(|&q| t.holds(q))
                })
                .collect();
            // the smallest size whose notes end on whole units, else the smallest that fits
            let on_units = |t: &Tup| inside.iter().all(|&q| t.on_unit(q));
            let Some(t) = fits.iter().find(|t| on_units(t)).or(fits.first()).copied() else {
                continue;
            };
            let crosses = segs
                .iter()
                .any(|&(a, b)| (a < s && s < b) || (a < e && e < b));
            let units = inside.iter().all(|&q| t.on_unit(q));
            let class = match (units, crosses) {
                (true, false) => 0,
                (true, true) => 1,
                (false, false) => 2,
                (false, true) => 3,
            };
            let missed = irregular.iter().filter(|q| !(s < **q && **q < e)).count();
            let key = (class, missed, node.len);
            if best.is_none_or(|(k, _)| key < k) {
                best = Some((key, t));
            }
        }
        chosen.push(best?.1);
    }
    chosen.sort_by_key(|t| t.start);
    Some(chosen)
}

// ---------------------------------------------------------------------------------------
// Pieces

/// One event of a voice in a bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Piece {
    /// Sounding onset within the bar (from the bar's start) and sounding length.
    pub on: Q,
    pub dur: Q,
    /// `None` only in a bar no tuplet fits (module comment, 3).
    pub written: Option<Written>,
    /// (actual, normal, normal value written).
    pub tuplet: Option<(i64, i64, Q)>,
    pub tup_start: bool,
    pub tup_stop: bool,
    /// Indices into the caller's notes of the notes sounding; empty: a rest.
    pub notes: Vec<usize>,
}

/// The bar's index among `count` bars (pickup, short last bar).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BarPlace {
    pub index: usize,
    pub count: usize,
}

/// The meter a bar is written in and the offset of its start in that meter's full bar
/// (module comment, 2).
fn bar_meter(bar: &Bar, place: BarPlace) -> (Meter, Q) {
    let nominal = bar.time.bar_len();
    if bar.len < nominal && place.index == 0 && place.count > 1 {
        return (bar.time, nominal - bar.len);
    }
    if bar.len == nominal || (place.index + 1 == place.count && bar.len < nominal) {
        return (bar.time, Q::ZERO);
    }
    // as the builder: the denominator doubled until the bar is a whole number of units
    let mut den = i128::from(bar.time.den);
    while (bar.len * Q::int(den)).denom() != 1 && den < 64 {
        den *= 2;
    }
    let whole = bar.len * Q::int(den);
    let m = (whole.denom() == 1 && (1..=32).contains(&whole.numer()))
        .then(|| Meter::new(whole.numer() as u8, den as u8))
        .flatten();
    (m.unwrap_or(bar.time), Q::ZERO)
}

/// The tree of a bar: the grouping whose beat starts hold most of the onsets (`evidence`,
/// relative to the bar's start), the first on a tie.
fn bar_tree(bar: &Bar, place: BarPlace, evidence: &[Q]) -> (Tree, Q) {
    let (meter, offset) = bar_meter(bar, place);
    let alts = groupings(meter);
    let hits = |t: &Tree| {
        t.beats
            .iter()
            .filter(|b| evidence.iter().any(|e| *e + offset == b.0))
            .count()
    };
    let mut best = Tree::of(meter, &alts[0]);
    let mut best_hits = hits(&best);
    for g in &alts[1..] {
        let t = Tree::of(meter, g);
        let h = hits(&t);
        if h > best_hits {
            best = t;
            best_hits = h;
        }
    }
    (best, offset)
}

/// The pieces of one voice in one bar. `notes`: (onset, end) of the voice's notes in whole
/// notes from the origin; `candidates`: the indices of those that may overlap the bar;
/// `rests`: the spans where gaps are rests (voice 1: the whole score); `evidence`: onsets of
/// the staff in this bar relative to the bar's start (the 5/8 and 7/8 choice).
pub(crate) fn bar_pieces(
    bar: &Bar,
    place: BarPlace,
    notes: &[(Q, Q)],
    candidates: &[usize],
    rests: &[(Q, Q)],
    evidence: &[Q],
) -> Vec<Piece> {
    let (s, e) = (bar.start, bar.start + bar.len);
    if bar.len <= Q::ZERO {
        return Vec::new();
    }
    let (tree, offset) = bar_tree(bar, place, evidence);
    let here: Vec<usize> = candidates
        .iter()
        .copied()
        .filter(|&i| notes[i].0 < e && notes[i].1 > s && notes[i].1 > notes[i].0)
        .collect();
    // boundaries in bar coordinates
    let mut cut: BTreeSet<Q> = BTreeSet::new();
    cut.insert(Q::ZERO);
    cut.insert(bar.len);
    for &i in &here {
        cut.insert(notes[i].0.max(s) - s);
        cut.insert(notes[i].1.min(e) - s);
    }
    let rest_in: Vec<(Q, Q)> = rests
        .iter()
        .filter(|r| r.0 < e && r.1 > s)
        .map(|r| (r.0.max(s) - s, r.1.min(e) - s))
        .collect();
    for r in &rest_in {
        cut.insert(r.0);
        cut.insert(r.1);
    }
    let pts: Vec<Q> = cut.into_iter().collect();
    // segments: (from, to, notes sounding, rest)
    let mut segs: Vec<(Q, Q, Vec<usize>, bool)> = Vec::new();
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let sounding: Vec<usize> = here
            .iter()
            .copied()
            .filter(|&i| notes[i].0 - s <= a && notes[i].1 - s > a)
            .collect();
        let rest = sounding.is_empty() && rest_in.iter().any(|r| r.0 <= a && b <= r.1);
        match segs.last_mut() {
            Some(last)
                if last.1 == a && sounding.is_empty() && last.2.is_empty() && last.3 == rest =>
            {
                last.1 = b;
            }
            _ => segs.push((a, b, sounding, rest)),
        }
    }
    // tuplets over the tree points of the written (non-gap) segments
    let tp = |x: Q| x + offset;
    let mut points: BTreeSet<Q> = BTreeSet::new();
    let mut spans: Vec<(Q, Q)> = Vec::new();
    for sg in segs.iter().filter(|sg| !sg.2.is_empty() || sg.3) {
        points.insert(tp(sg.0));
        points.insert(tp(sg.1));
        spans.push((tp(sg.0), tp(sg.1)));
    }
    let Some(tups) = tuplets(&tree, &points, &spans) else {
        return plain_pieces(&segs);
    };
    let in_tup = |a: Q, b: Q| tups.iter().any(|t| t.start < tp(b) && tp(a) < t.end());
    let mut out: Vec<Piece> = Vec::new();
    for (a, b, sounding, rest) in &segs {
        // gaps inside a tuplet become rests, so the tuplet is complete
        if sounding.is_empty() && !*rest && !in_tup(*a, *b) {
            continue;
        }
        let is_rest = sounding.is_empty();
        let (ta, tb) = (tp(*a), tp(*b));
        let mut cuts: Vec<Q> = vec![ta, tb];
        for t in &tups {
            for edge in [t.start, t.end()] {
                if ta < edge && edge < tb {
                    cuts.push(edge);
                }
            }
        }
        cuts.sort();
        cuts.dedup();
        for w in cuts.windows(2) {
            let (x, y) = (w[0], w[1]);
            let tup = tups.iter().find(|t| t.start <= x && y <= t.end());
            let parts: Option<Vec<(Q, Q, Q)>> = match tup {
                Some(t) => Tree::tuplet(t.a, t.unit)
                    .write(t.written(x), t.written(y), is_rest)
                    .map(|v| {
                        let scale = Q::new(t.n, t.a);
                        v.into_iter()
                            .map(|(w0, wl)| (t.start + w0 * scale, wl * scale, wl))
                            .collect()
                    }),
                None => tree
                    .write(x, y, is_rest)
                    .map(|v| v.into_iter().map(|(p, l)| (p, l, l)).collect()),
            };
            let Some(parts) = parts else {
                return plain_pieces(&segs);
            };
            for (p, len, wl) in parts {
                out.push(Piece {
                    on: p - offset,
                    dur: len,
                    written: single(wl),
                    tuplet: tup.map(|t| (t.a as i64, t.n as i64, t.unit)),
                    tup_start: false,
                    tup_stop: false,
                    notes: sounding.clone(),
                });
            }
        }
    }
    // tuplet brackets: the first and last piece inside each tuplet
    for t in &tups {
        let inside: Vec<usize> = (0..out.len())
            .filter(|&i| {
                let p = out[i].on + offset;
                t.start <= p && p < t.end()
            })
            .collect();
        if let (Some(&f), Some(&l)) = (inside.first(), inside.last()) {
            out[f].tup_start = true;
            out[l].tup_stop = true;
        }
    }
    out
}

/// A bar no tuplet fits: one piece per written segment, without written values.
fn plain_pieces(segs: &[(Q, Q, Vec<usize>, bool)]) -> Vec<Piece> {
    segs.iter()
        .filter(|sg| !sg.2.is_empty() || sg.3)
        .map(|(a, b, sounding, _)| Piece {
            on: *a,
            dur: *b - *a,
            written: None,
            tuplet: None,
            tup_start: false,
            tup_stop: false,
            notes: sounding.clone(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(n: i128, d: i128) -> Q {
        Q::new(n, d)
    }

    fn bar(num: u8, den: u8) -> Bar {
        let time = Meter::new(num, den).unwrap();
        Bar {
            start: Q::ZERO,
            len: time.bar_len(),
            time,
            pickup: false,
        }
    }

    const ONE_BAR: BarPlace = BarPlace { index: 1, count: 3 };

    /// LilyPond-like names of the pieces of notes at the given (onset, end) in one bar: ties
    /// as `~`, rests as `r`, tuplets as `3:2[...]`.
    fn notation(b: &Bar, spans: &[(Q, Q)], rests: bool) -> String {
        let idx: Vec<usize> = (0..spans.len()).collect();
        let rest_spans = if rests {
            vec![(b.start, b.start + b.len)]
        } else {
            Vec::new()
        };
        let ev: Vec<Q> = spans.iter().map(|s| s.0 - b.start).collect();
        let pieces = bar_pieces(b, ONE_BAR, spans, &idx, &rest_spans, &ev);
        let mut out = Vec::new();
        for p in &pieces {
            let mut s = String::new();
            if p.tup_start {
                let (a, n, _) = p.tuplet.unwrap();
                s.push_str(&format!("{a}:{n}["));
            }
            s.push(if p.notes.is_empty() { 'r' } else { 'c' });
            let w = p.written.expect("a written value");
            match w.base {
                Base::Fraction(n) => s.push_str(&n.to_string()),
                _ => s.push('?'),
            }
            for _ in 0..w.dots {
                s.push('.');
            }
            // tied: a note of the piece sounds on after it
            let end = b.start + p.on + p.dur;
            if p.notes.iter().any(|&i| spans[i].1 > end) {
                s.push('~');
            }
            if p.tup_stop {
                s.push(']');
            }
            out.push(s);
        }
        out.join(" ")
    }

    fn one(b: &Bar, on: Q, off: Q) -> String {
        notation(b, &[(on, off)], false)
    }

    #[test]
    fn the_grouping_table_covers_the_common_meters() {
        let first = |n, d| groupings(Meter::new(n, d).unwrap())[0];
        assert_eq!(first(4, 4).beats, [1, 1, 1, 1]);
        assert_eq!(first(4, 4).groups, [2, 2]);
        assert_eq!(first(6, 8).beats, [3, 3]);
        assert_eq!(first(3, 8).beats, [3]);
        assert_eq!(first(5, 8).beats, [3, 2]);
        assert_eq!(groupings(Meter::new(7, 8).unwrap()).len(), 3);
        // anything else: n beats of 1/d
        assert_eq!(first(11, 16).beats, [1; 11]);
        assert_eq!(first(11, 16).groups, [11]);
        for &(num, _, _, alts) in GROUPINGS {
            for g in alts {
                let units: u32 = g.beats.iter().map(|&u| u32::from(u)).sum();
                let grouped: u32 = g.groups.iter().map(|&u| u32::from(u)).sum();
                assert_eq!(units, u32::from(num), "{num}");
                assert_eq!(grouped as usize, g.beats.len(), "{num}");
            }
        }
    }

    #[test]
    fn single_values_plain_dotted_and_double_dotted() {
        let w = |l: Q| single(l).map(|w| (w.base, w.dots));
        assert_eq!(w(q(1, 4)), Some((Base::Fraction(4), 0)));
        assert_eq!(w(q(3, 8)), Some((Base::Fraction(4), 1)));
        assert_eq!(w(q(7, 16)), Some((Base::Fraction(4), 2)));
        assert_eq!(w(q(3, 2)), Some((Base::Fraction(1), 1)));
        assert_eq!(w(q(2, 1)), None);
        assert_eq!(w(q(1, 128)), Some((Base::Fraction(128), 0)));
        assert_eq!(w(q(5, 8)), None);
        assert_eq!(w(q(1, 256)), None);
        assert_eq!(w(q(1, 12)), None);
    }

    #[test]
    fn values_in_four_four() {
        let b = bar(4, 4);
        assert_eq!(one(&b, q(0, 1), q(1, 1)), "c1");
        assert_eq!(one(&b, q(0, 1), q(3, 4)), "c2.");
        assert_eq!(one(&b, q(0, 1), q(3, 8)), "c4.");
        assert_eq!(one(&b, q(0, 1), q(5, 8)), "c2~ c8");
        assert_eq!(one(&b, q(0, 1), q(7, 8)), "c2..");
        // the half bar stays visible: no dotted quarter or dotted half on beat 2
        assert_eq!(one(&b, q(1, 4), q(5, 8)), "c4~ c8");
        assert_eq!(one(&b, q(1, 4), q(1, 1)), "c4~ c2");
        assert_eq!(one(&b, q(1, 2), q(7, 8)), "c4.");
        // allowed syncopations: quarter-half-quarter, eighth-quarter-eighth, 16-8-16
        assert_eq!(one(&b, q(1, 4), q(3, 4)), "c2");
        assert_eq!(one(&b, q(1, 8), q(3, 8)), "c4");
        assert_eq!(one(&b, q(5, 8), q(7, 8)), "c4");
        assert_eq!(one(&b, q(1, 16), q(3, 16)), "c8");
        // not across the half bar
        assert_eq!(one(&b, q(3, 8), q(5, 8)), "c8~ c8");
        assert_eq!(one(&b, q(1, 8), q(7, 8)), "c8~ c4~ c4.");
        // a dotted eighth to the end of the beat
        assert_eq!(one(&b, q(1, 16), q(1, 4)), "c8.");
        assert_eq!(one(&b, q(1, 16), q(1, 2)), "c8.~ c4");
    }

    #[test]
    fn values_in_two_four_three_four_and_two_two() {
        let b = bar(2, 4);
        assert_eq!(one(&b, q(0, 1), q(3, 8)), "c4.");
        assert_eq!(one(&b, q(1, 8), q(3, 8)), "c4");
        assert_eq!(one(&b, q(0, 1), q(7, 16)), "c4..");
        let b = bar(3, 4);
        assert_eq!(one(&b, q(0, 1), q(3, 4)), "c2.");
        assert_eq!(one(&b, q(1, 4), q(3, 4)), "c2");
        assert_eq!(one(&b, q(1, 4), q(5, 8)), "c4.");
        assert_eq!(one(&b, q(0, 1), q(5, 8)), "c2~ c8");
        assert_eq!(one(&b, q(1, 8), q(3, 4)), "c8~ c2");
        let b = bar(2, 2);
        assert_eq!(one(&b, q(0, 1), q(3, 4)), "c2.");
        assert_eq!(one(&b, q(1, 4), q(3, 4)), "c4~ c4");
    }

    #[test]
    fn values_in_compound_meters() {
        let b = bar(6, 8);
        assert_eq!(one(&b, q(0, 1), q(3, 4)), "c2.");
        assert_eq!(one(&b, q(0, 1), q(1, 4)), "c4");
        assert_eq!(one(&b, q(1, 8), q(3, 8)), "c4");
        assert_eq!(one(&b, q(0, 1), q(5, 8)), "c4.~ c4");
        assert_eq!(one(&b, q(1, 8), q(5, 16)), "c8.");
        assert_eq!(one(&b, q(1, 4), q(1, 2)), "c8~ c8");
        let b = bar(9, 8);
        assert_eq!(one(&b, q(0, 1), q(9, 8)), "c2.~ c4.");
        assert_eq!(one(&b, q(3, 8), q(9, 8)), "c2.");
        let b = bar(12, 8);
        assert_eq!(one(&b, q(0, 1), q(3, 2)), "c1.");
        assert_eq!(one(&b, q(0, 1), q(3, 4)), "c2.");
        assert_eq!(one(&b, q(3, 8), q(9, 8)), "c4.~ c4.");
    }

    #[test]
    fn values_in_additive_meters() {
        let b = bar(5, 8);
        assert_eq!(one(&b, q(0, 1), q(5, 8)), "c4.~ c4");
        // the onsets decide 2 + 3
        let n = notation(&b, &[(q(0, 1), q(1, 4)), (q(1, 4), q(5, 8))], false);
        assert_eq!(n, "c4 c4.");
        let b = bar(7, 8);
        assert_eq!(one(&b, q(0, 1), q(7, 8)), "c2..");
        let n = notation(
            &b,
            &[(q(0, 1), q(3, 8)), (q(3, 8), q(5, 8)), (q(5, 8), q(7, 8))],
            false,
        );
        assert_eq!(n, "c4. c4 c4");
        let b = bar(5, 4);
        assert_eq!(one(&b, q(0, 1), q(5, 4)), "c2.~ c2");
        let b = bar(7, 4);
        assert_eq!(one(&b, q(0, 1), q(7, 4)), "c1..");
        assert_eq!(one(&b, q(0, 1), q(3, 2)), "c1.");
    }

    #[test]
    fn rests_show_the_beats() {
        let b = bar(4, 4);
        assert_eq!(notation(&b, &[(q(1, 4), q(1, 2))], true), "r4 c4 r2");
        assert_eq!(notation(&b, &[(q(3, 4), q(1, 1))], true), "r2 r4 c4");
        // no dotted rest across a beat, no syncopated rest
        assert_eq!(notation(&b, &[(q(3, 8), q(1, 2))], true), "r4 r8 c8 r2");
        assert_eq!(notation(&b, &[(q(0, 1), q(1, 8))], true), "c8 r8 r4 r2");
        // a dotted rest from the start of a beat's half
        assert_eq!(notation(&b, &[(q(3, 16), q(1, 4))], true), "r8. c16 r4 r2");
        let b = bar(3, 4);
        assert_eq!(notation(&b, &[(q(1, 2), q(3, 4))], true), "r4 r4 c4");
        let b = bar(6, 8);
        assert_eq!(notation(&b, &[(q(1, 4), q(3, 8))], true), "r4 c8 r4.");
        assert_eq!(notation(&b, &[(q(0, 1), q(1, 8))], true), "c8 r8 r8 r4.");
    }

    #[test]
    fn tuplets_from_non_dyadic_positions() {
        let b = bar(4, 4);
        // eighth triplets on beat 1
        let n = notation(
            &b,
            &[
                (q(0, 1), q(1, 12)),
                (q(1, 12), q(1, 6)),
                (q(1, 6), q(1, 4)),
                (q(1, 4), q(1, 2)),
            ],
            true,
        );
        assert_eq!(n, "3:2[c8 c8 c8] c4 r2");
        // quarter triplets over the first half: the half is the node no note crosses
        let n = notation(
            &b,
            &[(q(0, 1), q(1, 6)), (q(1, 6), q(1, 3)), (q(1, 3), q(1, 2))],
            true,
        );
        assert_eq!(n, "3:2[c4 c4 c4] r2");
        // quarter triplets across the half bar
        let n = notation(
            &b,
            &[
                (q(0, 1), q(1, 4)),
                (q(1, 4), q(5, 12)),
                (q(7, 12), q(3, 4)),
                (q(3, 4), q(1, 1)),
            ],
            true,
        );
        assert_eq!(n, "c4 3:2[c4 r4 c4] c4");
        // quarter then eighth in a triplet
        let n = notation(&b, &[(q(0, 1), q(1, 6)), (q(1, 6), q(1, 4))], true);
        assert_eq!(n, "3:2[c4 c8] r4 r2");
        // a rest inside a triplet
        let n = notation(&b, &[(q(1, 12), q(1, 4))], true);
        assert_eq!(n, "3:2[r8 c4] r4 r2");
        // quintuplet sixteenths on beat 2
        let five: Vec<(Q, Q)> = (0..5)
            .map(|k| (q(1, 4) + q(k, 20), q(1, 4) + q(k + 1, 20)))
            .collect();
        assert_eq!(notation(&b, &five, true), "r4 5:4[c16 c16 c16 c16 c16] r2");
        // an 11-tuplet of 32nds on beat 1, 7 in the time of 4 on beat 3
        let eleven: Vec<(Q, Q)> = (0..11).map(|k| (q(k, 44), q(k + 1, 44))).collect();
        assert_eq!(
            notation(&b, &eleven, false),
            format!("11:8[{}]", ["c32"; 11].join(" "))
        );
        let seven: Vec<(Q, Q)> = (0..7)
            .map(|k| (q(1, 2) + q(k, 28), q(1, 2) + q(k + 1, 28)))
            .collect();
        assert_eq!(
            notation(&b, &seven, false),
            format!("7:4[{}]", ["c16"; 7].join(" "))
        );
        // five in the time of three eighths in 6/8
        let b = bar(6, 8);
        let five: Vec<(Q, Q)> = (0..5).map(|k| (q(3 * k, 40), q(3 * (k + 1), 40))).collect();
        assert_eq!(
            notation(&b, &five, false),
            format!("5:3[{}]", ["c8"; 5].join(" "))
        );
        // six sixteenths in a beat are a sextuplet; a triplet with a split part stays 3:2 only
        // when its notes end on its eighths
        let b4 = bar(4, 4);
        let six: Vec<(Q, Q)> = (0..6).map(|k| (q(k, 24), q(k + 1, 24))).collect();
        assert_eq!(
            notation(&b4, &six, false),
            format!("6:4[{}]", ["c16"; 6].join(" "))
        );
        let n = notation(
            &b4,
            &[(q(0, 1), q(1, 12)), (q(1, 12), q(1, 6)), (q(1, 6), q(1, 4))],
            false,
        );
        assert_eq!(n, "3:2[c8 c8 c8]");
        // a duplet in 6/8 is dotted eighths, no tuplet
        assert_eq!(
            notation(&b, &[(q(0, 1), q(3, 16)), (q(3, 16), q(3, 8))], false),
            "c8. c8."
        );
    }

    #[test]
    fn a_note_crossing_a_tuplet_edge_is_split_and_tied() {
        let b = bar(4, 4);
        // triplet eighths on beat 1, the last tied into beat 2
        let n = notation(
            &b,
            &[(q(0, 1), q(1, 12)), (q(1, 12), q(1, 6)), (q(1, 6), q(1, 2))],
            false,
        );
        assert_eq!(n, "3:2[c8 c8 c8~] c4");
    }

    #[test]
    fn pickups_short_and_irregular_bars() {
        let time = Meter::new(4, 4).unwrap();
        let pickup = Bar {
            start: Q::ZERO,
            len: q(3, 8),
            time,
            pickup: true,
        };
        let place = BarPlace { index: 0, count: 4 };
        // the pickup is the end of a full bar: an eighth on the off-beat, then a quarter
        let pieces = bar_pieces(
            &pickup,
            place,
            &[(q(0, 1), q(1, 8)), (q(1, 8), q(3, 8))],
            &[0, 1],
            &[(Q::ZERO, q(3, 8))],
            &[],
        );
        let lens: Vec<Q> = pieces.iter().map(|p| p.dur).collect();
        assert_eq!(lens, [q(1, 8), q(1, 4)]);
        assert_eq!(pieces[1].on, q(1, 8));
        // a dotted quarter filling a 3/8 pickup starts off the beat: split
        let pieces = bar_pieces(&pickup, place, &[(q(0, 1), q(3, 8))], &[0], &[], &[]);
        let lens: Vec<Q> = pieces.iter().map(|p| p.dur).collect();
        assert_eq!(lens, [q(1, 8), q(1, 4)]);
        // a short last bar is the start of a full one
        let last = Bar {
            start: Q::int(3),
            len: q(3, 8),
            time,
            pickup: false,
        };
        let place = BarPlace { index: 3, count: 4 };
        let pieces = bar_pieces(&last, place, &[(Q::int(3), q(27, 8))], &[0], &[], &[]);
        assert_eq!(pieces.len(), 1);
        // an irregular inner bar of 3/8 in 4/4 is one beat of three eighths
        let inner = Bar {
            start: Q::int(2),
            len: q(3, 8),
            time,
            pickup: false,
        };
        let place = BarPlace { index: 2, count: 4 };
        let pieces = bar_pieces(&inner, place, &[(Q::int(2), q(19, 8))], &[0], &[], &[]);
        assert_eq!(pieces.len(), 1);
        assert_eq!(pieces[0].written.unwrap().dots, 1);
    }

    #[test]
    fn chords_held_notes_and_gaps() {
        let b = bar(4, 4);
        // a held note under two moving notes in one voice: the held note in both pieces
        let spans = [(q(0, 1), q(1, 2)), (q(0, 1), q(1, 4)), (q(1, 4), q(1, 2))];
        let pieces = bar_pieces(&b, ONE_BAR, &spans, &[0, 1, 2], &[], &[]);
        let sets: Vec<Vec<usize>> = pieces.iter().map(|p| p.notes.clone()).collect();
        assert_eq!(sets, [vec![0, 1], vec![0, 2]]);
        // without rest spans a gap writes nothing
        let pieces = bar_pieces(&b, ONE_BAR, &[(q(1, 2), q(3, 4))], &[0], &[], &[]);
        assert_eq!(pieces.len(), 1);
        assert_eq!(pieces[0].on, q(1, 2));
        // a note crossing into the bar is cut at the bar line
        let later = Bar { start: Q::ONE, ..b };
        let pieces = bar_pieces(&later, ONE_BAR, &[(q(1, 2), q(5, 4))], &[0], &[], &[]);
        assert_eq!(pieces.len(), 1);
        assert_eq!((pieces[0].on, pieces[0].dur), (Q::ZERO, q(1, 4)));
    }

    #[test]
    fn a_bar_no_tuplet_fits_keeps_its_lengths() {
        let b = bar(4, 4);
        // a note ending at 1/37 of a bar: no tuplet of 3..31 parts holds it
        let pieces = bar_pieces(&b, ONE_BAR, &[(q(0, 1), q(1, 37))], &[0], &[], &[]);
        assert_eq!(pieces.len(), 1);
        assert_eq!(pieces[0].written, None);
        assert_eq!(pieces[0].dur, q(1, 37));
    }
}
