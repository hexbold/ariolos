//! Slurs from one staff of a piano staff to the other (after a `\change Staff`).
//!
//! The staves get their distance last, so such a slur is fitted when they have it
//! ([`CrossSlur::path`]), by the same rules as any other. Until then its parts in each staff stand
//! in for it ([`CrossSlur::parts`]): the marks of its notes keep clear of them.
//!
//! - It begins and ends as a slur within one staff does; at a stem that reaches a beam between
//!   the staves, past the beam.
//! - It clears the notes it covers. Other ink of the staff it leaves on its outer side (the upper
//!   staff for a slur above) stands in its way only as far as its own notes there go; past them it
//!   is on its way to the other staff.
//! - The slur a grace note implies reaches a main note on the other staff at the side it comes
//!   from.

use super::*;
use crate::layout::system::MIN_STAFF_DISTANCE;

/// How far past its last note on the outer staff the slur still clears that staff's ink.
const REACH: f32 = 1.5;
/// Steps of the outline that stands in for the slur.
const STEPS: usize = 32;
/// How far outside its staff a part of the slur still counts as in it.
const PART_PAD: f32 = 0.5;

/// The end of a stem that reaches the other staff's side.
#[derive(Debug, Clone, Copy)]
pub(in crate::layout) struct LongStem {
    pub element: u32,
    pub x: f32,
    /// The tip, in the coordinates of the staff it goes with.
    pub tip: f32,
    /// That is the lower staff.
    pub lower: bool,
}

/// A point of the slur's surroundings: in the coordinates of the lower staff or of the upper one.
type On<T> = (T, bool);

#[derive(Debug, Clone)]
pub(in crate::layout) struct CrossSlur {
    pub upper: usize,
    pub lower: usize,
    /// The slur's item with an empty path.
    pub item: Item,
    a: On<EndSpec>,
    b: On<EndSpec>,
    s: f32,
    pts: Vec<On<Pt>>,
    ratio: f32,
    d: EngravingDefaults,
}

impl CrossSlur {
    fn curve(&self, distance: f32) -> Curve {
        let down = |lower: bool| if lower { distance } else { 0.0 };
        let end = |(e, lower): On<EndSpec>| EndSpec { y: e.y + down(lower), ..e };
        let pts: Vec<Pt> = self.pts.iter().map(|&(p, lower)| Pt { y: p.y + down(lower), ..p }).collect();
        fit_ratio(end(self.a), end(self.b), self.s, &pts, &self.d, self.ratio)
    }

    /// Its outline in the coordinates of the upper staff, for staves `distance` apart.
    pub fn path(&self, distance: f32) -> Vec<PathCmd> {
        self.curve(distance).path(&self.d)
    }

    /// What of it lies in either staff, each part in the coordinates of its staff, for staves
    /// [`MIN_STAFF_DISTANCE`] apart.
    pub fn parts(&self) -> Vec<Item> {
        let cv = self.curve(MIN_STAFF_DISTANCE);
        let (_, half) = thickness(&self.d);
        let mut out = Vec::new();
        for (staff, top) in [(self.upper, 0.0), (self.lower, MIN_STAFF_DISTANCE)] {
            let inside = |y: f32| if staff == self.upper { y < 4.0 + PART_PAD } else { y > top - PART_PAD };
            let points: Vec<(f32, f32)> = (0..=STEPS).map(|k| cv.at(k as f32 / STEPS as f32)).collect();
            for run in points.split(|p| !inside(p.1)).filter(|r| r.len() > 1) {
                let edge = |h: f32| run.iter().map(move |&(x, y)| (x, y - top + h));
                let outline: Vec<(f32, f32)> = edge(-half).chain(edge(half).rev()).collect();
                let mut cmds = vec![PathCmd::Move(outline[0].0, outline[0].1)];
                cmds.extend(outline[1..].iter().map(|&(x, y)| PathCmd::Line(x, y)));
                cmds.push(PathCmd::Close);
                out.push(Item { shape: Shape::Path { cmds }, staff: Some(staff as u16), ..self.item.clone() });
            }
        }
        out
    }
}

/// The staves of the slur's notes, top one first, if it has notes on two.
pub(super) fn staves(piece: &Piece, events: &[EvRef]) -> Option<(usize, usize)> {
    let of = |r: &EvRef| {
        let vm = &piece.measures[r.measure].voices[r.voice];
        let e = &vm.events[r.event];
        (!matches!(e.kind, EventKind::Spacer)).then(|| piece.staff_of(vm.voice, e))
    };
    let (lo, hi) = events.iter().filter_map(of).fold((usize::MAX, 0), |(lo, hi), s| (lo.min(s), hi.max(s)));
    (lo < hi).then_some((lo, hi))
}

/// The slurs of the system that go from one staff to the other, ordinary ones first. `stems` are
/// the stems that reach from one staff to the other's side.
pub(in crate::layout) fn draw(view: &SystemView, stems: &[LongStem]) -> Vec<CrossSlur> {
    let ctx = view.ctx;
    let all = collect_range(ctx.piece, ctx.notated, view.first, view.last);
    let cross: Vec<(&Slur, (usize, usize))> = all.iter().filter_map(|s| Some((s, s.cross?))).collect();
    if cross.is_empty() {
        return Vec::new();
    }
    let shown: Vec<usize> = cross.iter().flat_map(|(_, (u, l))| [*u, *l]).collect();
    let mut geo = Geometry::new(view, &shown);
    let slurs: Vec<Item> = view.drawn.iter().flatten().filter(|it| it.role == Role::Slur).cloned().collect();
    let mut out: Vec<CrossSlur> = Vec::new();
    for phrasing in [false, true] {
        if phrasing {
            geo.add_slurs(&slurs);
        }
        let inner = out.clone();
        for &(slur, (upper, lower)) in cross.iter().filter(|(s, _)| s.phrasing == phrasing) {
            let same = |o: &Slur| o.phrasing == phrasing && o.dir == slur.dir;
            let meet = (all.iter().any(|o| same(o) && o.end == slur.start), all.iter().any(|o| same(o) && o.start == slur.end));
            out.extend(place(view, &geo, stems, slur, (upper, lower), meet, &inner));
        }
    }
    out
}

fn place(
    view: &SystemView,
    geo: &Geometry,
    stems: &[LongStem],
    slur: &Slur,
    (upper, lower): (usize, usize),
    (meet_start, meet_end): (bool, bool),
    inner: &[CrossSlur],
) -> Option<CrossSlur> {
    let ctx = view.ctx;
    let d = ctx.font.defaults();
    let s = if slur.dir == Dir::Up { -1.0 } else { 1.0 };
    let half = d.slur_endpoint_thickness / 2.0;
    let placed: Vec<&PlacedNote> = slur.events.iter().filter_map(|r| geo.note(*r)).collect();
    let outside = |r: &EvRef| r.measure < view.first || r.measure > view.last;
    let is_lower = |r: &EvRef| {
        let vm = &ctx.piece.measures[r.measure].voices[r.voice];
        ctx.piece.staff_of(vm.voice, &vm.events[r.event]) == lower
    };

    // Where the slur touches a note, clear of the ties there; `step` moves it aside for the
    // slur it meets.
    let at_note = |n: &PlacedNote, step: f32, main: bool| -> On<EndSpec> {
        let on_lower = n.staff == lower;
        if main {
            // The side of the main note that faces the grace notes' staff.
            let (x, y) = geo.attachment(n, if on_lower { -1.0 } else { 1.0 }, true);
            return (EndSpec { x, y, note: true, tie: false, marks: false }, on_lower);
        }
        let towards = n.note.stem.is_some_and(|st| (st.dir == Dir::Up) == (s < 0.0));
        if let Some(st) = stems.iter().find(|st| towards && Some(st.element) == n.element) {
            let y = st.tip + s * STEM_GAP * n.note.scale;
            return (EndSpec { x: st.x + step, y, note: true, tie: false, marks: false }, st.lower);
        }
        let (x, y) = geo.attachment(n, s, false);
        let (tx, y, tie) = geo.clear_tie(n.staff, x, y, s, half);
        (EndSpec { x: if tie { tx } else { x + step }, y, note: true, tie, marks: false }, on_lower)
    };
    // The open end of a slur broken at the line's edge: at the height its nearest note here
    // gives, else its nearest on the other line.
    let open = |x: f32, near: Option<&&PlacedNote>, far: Option<&EvRef>| -> On<EndSpec> {
        let (y, on_lower) = match (near, far) {
            (Some(n), _) => {
                let (e, on_lower) = at_note(n, 0.0, false);
                (e.y, on_lower)
            }
            (None, Some(r)) => (estimate(view, *r, s).unwrap_or(if s < 0.0 { -1.5 } else { 5.5 }), is_lower(r)),
            (None, None) => (if s < 0.0 { -1.5 } else { 5.5 }, s > 0.0),
        };
        let (y, tie) = geo.clear_open(if on_lower { lower } else { upper }, x, y, s, half);
        (EndSpec { x, y, note: false, tie, marks: false }, on_lower)
    };
    let start = (!outside(&slur.start)).then(|| geo.note(slur.start)).flatten();
    let end = (!outside(&slur.end)).then(|| geo.note(slur.end)).flatten();
    let mut a = match start {
        Some(n) => at_note(n, if meet_start { MEET_SHIFT } else { 0.0 }, false),
        None => {
            let x = if outside(&slur.start) { view.line_start } else { spacer_x(view, slur.start)? };
            open(x, placed.first(), slur.events.iter().rev().find(|r| r.measure < view.first))
        }
    };
    let mut b = match end {
        Some(n) => at_note(n, if meet_end { -MEET_SHIFT } else { 0.0 }, slur.grace),
        None => {
            let x = if outside(&slur.end) { view.line_end } else { spacer_x(view, slur.end)? };
            open(x, placed.last(), slur.events.iter().find(|r| r.measure > view.last))
        }
    };
    if b.0.x - a.0.x < 0.6 {
        let m = (a.0.x + b.0.x) / 2.0;
        a.0.x = m - 0.3;
        b.0.x = m + 0.3;
    }

    let own: HashSet<u32> = placed.iter().filter_map(|n| n.element).collect();
    let skip: Vec<u32> = [start, end].iter().flatten().filter_map(|n| n.element).collect();
    let mut pts: Vec<On<Pt>> = Vec::new();
    for (staff, on_lower) in [(upper, false), (lower, true)] {
        let outer = on_lower == (s > 0.0);
        // How far the slur's notes go on this staff, with the open ends.
        let xs = || {
            let ends = [&a, &b].into_iter().filter(|(e, l)| !e.note && *l == on_lower).map(|(e, _)| e.x);
            placed.iter().filter(|n| n.staff == staff).map(|n| n.x).chain(ends)
        };
        let (from, to) = (xs().fold(f32::MAX, f32::min) - REACH, xs().fold(f32::MIN, f32::max) + REACH);
        let list = geo.ink.get(staff).into_iter().flatten().filter(|ink| {
            if slur.grace {
                // It comes down to its main note, or up to it, from the grace notes' side.
                return ink.element.is_some_and(|e| own.contains(&e) && Some(e) != end.and_then(|n| n.element));
            }
            !outer || ink.element.is_some_and(|e| own.contains(&e)) || (ink.b.x1 >= from && ink.b.x0 <= to)
        });
        pts.extend(obstacles_in(list, a.0.x, b.0.x, s, &skip).into_iter().map(|p| (p, on_lower)));
    }
    if slur.phrasing {
        for o in inner.iter().filter(|o| (o.upper, o.lower) == (upper, lower) && o.s == s) {
            // The inner slur moves with the staves as its ends do: its points go with the nearer.
            let cv = o.curve(MIN_STAFF_DISTANCE);
            for k in 0..=STEPS {
                let t = k as f32 / STEPS as f32;
                let (x, y) = cv.at(t);
                let on_lower = if t < 0.5 { o.a.1 } else { o.b.1 };
                let y = if on_lower { y - MIN_STAFF_DISTANCE } else { y };
                pts.push((Pt { x, y: y + s * half, c: PHRASING_WHITE + half, lift: false }, on_lower));
            }
            for (me, it) in [(&mut a, o.a), (&mut b, o.b)] {
                if (me.0.x - it.0.x).abs() < END_SKIP + MEET_SHIFT && me.1 == it.1 {
                    let y = it.0.y + s * (PHRASING_WHITE + 2.0 * half);
                    if s * (y - me.0.y) > 0.0 {
                        me.0 = EndSpec { y, tie: true, ..me.0 };
                    }
                }
            }
        }
        for me in [&mut a, &mut b] {
            let (y, moved) = geo.clear_slurs(if me.1 { lower } else { upper }, me.0.x, me.0.y, s, half);
            me.0 = EndSpec { y, tie: me.0.tie | moved, ..me.0 };
        }
    }
    let item = Item { shape: Shape::Path { cmds: Vec::new() }, staff: Some(upper as u16), ..item_of(view, slur, Vec::new()) };
    let ratio = if slur.phrasing { PHRASING_RATIO } else { RATIO };
    Some(CrossSlur { upper, lower, item, a, b, s, pts, ratio, d: d.clone() })
}
