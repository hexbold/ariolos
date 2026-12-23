//! Beam geometry of one beam group (from [`crate::notation::BeamGroup`]): slope, position,
//! primary and secondary beams, beamlets, and the stem ends.
//!
//! Rules:
//! - One direction for the group (the notation's).
//! - Ideal slope from the musical interval between the first and last notes (the heads
//!   nearest the beam), not from x, so a respaced line does not tilt its beams
//!   ([`ideal_rise`]). Horizontal when the outer notes are equal, when an inner note comes
//!   nearer the beam than both outer notes (concave), when an inner note reaches the nearer
//!   outer note in a figure that turns back (c g e g), and for a repeated figure (Ross, Gould).
//!   Never against the melody, never steeper than the notes, at most 1 sp for two notes.
//! - Ideal stem length (head to the outer edge of the primary beam): 3.25 sp with one beam,
//!   3.5 with two, and with three or more the stack plus 2.25 so the innermost beam never
//!   comes nearer the head than a sixteenth's second beam (Gould, quoted in LilyPond issue
//!   4765). Stems from notes outside the staff pointing into it reach the middle line with the
//!   beam's centre; stems pointing away from the staff are shortened, so the beam of notes
//!   outside the staff stays near them (the amounts: reason open).
//! - Quants: every beam end inside the staff sits on a line, straddles it or hangs from it,
//!   never floats in a space; outside the staff it keeps 0.3 sp of white from the outer line
//!   (Ross, Gould). Applied to every beam of the stack at both ends, not only to the primary
//!   (LilyPond quantises the primary only, issue 6881).
//! - Wedges (Ross): a sloped beam end that is flush with a line on the side the beam moves
//!   away from leaves a thin white wedge at the stem. Rising: no sit at the left end, no hang
//!   at the right end; falling: the reverse. Straddles and horizontal beams have none.
//! - Beam centres are `(2 + line - beam) / 2` apart (0.815 sp in Bravura), so a beam that
//!   hangs from a line puts the second on the next line and the third sitting on the one
//!   after: three beams fill two spaces exactly.
//! - Beamlets are a notehead wide, at most [`BEAMLET_SHARE`] of the distance to the neighbouring
//!   stem.
//!
//! The position is found by a small search over legal end positions near the ideal, scored by
//! stem lengths and slope; it needs microseconds per group.

use super::columns::MeasureColumns;
use crate::font::EngravingDefaults;
use crate::notation::{Dir, Hook, MeasureNotation};
use crate::scene::Rect;

/// One note of a beam group: stem centre x, staff y of the head nearest the beam and of the
/// stem base, and its number of beams.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeamNote {
    pub x: f32,
    pub near_y: f32,
    pub base_y: f32,
    pub count: u8,
}

/// A beam segment by note indices within the group (`first == last` with a hook: beamlet).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Segment {
    pub level: u8,
    pub first: usize,
    pub last: usize,
    pub hook: Option<Hook>,
}

/// The drawn beam: polygons (staff y) and each stem's end.
#[derive(Debug, Clone, PartialEq)]
pub struct BeamLayout {
    pub polygons: Vec<Vec<(f32, f32)>>,
    /// Staff y of each stem's end (on the outer edge of the primary beam).
    pub tips: Vec<f32>,
    /// Outer edge of the primary beam: y = `y0 + slope * (x - x0)`.
    pub x0: f32,
    pub y0: f32,
    pub slope: f32,
}

/// How a beam stands to the staff lines at one end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quant {
    /// Clear of the staff.
    Free,
    /// Centred on a line.
    Straddle,
    /// On a line: the line is flush with the beam's lower edge.
    Sit,
    /// Below a line: the line is flush with the beam's upper edge.
    Hang,
    /// In a space or near an outer line: leaves a sliver of white.
    Sliver,
}

/// White between a beam outside the staff and the outer line, so no sliver shows.
pub const OUTSIDE_CLEARANCE: f32 = 0.3;
/// Free stem (head centre to the innermost beam) never shorter than this: one beam, more.
/// LilyPond's extreme minimum free lengths are 2.0 and 1.25 (`beamed-extreme-minimum-free-lengths`);
/// these are longer so beams stay off the heads.
pub const MIN_FREE: [f32; 2] = [2.25, 1.5];
/// Search weights, per sp squared: stems shorter and longer than ideal (mean over the group),
/// the stem that comes nearest the beam shorter and longer than ideal, and the rise away
/// from the ideal; a sliver at an inner segment end.
const W_SHORT: f32 = 4.0;
const W_LONG: f32 = 2.0;
const W_LEAST_SHORT: f32 = 4.0;
const W_LEAST_LONG: f32 = 3.0;
const W_SLOPE: f32 = 2.0;
const W_SLIVER: f32 = 0.25;
/// A wedge at the third or a deeper beam: three beams fill two spaces as hang, straddle and
/// sit, so a sloped stack of three inside the staff always has one; it costs instead of
/// being forbidden (the primary and the second beam never get one).
const W_DEEP_WEDGE: f32 = 0.3;
/// Largest ideal rise of a beam that most stems extend to the middle line.
const MIDDLE_LINE_RISE: f32 = 0.5;
/// Beams whose wedges are forbidden.
const HARD_WEDGE_LEVELS: u8 = 2;
const EPS: f32 = 1e-3;

/// Distance between beam centres.
pub fn translation(d: &EngravingDefaults) -> f32 {
    let t = d.beam_thickness;
    let gap = ((2.0 + d.staff_line_thickness - t) / 2.0 - t).clamp(0.25, 0.33);
    t + gap
}

/// Rise of the beam (sp, positive = the end is higher) for the outer notes' interval in
/// steps, before the caps.
pub fn ideal_rise(steps: i32) -> f32 {
    let a = steps.unsigned_abs();
    let r = match a {
        0 => 0.0,
        1 => 0.25,
        2 => 0.5,
        3 => 0.75,
        4 | 5 => 1.0,
        6..=13 => 1.25,
        _ => 1.5,
    };
    r * steps.signum() as f32
}

/// Most of the distance to the neighbouring stem that a beamlet takes: two fifths of it stay
/// white, so the beamlet is never read as a beam that reaches that stem.
pub const BEAMLET_SHARE: f32 = 0.6;

/// Ideal stem length (head to the outer beam edge) for a number of beams.
pub fn ideal_length(beams: u8, d: &EngravingDefaults) -> f32 {
    let stack = d.beam_thickness + f32::from(beams.saturating_sub(1)) * translation(d);
    let base: f32 = if beams <= 1 { 3.25 } else { 3.5 };
    base.max(stack + 2.25)
}

/// How much an ideal stem is shortened when it points away from the staff, by beam count (the
/// amounts: reason open).
pub fn shorten(beams: u8) -> f32 {
    if beams <= 1 {
        0.5
    } else {
        0.25
    }
}

/// The relation of a beam whose centre is `c` (sp above the middle line) to a five-line staff.
pub fn quant(c: f32, t: f32, l: f32) -> Quant {
    let edge = 2.0 + l / 2.0 + OUTSIDE_CLEARANCE;
    if c - t / 2.0 >= edge - EPS || c + t / 2.0 <= -edge + EPS {
        return Quant::Free;
    }
    let q = (t - l) / 2.0;
    let line = c.round().clamp(-2.0, 2.0);
    let f = c - line;
    if f.abs() < EPS {
        Quant::Straddle
    } else if (f - q).abs() < EPS {
        Quant::Sit
    } else if (f + q).abs() < EPS {
        Quant::Hang
    } else {
        Quant::Sliver
    }
}

/// Whether a beam end with this quant leaves a wedge: `rise` > 0 for a rising beam.
pub fn wedge(q: Quant, left_end: bool, rise: f32) -> bool {
    if rise.abs() < EPS {
        return false;
    }
    match (rise > 0.0, left_end) {
        (true, true) | (false, false) => q == Quant::Sit,
        (true, false) | (false, true) => q == Quant::Hang,
    }
}

fn horizontal(near: &[f32], dir: Dir) -> bool {
    let n = near.len();
    if n < 2 {
        return true;
    }
    let (a, b) = (near[0], near[n - 1]);
    if (a - b).abs() < 1e-4 {
        return true;
    }
    // y down: for stems up, nearer the beam is a smaller y.
    let toward = |y: f32, than: f32| match dir {
        Dir::Up => y < than - 1e-4,
        Dir::Down => y > than + 1e-4,
    };
    let inner = &near[1..n - 1];
    // Concave: an inner head nearer the beam than both outer heads.
    let nearer_end = if toward(a, b) { a } else { b };
    if inner.iter().any(|&y| toward(y, nearer_end)) {
        return true;
    }
    // An inner head as near as the nearer outer head in a figure that turns back (c g e g).
    let reaches = inner.iter().any(|&y| (y - nearer_end).abs() < 1e-4);
    let rising = near.windows(2).all(|w| w[1] <= w[0] + 1e-4);
    let falling = near.windows(2).all(|w| w[1] >= w[0] - 1e-4);
    if reaches && !rising && !falling {
        return true;
    }
    // A repeated figure: the pattern repeats with a period of 2 or more, at least twice.
    (2..=n / 2).any(|p| n.is_multiple_of(p) && (p..n).all(|i| (near[i] - near[i - p]).abs() < 1e-4))
}

/// Everything the search needs about one group, in sp above the middle line (y up).
struct Problem<'a> {
    notes: &'a [BeamNote],
    segments: &'a [Segment],
    /// +1 when the beam is above the heads (stems up).
    s: f32,
    /// Head nearest the beam, y up.
    head: Vec<f32>,
    /// Share of the span from the first stem.
    frac: Vec<f32>,
    ideal: Vec<f32>,
    min_len: Vec<f32>,
    /// Fraction along the beam and minimum outward location of its centre there.
    obstacles: Vec<(f32, f32)>,
    t: f32,
    tr: f32,
    l: f32,
    quantise: bool,
    flat: bool,
    ideal_rise: f32,
    /// Allowed rise range (sp, y up).
    rise_lo: f32,
    rise_hi: f32,
}

impl Problem<'_> {
    fn stack_ok(&self, c: f32, levels: u8) -> bool {
        !self.quantise || (0..levels).all(|j| quant(self.level_centre(c, j), self.t, self.l) != Quant::Sliver)
    }

    fn level_centre(&self, c: f32, j: u8) -> f32 {
        c - self.s * f32::from(j) * self.tr
    }

    /// Cost of the primary centre line between two ends, or `None` when a rule forbids it.
    fn cost(&self, left: &End, right: &End) -> Option<f32> {
        let (cl, cr) = (left.c, right.c);
        let rise = cr - cl;
        if self.flat {
            if rise.abs() > EPS {
                return None;
            }
        } else if rise < self.rise_lo - EPS || rise > self.rise_hi + EPS {
            return None;
        }
        let n = self.notes.len();
        // Wedges (see [`wedge`]): rising, a sit on the left and a hang on the right.
        let ((left_hard, left_deep), (right_hard, right_deep)) = if rise > EPS {
            (left.sit, right.hang)
        } else if rise < -EPS {
            (left.hang, right.sit)
        } else {
            ((false, 0), (false, 0))
        };
        if left_hard || right_hard {
            return None;
        }
        if self.obstacles.iter().any(|&(f, limit)| self.s * (cl + rise * f) < limit - EPS) {
            return None;
        }
        let (mut short, mut long, mut least) = (0.0, 0.0, f32::INFINITY);
        for i in 0..n {
            let len = self.s * (cl + rise * self.frac[i] - self.head[i]) + self.t / 2.0;
            if len < self.min_len[i] - EPS {
                return None;
            }
            let d = len - self.ideal[i];
            if d < 0.0 {
                short += d * d;
            } else {
                long += d * d;
            }
            least = least.min(d);
        }
        let mut cost = W_SLOPE * (rise - self.ideal_rise).powi(2) + (W_SHORT * short + W_LONG * long) / n as f32;
        cost += if least < 0.0 { W_LEAST_SHORT } else { W_LEAST_LONG } * least * least;
        cost += W_DEEP_WEDGE * f32::from(left_deep + right_deep);
        if self.quantise && rise.abs() > EPS {
            cost += W_SLIVER * self.inner_slivers(cl, rise) as f32;
        }
        Some(cost)
    }

    /// Segment ends at inner stems that leave a sliver against a line.
    fn inner_slivers(&self, cl: f32, rise: f32) -> usize {
        let n = self.notes.len();
        let mut count = 0;
        for seg in self.segments {
            let lvl = seg.level.saturating_sub(1);
            if lvl == 0 {
                continue;
            }
            for i in [seg.first, seg.last] {
                if i == 0 || i + 1 >= n {
                    continue;
                }
                let c = self.level_centre(cl + rise * self.frac[i], lvl);
                if quant(c, self.t, self.l) == Quant::Sliver {
                    count += 1;
                }
            }
        }
        count
    }
}

/// A legal place for one end of the primary beam: its centre, and whether the stack there has
/// a beam sitting on or hanging from a line, among the first [`HARD_WEDGE_LEVELS`] beams and
/// how many deeper.
struct End {
    c: f32,
    sit: (bool, u8),
    hang: (bool, u8),
}

/// Candidate ends of the primary beam: every eighth of a space and, when quantised, every
/// place that puts one of the `levels` beams of the stack on a quant (centre `c - s * j * tr`
/// for beam `j`). Sorted by centre.
fn candidates(lo: f32, hi: f32, p: &Problem, levels: u8) -> Vec<End> {
    let mut v = Vec::new();
    let step = 0.125;
    let mut k = (lo / step).floor() as i32;
    while k as f32 * step <= hi {
        v.push(k as f32 * step);
        k += 1;
    }
    if p.quantise {
        let q = (p.t - p.l) / 2.0;
        for j in 0..levels {
            let shift = p.s * f32::from(j) * p.tr;
            for line in (lo - shift).floor() as i32 - 1..=(hi - shift).ceil() as i32 + 1 {
                for c in [line as f32 - q, line as f32, line as f32 + q] {
                    let c = c + shift;
                    if (lo..=hi).contains(&c) {
                        v.push(c);
                    }
                }
            }
        }
    }
    v.sort_by(f32::total_cmp);
    v.dedup_by(|a, b| (*a - *b).abs() < EPS);
    v.into_iter()
        .filter(|&c| p.stack_ok(c, levels))
        .map(|c| {
            let mut end = End { c, sit: (false, 0), hang: (false, 0) };
            if p.quantise {
                for j in 0..levels {
                    let slot = match quant(p.level_centre(c, j), p.t, p.l) {
                        Quant::Sit => &mut end.sit,
                        Quant::Hang => &mut end.hang,
                        _ => continue,
                    };
                    if j < HARD_WEDGE_LEVELS {
                        slot.0 = true;
                    } else {
                        slot.1 += 1;
                    }
                }
            }
            end
        })
        .collect()
}

/// Lays out a beam group. `scale` is 1 or the grace size; `stem_thickness` already scaled;
/// `head_width` the notehead width for beamlets.
pub fn layout(
    notes: &[BeamNote],
    dir: Dir,
    segments: &[Segment],
    scale: f32,
    stem_thickness: f32,
    head_width: f32,
    d: &EngravingDefaults,
) -> BeamLayout {
    layout_avoiding(notes, dir, segments, scale, stem_thickness, head_width, d, &[])
}

/// Also keep the opposite voice's heads and signs on the inside of the beam.
/// Test candidates during the normal search so quantisation and slope rules still hold.
pub(super) fn layout_avoiding(
    notes: &[BeamNote],
    dir: Dir,
    segments: &[Segment],
    scale: f32,
    stem_thickness: f32,
    head_width: f32,
    d: &EngravingDefaults,
    ink: &[Rect],
) -> BeamLayout {
    let n = notes.len();
    if n == 0 {
        return BeamLayout { polygons: Vec::new(), tips: Vec::new(), x0: 0.0, y0: 0.0, slope: 0.0 };
    }
    let s = if dir == Dir::Up { 1.0 } else { -1.0 };
    let near: Vec<f32> = notes.iter().map(|b| b.near_y).collect();
    let head: Vec<f32> = near.iter().map(|y| 2.0 - y).collect();
    let (x0, x1) = (notes[0].x, notes[n - 1].x);
    let span = (x1 - x0).max(1e-3);
    let grace = scale < 1.0;
    let t = d.beam_thickness * scale;
    let tr = translation(d) * scale;
    let l = d.staff_line_thickness;

    let mut ideal = Vec::with_capacity(n);
    let mut min_len = Vec::with_capacity(n);
    let mut to_middle = 0;
    for (b, &y) in notes.iter().zip(&head) {
        let k = b.count.max(1);
        let stack = t + f32::from(k - 1) * tr;
        let mut len = ideal_length(k, d) * scale;
        let mut least = stack + MIN_FREE[usize::from(k > 1)] * scale;
        // Pointing away from the staff: the head is on the beam's side of the middle line, or
        // on it with the stem up (a middle-line note's own stem points down).
        if s * y > 0.0 || (s > 0.0 && y == 0.0) {
            len -= shorten(k) * scale;
            least -= shorten(k) * scale;
        } else if !grace {
            // Into the staff from outside it: the beam's centre reaches the middle line.
            let reach = -s * y + t / 2.0;
            if reach > len {
                len = reach;
                to_middle += 1;
            }
        }
        ideal.push(len);
        min_len.push(least.min(len));
    }

    let flat = horizontal(&near, dir);
    let musical = head[n - 1] - head[0];
    let steps = (musical * 2.0).round() as i32;
    let cap = if n == 2 { 1.0f32 } else { 2.0 }.min(musical.abs()).min(0.4 * span);
    // A beam held at the middle line by notes outside the staff slants little (Gould).
    let cap = if 2 * to_middle >= n { cap.min(MIDDLE_LINE_RISE) } else { cap };
    let ideal_r = if flat { 0.0 } else { ideal_rise(steps).clamp(-cap, cap) };
    let (rise_lo, rise_hi) = if musical > 0.0 { (0.0, cap) } else { (-cap, 0.0) };
    let frac: Vec<f32> = notes.iter().map(|b| (b.x - x0) / span).collect();
    // A slope never reverses the melody. Of the two ends of the overlap, only
    // the one furthest towards the heads can constrain the beam. Leave a
    // quarter-space between the innermost beam and the other voice's ink.
    let mut obstacles = Vec::new();
    if !ink.is_empty() {
        let stack = t / 2.0 + f32::from(notes.iter().map(|b| b.count).max().unwrap_or(1).saturating_sub(1)) * tr;
        for b in ink {
            let left = b.x0.max(x0 - stem_thickness / 2.0);
            let right = b.x1.min(x1 + stem_thickness / 2.0);
            if left >= right { continue; }
            let x = if s * musical >= 0.0 { left } else { right };
            let y = if s > 0.0 { b.y0 } else { b.y1 };
            obstacles.push(((x - x0) / span, s * (2.0 - y) + stack + 0.25 * scale));
        }
    }
    let mut p = Problem {
        notes,
        segments,
        s,
        head,
        frac,
        ideal,
        min_len,
        obstacles,
        t,
        tr,
        l,
        quantise: !grace,
        flat,
        ideal_rise: ideal_r,
        rise_lo,
        rise_hi,
    };

    // The ideal line: the stem that needs it most gets its ideal length.
    let start = (0..n)
        .map(|i| p.head[i] + s * (p.ideal[i] - t / 2.0) - ideal_r * p.frac[i])
        .fold(if s > 0.0 { f32::NEG_INFINITY } else { f32::INFINITY }, |a, v| if s > 0.0 { a.max(v) } else { a.min(v) });
    // A large crossing can put the first feasible beam outside the ordinary
    // search window. Include that position even for a leap of several octaves.
    let start = p.obstacles.iter().fold(start, |c, &(f, limit)| s * (s * c).max(limit - s * ideal_r * f));
    let first_levels = notes[0].count.max(1);
    let last_levels = notes[n - 1].count.max(1);
    let (lo, hi) = if flat { (0.0, 0.0) } else { (rise_lo, rise_hi) };
    // Near the ideal first; should nothing there be legal, further out and without the
    // minimum stem lengths, so the ends stay legal.
    let mut best: Option<(f32, f32, f32)> = None;
    for (shorter, longer) in [(1.0, 2.5), (1.5, 6.0)] {
        let window = |c: f32| if s > 0.0 { (c - shorter, c + longer) } else { (c - longer, c + shorter) };
        let (llo, lhi) = window(start);
        let (rlo, rhi) = window(start + ideal_r);
        let lefts = candidates(llo, lhi, &p, first_levels);
        let rights = candidates(rlo, rhi, &p, last_levels);
        for left in &lefts {
            let cl = left.c;
            let first = rights.partition_point(|r| r.c < cl + lo - EPS);
            for right in rights[first..].iter().take_while(|r| r.c <= cl + hi + EPS) {
                let cr = right.c;
                // The slope's share alone already loses.
                if best.is_some_and(|b| W_SLOPE * (cr - cl - ideal_r).powi(2) > b.0 + 1e-6) {
                    continue;
                }
                let Some(cost) = p.cost(left, right) else { continue };
                let better = match best {
                    None => true,
                    Some((bc, bl, br)) => {
                        cost < bc - 1e-6
                            || ((cost - bc).abs() <= 1e-6
                                && ((cr - cl - ideal_r).abs(), s * cl) < ((br - bl - ideal_r).abs(), s * bl))
                    }
                };
                if better {
                    best = Some((cost, cl, cr));
                }
            }
        }
        if best.is_some() {
            break;
        }
        p.min_len.iter_mut().for_each(|m| *m = 0.0);
    }
    let (cl, cr) = best.map_or((start, start + ideal_r), |(_, l, r)| (l, r));

    // Staff y (down) of the primary's centre line, and the beams around it.
    let rise = cr - cl;
    let centre = |x: f32| 2.0 - (cl + rise * (x - x0) / span);
    let mut polygons = Vec::new();
    let half = stem_thickness / 2.0;
    for seg in segments {
        let (Some(a), Some(b)) = (notes.get(seg.first), notes.get(seg.last)) else { continue };
        let (xa, xb) = match seg.hook {
            Some(hook) if seg.first == seg.last => {
                let i = seg.first;
                let neighbour = match hook {
                    Hook::Left if i > 0 => (notes[i].x - notes[i - 1].x).abs(),
                    Hook::Right if i + 1 < n => (notes[i + 1].x - notes[i].x).abs(),
                    _ => head_width * 2.0,
                };
                let len = (head_width * 0.9).min(BEAMLET_SHARE * neighbour).max(0.3 * scale);
                match hook {
                    Hook::Left => (notes[i].x - len, notes[i].x + half),
                    Hook::Right => (notes[i].x - half, notes[i].x + len),
                }
            }
            _ => (a.x - half, b.x + half),
        };
        // y down: the stack grows from the outer edge towards the heads.
        let off = f32::from(seg.level.saturating_sub(1)) * tr;
        let outer = |x: f32| centre(x) - s * (t / 2.0) + s * off;
        let inner = |x: f32| outer(x) + s * t;
        polygons.push(vec![(xa, outer(xa)), (xb, outer(xb)), (xb, inner(xb)), (xa, inner(xa))]);
    }
    let tips: Vec<f32> = notes.iter().map(|b| centre(b.x) - s * t / 2.0).collect();
    BeamLayout { polygons, tips, x0, y0: centre(x0) - s * t / 2.0, slope: -rise / span }
}

/// White between a beam that runs between two staves and the bottom line of the upper one.
pub const KNEE_STAFF_WHITE: f32 = 0.8;
/// White between such a beam and ink of the upper staff that is not in the group.
pub const KNEE_INK_WHITE: f32 = 0.4;

/// One note under a beam that runs between two staves, as [`BeamNote`]; `y` is the head
/// nearest the beam in the coordinates of the upper staff.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KneeNote {
    pub x: f32,
    pub y: f32,
    pub count: u8,
    /// The note stands on the lower staff: its stem goes up to the beam.
    pub below: bool,
}

/// Least distance of two neighbouring stems under a beam between the staves, at full size. The
/// stem of a lower note stands at the right of its head and that of the next, upper note at the
/// left of its own, a head's width nearer than their columns: without it the beam of two close
/// notes shrinks to a point. About the distance of the closest notes on one staff.
const KNEE_STEMS: f32 = 2.0;

/// Rods that keep the stems under the beams between the staves of a measure [`KNEE_STEMS`]
/// apart: (column, column, distance of the columns).
pub fn knee_rods(mn: &MeasureNotation, cols: &MeasureColumns) -> Vec<(usize, usize, f32)> {
    let mut rods = Vec::new();
    for (vi, vn) in mn.voices.iter().enumerate() {
        for b in vn.beams.iter().filter(|b| b.knee) {
            let stems: Vec<(usize, f32, f32)> = b.events.iter().filter_map(|&ei| {
                cols.columns.iter().enumerate().find_map(|(ci, c)| {
                    let n = c.notes.iter().find(|n| n.voice == vi && n.event == ei)?;
                    Some((ci, n.stem?.x, n.scale))
                })
            }).collect();
            rods.extend(stems.windows(2).filter(|w| w[0].0 < w[1].0).map(|w| (w[0].0, w[1].0, KNEE_STEMS * w[0].2 + w[0].1 - w[1].1)));
        }
    }
    rods
}

/// The beam of a group with notes on both staves of a piano staff, between the staves (Gould,
/// "Cross-staff beaming"): the notes of the upper staff stem down to it, those of the lower
/// staff up. In the coordinates of the upper staff, and it keeps its place to that staff:
/// `notes` are given with the lower staff at its least distance, and where the staves stand
/// further apart only the stems of the lower notes grow.
///
/// - Height: the middle between the staves, but no stem's free part is shorter than
///   [`MIN_FREE`] (the lower staff moves away where both cannot be had), and the beam stays
///   clear of the upper staff and of `ink`, other things of that staff.
/// - Slope: with the melody where all notes go one way, at most 1 sp; else level.
/// - A second or deeper beam stands on the side of its notes' heads; one over notes of both
///   staves on the side of most of them. Every stem reaches the farthest of its beams.
#[allow(clippy::too_many_arguments)]
pub fn knee(
    notes: &[KneeNote],
    segments: &[Segment],
    scale: f32,
    stem_thickness: f32,
    head_width: f32,
    d: &EngravingDefaults,
    gap: (f32, f32),
    ink: &[Rect],
) -> BeamLayout {
    let (Some(first), Some(last)) = (notes.first(), notes.last()) else {
        return BeamLayout { polygons: Vec::new(), tips: Vec::new(), x0: 0.0, y0: 0.0, slope: 0.0 };
    };
    let (x0, span) = (first.x, (last.x - first.x).max(1e-3));
    let t = d.beam_thickness * scale;
    let tr = translation(d) * scale;
    let one_way = notes.windows(2).all(|w| w[0].y <= w[1].y) || notes.windows(2).all(|w| w[0].y >= w[1].y);
    let steps = ((first.y - last.y) * 2.0).round() as i32;
    let cap = 1.0f32.min(0.15 * span);
    let rise = if one_way { ideal_rise(steps).clamp(-cap, cap) * scale } else { 0.0 };

    // The side of each beam from the primary one: 1 below it, -1 above.
    let mut sides: Vec<f32> = Vec::with_capacity(segments.len());
    for (i, seg) in segments.iter().enumerate() {
        let parent = segments[..i].iter().rposition(|p| p.level > 1 && p.level < seg.level && p.first <= seg.first && seg.last <= p.last);
        sides.push(parent.map_or_else(
            || {
                let members = &notes[seg.first.min(notes.len() - 1)..=seg.last.min(notes.len() - 1)];
                let below = members.iter().filter(|n| n.below).count();
                match (2 * below).cmp(&members.len()) {
                    std::cmp::Ordering::Greater => 1.0,
                    std::cmp::Ordering::Less => -1.0,
                    std::cmp::Ordering::Equal => if members[0].below { 1.0 } else { -1.0 },
                }
            },
            |p| sides[p],
        ));
    }
    let off = |i: usize| sides[i] * f32::from(segments[i].level.saturating_sub(1)) * tr;
    // How far the beams at a note reach above and below the primary beam's centre.
    let reach = |k: usize| {
        let at = segments.iter().enumerate().filter(|(_, s)| s.first <= k && k <= s.last).map(|(i, _)| off(i));
        let (lo, hi) = at.fold((0.0f32, 0.0f32), |(lo, hi), o| (lo.min(o), hi.max(o)));
        (lo - t / 2.0, hi + t / 2.0)
    };
    let tilt = |x: f32| -rise * ((x - x0) / span - 0.5);

    // Bounds of the primary beam's centre at the middle of the group.
    let (mut top, mut bottom) = (f32::NEG_INFINITY, f32::INFINITY);
    let mut above = 0.0f32;
    for (k, n) in notes.iter().enumerate() {
        let free = MIN_FREE[usize::from(n.count > 1)] * scale;
        let (up, down) = reach(k);
        above = above.min(up);
        if n.below {
            bottom = bottom.min(n.y - free - down - tilt(n.x));
        } else {
            top = top.max(n.y + free - up - tilt(n.x));
        }
    }
    top = top.max(gap.0 + KNEE_STAFF_WHITE - above + rise.abs() / 2.0);
    for b in ink {
        let (l, r) = (b.x0.max(x0), b.x1.min(last.x));
        if l < r {
            top = top.max(b.y1 + KNEE_INK_WHITE - above - tilt(l).min(tilt(r)));
        }
    }
    let middle = ((gap.0 + gap.1) / 2.0).min(bottom).max(top);
    let centre = |x: f32| middle + tilt(x);

    let half = stem_thickness / 2.0;
    let mut polygons = Vec::with_capacity(segments.len());
    for (i, seg) in segments.iter().enumerate() {
        let (Some(a), Some(b)) = (notes.get(seg.first), notes.get(seg.last)) else { continue };
        let (xa, xb) = match seg.hook {
            Some(hook) if seg.first == seg.last => {
                let other = match hook {
                    Hook::Left => seg.first.checked_sub(1),
                    Hook::Right => Some(seg.first + 1),
                };
                let neighbour = other.and_then(|j| notes.get(j)).map_or(head_width * 2.0, |n| (n.x - a.x).abs());
                let len = (head_width * 0.9).min(BEAMLET_SHARE * neighbour).max(0.3 * scale);
                match hook {
                    Hook::Left => (a.x - len, a.x + half),
                    Hook::Right => (a.x - half, a.x + len),
                }
            }
            _ => (a.x - half, b.x + half),
        };
        let edge = |x: f32, e: f32| (x, centre(x) + off(i) + e);
        polygons.push(vec![edge(xa, -t / 2.0), edge(xb, -t / 2.0), edge(xb, t / 2.0), edge(xa, t / 2.0)]);
    }
    let tips = notes
        .iter()
        .enumerate()
        .map(|(k, n)| centre(n.x) + if n.below { reach(k).0 } else { reach(k).1 })
        .collect();
    BeamLayout { polygons, tips, x0, y0: centre(x0) - t / 2.0, slope: -rise / span }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d() -> EngravingDefaults {
        EngravingDefaults::default()
    }

    fn group(ys: &[f32], dx: f32, count: u8) -> Vec<BeamNote> {
        ys.iter().enumerate().map(|(i, &y)| BeamNote { x: i as f32 * dx, near_y: y, base_y: y, count }).collect()
    }

    #[test]
    fn translation_fills_two_spaces_with_three_beams() {
        let d = d();
        let tr = translation(&d);
        assert!((tr - 0.815).abs() < 1e-3, "{tr}");
        assert!((2.0 * tr + d.beam_thickness - (2.0 + d.staff_line_thickness)).abs() < 1e-3);
    }

    #[test]
    fn quants_and_wedges() {
        let (t, l) = (0.5, 0.13);
        assert_eq!(quant(0.0, t, l), Quant::Straddle);
        assert_eq!(quant(1.185, t, l), Quant::Sit);
        assert_eq!(quant(0.815, t, l), Quant::Hang);
        assert_eq!(quant(0.5, t, l), Quant::Sliver);
        assert_eq!(quant(2.6, t, l), Quant::Sliver);
        assert_eq!(quant(2.75, t, l), Quant::Free);
        assert!(wedge(Quant::Sit, true, 0.5) && wedge(Quant::Hang, false, 0.5));
        assert!(wedge(Quant::Hang, true, -0.5) && wedge(Quant::Sit, false, -0.5));
        assert!(!wedge(Quant::Straddle, true, 0.5) && !wedge(Quant::Sit, true, 0.0));
    }

    #[test]
    fn rising_group_with_stems_up() {
        // e' f' g' a' (y 3.5 3.0 2.5 2.0) eighths, stems up at x 0 2.5 5 7.5.
        let notes = group(&[3.5, 3.0, 2.5, 2.0], 2.5, 1);
        let seg = [Segment { level: 1, first: 0, last: 3, hook: None }];
        let b = layout(&notes, Dir::Up, &seg, 1.0, 0.12, 1.18, &d());
        let rise = b.tips[0] - b.tips[3];
        assert!(rise > 0.1 && rise <= 1.5 + 1e-4, "{:?}", b.tips);
        // Both ends legal and without wedges.
        let c = |y: f32| 2.0 - y - 0.25;
        let (ql, qr) = (quant(c(b.tips[0]), 0.5, 0.13), quant(c(b.tips[3]), 0.5, 0.13));
        assert!(ql != Quant::Sliver && qr != Quant::Sliver, "{ql:?} {qr:?}");
        assert!(!wedge(ql, true, rise) && !wedge(qr, false, rise));
        // No stem shorter than the minimum.
        let lens: Vec<f32> = notes.iter().zip(&b.tips).map(|(n, t)| n.near_y - t).collect();
        assert!(lens.iter().all(|&l| l >= 0.5 + MIN_FREE[0] - 1e-3), "{lens:?}");
        assert_eq!(b.polygons.len(), 1);
    }

    #[test]
    fn concave_and_repeated_are_flat() {
        assert!(horizontal(&[2.0, 1.0, 2.5], Dir::Up));
        assert!(horizontal(&[2.0, 3.0, 2.0, 3.0], Dir::Up));
        assert!(!horizontal(&[3.5, 3.0, 2.5, 2.0], Dir::Up));
        // c g e g with stems up: the inner g reaches the last g, the figure turns back.
        assert!(horizontal(&[5.0, 3.0, 4.0, 3.0], Dir::Up));
        // c d e e rises and stays: sloped.
        assert!(!horizontal(&[5.0, 4.5, 4.0, 4.0], Dir::Up));
    }

    #[test]
    fn low_notes_reach_the_middle_line() {
        // Two notes far below the staff, stems up: the beam's centre is on the middle line.
        let notes = [
            BeamNote { x: 0.0, near_y: 7.0, base_y: 7.0, count: 1 },
            BeamNote { x: 3.0, near_y: 7.0, base_y: 7.0, count: 1 },
        ];
        let seg = [Segment { level: 1, first: 0, last: 1, hook: None }];
        let b = layout(&notes, Dir::Up, &seg, 1.0, 0.12, 1.18, &d());
        assert!(b.tips.iter().all(|&t| (t + 0.25 - 2.0).abs() < 1e-4), "{:?}", b.tips);
    }

    /// Eighths or shorter between staves whose lines are 5 sp apart (4 to 9).
    fn knee_of(notes: &[(f32, bool)], count: u8, segments: &[Segment], ink: &[Rect]) -> (Vec<KneeNote>, BeamLayout) {
        let notes: Vec<KneeNote> =
            notes.iter().enumerate().map(|(i, &(y, below))| KneeNote { x: 2.5 * i as f32, y, count, below }).collect();
        let b = knee(&notes, segments, 1.0, 0.12, 1.18, &d(), (4.0, 9.0), ink);
        (notes, b)
    }

    #[test]
    fn a_beam_between_the_staves_stands_midway_and_slopes_with_the_melody() {
        // c'' g' on the upper staff, e c on the lower one.
        let seg = [Segment { level: 1, first: 0, last: 3, hook: None }];
        let (notes, b) = knee_of(&[(1.5, false), (3.0, false), (10.0, true), (11.0, true)], 1, &seg, &[]);
        let mid = (b.y0 + b.y0 + b.slope * 7.5) / 2.0 + 0.25;
        assert!((mid - 6.5).abs() < 0.3, "{mid}");
        assert!(b.slope > 0.05 && b.slope * 7.5 <= 1.0 + 1e-4, "{}", b.slope);
        for (n, tip) in notes.iter().zip(&b.tips) {
            let free = (n.y - tip).abs() - 0.5;
            assert!(free >= MIN_FREE[0] - 1e-3, "{n:?} {tip}");
            assert_eq!(n.below, *tip < n.y);
        }
        // To and fro: level.
        let (_, b) = knee_of(&[(1.5, false), (10.0, true), (1.5, false), (11.0, true)], 1, &seg, &[]);
        assert_eq!(b.slope, 0.0);
    }

    #[test]
    fn a_beam_between_the_staves_clears_low_heads_and_other_ink_of_the_upper_staff() {
        let seg = [Segment { level: 1, first: 0, last: 1, hook: None }];
        // c' under the upper staff.
        let (notes, b) = knee_of(&[(5.0, false), (10.0, true)], 1, &seg, &[]);
        assert!(b.tips[0] - 0.5 - notes[0].y >= MIN_FREE[0] - 1e-3, "{:?}", b.tips);
        let ink = Rect::new(1.0, 5.0, 2.0, 7.5);
        let (_, b) = knee_of(&[(1.5, false), (10.0, true)], 1, &seg, &[ink]);
        // The upper edge over the ink; the beam slopes and may start higher beside it.
        let (l, r) = (b.polygons[0][0], b.polygons[0][1]);
        let at = |x: f32| l.1 + (r.1 - l.1) * (x - l.0) / (r.0 - l.0);
        let top = at(ink.x0).min(at(ink.x1));
        assert!(top >= ink.y1 + KNEE_INK_WHITE - 1e-3, "{top}");
    }

    #[test]
    fn second_beams_stand_on_the_side_of_their_heads_and_stems_reach_them() {
        let seg = [
            Segment { level: 1, first: 0, last: 3, hook: None },
            Segment { level: 2, first: 0, last: 1, hook: None },
            Segment { level: 2, first: 2, last: 3, hook: None },
        ];
        let (_, b) = knee_of(&[(1.5, false), (3.0, false), (10.0, true), (11.0, true)], 2, &seg, &[]);
        let y = |i: usize, x: f32| {
            let p = &b.polygons[i];
            p[0].1 + (p[1].1 - p[0].1) * (x - p[0].0) / (p[1].0 - p[0].0)
        };
        assert!(y(1, 1.0) < y(0, 1.0) - 0.5 && y(2, 6.0) > y(0, 6.0) + 0.5);
        // One beam for all four: every stem crosses to its far edge.
        let both = [seg[0], Segment { level: 2, first: 0, last: 3, hook: None }];
        let (notes, b) = knee_of(&[(1.5, false), (3.0, false), (10.0, true), (11.0, true)], 2, &both, &[]);
        for (n, tip) in notes.iter().zip(&b.tips) {
            let edges: Vec<f32> = b.polygons.iter().flat_map(|p| {
                let at = |a: (f32, f32), c: (f32, f32)| a.1 + (c.1 - a.1) * (n.x - a.0) / (c.0 - a.0);
                [at(p[0], p[1]), at(p[3], p[2])]
            }).collect();
            let far = edges.iter().copied().fold(if n.below { f32::INFINITY } else { f32::NEG_INFINITY }, if n.below { f32::min } else { f32::max });
            assert!((far - tip).abs() < 0.02, "{n:?} {tip} {edges:?}");
        }
    }
}
