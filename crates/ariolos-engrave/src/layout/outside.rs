//! Placement of marks around the notes: the ink of a staff as an outline of boxes, the nearest
//! free place for a mark, and rows of marks that share one height ("lanes").
//!
//! Everything is in staff coordinates (y down, 0 on the top line). A side is a [`Dir`]: `Up`
//! places above the staff, `Down` below. Placement works in an outward coordinate `o` that
//! grows away from the staff on that side (`o = y` below, `o = -y` above), so one code path
//! serves both sides.
//!
//! The items of a lane are split into rows (an item goes to the first row where it has
//! horizontal room), and each row is cut into runs of one height by [`segment`], a small
//! dynamic programme that trades the distance of every item from its own lowest possible place
//! against the number of height changes. LilyPond places items one by one, which gives every
//! dynamic and text its own height (the "staircase").

use crate::dump::item_bounds;
use crate::font::Font;
use crate::notation::Dir;
use crate::scene::{Item, PathCmd, Rect, Shape};

/// Width of the slices that sloped beams, sloped lines and curves are cut into, so that their
/// boxes follow the shape instead of covering its whole bounding box.
const SLICE: f32 = 0.5;
/// Points sampled per cubic segment of a curve.
const CURVE_SAMPLES: usize = 12;

/// The ink of one staff as boxes, staff coordinates.
#[derive(Debug, Clone, Default)]
pub struct Outline {
    boxes: Vec<Rect>,
}

impl Outline {
    pub fn new() -> Outline {
        Outline::default()
    }

    /// The outline of drawn items.
    pub fn from_items<'a>(items: impl IntoIterator<Item = &'a Item>, font: &Font) -> Outline {
        let mut o = Outline::new();
        for it in items {
            o.add_shape(&it.shape, font);
        }
        o
    }

    pub fn boxes(&self) -> &[Rect] {
        &self.boxes
    }

    pub fn add(&mut self, r: Rect) {
        self.boxes.push(r);
    }

    /// Adds a shape: glyphs and texts by their box, straight horizontal or vertical lines by
    /// their stroke, everything sloped or curved in slices of [`SLICE`].
    pub fn add_shape(&mut self, shape: &Shape, font: &Font) {
        match shape {
            Shape::Line { x0, y0, x1, y1, width } if (y1 - y0).abs() > 0.05 && (x1 - x0).abs() > SLICE => {
                let h = width / 2.0;
                let pts = [(*x0, y0 - h), (*x1, y1 - h), (*x1, y1 + h), (*x0, y0 + h)];
                self.add_polygon(&pts);
            }
            Shape::Polygon { points } if points.len() >= 3 => self.add_polygon(points),
            Shape::Path { cmds } => self.add_path(cmds),
            _ => self.boxes.push(item_bounds(shape, font)),
        }
    }

    /// A closed polygon, cut into vertical slices; each slice gets the y range of the edges
    /// inside it.
    fn add_polygon(&mut self, pts: &[(f32, f32)]) {
        let (lo, hi) = pts.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), p| (a.min(p.0), b.max(p.0)));
        if !(hi - lo).is_finite() {
            return;
        }
        let n = ((hi - lo) / SLICE).ceil().max(1.0) as usize;
        for k in 0..n {
            let xa = lo + (hi - lo) * k as f32 / n as f32;
            let xb = lo + (hi - lo) * (k + 1) as f32 / n as f32;
            let (mut y0, mut y1) = (f32::INFINITY, f32::NEG_INFINITY);
            for i in 0..pts.len() {
                let (p, q) = (pts[i], pts[(i + 1) % pts.len()]);
                if let Some((ya, yb)) = clip_segment(p, q, xa, xb) {
                    y0 = y0.min(ya);
                    y1 = y1.max(yb);
                }
            }
            if y0 <= y1 {
                self.boxes.push(Rect::new(xa, y0, xb, y1));
            }
        }
    }

    /// A filled path (ties, slurs): its outline sampled into short segments, one box each.
    fn add_path(&mut self, cmds: &[PathCmd]) {
        let mut cur = (0.0f32, 0.0f32);
        let mut start = cur;
        for c in cmds {
            match *c {
                PathCmd::Move(x, y) => {
                    cur = (x, y);
                    start = cur;
                }
                PathCmd::Line(x, y) => {
                    self.segment_box(cur, (x, y));
                    cur = (x, y);
                }
                PathCmd::Cubic(ax, ay, bx, by, x, y) => {
                    let mut prev = cur;
                    for i in 1..=CURVE_SAMPLES {
                        let t = i as f32 / CURVE_SAMPLES as f32;
                        let u = 1.0 - t;
                        let px = u * u * u * cur.0 + 3.0 * u * u * t * ax + 3.0 * u * t * t * bx + t * t * t * x;
                        let py = u * u * u * cur.1 + 3.0 * u * u * t * ay + 3.0 * u * t * t * by + t * t * t * y;
                        self.segment_box(prev, (px, py));
                        prev = (px, py);
                    }
                    cur = (x, y);
                }
                PathCmd::Close => {
                    self.segment_box(cur, start);
                    cur = start;
                }
            }
        }
    }

    fn segment_box(&mut self, p: (f32, f32), q: (f32, f32)) {
        self.boxes.push(Rect::new(p.0, p.1, q.0, q.1));
    }

    /// Outermost ink on `side` over `x0..x1` in outward coordinates, or `None` when there is
    /// none.
    pub fn edge(&self, x0: f32, x1: f32, side: Dir) -> Option<f32> {
        self.boxes
            .iter()
            .filter(|b| b.x0 < x1 && b.x1 > x0)
            .map(|b| out_range(b, side).1)
            .fold(None, |m, v| Some(m.map_or(v, |m: f32| m.max(v))))
    }

    /// The smallest outward shift (>= 0) of `r` after which `r`, grown by `pad` across and
    /// `hpad` along the staff, overlaps no box. Boxes entirely behind `r` (nearer the staff)
    /// do not count, so a mark can stay in a gap between the note and a curve above it.
    pub fn clear_shift(&self, r: Rect, side: Dir, pad: f32, hpad: f32) -> f32 {
        let (rn, rf) = out_range(&r, side);
        let mut hits: Vec<(f32, f32)> = self
            .boxes
            .iter()
            .filter(|b| b.x0 < r.x1 + hpad && b.x1 > r.x0 - hpad)
            .map(|b| out_range(b, side))
            .filter(|&(_, bf)| bf + pad > rn)
            .collect();
        hits.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut s = 0.0f32;
        for (bn, bf) in hits {
            if bn >= rf + s + pad {
                break;
            }
            if bf + pad > rn + s {
                s = bf + pad - rn;
            }
        }
        s
    }
}

/// `(near, far)` of a box in outward coordinates.
pub fn out_range(b: &Rect, side: Dir) -> (f32, f32) {
    match side {
        Dir::Down => (b.y0, b.y1),
        Dir::Up => (-b.y1, -b.y0),
    }
}

/// Staff y of an outward coordinate.
pub fn y_of(o: f32, side: Dir) -> f32 {
    match side {
        Dir::Down => o,
        Dir::Up => -o,
    }
}

/// Moves a box outward by `d`.
pub fn shift_out(r: Rect, side: Dir, d: f32) -> Rect {
    r.translate(0.0, y_of(d, side))
}

/// y range of the segment p-q inside x in [xa, xb].
fn clip_segment(p: (f32, f32), q: (f32, f32), xa: f32, xb: f32) -> Option<(f32, f32)> {
    let (p, q) = if p.0 <= q.0 { (p, q) } else { (q, p) };
    let (a, b) = (p.0.max(xa), q.0.min(xb));
    if a > b {
        return None;
    }
    let at = |x: f32| if (q.0 - p.0).abs() < 1e-6 { p.1 } else { p.1 + (q.1 - p.1) * (x - p.0) / (q.0 - p.0) };
    if (q.0 - p.0).abs() < 1e-6 {
        return Some((p.1.min(q.1), p.1.max(q.1)));
    }
    let (ya, yb) = (at(a), at(b));
    Some((ya.min(yb), ya.max(yb)))
}

/// One object of a lane, relative to its baseline: its horizontal extent and its extent
/// across the lane in outward coordinates (`near` toward the staff, `far` away from it).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LaneItem {
    pub x0: f32,
    pub x1: f32,
    pub near: f32,
    pub far: f32,
    /// The near extent that must clear the staff lines (dynamics use their x-height here, so
    /// an ascender may reach a little closer than the row).
    pub staff_near: f32,
    /// Items with the same chain share one height and one row (a hairpin with its dynamics).
    pub chain: usize,
    /// How far the item may move right to stay in a row instead of going out to the next one
    /// (a chain moves as a whole, by its smallest allowance).
    pub nudge: f32,
    /// A word, which a word or mark beside it may join into one phrase ([`LaneStyle::apart`]).
    pub word: bool,
}

/// Where a lane item went: its baseline (outward coordinate) and its move to the right.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placed {
    pub base: f32,
    pub dx: f32,
}

/// How a lane is placed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LaneStyle {
    /// Least distance to any ink.
    pub pad: f32,
    /// Least distance from the outer staff line.
    pub staff_pad: f32,
    /// Horizontal room kept around every item when looking for ink.
    pub hpad: f32,
    /// Least white between two items of one row.
    pub gap: f32,
    /// Cost per unit of distance between an item and its own lowest place ([`segment`]).
    pub weight: f32,
    /// Cost of one more height in a row; infinite keeps every row at one height.
    pub beta: f32,
    /// Least white beside an item of an earlier row at its height where one of the two is a
    /// word ([`LaneItem::word`]): a chain that leaves a row for want of `gap` and comes nearer
    /// than this to such an item of that row stands outside it, not beside it, where `hpad`
    /// alone would let it stand. For marks that a word beside them would join into one phrase
    /// (tempo marks, "Meno mosso a tempo"); 0: off.
    pub apart: f32,
}

/// Places the items of one lane on `side`; `staff_edge` is the outer staff line's edge in
/// outward coordinates. Returns where each item went and adds the placed items to the
/// outline, so later lanes stand outside this one.
pub fn place_lane(outline: &mut Outline, side: Dir, staff_edge: f32, items: &[LaneItem], st: &LaneStyle) -> Vec<Placed> {
    let n = items.len();
    let mut base = vec![0.0f32; n];
    let mut dx = vec![0.0f32; n];
    if n == 0 {
        return Vec::new();
    }
    // Chains in order of their left edge.
    let mut chains: Vec<usize> = items.iter().map(|i| i.chain).collect();
    chains.sort_unstable();
    chains.dedup();
    let extent = |c: usize| {
        items.iter().filter(|i| i.chain == c).fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), i| (a.min(i.x0), b.max(i.x1)))
    };
    let allowance = |c: usize| items.iter().filter(|i| i.chain == c).map(|i| i.nudge).fold(f32::INFINITY, f32::min).max(0.0);
    let mut order: Vec<(usize, (f32, f32))> = chains.iter().map(|&c| (c, extent(c))).collect();
    order.sort_by(|a, b| a.1 .0.total_cmp(&b.1 .0).then(a.0.cmp(&b.0)));

    // Rows: a chain goes to the first row where it has room, moved right by at most its
    // allowance. Chains come in order of their left edge, so one move clears every conflict.
    let mut rows: Vec<Vec<(usize, (f32, f32))>> = Vec::new();
    let mut moved: Vec<(usize, f32)> = Vec::new();
    for &(c, (x0, x1)) in &order {
        let shift = |row: &Vec<(usize, (f32, f32))>| {
            row.iter()
                .filter(|&&(_, (a, b))| x1 + st.gap > a && x0 < b + st.gap)
                .map(|&(_, (_, b))| b + st.gap - x0)
                .fold(0.0f32, f32::max)
        };
        let room = allowance(c);
        match rows.iter_mut().find(|r| shift(r) <= room) {
            Some(r) => {
                let s = shift(r);
                r.push((c, (x0 + s, x1 + s)));
                moved.push((c, s));
            }
            None => rows.push(vec![(c, (x0, x1))]),
        }
    }
    for (i, it) in items.iter().enumerate() {
        dx[i] = moved.iter().find(|m| m.0 == it.chain).map_or(0.0, |m| m.1);
    }

    // The items of the rows placed so far: (x0, x1, far edge, word), outward coordinates.
    let mut earlier: Vec<(f32, f32, f32, bool)> = Vec::new();
    for row in &rows {
        // Lowest baseline of every chain in this row.
        let needs: Vec<f32> = row
            .iter()
            .map(|&(c, _)| {
                items
                    .iter()
                    .enumerate()
                    .filter(|(_, i)| i.chain == c)
                    .map(|(k, i)| {
                        let (x0, x1) = (i.x0 + dx[k], i.x1 + dx[k]);
                        let ink = outline.edge(x0 - st.hpad, x1 + st.hpad, side).map_or(f32::NEG_INFINITY, |e| e + st.pad - i.near);
                        let staff = staff_edge + st.staff_pad - i.staff_near;
                        let apart = earlier
                            .iter()
                            .filter(|&&(a, b, _, word)| {
                                st.apart > 0.0 && (word || i.word) && x0 < b + st.apart && x1 > a - st.apart
                            })
                            .map(|&(_, _, far, _)| far + st.pad - i.near)
                            .fold(f32::NEG_INFINITY, f32::max);
                        ink.max(staff).max(apart)
                    })
                    .fold(f32::NEG_INFINITY, f32::max)
            })
            .collect();
        let heights = segment(&needs, st.weight, st.beta);
        for (k, &(c, _)) in row.iter().enumerate() {
            for (i, it) in items.iter().enumerate() {
                if it.chain == c {
                    base[i] = heights[k];
                }
            }
        }
        // This row is ink for the next one.
        for (i, it) in items.iter().enumerate() {
            if row.iter().any(|&(c, _)| c == it.chain) {
                let (y0, y1) = (y_of(base[i] + it.near, side), y_of(base[i] + it.far, side));
                outline.add(Rect::new(it.x0 + dx[i], y0, it.x1 + dx[i], y1));
                earlier.push((it.x0 + dx[i], it.x1 + dx[i], base[i] + it.far, it.word));
            }
        }
    }
    base.into_iter().zip(dx).map(|(base, dx)| Placed { base, dx }).collect()
}

/// Splits a sequence of items (left to right) into runs that share one height: an item's
/// height is the largest need of its run. Minimises `weight * sum(height - need) + beta *
/// runs` exactly (O(n^2)). With `beta` infinite the whole sequence is one run.
pub fn segment(needs: &[f32], weight: f32, beta: f32) -> Vec<f32> {
    let n = needs.len();
    if n == 0 {
        return Vec::new();
    }
    if !beta.is_finite() {
        let m = needs.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        return vec![m; n];
    }
    // best[j]: cost of the first j items; from[j]: start of the last run.
    let mut best = vec![f32::INFINITY; n + 1];
    let mut from = vec![0usize; n + 1];
    best[0] = 0.0;
    for j in 1..=n {
        let mut top = f32::NEG_INFINITY;
        let mut sum = 0.0f32;
        for i in (0..j).rev() {
            // Run i..j.
            top = top.max(needs[i]);
            sum += needs[i];
            let cost = best[i] + beta + weight * (top * (j - i) as f32 - sum);
            if cost < best[j] - 1e-6 {
                best[j] = cost;
                from[j] = i;
            }
        }
    }
    let mut out = vec![0.0; n];
    let mut j = n;
    while j > 0 {
        let i = from[j];
        let top = needs[i..j].iter().copied().fold(f32::NEG_INFINITY, f32::max);
        for v in &mut out[i..j] {
            *v = top;
        }
        j = i;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segment_trades_heights_against_runs() {
        // p f mp ff with needs 3.3 5.0 2.3 9.0 gives two
        // runs, p f mp at 5.0 and ff at 9.0.
        let h = segment(&[3.3, 5.0, 2.3, 9.0], 1.0, 3.0);
        assert_eq!(h, vec![5.0, 5.0, 5.0, 9.0]);
        // Equal needs: one run.
        assert_eq!(segment(&[2.0, 2.0, 2.0], 1.0, 3.0), vec![2.0; 3]);
        // Infinite beta: one height.
        assert_eq!(segment(&[1.0, 4.0], 1.0, f32::INFINITY), vec![4.0, 4.0]);
        // Far apart needs pay for a second run.
        assert_eq!(segment(&[1.0, 1.0, 9.0, 9.0], 1.0, 3.0), vec![1.0, 1.0, 9.0, 9.0]);
        assert!(segment(&[], 1.0, 3.0).is_empty());
    }

    #[test]
    fn clear_shift_finds_the_gap_under_a_curve() {
        let mut o = Outline::new();
        // A head at y 2..3 and a "slur" box well below it at y 5..5.2.
        o.add(Rect::new(0.0, 2.0, 1.2, 3.0));
        o.add(Rect::new(-2.0, 5.0, 3.0, 5.2));
        // A small mark just under the head fits in the gap.
        let r = Rect::new(0.4, 3.2, 0.8, 3.5);
        assert_eq!(o.clear_shift(r, Dir::Down, 0.2, 0.1), 0.0);
        // A tall one does not, it goes below the curve.
        let r = Rect::new(0.0, 3.2, 1.2, 4.9);
        let s = o.clear_shift(r, Dir::Down, 0.2, 0.1);
        assert!((s - (5.2 + 0.2 - 3.2)).abs() < 1e-5, "{s}");
        // Above: the head pushes a mark that starts inside it.
        let r = Rect::new(0.4, 2.5, 0.8, 2.8);
        let s = o.clear_shift(r, Dir::Up, 0.2, 0.1);
        assert!((s - (-2.0 + 0.2 + 2.8)).abs() < 1e-5, "{s}");
    }

    #[test]
    fn sloped_shapes_are_sliced() {
        let mut o = Outline::new();
        // A beam from (0, 0) to (4, 2), half a space thick.
        o.add_polygon(&[(0.0, 0.0), (4.0, 2.0), (4.0, 2.5), (0.0, 0.5)]);
        // Under its left end the ink ends near y 0.75, not at its overall bottom 2.5.
        let e = o.edge(0.0, 0.5, Dir::Down).unwrap();
        assert!(e < 0.8, "{e}");
        let e = o.edge(3.5, 4.0, Dir::Down).unwrap();
        assert!((e - 2.5).abs() < 1e-4, "{e}");
    }

    #[test]
    fn lane_rows_share_heights() {
        let mut o = Outline::new();
        // A low note under the third item.
        o.add(Rect::new(10.0, 4.0, 11.0, 8.0));
        let it = |x0: f32, x1: f32, chain: usize| LaneItem { x0, x1, near: -1.0, far: 0.5, staff_near: -1.0, chain, nudge: 0.0, word: true };
        let style = LaneStyle { pad: 0.5, staff_pad: 1.0, hpad: 0.3, gap: 0.3, weight: 1.0, beta: 3.0, apart: 0.0 };
        let items = [it(0.0, 2.0, 0), it(4.0, 6.0, 1), it(9.5, 11.5, 2), it(4.5, 5.5, 3)];
        let b: Vec<f32> = place_lane(&mut o, Dir::Down, 4.0, &items, &style).iter().map(|p| p.base).collect();
        // The first two share a height; the overlapping fourth goes to a second row outside.
        assert_eq!(b[0], b[1]);
        assert!(b[3] > b[1] + 1.4, "{b:?}");
        // The low note's item clears it.
        assert!(b[2] - 1.0 >= 8.5 - 1e-4, "{b:?}");

        // Items 0.2 and 0.45 after one, nearer than the gap of 0.5 but not within hpad 0.1 of
        // it: each leaves the row. Without `apart` its own row has the same height, so it
        // stands beside the first; with `apart` 0.3, the nearer one stands outside the first,
        // the other beside it; the nearer one too where neither is a word.
        let mut near = LaneStyle { gap: 0.5, hpad: 0.1, ..style };
        let place = |items: &[LaneItem], st: &LaneStyle| -> Vec<f32> {
            place_lane(&mut Outline::new(), Dir::Down, 4.0, items, st).iter().map(|p| p.base).collect()
        };
        for x in [2.2, 2.45] {
            let b = place(&[it(0.0, 2.0, 0), it(x, x + 0.8, 1)], &near);
            assert_eq!(b[0], b[1], "{x}: {b:?}");
        }
        near.apart = 0.3;
        let b = place(&[it(0.0, 2.0, 0), it(2.2, 3.0, 1)], &near);
        assert!(b[1] - 1.0 >= b[0] + 0.5 + 0.5 - 1e-4, "{b:?}");
        let b = place(&[it(0.0, 2.0, 0), it(2.45, 3.25, 1)], &near);
        assert_eq!(b[0], b[1], "{b:?}");
        let mark = |x0: f32, x1: f32, chain: usize| LaneItem { word: false, ..it(x0, x1, chain) };
        let b = place(&[mark(0.0, 2.0, 0), mark(2.2, 3.0, 1)], &near);
        assert_eq!(b[0], b[1], "{b:?}");

        // A small overlap is taken by a move to the right when the item allows it.
        let mut o = Outline::new();
        let items = [it(0.0, 2.0, 0), LaneItem { nudge: 1.0, ..it(1.8, 3.0, 1) }];
        let p = place_lane(&mut o, Dir::Down, 4.0, &items, &style);
        assert_eq!(p[0].base, p[1].base);
        assert!((p[1].dx - 0.5).abs() < 1e-5, "{p:?}");
    }
}
