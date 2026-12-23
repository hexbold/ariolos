//! Line breaking over measures and the force that justifies each line.
//!
//! Breaks are allowed at every bar line. A dynamic programme over measure ends finds the
//! breaks with the least total cost (Hegazy and Gourlay 1987; LilyPond's
//! `constrained-breaking.cc` and Knuth and Plass have the same structure):
//!
//! - a line's force F is the force that makes its width equal to the line width;
//! - its own cost is `F^2` when stretched, [`COMPRESSION_WEIGHT`] times that when compressed
//!   (a line squeezed a little keeps its bars together and reads as evenly as one stretched a
//!   little), and more again beyond
//!   [`LOOSE_FORCE`] and [`TIGHT_FORCE`]; a line whose rods alone exceed the width is not
//!   allowed, unless it is one measure;
//! - neighbouring lines pay [`CONSISTENCY_WEIGHT`] times the square of their force
//!   difference, so the density does not jump from line to line, and in a second pass every
//!   justified line pays [`MEDIAN_WEIGHT`] times the square of its distance from the median
//!   force of the first pass, so equal notes get nearly equal widths all through the piece
//!   (LilyPond justifies each system on its own);
//! - the last line is justified when its natural width fills at least [`RAGGED_FILL`] of the
//!   line (unless staying ragged costs less, [`RAGGED_FULL_WEIGHT`]), else it stays at
//!   natural spacing and pays [`SPARSE_WEIGHT`] times the square of what it lacks to that
//!   fill, so a very short last line is avoided when the lines above can take its measures
//!   without much stretching or squeezing; a last line of one measure pays
//!   [`LONE_LAST_MEASURE`] on top, and left ragged [`LONE_SPARSE_WEIGHT`] times the same
//!   square, all of it at most [`LONE_MOST`]: the lines above share their measures with a
//!   short lone measure where that costs less (stretched, or squeezed by about half their
//!   white space at most), and it ends the piece only where every such breaking costs more
//!   (lines much looser than the rest, or one squeezed further). A one-line piece follows the
//!   same rule.
//!
//! [`break_lines_sticky`] adds a penalty for every break that differs from a given earlier
//! set, so a line layout does not jump while the music is edited.
//!
//! Every measure contributes a space-force function ([`super::spacing::SpaceForce`]), and a
//! second one for when it starts a line where that differs (an accidental printed again on a
//! tied note), and fixed widths: its bar line (narrower at a line end when a repeat starts
//! after it), the changes printed inside a line, the header when it starts a line (with the
//! repeat sign of a repeat starting there), and the courtesy items it leaves at the end of the
//! line before it.
//!
//! A line also makes room at its end for the texts that would run past it, so they end by the
//! staff lines: tempo marks, rehearsal marks and section labels, the rows of
//! dynamics and texts ([`super::marks::line_end_reach`]). [`line_tail`] is what the line must
//! be longer for them; it counts in the line's width and goes into the last measure's springs
//! after the latest column such a text hangs from. Mid-line texts take no room. A measure too
//! wide for its line on its own gets no more than the room left: the room never makes a line
//! overfull, the text then reaches past the line end.

use super::spacing::{MeasureSpacing, SpaceForce, GIVE_FORCE};

/// Natural spacing is the target.
pub const TARGET: f32 = 0.0;
/// Compression costs this many times more than the same stretch, so lines are squeezed about
/// as readily as stretched: a slight squeeze keeps a bar on its line instead of loosening the
/// lines around it, and squeezing past [`TIGHT_FORCE`] is stopped there. The value: reason
/// open.
pub const COMPRESSION_WEIGHT: f32 = 2.0;
/// Beyond this force (white space doubled) a line is loose: its cost rises
/// [`LOOSE_WEIGHT`] times faster.
pub const LOOSE_FORCE: f32 = 1.0;
pub const LOOSE_WEIGHT: f32 = 4.0;
/// Below this force (white space squeezed by 30 %) a line is tight: [`TIGHT_WEIGHT`] times the
/// square of the excess on top. The amount: reason open.
pub const TIGHT_FORCE: f32 = -0.3;
pub const TIGHT_WEIGHT: f32 = 50.0;
/// Weight of the squared force difference between neighbouring lines. The term and its weight
/// are the ones LilyPond's line breaker adds between neighbouring lines.
pub const CONSISTENCY_WEIGHT: f32 = 1.0;
/// Weight of the squared distance from the piece's median force: half the neighbour term.
pub const MEDIAN_WEIGHT: f32 = 0.5;
/// A last line (or the only line) is justified when its natural width fills at least this
/// share of the line: below it, justifying would about double its white space.
pub const RAGGED_FILL: f32 = 0.7;
/// Just above [`RAGGED_FILL`] a last line may still stay ragged when justifying it would cost
/// more than this times the square of its fill above the threshold, so the cost has no step
/// there (otherwise a line is squeezed to leave a 69 % last line rather than justify a 71 %
/// one). From about 75 % fill the last line is justified.
pub const RAGGED_FULL_WEIGHT: f32 = 400.0;
/// Weight of the squared shortfall of a ragged last line below [`RAGGED_FILL`].
pub const SPARSE_WEIGHT: f32 = 4.0;
/// A last line of a single measure after other lines (Gould: avoid a final system of one
/// bar) costs this much on top.
pub const LONE_LAST_MEASURE: f32 = 0.25;
/// A ragged last line of a single measure pays this times the square of its shortfall below
/// [`RAGGED_FILL`] as well: with the rest of its cost about 2 for a bar filling half the line,
/// [`LONE_MOST`] for one filling 40 % or less, and next to nothing for a wide bar that nearly
/// fills it.
pub const LONE_SPARSE_WEIGHT: f32 = 40.0;
/// Most a ragged last line of a single measure costs in all: what a page costs
/// ([`super::PAGE_COST`], about one line squeezed by 55 % of its white space). However short
/// the measure, the lines above take it in squeezed by about half their white space at most,
/// as they would to save a page.
pub const LONE_MOST: f32 = super::PAGE_COST;
/// Cost of keeping a line that cannot be justified (one measure wider than the line).
pub const OVERFULL_COST: f32 = 1e6;
/// Default penalty of [`break_lines_sticky`] per break that differs from the earlier ones:
/// about the cost of stretching one line by half its white space.
pub const STICKY_PENALTY: f32 = 0.25;
/// Forces enter the neighbour and median terms clamped to this range, so an overfull line
/// does not dominate them.
const FORCE_RANGE: (f32, f32) = (-2.0, 4.0);

/// What breaking needs to know about a measure.
#[derive(Debug, Clone, Copy)]
pub struct BreakItem<'a> {
    pub body: &'a SpaceForce,
    /// The body when the measure starts a line, where it differs (a tied note's accidental
    /// printed again at the line start).
    pub start_body: Option<&'a SpaceForce>,
    /// Its own bar line.
    pub bar: f32,
    /// Its bar line where it ends a line (without a repeat start, which moves to the next
    /// line's header).
    pub bar_line_end: f32,
    /// Changes (clef before the previous bar line, key and time after it) when not at a line
    /// start.
    pub mid: f32,
    /// Line-start header when it starts a line.
    pub header: f32,
    /// Courtesy items at the end of the previous line when it starts a line.
    pub trailer: f32,
    /// The measure's springs, and those of [`BreakItem::start_body`] when it differs: where
    /// the anchors of [`BreakItem::reach`] stand.
    pub spacing: Option<&'a MeasureSpacing>,
    pub start_spacing: Option<&'a MeasureSpacing>,
    /// How far right the texts of the measure reach from their anchor
    /// ([`super::marks::line_end_reach`]).
    pub reach: &'a [(ReachFrom, f32)],
    /// The longest reach of any measure: [`line_tail`] looks no further back than this.
    pub reach_max: f32,
}

/// Where a text that may reach past the line end ([`BreakItem::reach`]) hangs from in its
/// measure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReachFrom {
    /// The body start (a mark at the bar line before it).
    Start,
    /// A rhythmic column of the measure.
    Column(usize),
    /// The middle of the body, where a whole-bar rest is centred: it moves by half of what the
    /// body grows.
    Middle,
}

/// A line of measures `first..=last`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line {
    pub first: usize,
    pub last: usize,
    /// Force applied to every measure body.
    pub force: f32,
    /// Width the line is drawn at (the target width when justified, else its natural width).
    pub width: f32,
    pub ragged: bool,
    /// Room added at the end of the last measure so the texts that reach past the line end
    /// stay inside it ([`line_tail`]), and the column of that measure after which it goes
    /// (`None`: all its springs).
    pub tail: f32,
    pub tail_col: Option<usize>,
}

/// How much longer at its end a line `first..=last` at `force` must be so that every text that
/// reaches past it ([`BreakItem::reach`]) ends inside it, and after which column of the last
/// measure that room goes: the latest column a text that needs room hangs from (texts of an
/// earlier measure, at the body start or at its middle take any; `None` when only those need
/// it). A text at the middle of the last measure moves by half the room, so it needs twice its
/// shortfall.
pub fn line_tail(items: &[BreakItem], first: usize, last: usize, force: f32) -> (f32, Option<usize>) {
    // From a body's end to the end of the line's last bar line.
    let mut acc = items[last].bar_line_end;
    let (mut tail, mut col) = (0.0f32, None);
    for j in (first..=last).rev() {
        let it = &items[j];
        if acc >= it.reach_max {
            break;
        }
        let spacing = if j == first { it.start_spacing.or(it.spacing) } else { it.spacing };
        if let (false, Some(sp)) = (it.reach.is_empty(), spacing) {
            let pos = sp.positions(force);
            let end = pos.last().copied().unwrap_or(0.0);
            for &(from, ext) in it.reach {
                // Where it hangs from, and the share of the tail it moves away from the end by.
                let (ax, share) = match from {
                    ReachFrom::Start => (0.0, 0.0),
                    ReachFrom::Column(c) => (pos.get(c).copied().unwrap_or(0.0), 0.0),
                    ReachFrom::Middle if j == last => (end / 2.0, 0.5),
                    ReachFrom::Middle => (end / 2.0, 0.0),
                };
                let need = (ext - (end - ax + acc)) / (1.0 - share);
                if need > 0.0 {
                    tail = tail.max(need);
                    if let (true, ReachFrom::Column(c)) = (j == last, from) {
                        col = col.max(Some(c));
                    }
                }
            }
        }
        acc += body(items, j, first).width(force) + if j > first { it.mid + items[j - 1].bar } else { 0.0 };
    }
    (tail, col)
}

fn fixed(items: &[BreakItem], first: usize, last: usize) -> f32 {
    let mut w = items[first].header;
    for (k, it) in items.iter().enumerate().take(last + 1).skip(first) {
        w += if k == last && k + 1 < items.len() { it.bar_line_end } else { it.bar };
        if k > first {
            w += it.mid;
        }
    }
    if let Some(next) = items.get(last + 1) {
        w += next.trailer;
    }
    w
}

/// The body of measure `k` in a line starting at `first`.
fn body<'a>(items: &[BreakItem<'a>], k: usize, first: usize) -> &'a SpaceForce {
    match items[k].start_body {
        Some(b) if k == first => b,
        _ => items[k].body,
    }
}

/// Width of a line at a force, its [`line_tail`] included. Non-decreasing in the force: the
/// tail shrinks at most as fast as the springs after the texts' anchors grow.
pub fn line_width(items: &[BreakItem], first: usize, last: usize, force: f32) -> f32 {
    fixed(items, first, last) + (first..=last).map(|k| body(items, k, first).width(force)).sum::<f32>() + line_tail(items, first, last, force).0
}

/// Width of a line with every spring at its rod.
pub fn min_width(items: &[BreakItem], first: usize, last: usize) -> f32 {
    fixed(items, first, last) + (first..=last).map(|k| body(items, k, first).min_width()).sum::<f32>() + line_tail(items, first, last, MIN_FORCE).0
}

/// A force at which every spring is at its least length (an overfull line's).
const MIN_FORCE: f32 = super::spacing::HARD_FORCE;

/// The force that makes the line exactly `target` wide; `None` when its rods alone are wider.
/// Returns 0 for a line that cannot stretch at all.
pub fn solve_force(items: &[BreakItem], first: usize, last: usize, target: f32) -> Option<f32> {
    if min_width(items, first, last) > target + 1e-4 {
        return None;
    }
    let w = |f: f32| line_width(items, first, last, f);
    // Bracket the root: width is non-decreasing in the force.
    let (mut lo, mut hi) = (-1.0f32, 1.0f32);
    while w(lo) > target && lo > -1e4 {
        lo *= 2.0;
    }
    while w(hi) < target {
        if hi > 1e4 {
            return Some(hi);
        }
        hi *= 2.0;
    }
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        if w(mid) < target {
            lo = mid;
        } else {
            hi = mid;
        }
        if hi - lo < 1e-5 {
            break;
        }
    }
    Some(0.5 * (lo + hi))
}

/// Cost of a justified line's own force.
pub fn force_cost(f: f32) -> f32 {
    let d = f - TARGET;
    if d < 0.0 {
        let tight = (TIGHT_FORCE - d).max(0.0);
        COMPRESSION_WEIGHT * d * d + TIGHT_WEIGHT * tight * tight
    } else {
        let loose = (d - LOOSE_FORCE).max(0.0);
        d * d + LOOSE_WEIGHT * loose * loose
    }
}

/// One line of all measures at natural spacing (the endless view).
pub fn natural_line(items: &[BreakItem], first: usize, last: usize) -> Line {
    let (tail, tail_col) = line_tail(items, first, last, 0.0);
    Line { first, last, force: 0.0, width: line_width(items, first, last, 0.0), ragged: true, tail, tail_col }
}

/// Lays out one line: justified to `target` unless it is the last line and its natural
/// width fills less than [`RAGGED_FILL`], or it cannot be justified (overfull: drawn at its
/// rods). Returns the line and its own cost (without the neighbour and median terms).
pub fn fit_line(items: &[BreakItem], first: usize, last: usize, target: f32) -> (Line, f32) {
    let is_last = last + 1 == items.len();
    let lone = if is_last && first == last && first > 0 { LONE_LAST_MEASURE } else { 0.0 };
    let natural = line_width(items, first, last, 0.0);
    if is_last && natural < target * RAGGED_FILL {
        let short = RAGGED_FILL - natural / target.max(1e-3);
        let (tail, tail_col) = line_tail(items, first, last, 0.0);
        let sparse = SPARSE_WEIGHT * short * short;
        let cost = if lone > 0.0 { (sparse + lone + LONE_SPARSE_WEIGHT * short * short).min(LONE_MOST) } else { sparse };
        return (Line { first, last, force: 0.0, width: natural, ragged: true, tail, tail_col }, cost);
    }
    match solve_force(items, first, last, target) {
        // It fits only with the white after its dots given up: a bar too wide for its line at
        // its rods, kept inside it ([`super::spacing::give_way`]). As dear as an overfull line,
        // so no line of several measures needs it.
        Some(f) if f < GIVE_FORCE => {
            let (tail, tail_col) = line_tail(items, first, last, f);
            (Line { first, last, force: f, width: target, ragged: false, tail, tail_col }, OVERFULL_COST)
        }
        Some(f) => {
            let justified = force_cost(f);
            let above = natural / target.max(1e-3) - RAGGED_FILL;
            if is_last && above >= 0.0 && RAGGED_FULL_WEIGHT * above * above < justified {
                let (tail, tail_col) = line_tail(items, first, last, 0.0);
                return (Line { first, last, force: 0.0, width: natural, ragged: true, tail, tail_col }, RAGGED_FULL_WEIGHT * above * above + lone);
            }
            let (tail, tail_col) = line_tail(items, first, last, f);
            (Line { first, last, force: f, width: target, ragged: false, tail, tail_col }, justified + lone)
        }
        None => {
            // Overfull: every spring at its rod. The room for texts at its end never makes the
            // line wider than it is: they stick out by what is left.
            let f = MIN_FORCE;
            let (tail, tail_col) = line_tail(items, first, last, f);
            let bare = line_width(items, first, last, f) - tail;
            let tail = tail.min((target - bare).max(0.0));
            let w = bare + tail;
            (Line { first, last, force: f, width: w, ragged: false, tail, tail_col }, OVERFULL_COST + (w - target) * 1e3)
        }
    }
}

fn clamped(f: f32) -> f32 {
    f.clamp(FORCE_RANGE.0, FORCE_RANGE.1)
}

/// The terms of the total cost that tie a line to the others: the neighbour term with the
/// previous line's force, and the median term.
fn link_cost(line: &Line, prev: Option<&Line>, median: Option<f32>) -> f32 {
    let f = clamped(line.force);
    let mut c = 0.0;
    if let Some(p) = prev {
        let d = f - clamped(p.force);
        c += CONSISTENCY_WEIGHT * d * d;
    }
    if let (Some(m), false) = (median, line.ragged) {
        let d = f - m;
        c += MEDIAN_WEIGHT * d * d;
    }
    c
}

/// Penalty of a line `first..=last` against earlier line starts (sorted measure indices,
/// 0 left out): a new break, and every earlier break the line runs over.
fn sticky_cost(previous: &[usize], first: usize, last: usize, penalty: f32) -> f32 {
    if previous.is_empty() || penalty == 0.0 {
        return 0.0;
    }
    let mut c = 0.0;
    if first > 0 && previous.binary_search(&first).is_err() {
        c += penalty;
    }
    let lo = previous.partition_point(|&p| p <= first);
    let hi = previous.partition_point(|&p| p <= last);
    c + penalty * (hi - lo) as f32
}

/// Total cost of a set of lines (consecutive, covering the piece), as the breaker counts it.
pub fn total_cost(items: &[BreakItem], cuts: &[(usize, usize)], first_width: f32, width: f32, median: Option<f32>) -> f32 {
    let mut prev: Option<Line> = None;
    let mut total = 0.0;
    for &(a, b) in cuts {
        let (line, own) = fit_line(items, a, b, if a == 0 { first_width } else { width });
        total += own + link_cost(&line, prev.as_ref(), median);
        prev = Some(line);
    }
    total
}

/// The first measure of every line but the first: the breaks to hand to
/// [`break_lines_sticky`] on the next layout.
pub fn line_starts(lines: &[Line]) -> Vec<usize> {
    lines.iter().skip(1).map(|l| l.first).collect()
}

/// Breaks measures into lines: the first line is `first_width` wide, the others `width`.
pub fn break_lines(items: &[BreakItem], first_width: f32, width: f32) -> Vec<Line> {
    break_lines_sticky(items, first_width, width, &[], 0.0)
}

/// [`break_lines`] that prefers earlier breaks: `previous` holds the first measure of every
/// earlier line but the first ([`line_starts`]); every new break and every earlier break
/// that is dropped costs `penalty` ([`STICKY_PENALTY`] is a good default). Breaks change
/// only where they gain more than that, or where an edit makes a line overfull.
pub fn break_lines_sticky(items: &[BreakItem], first_width: f32, width: f32, previous: &[usize], penalty: f32) -> Vec<Line> {
    breaks(items, first_width, width, previous, penalty, None).map_or_else(Vec::new, |b| b.lines)
}

/// A set of line breaks and its total cost (own costs, neighbour and median terms, sticky
/// penalties), as the breaker counts it.
#[derive(Debug, Clone, PartialEq)]
pub struct Breaks {
    pub lines: Vec<Line>,
    pub cost: f32,
}

/// The cheapest breaks ([`break_lines_sticky`]), or the cheapest with exactly `count` lines;
/// `None` when no set of breaks has that many lines (or there are no measures).
pub fn breaks(items: &[BreakItem], first_width: f32, width: f32, previous: &[usize], penalty: f32, count: Option<usize>) -> Option<Breaks> {
    let n = items.len();
    if n == 0 || count.is_some_and(|c| c == 0 || c > n) {
        return None;
    }
    let mut prev: Vec<usize> = previous.iter().copied().filter(|&p| p > 0 && p < n).collect();
    prev.sort_unstable();
    prev.dedup();

    // Every feasible line, by its last measure.
    let mut cands: Vec<Vec<(Line, f32)>> = Vec::with_capacity(n);
    for last in 0..n {
        let mut here = Vec::new();
        for first in (0..=last).rev() {
            let target = if first == 0 { first_width } else { width };
            if first < last && min_width(items, first, last) > target {
                // Longer lines from further left only get wider.
                break;
            }
            let (line, own) = fit_line(items, first, last, target);
            here.push((line, own + sticky_cost(&prev, first, last, penalty)));
        }
        cands.push(here);
    }

    let first = solve(&cands, None, count)?;
    let mut forces: Vec<f32> = first.lines.iter().filter(|l| !l.ragged && l.force > -1e3).map(|l| l.force).collect();
    if forces.len() < 3 {
        return Some(first);
    }
    forces.sort_by(f32::total_cmp);
    let median = forces[forces.len() / 2];
    solve(&cands, Some(median), count)
}

/// The dynamic programme over `cands[last]` (every feasible line ending at `last`, with its
/// own cost). The state is a whole line, so the neighbour term can see the previous line's
/// force: O(measures x lines per end^2); with a `count` of lines, multiplied by the number
/// of possible line counts at each break ([`count_ranges`]).
fn solve(cands: &[Vec<(Line, f32)>], median: Option<f32>, count: Option<usize>) -> Option<Breaks> {
    match count {
        None => {
            let lines = solve_free(cands, median);
            (!lines.is_empty()).then(|| Breaks { cost: chain_cost(cands, &lines, median), lines })
        }
        Some(c) => solve_counted(cands, median, c),
    }
}

/// Total cost of consecutive lines taken from `cands`, as [`solve`] counts it.
fn chain_cost(cands: &[Vec<(Line, f32)>], lines: &[Line], median: Option<f32>) -> f32 {
    let mut total = 0.0;
    for (k, l) in lines.iter().enumerate() {
        let own = cands[l.last].iter().find(|(c, _)| c.first == l.first).map_or(0.0, |(_, o)| *o);
        total += own + link_cost(l, k.checked_sub(1).map(|j| &lines[j]), median);
    }
    total
}

/// How many lines can have ended after each measure if the whole score must fit in `count`?
/// A prefix and its remaining suffix each need at least their shortest path through the
/// candidate lines, and at most one line per measure. A boundary can be unusable (empty
/// range). Every measure has a one-bar candidate, even an overfull one.
fn count_ranges(cands: &[Vec<(Line, f32)>], count: usize) -> Option<Vec<std::ops::Range<usize>>> {
    let n = cands.len();
    let mut prefix = vec![0; n + 1];
    for (last, here) in cands.iter().enumerate() {
        prefix[last + 1] = 1 + here.iter().map(|(line, _)| prefix[line.first]).min()?;
    }
    if prefix[n] > count || count > n {
        return None;
    }
    let mut suffix = vec![n; n + 1];
    suffix[n] = 0;
    let mut ranges = vec![0..0; n];
    for (last, here) in cands.iter().enumerate().rev() {
        let end = last + 1;
        let lo = prefix[end].max(count.saturating_sub(n - end));
        let hi = end.min(count.saturating_sub(suffix[end]));
        ranges[last] = lo..hi + 1;
        for (line, _) in here {
            suffix[line.first] = suffix[line.first].min(1 + suffix[end]);
        }
    }
    Some(ranges)
}

/// [`solve`] with exactly `count` lines: the state is a line and the number of lines up to it.
fn solve_counted(cands: &[Vec<(Line, f32)>], median: Option<f32>, count: usize) -> Option<Breaks> {
    let n = cands.len();
    let ranges = count_ranges(cands, count)?;
    // At each last measure store costs and predecessors only for counts in ranges[last].
    // Index zero is its first possible count; at the final measure that is count itself.
    let mut best: Vec<Vec<Vec<f32>>> = Vec::with_capacity(n);
    let mut from: Vec<Vec<Vec<usize>>> = Vec::with_capacity(n);
    for (here, range) in cands.iter().zip(&ranges) {
        let mut b = Vec::with_capacity(here.len());
        let mut fr = Vec::with_capacity(here.len());
        for (line, own) in here {
            let mut bc = vec![f32::INFINITY; range.len()];
            let mut fc = vec![usize::MAX; range.len()];
            if line.first == 0 {
                if range.contains(&1) {
                    bc[0] = own + link_cost(line, None, median);
                }
            } else {
                let p = line.first - 1;
                let prev = &ranges[p];
                let counts = range.start.max(prev.start + 1)..range.end.min(prev.end + 1);
                for (k, (pl, _)) in cands[p].iter().enumerate() {
                    let link = link_cost(line, Some(pl), median);
                    for c in counts.clone() {
                        let before = best[p][k][c - 1 - prev.start];
                        if !before.is_finite() {
                            continue;
                        }
                        let v = before + link + own;
                        let i = c - range.start;
                        if v < bc[i] {
                            bc[i] = v;
                            fc[i] = k;
                        }
                    }
                }
            }
            b.push(bc);
            fr.push(fc);
        }
        best.push(b);
        from.push(fr);
    }
    let (mut k, cost) = best[n - 1]
        .iter()
        .enumerate()
        .map(|(k, bc)| (k, bc[0]))
        .filter(|(_, c)| c.is_finite())
        .min_by(|a, b| a.1.total_cmp(&b.1))?;
    let mut out = Vec::with_capacity(count);
    let mut last = n - 1;
    let mut c = count;
    loop {
        let line = cands[last][k].0;
        out.push(line);
        if line.first == 0 || c == 1 {
            break;
        }
        k = from[last][k][c - ranges[last].start];
        last = line.first - 1;
        c -= 1;
    }
    out.reverse();
    Some(Breaks { lines: out, cost })
}

fn solve_free(cands: &[Vec<(Line, f32)>], median: Option<f32>) -> Vec<Line> {
    let n = cands.len();
    if n == 0 {
        return Vec::new();
    }
    // best[last][k]: least cost of measures 0..=last ending with cands[last][k];
    // from[last][k]: the index of the line before it among cands[first - 1].
    let mut best: Vec<Vec<f32>> = Vec::with_capacity(n);
    let mut from: Vec<Vec<usize>> = Vec::with_capacity(n);
    for here in cands {
        let mut b = Vec::with_capacity(here.len());
        let mut fr = Vec::with_capacity(here.len());
        for (line, own) in here {
            if line.first == 0 {
                b.push(own + link_cost(line, None, median));
                fr.push(usize::MAX);
                continue;
            }
            let p = line.first - 1;
            let mut top = (f32::INFINITY, usize::MAX);
            for (k, (pl, _)) in cands[p].iter().enumerate() {
                let c = best[p][k] + link_cost(line, Some(pl), median);
                if c < top.0 {
                    top = (c, k);
                }
            }
            b.push(top.0 + own);
            fr.push(top.1);
        }
        best.push(b);
        from.push(fr);
    }
    let Some((mut k, _)) = best[n - 1].iter().enumerate().min_by(|a, b| a.1.total_cmp(b.1)) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut last = n - 1;
    loop {
        let line = cands[last][k].0;
        out.push(line);
        if line.first == 0 || from[last][k] == usize::MAX {
            break;
        }
        k = from[last][k];
        last = line.first - 1;
    }
    out.reverse();
    out
}

#[cfg(test)]
mod tests {
    use super::super::spacing::Spring;
    use super::*;

    fn measure(ideal: f32) -> SpaceForce {
        SpaceForce::new(&[Spring { ideal, min: ideal * 0.5, flex: ideal * 0.7, squeeze: ideal * 0.7, hard: None }])
    }

    fn items(bodies: &[SpaceForce]) -> Vec<BreakItem<'_>> {
        bodies
            .iter()
            .map(|b| BreakItem {
                body: b,
                start_body: None,
                bar: 0.0,
                bar_line_end: 0.0,
                mid: 0.0,
                header: 0.0,
                trailer: 0.0,
                spacing: None,
                start_spacing: None,
                reach: &[],
                reach_max: 0.0,
            })
            .collect()
    }

    fn cuts(lines: &[Line]) -> Vec<(usize, usize)> {
        lines.iter().map(|l| (l.first, l.last)).collect()
    }

    /// All 2^(n-1) ways to break n measures.
    fn every_break_set(n: usize) -> Vec<Vec<(usize, usize)>> {
        (0u32..(1 << (n - 1)))
            .map(|mask| {
                let mut cuts = Vec::new();
                let mut start = 0;
                for k in 0..n - 1 {
                    if mask & (1 << k) != 0 {
                        cuts.push((start, k));
                        start = k + 1;
                    }
                }
                cuts.push((start, n - 1));
                cuts
            })
            .collect()
    }

    #[test]
    fn a_reach_past_the_line_end_widens_the_line() {
        use super::super::spacing::MeasureSpacing;
        // Two measures of two columns, every spring 4 sp at natural spacing.
        let springs = vec![Spring { ideal: 4.0, min: 2.0, flex: 2.8, squeeze: 2.8, hard: None }; 3];
        let sp = MeasureSpacing { force: SpaceForce::new(&springs), springs, bar_width: 0.0, line_end_bar_width: 0.0 };
        let b = [sp.force.clone(), sp.force.clone()];
        let mut it = items(&b);
        for i in &mut it {
            i.spacing = Some(&sp);
            i.reach_max = 30.0;
        }
        // A text hanging from the last measure's second column, 10 sp long: 4 sp of it fit
        // before the line end at natural spacing.
        let last = [(ReachFrom::Column(1), 10.0)];
        it[1].reach = &last;
        assert_eq!(line_tail(&it, 0, 1, 0.0), (6.0, Some(1)));
        assert!((line_width(&it, 0, 1, 0.0) - 30.0).abs() < 1e-4);
        assert_eq!(natural_line(&it, 0, 1).tail, 6.0);
        // Monotone in the force, so the force is still found by bisection.
        let widths: Vec<f32> = [-1e4, -1.0, -0.5, 0.0, 0.5, 1.0, 3.0].iter().map(|&f| line_width(&it, 0, 1, f)).collect();
        assert!(widths.windows(2).all(|w| w[1] >= w[0] - 1e-4), "{widths:?}");
        let f = solve_force(&it, 0, 1, 33.0).unwrap();
        assert!((line_width(&it, 0, 1, f) - 33.0).abs() < 1e-3);
        let (line, _) = fit_line(&it, 0, 1, 33.0);
        assert_eq!(line.tail_col, Some(1));
        assert!(line.tail > 0.0);
        // A text of the penultimate measure from its body start, 30 sp long: the last measure
        // (12 sp) and its own body (12 sp) leave 6 sp to add, anywhere in the last measure.
        let first = [(ReachFrom::Start, 30.0)];
        it[1].reach = &[];
        it[0].reach = &first;
        assert_eq!(line_tail(&it, 0, 1, 0.0), (6.0, None));
        assert!((line_width(&it, 0, 1, 0.0) - 30.0).abs() < 1e-4);
        // It ends inside a line of the first measure only when that line is longer.
        assert_eq!(line_tail(&it, 0, 0, 0.0), (18.0, None));
        // A line that already has the room adds none.
        it[0].reach = &[(ReachFrom::Start, 20.0)];
        assert_eq!(line_tail(&it, 0, 1, 0.0), (0.0, None));
        // A text over a whole-bar rest hangs from the middle of its bar: 10 sp from the middle
        // of the last bar (12 sp) lack 4, and the middle moves by half of what the bar grows,
        // so the bar grows by 8; from the penultimate bar's middle the room adds in full.
        it[0].reach = &[];
        it[1].reach = &[(ReachFrom::Middle, 10.0)];
        assert_eq!(line_tail(&it, 0, 1, 0.0), (8.0, None));
        let widths: Vec<f32> = [-1e4, -1.0, 0.0, 1.0, 3.0].iter().map(|&f| line_width(&it, 0, 1, f)).collect();
        assert!(widths.windows(2).all(|w| w[1] >= w[0] - 1e-4), "{widths:?}");
        it[1].reach = &[];
        it[0].reach = &[(ReachFrom::Middle, 20.0)];
        assert_eq!(line_tail(&it, 0, 1, 0.0), (2.0, None));
    }

    #[test]
    fn the_room_at_the_end_never_makes_a_line_overfull() {
        use super::super::spacing::MeasureSpacing;
        // One measure of rods 2 + 2 + 2 sp: its text from the last column needs 10 sp more.
        let springs = vec![Spring { ideal: 4.0, min: 2.0, flex: 2.8, squeeze: 2.8, hard: None }; 3];
        let sp = MeasureSpacing { force: SpaceForce::new(&springs), springs, bar_width: 0.0, line_end_bar_width: 0.0 };
        let b = [sp.force.clone()];
        let mut it = items(&b);
        it[0].spacing = Some(&sp);
        it[0].reach_max = 30.0;
        let reach = [(ReachFrom::Column(1), 12.0)];
        it[0].reach = &reach;
        // 9 sp: the bar fits at its rods (6), the room (+ 8 at the rods) does not; it gets
        // what is left, so the line is 9 sp wide.
        let (line, _) = fit_line(&it, 0, 0, 9.0);
        assert!((line.width - 9.0).abs() < 1e-4, "{line:?}");
        assert!((line.tail - 3.0).abs() < 1e-4, "{line:?}");
        // Its rods alone too wide: no room at all.
        let (line, _) = fit_line(&it, 0, 0, 5.0);
        assert!((line.width - 6.0).abs() < 1e-4 && line.tail == 0.0, "{line:?}");
        // Wide enough for the room: justified with it.
        let (line, _) = fit_line(&it, 0, 0, 20.0);
        assert!((line.width - 20.0).abs() < 1e-3 && line.tail > 0.0 && !line.ragged, "{line:?}");
    }

    #[test]
    fn force_solves_the_width() {
        let b = [measure(10.0), measure(10.0)];
        let it = items(&b);
        let f = solve_force(&it, 0, 1, 27.0).unwrap();
        assert!((line_width(&it, 0, 1, f) - 27.0).abs() < 1e-3);
        // 20 + 14 F = 27.
        assert!((f - 0.5).abs() < 1e-3);
        assert!(solve_force(&it, 0, 1, 9.0).is_none());
    }

    #[test]
    fn line_start_body_and_line_end_bar_count_only_there() {
        // Measure 1 is wider when it starts a line (an accidental printed again); measure 0's
        // bar line is narrower at a line end (a repeat start moves to the next line).
        let b = [measure(10.0), measure(10.0), measure(10.0)];
        let wide = measure(12.0);
        let mut it = items(&b);
        it[0].bar = 1.5;
        it[0].bar_line_end = 0.2;
        it[1].start_body = Some(&wide);
        assert!((line_width(&it, 0, 2, 0.0) - 31.5).abs() < 1e-3);
        assert!((line_width(&it, 0, 0, 0.0) - 10.2).abs() < 1e-3);
        assert!((line_width(&it, 1, 2, 0.0) - 22.0).abs() < 1e-3);
        assert!((min_width(&it, 1, 1) - 6.0).abs() < 1e-3);
        // The last measure of the piece keeps its own bar line.
        it[2].bar = 1.0;
        it[2].bar_line_end = 0.1;
        assert!((line_width(&it, 2, 2, 0.0) - 11.0).abs() < 1e-3);
    }

    #[test]
    fn dynamic_programme_finds_the_optimum() {
        // Measures of different widths: the result must cost no more than the best of all
        // 2^(n-1) break sets, neighbour terms included.
        let widths = [10.0, 12.0, 9.0, 14.0, 8.0, 11.0, 13.0, 10.0, 9.0];
        let b: Vec<SpaceForce> = widths.iter().map(|&w| measure(w)).collect();
        let it = items(&b);
        let cands: Vec<Vec<(Line, f32)>> = (0..it.len())
            .map(|last| {
                (0..=last)
                    .rev()
                    .take_while(|&first| first == last || min_width(&it, first, last) <= 30.0)
                    .map(|first| fit_line(&it, first, last, 30.0))
                    .collect()
            })
            .collect();
        let ours = cuts(&solve_free(&cands, None));
        let best = every_break_set(widths.len())
            .iter()
            .map(|c| total_cost(&it, c, 30.0, 30.0, None))
            .fold(f32::INFINITY, f32::min);
        let got = total_cost(&it, &ours, 30.0, 30.0, None);
        assert!((got - best).abs() < 1e-4, "ours {got} best {best}: {ours:?}");
        // Justified lines are exactly as wide as the target.
        for l in break_lines(&it, 30.0, 30.0).iter().filter(|l| !l.ragged) {
            assert!((line_width(&it, l.first, l.last, l.force) - 30.0).abs() < 1e-2);
        }
    }

    #[test]
    fn counted_breaks_are_the_cheapest_with_that_many_lines() {
        // For every line count, the counted programme costs no more than the best of all
        // break sets with that many lines; at the free optimum's count it finds the same lines.
        let widths = [10.0, 12.0, 9.0, 14.0, 8.0, 11.0, 13.0, 10.0];
        let b: Vec<SpaceForce> = widths.iter().map(|&w| measure(w)).collect();
        let it = items(&b);
        let free = breaks(&it, 28.0, 30.0, &[], 0.0, None).unwrap();
        for count in 1..=widths.len() {
            let all = every_break_set(widths.len());
            let feasible: Vec<&Vec<(usize, usize)>> = all
                .iter()
                .filter(|c| c.len() == count)
                .filter(|c| c.iter().all(|&(a, z)| a == z || min_width(&it, a, z) <= if a == 0 { 28.0 } else { 30.0 }))
                .collect();
            let got = breaks(&it, 28.0, 30.0, &[], 0.0, Some(count));
            if feasible.is_empty() {
                assert!(got.is_none(), "{count} lines: {got:?}");
                continue;
            }
            let got = got.unwrap();
            assert_eq!(got.lines.len(), count);
            // Without a median term (fewer than three justified lines it is not used) the
            // brute force sees the same costs.
            let median = {
                let mut f: Vec<f32> = got.lines.iter().filter(|l| !l.ragged && l.force > -1e3).map(|l| l.force).collect();
                f.sort_by(f32::total_cmp);
                (f.len() >= 3).then(|| f[f.len() / 2])
            };
            if median.is_none() {
                let best = feasible.iter().map(|c| total_cost(&it, c, 28.0, 30.0, None)).fold(f32::INFINITY, f32::min);
                assert!((got.cost - best).abs() < 1e-3, "{count} lines: {} against {best}", got.cost);
            }
            if count == free.lines.len() {
                assert_eq!(got.lines, free.lines);
            }
        }
    }

    #[test]
    fn count_ranges_keep_exactly_the_reachable_boundaries() {
        // Verify both ends of each stored range by enumerating every legal breaking.
        // The middle bar is overfull and must stand alone.
        let b: Vec<_> = [8.0, 9.0, 6.0, 34.0, 7.0, 5.0, 9.0, 8.0].into_iter().map(measure).collect();
        let it = items(&b);
        let cands: Vec<Vec<_>> = (0..it.len())
            .map(|last| {
                (0..=last)
                    .rev()
                    .take_while(|&first| first == last || min_width(&it, first, last) <= 12.0)
                    .map(|first| fit_line(&it, first, last, 12.0))
                    .collect()
            })
            .collect();
        let legal: Vec<_> = every_break_set(it.len())
            .into_iter()
            .filter(|cuts| cuts.iter().all(|&(i, j)| i == j || min_width(&it, i, j) <= 12.0))
            .collect();
        for count in 1..=it.len() {
            let mut possible = vec![vec![]; it.len()];
            for cuts in legal.iter().filter(|cuts| cuts.len() == count) {
                for (i, &(_, last)) in cuts.iter().enumerate() {
                    possible[last].push(i + 1);
                }
            }
            let Some(ranges) = count_ranges(&cands, count) else {
                assert!(possible.iter().all(Vec::is_empty));
                continue;
            };
            for (range, mut expected) in ranges.into_iter().zip(possible) {
                expected.sort_unstable();
                expected.dedup();
                assert_eq!(range.collect::<Vec<_>>(), expected, "{count} lines");
            }
        }
    }

    #[test]
    fn dense_score_has_only_one_way_to_fit_the_minimum_line_count() {
        // The narrow first line holds one bar, every other line at most two.
        // At the minimum line count there is only one possible count at each usable boundary.
        let b = vec![measure(10.0); 2_001];
        let it = items(&b);
        assert!(breaks(&it, 9.0, 11.0, &[], 0.0, Some(1_000)).is_none());
        let solution = breaks(&it, 9.0, 11.0, &[], 0.0, Some(1_001)).unwrap();
        assert_eq!(solution.lines.len(), 1_001);
        assert_eq!((solution.lines[0].first, solution.lines[0].last), (0, 0));
        for (k, line) in solution.lines.iter().enumerate().skip(1) {
            assert_eq!((line.first, line.last), (2 * k - 1, 2 * k));
        }
    }

    #[test]
    fn short_last_line_stays_ragged() {
        // Five measures, three fit a line: squeezing all five into one would take 45 % of the
        // white space (beyond TIGHT_FORCE), so the last two stand ragged.
        let b: Vec<SpaceForce> = (0..5).map(|_| measure(10.0)).collect();
        let it = items(&b);
        let lines = break_lines(&it, 31.0, 31.0);
        let last = lines.last().unwrap();
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert!(last.ragged && last.force == 0.0);
    }

    #[test]
    fn lines_are_squeezed_a_little_rather_than_added() {
        // Four measures of 10 into 37: one line squeezed by 9 % of its white space rather than
        // three measures and a lone fourth.
        let b: Vec<SpaceForce> = (0..4).map(|_| measure(10.0)).collect();
        let it = items(&b);
        let lines = break_lines(&it, 37.0, 37.0);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0].force < 0.0 && lines[0].force > TIGHT_FORCE, "{lines:?}");
        // Compression costs COMPRESSION_WEIGHT times a stretch, and steeply more past TIGHT_FORCE.
        assert!((force_cost(-0.1) - COMPRESSION_WEIGHT * 0.01).abs() < 1e-6);
        assert!(force_cost(-0.4) > COMPRESSION_WEIGHT * 0.16 + TIGHT_WEIGHT * 0.01 - 1e-4);
    }

    #[test]
    fn lines_are_not_squeezed_to_leave_a_short_last_line() {
        // Seven measures, four fit a line with a little room: 5 + 2 would squeeze the first
        // line to leave a short last one; 4 + 3 keeps every line at or above its natural width
        // (the 71 % last line stays ragged rather than being stretched by half).
        let b: Vec<SpaceForce> = (0..7).map(|_| measure(10.0)).collect();
        let it = items(&b);
        let lines = break_lines(&it, 42.0, 42.0);
        assert_eq!(cuts(&lines), vec![(0, 3), (4, 6)], "{lines:?}");
        assert!(lines.iter().all(|l| l.force >= 0.0), "{lines:?}");
        assert!(lines[1].ragged, "{lines:?}");
    }

    #[test]
    fn the_last_line_is_not_one_short_measure() {
        // Stiff measures: four fit a line loosely, five do not fit, three are stretched past
        // LOOSE_FORCE. Nine of them still do not end on a lone measure a quarter of the line
        // wide: the lines share them.
        let stiff = |ideal: f32| SpaceForce::new(&[Spring { ideal, min: ideal * 0.95, flex: ideal * 0.3, squeeze: ideal * 0.3, hard: None }]);
        let b: Vec<SpaceForce> = (0..9).map(|_| stiff(10.0)).collect();
        let it = items(&b);
        let lines = break_lines(&it, 42.0, 42.0);
        assert_eq!(lines.len(), 3, "{lines:?}");
        let last = lines.last().unwrap();
        assert!(last.last > last.first, "{lines:?}");
        assert!(lines.iter().all(|l| l.force > TIGHT_FORCE), "{lines:?}");
        // A wide last measure that nearly fills its line is no orphan: the lines above stay
        // as they are.
        let mut b: Vec<SpaceForce> = (0..8).map(|_| stiff(10.0)).collect();
        b.push(stiff(28.0));
        let it = items(&b);
        assert_eq!(cuts(&break_lines(&it, 42.0, 42.0)), vec![(0, 3), (4, 7), (8, 8)]);
        // Where no other breaking with as many lines exists, the lone measure stays.
        let b: Vec<SpaceForce> = (0..5).map(|_| stiff(10.0)).collect();
        let it = items(&b);
        assert_eq!(break_lines(&it, 42.0, 42.0).len(), 2);
    }

    #[test]
    fn a_lone_measure_buys_no_squeeze_past_about_half_the_white() {
        // Two stiff measures fill a line; a third, a tenth of a line wide, either stands alone
        // or squeezes all three into one line at a force of about -0.68. However short the
        // lone measure, it costs at most LONE_MOST, so the line is not squeezed that far.
        let stiff = |ideal: f32| SpaceForce::new(&[Spring { ideal, min: ideal * 0.5, flex: ideal * 0.1, squeeze: ideal * 0.1, hard: None }]);
        let b = [stiff(10.0), stiff(10.0), stiff(2.0)];
        let it = items(&b);
        let all = solve_force(&it, 0, 2, 20.5).unwrap();
        assert!(force_cost(all) > LONE_MOST && all < -0.6, "{all}");
        let lines = break_lines(&it, 20.5, 20.5);
        assert_eq!(cuts(&lines), vec![(0, 1), (2, 2)], "{lines:?}");
        // A line squeezed by half its white space costs less, one by 60 % more.
        assert!(force_cost(-0.5) < LONE_MOST && force_cost(-0.6) > LONE_MOST);
    }

    #[test]
    fn a_one_line_piece_is_justified_when_seventy_percent_full() {
        let b: Vec<SpaceForce> = (0..3).map(|_| measure(10.0)).collect();
        let it = items(&b);
        let full = break_lines(&it, 40.0, 40.0);
        assert_eq!(full.len(), 1);
        assert!(!full[0].ragged && (full[0].width - 40.0).abs() < 1e-3, "{full:?}");
        let sparse = break_lines(&it, 46.0, 46.0);
        assert!(sparse[0].ragged && sparse[0].force == 0.0, "{sparse:?}");
    }

    #[test]
    fn equal_measures_get_even_forces() {
        // 22 equal measures, 4.4 fit a line: every justified line is stretched, none
        // squeezed, and the forces stay close together.
        let b: Vec<SpaceForce> = (0..22).map(|_| measure(10.0)).collect();
        let it = items(&b);
        let lines = break_lines(&it, 44.0, 44.0);
        let f: Vec<f32> = lines.iter().filter(|l| !l.ragged).map(|l| l.force).collect();
        let (lo, hi) = f.iter().fold((f32::MAX, f32::MIN), |(a, b), &x| (a.min(x), b.max(x)));
        assert!(lo >= 0.0 && hi - lo < 0.15, "{lines:?}");
    }

    #[test]
    fn sticky_breaks_survive_a_small_change() {
        let widths: Vec<f32> = (0..24).map(|k| 9.0 + (k % 5) as f32).collect();
        let b: Vec<SpaceForce> = widths.iter().map(|&w| measure(w)).collect();
        let it = items(&b);
        let starts = line_starts(&break_lines(&it, 50.0, 50.0));
        // One measure grows a little: the sticky breaker keeps the earlier breaks.
        let mut widths2 = widths.clone();
        widths2[5] += 1.5;
        let b2: Vec<SpaceForce> = widths2.iter().map(|&w| measure(w)).collect();
        let it2 = items(&b2);
        assert_eq!(line_starts(&break_lines_sticky(&it2, 50.0, 50.0, &starts, STICKY_PENALTY)), starts);
        // A change that makes a line overfull moves the breaks anyway.
        let mut widths3 = widths.clone();
        widths3[5] += 30.0;
        let b3: Vec<SpaceForce> = widths3.iter().map(|&w| measure(w)).collect();
        let it3 = items(&b3);
        let moved = break_lines_sticky(&it3, 50.0, 50.0, &starts, STICKY_PENALTY);
        assert!(moved.iter().all(|l| l.first == l.last || min_width(&it3, l.first, l.last) <= 50.0));
        assert_ne!(line_starts(&moved), starts);
        // Without a penalty the sticky version is the free optimum.
        assert_eq!(break_lines_sticky(&it2, 50.0, 50.0, &starts, 0.0), break_lines(&it2, 50.0, 50.0));
    }
}
