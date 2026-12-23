//! Tuplet numbers and brackets on the beam or stem side.
//!
//! Rules (Gould, "Tuplets"):
//! - Side and bracket come from the notation ([`crate::notation::TupletNotation`]): the voice's
//!   side, else the stem side; no bracket when one beam holds exactly the tuplet's notes.
//! - Beamed, no bracket: the number is centred on the beam (between the outer stems) and sits
//!   [`BEAM_GAP`] outside it, following the beam's height where the number stands, so every
//!   beamed tuplet number keeps the same distance from its beam; under a steep beam its nearer
//!   corner keeps [`BEAM_CORNER_GAP`]. At a beam between the staves of a piano staff it stands
//!   on the side where no stem is in its way; a bracket over notes of both staves stands outside
//!   them, above or below, by the staff of the voice.
//! - Bracket: from the left edge of the first note to the right edge of the last, hooks of
//!   [`HOOK`] towards the notes, the number centred in a gap of the line. The line follows the
//!   outer notes' contour (parallel to a beam under it, half as steep over loose notes:
//!   [`LOOSE_SLOPE`]; at most [`MAX_SLOPE`]), horizontal when an inner note sticks out
//!   (a concave figure), and keeps [`BRACKET_GAP`] of white between the hook ends and the notes,
//!   stems, beams, flags and dots under it. Brackets stay outside the staff ([`STAFF_PAD`]),
//!   where their lines cannot be taken for staff lines; numbers by a beam may stand inside it.
//! - Thickness `tupletBracketThickness` from the font; the number in the text font, italic, at
//!   [`NUMBER_SIZE`], lighter than the SMuFL digits, which look like time-signature digits.
//! - Placement reads the notes, stems, beams, ties and accidentals only, never slurs: the
//!   slurs are drawn first and make room for the numbers and brackets ([`obstacles`]), so a
//!   number stays at its beam under a slur.
//! - Nested tuplets are placed inside out. The outer bracket clears the inner numbers and
//!   brackets.

use std::collections::HashMap;

use crate::dump::item_bounds;
use crate::font::Font;
use crate::notation::Dir;
use crate::scene::{Addr, EventPart, Item, Rect, Role, Shape, TextAnchor, TextStyle};
use crate::text;

use super::view::{PlacedNote, SystemView};

/// Size (sp per em) of the italic tuplet number: two steps below the text size,
/// 2.2 * 2^(-2/6), LilyPond's default (`TupletNumber.font-size` -2).
pub const NUMBER_SIZE: f32 = 1.746;
/// White between a beam and the number beside it, at the number's centre; under a steep beam
/// the nearer corner of the number keeps at least [`BEAM_CORNER_GAP`] (reason open).
pub const BEAM_GAP: f32 = 0.52;
pub const BEAM_CORNER_GAP: f32 = 0.4;
/// White between a number and other ink.
pub const INK_GAP: f32 = 0.3;
/// Hook length (Gould: short hooks).
pub const HOOK: f32 = 0.6;
/// White between a hook's end and the notes under the bracket.
pub const BRACKET_GAP: f32 = 0.35;
/// Gap in the bracket line on each side of the number's ink (reason open).
pub const NUMBER_PAD: f32 = 0.5;
/// Steepest bracket, sp per sp (beams of three notes are rarely steeper than this).
pub const MAX_SLOPE: f32 = 0.25;
/// Share of the notes' slope a bracket over unbeamed notes takes.
pub const LOOSE_SLOPE: f32 = 0.5;
/// White between a bracket (hooks and number included) and the outer staff line (LilyPond's
/// `TupletBracket.staff-padding`).
pub const STAFF_PAD: f32 = 0.25;
/// A note sticking out of the line through the outer notes by more than this makes the
/// bracket horizontal.
pub const CONCAVE: f32 = 0.25;
const LINE_HALF: f32 = 0.065;

/// A placed tuplet: the number and an optional bracket, staff coordinates.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    pub staff: usize,
    /// The first note of the tuplet.
    pub element: Option<u32>,
    /// The `\tuplet` (its first event's `/tuplet`, `/tuplet.1`, …).
    pub addr: Addr,
    /// The number as text: its digits, the start of its run and its baseline.
    pub text: String,
    pub x: f32,
    pub y: f32,
    /// Ink box of the number.
    pub number: Rect,
    pub bracket: Option<Bracket>,
}

/// A bracket line from (x0, y0) to (x1, y1) with a gap from `gap.0` to `gap.1` (x) for the
/// number and hooks of signed length `hook` (y) at both ends.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bracket {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
    pub gap: (f32, f32),
    pub hook: f32,
}

impl Bracket {
    pub fn y_at(&self, x: f32) -> f32 {
        if (self.x1 - self.x0).abs() < 1e-6 {
            return self.y0;
        }
        self.y0 + (self.y1 - self.y0) * (x - self.x0) / (self.x1 - self.x0)
    }

    /// Box of the line and the hooks.
    pub fn bounds(&self, thickness: f32) -> Rect {
        let h = thickness / 2.0;
        Rect::new(self.x0 - h, self.y0.min(self.y1).min(self.y0 + self.hook).min(self.y1 + self.hook) - h,
            self.x1 + h, self.y0.max(self.y1).max(self.y0 + self.hook).max(self.y1 + self.hook) + h)
    }
}

/// Items to add to the system, each with its staff set, in staff coordinates.
pub fn draw(view: &SystemView) -> Vec<Item> {
    let t = view.ctx.font.defaults().tuplet_bracket_thickness;
    let mut out = Vec::new();
    for p in place(view) {
        let staff = Some(p.staff as u16);
        let shape = Shape::Text { text: p.text.clone(), x: p.x, y: p.y, size: NUMBER_SIZE, style: TextStyle::Italic, anchor: TextAnchor::Start };
        out.push(Item { shape, role: Role::Tuplet, element: p.element, staff, addr: p.addr });
        if let Some(b) = p.bracket {
            let h = t / 2.0;
            let line = |x0: f32, x1: f32| Shape::Line { x0, y0: b.y_at(x0), x1, y1: b.y_at(x1), width: t };
            // The line reaches over the hooks by half its thickness, the hooks start half a
            // thickness beyond the line: the corners are closed.
            for shape in [
                line(b.x0 - h, b.gap.0),
                line(b.gap.1, b.x1 + h),
                Shape::Line { x0: b.x0, y0: b.y0 - b.hook.signum() * h, x1: b.x0, y1: b.y0 + b.hook, width: t },
                Shape::Line { x0: b.x1, y0: b.y1 - b.hook.signum() * h, x1: b.x1, y1: b.y1 + b.hook, width: t },
            ] {
                out.push(Item { shape, role: Role::Tuplet, element: p.element, staff, addr: p.addr });
            }
        }
    }
    out
}

/// Boxes of every tuplet number and bracket of the system, per staff, for the slurs to clear.
pub fn obstacles(view: &SystemView) -> Vec<(usize, Rect)> {
    let t = view.ctx.font.defaults().tuplet_bracket_thickness;
    let mut out = Vec::new();
    for p in place(view) {
        out.push((p.staff, p.number));
        if let Some(b) = p.bracket {
            out.push((p.staff, b.bounds(t)));
        }
    }
    out
}

/// Ink of one staff the tuplets must clear.
#[derive(Clone)]
struct Ink {
    b: Rect,
    role: Role,
    element: Option<u32>,
    polygon: Option<Vec<(f32, f32)>>,
}

/// Where every tuplet of the system goes.
pub fn place(view: &SystemView) -> Vec<Placed> {
    let ctx = view.ctx;
    let font = ctx.font;
    let mut out = Vec::new();
    let mut ink: Option<Vec<Vec<Ink>>> = None;
    let mut stems: HashMap<u32, (f32, f32, f32)> = HashMap::new();
    for mp in view.measures {
        let k = mp.measure;
        let (Some(m), Some(mn)) = (ctx.piece.measures.get(k), ctx.notated.measures.get(k)) else { continue };
        for (vi, vm) in m.voices.iter().enumerate() {
            let Some(vn) = mn.voices.get(vi) else { continue };
            // The front records spans in preorder, including nested groups with exactly
            // equal endpoints. Reversing it places every descendant before its parent.
            let mut placed: Vec<(usize, Placed)> = Vec::new();
            for (j, span) in vm.tuplets.iter().enumerate().rev() {
                let Some(tn) = vn.tuplets.get(j) else { continue };
                let members: Vec<&PlacedNote> = (span.first..=span.last)
                    .filter(|&e| vm.events.get(e).is_some_and(|ev| ev.grace.is_none()))
                    .filter_map(|e| view.note(k, vi, e))
                    .collect();
                if members.is_empty() {
                    continue;
                }
                let ink = ink.get_or_insert_with(|| collect_ink(view, font, &mut stems));
                let staves = || members.iter().map(|n| n.staff);
                let (upper, lower) = (staves().min().unwrap_or(0), staves().max().unwrap_or(0));
                let across = upper != lower;
                // The beam that holds the notes of both staves, and the staff it is drawn with.
                let beam = vn.beams.iter().find(|b| across && !tn.bracket && b.events.contains(&span.first));
                let side = match beam {
                    Some(b) if b.knee => knee_side(&members, upper).unwrap_or(tn.side),
                    None if across => if ctx.piece.voices.get(vm.voice).is_some_and(|v| v.staff == lower) { Dir::Down } else { Dir::Up },
                    _ => tn.side,
                };
                let staff = match beam {
                    Some(b) if b.knee || b.dir == Dir::Up => upper,
                    Some(_) => lower,
                    None if across => if side == Dir::Up { upper } else { lower },
                    None => upper,
                };
                let Some(base_ink) = ink.get(staff) else { continue };
                let descendants: Vec<&Placed> = placed.iter().filter_map(|(inner, p)| {
                    let child = &vm.tuplets[*inner];
                    (p.staff == staff && span.first <= child.first && child.last <= span.last).then_some(p)
                }).collect();
                let nested = !descendants.is_empty();
                let mut nested_ink;
                let list = if nested {
                    nested_ink = base_ink.clone();
                    for p in descendants {
                        nested_ink.push(Ink { b: p.number, role: Role::Tuplet, element: None, polygon: None });
                        if let Some(b) = p.bracket {
                            nested_ink.push(Ink {
                                b: b.bounds(font.defaults().tuplet_bracket_thickness),
                                role: Role::Tuplet, element: None, polygon: None,
                            });
                        }
                    }
                    nested_ink.sort_by(|a, b| a.b.x0.total_cmp(&b.b.x0));
                    &nested_ink
                } else {
                    base_ink
                };
                // Even with equal spans on one beam, an outer bracket makes the two
                // grouping levels distinguishable and gives their numbers separate lanes.
                let bracket_needed = tn.bracket || nested;
                let s = if side == Dir::Up { -1.0 } else { 1.0 };
                let label = tn.number.to_string();
                let Some(ink) = text::extent(&label, NUMBER_SIZE, TextStyle::Italic).ink else { continue };
                let (nw, nh, nbx0, nyc) = (ink.x1 - ink.x0, ink.y1 - ink.y0, ink.x0, (ink.y0 + ink.y1) / 2.0);
                let tip = |n: &PlacedNote| -> Option<(f32, f32)> {
                    let st = n.note.stem?;
                    let (x, top, bottom) = n.element.and_then(|e| stems.get(&e).copied()).unwrap_or((n.x + st.x, st.tip_y.min(st.base_y), st.tip_y.max(st.base_y)));
                    Some((x, if st.dir == Dir::Up { top } else { bottom }))
                };
                let beam_side = members.iter().all(|n| n.note.beam.is_some() && n.note.stem.is_some_and(|st| st.dir == tn.side));
                let cross_beam = beam.filter(|_| !bracket_needed).and_then(|b| {
                    let x = |n: &PlacedNote| n.note.stem.map(|st| n.x + st.x);
                    let x = (x(members[0])? + x(members[members.len() - 1])?) / 2.0;
                    // The beam's edge over the number's width, whichever of its lines is outermost.
                    let addr = ctx.event_addr(k, vi, b.events[0], EventPart::Beam);
                    let edges = view.drawn_with(staff, Role::Beam).filter(|it| it.addr == addr).filter_map(|it| match &it.shape {
                        Shape::Polygon { points } => [x - nw / 2.0, x, x + nw / 2.0].into_iter().filter_map(|x| edge_at(points, x, s)).reduce(|a, b| if s < 0.0 { a.min(b) } else { a.max(b) }),
                        _ => None,
                    });
                    let y = edges.reduce(|a, b| if s < 0.0 { a.min(b) } else { a.max(b) })?;
                    Some((x, y + s * (BEAM_CORNER_GAP + nh / 2.0)))
                });
                let (cx, cy, bracket) = if let Some((x, y)) = cross_beam {
                    (x, y, None)
                } else if !bracket_needed && beam_side && !across && members.len() >= 2 {
                    let (Some(a), Some(b)) = (tip(members[0]), tip(members[members.len() - 1])) else { continue };
                    let x = (a.0 + b.0) / 2.0;
                    let beam_y = if (b.0 - a.0).abs() < 1e-4 { a.1 } else { a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0) };
                    let mut cy = beam_y + s * (BEAM_GAP + nh / 2.0);
                    // Anything else in the number's way pushes it outwards; a beam only within
                    // the number's own width, where a steep beam comes nearer at one corner.
                    let others = outer_points(list, x - nw / 2.0 - INK_GAP, x + nw / 2.0 + INK_GAP, s, &[]).into_iter().filter(|p| p.2 != Role::Beam);
                    let beams = outer_points(list, x - nw / 2.0, x + nw / 2.0, s, &[]).into_iter().filter(|p| p.2 == Role::Beam);
                    for p in others.chain(beams) {
                        let gap = if p.2 == Role::Beam { BEAM_CORNER_GAP } else { INK_GAP };
                        let need = p.1 + s * (gap + nh / 2.0);
                        if s * (need - cy) > 0.0 {
                            cy = need;
                        }
                    }
                    (x, cy, None)
                } else {
                    let b = bracket_line(list, &members, s, nw, nh);
                    let x = (b.x0 + b.x1) / 2.0;
                    let y = b.y_at(x);
                    // A beamed tuplet whose beam is on the other side gets its number alone.
                    (x, y, bracket_needed.then_some(b))
                };
                let left = cx - nw / 2.0 - nbx0;
                let base = cy - nyc;
                let number = Rect::new(cx - nw / 2.0, cy - nh / 2.0, cx + nw / 2.0, cy + nh / 2.0);
                let bracket = bracket.map(|mut b| {
                    b.gap = (cx - nw / 2.0 - NUMBER_PAD, cx + nw / 2.0 + NUMBER_PAD);
                    b
                });
                let level = vm.tuplets[..j].iter().filter(|t| t.first == span.first).count() as u16;
                let addr = ctx.event_addr(k, vi, span.first, EventPart::Tuplet(level));
                placed.push((j, Placed { staff, element: members[0].element, addr, text: label, x: left, y: base, number, bracket }));
            }
            placed.sort_by_key(|(j, _)| *j);
            out.extend(placed.into_iter().map(|(_, p)| p));
        }
    }
    out
}

/// The side of a beam between the staves on which its middle is free: away from the stem nearest
/// to the middle, whose note is above the beam (on staff `upper`) or below it. Where the nearest
/// stems of the two sides are about as near, the side whose head leaves more room to the beam.
fn knee_side(members: &[&PlacedNote], upper: usize) -> Option<Dir> {
    let stem = |n: &PlacedNote| n.note.stem.map(|st| n.x + st.x);
    let middle = (stem(members.first()?)? + stem(members.last()?)?) / 2.0;
    // How far the nearest stem of a side is, and the steps from its head to the staff's edge
    // towards the beam.
    let nearest = |above: bool| {
        members
            .iter()
            .filter(|n| (n.staff == upper) == above)
            .filter_map(|n| {
                let heads = n.note.heads.iter().map(|h| if above { h.pos + 4 } else { 4 - h.pos });
                Some(((stem(n)? - middle).abs(), heads.min()?))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
    };
    let (above, below) = (nearest(true)?, nearest(false)?);
    let below_free = if (above.0 - below.0).abs() < 0.5 { below.1 >= above.1 } else { below.0 > above.0 };
    Some(if below_free { Dir::Down } else { Dir::Up })
}

fn collect_ink(view: &SystemView, font: &Font, stems: &mut HashMap<u32, (f32, f32, f32)>) -> Vec<Vec<Ink>> {
    let mut ink = Vec::with_capacity(view.drawn.len());
    for items in view.drawn {
        let mut list = Vec::new();
        for it in items {
            if matches!(it.role, Role::StaffLine | Role::BarLine | Role::Slur | Role::Text | Role::Tuplet) {
                continue;
            }
            if let (Role::Stem, Some(e), Shape::Line { x0, y0, y1, .. }) = (it.role, it.element, &it.shape) {
                stems.insert(e, (*x0, y0.min(*y1), y0.max(*y1)));
            }
            let polygon = match &it.shape {
                Shape::Polygon { points } => Some(points.clone()),
                _ => None,
            };
            list.push(Ink { b: item_bounds(&it.shape, font), role: it.role, element: it.element, polygon });
        }
        list.sort_by(|a, b| a.b.x0.total_cmp(&b.b.x0));
        ink.push(list);
    }
    ink
}

/// Outer edges (`s` = -1: tops) of the ink between x0 and x1: (x, y, role, element), two
/// points per item (beams at their exact edge).
fn outer_points(list: &[Ink], x0: f32, x1: f32, s: f32, only: &[u32]) -> Vec<(f32, f32, Role, Option<u32>)> {
    let mut out = Vec::new();
    for ink in list {
        if ink.b.x0 > x1 {
            break;
        }
        if ink.b.x1 < x0 || (!only.is_empty() && !ink.element.is_some_and(|e| only.contains(&e))) {
            continue;
        }
        let (a, b) = (ink.b.x0.max(x0), ink.b.x1.min(x1));
        match &ink.polygon {
            Some(poly) => {
                for x in [a, b] {
                    if let Some(y) = edge_at(poly, x, s) {
                        out.push((x, y, ink.role, ink.element));
                    }
                }
            }
            None => {
                let y = if s < 0.0 { ink.b.y0 } else { ink.b.y1 };
                out.push((a, y, ink.role, ink.element));
                out.push((b, y, ink.role, ink.element));
            }
        }
    }
    out
}

/// Outer edge (`s` = -1: top) of a convex polygon at x.
fn edge_at(poly: &[(f32, f32)], x: f32, s: f32) -> Option<f32> {
    let n = poly.len();
    let mut best: Option<f32> = None;
    for i in 0..n {
        let (p, q) = (poly[i], poly[(i + 1) % n]);
        let (lo, hi) = if p.0 <= q.0 { (p, q) } else { (q, p) };
        if x < lo.0 - 1e-4 || x > hi.0 + 1e-4 {
            continue;
        }
        let y = if hi.0 - lo.0 < 1e-6 { if s < 0.0 { lo.1.min(hi.1) } else { lo.1.max(hi.1) } } else { lo.1 + (hi.1 - lo.1) * (x - lo.0) / (hi.0 - lo.0) };
        best = Some(best.map_or(y, |b| if s < 0.0 { b.min(y) } else { b.max(y) }));
    }
    best
}

/// The bracket line over (or under) the members, with the number of width `nw` and height
/// `nh` centred on it.
fn bracket_line(list: &[Ink], members: &[&PlacedNote], s: f32, nw: f32, nh: f32) -> Bracket {
    // Horizontal extent: the outer notes' heads, rests and stems.
    let extent = |n: &PlacedNote| -> (f32, f32) {
        let mut lo = f32::INFINITY;
        let mut hi = f32::NEG_INFINITY;
        for h in &n.note.heads {
            lo = lo.min(n.x + h.x);
            hi = hi.max(n.x + h.x + h.width);
        }
        if let Some(st) = &n.note.stem {
            lo = lo.min(n.x + st.x - st.thickness / 2.0);
            hi = hi.max(n.x + st.x + st.thickness / 2.0);
        }
        for ink in list.iter().filter(|i| i.role == Role::Rest && i.element.is_some() && i.element == n.element) {
            lo = lo.min(ink.b.x0);
            hi = hi.max(ink.b.x1);
        }
        if !lo.is_finite() {
            (n.x, n.x + 1.0)
        } else {
            (lo, hi)
        }
    };
    let first = members[0];
    let last = members[members.len() - 1];
    let x0 = extent(first).0;
    let x1 = extent(last).1.max(x0 + nw + 2.0 * NUMBER_PAD + 0.5);
    // Outer extreme of each member (its own heads, stems, flags, rests, dots).
    let extreme = |n: &PlacedNote| -> Option<(f32, f32)> {
        let e = n.element?;
        let (a, b) = extent(n);
        let pts = outer_points(list, a - 1.0, b + 1.0, s, &[e]);
        let y = pts.iter().map(|p| p.1).fold(None, |m: Option<f32>, y| Some(m.map_or(y, |m| if s < 0.0 { m.min(y) } else { m.max(y) })))?;
        Some(((a + b) / 2.0, y))
    };
    let ends = (extreme(first), extreme(last));
    // Over a beam the bracket runs parallel to it; over flags, stems and heads it only hints
    // at the notes' direction, so a bracket over loose notes stays calm.
    let on_beam = members.iter().all(|n| n.note.beam.is_some() && n.note.stem.is_some_and(|st| (st.dir == Dir::Up) == (s < 0.0)));
    let damp = if on_beam { 1.0 } else { LOOSE_SLOPE };
    let mut slope = match ends {
        (Some(a), Some(b)) if (b.0 - a.0).abs() > 1e-3 => (damp * (b.1 - a.1) / (b.0 - a.0)).clamp(-MAX_SLOPE, MAX_SLOPE),
        _ => 0.0,
    };
    if let (Some(a), Some(b)) = ends {
        let line = |x: f32| a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0).max(1e-3);
        let concave = members.iter().skip(1).take(members.len().saturating_sub(2))
            .filter_map(|n| extreme(n))
            .any(|(x, y)| s * (y - line(x)) > CONCAVE);
        if concave {
            slope = 0.0;
        }
    }
    // Offset: every ink point under the bracket keeps its white from the hooks' ends and the
    // number; the bracket stays outside the staff. A sloped bracket that the staff pushes out
    // no longer follows its notes, so it becomes horizontal.
    let dist = (HOOK + BRACKET_GAP).max(nh / 2.0 + INK_GAP);
    let points = outer_points(list, x0, x1, s, &[]);
    let offset = |slope: f32| -> (f32, bool) {
        let base = |x: f32| slope * (x - x0);
        let mut off = f32::NAN;
        for &(x, y, _, _) in &points {
            // line(x) = base(x) + off must satisfy s * (line - y) >= dist.
            let need = y + s * dist - base(x);
            if off.is_nan() || s * (need - off) > 0.0 {
                off = need;
            }
        }
        if off.is_nan() {
            off = if s < 0.0 { -1.0 } else { 5.0 };
        }
        let edge = if s < 0.0 { -LINE_HALF } else { 4.0 + LINE_HALF };
        let inner = HOOK.max(nh / 2.0) + STAFF_PAD;
        let mut pushed = false;
        for x in [x0, x1, (x0 + x1) / 2.0] {
            let need = edge + s * inner - base(x);
            if s * (need - off) > 1e-4 {
                off = need;
                pushed = true;
            }
        }
        (off, pushed)
    };
    let (mut off, pushed) = offset(slope);
    if pushed && slope != 0.0 {
        slope = 0.0;
        off = offset(0.0).0;
    }
    let base = |x: f32| slope * (x - x0);
    Bracket { x0, y0: base(x0) + off, x1, y1: base(x1) + off, gap: (x0, x0), hook: -s * HOOK }
}
