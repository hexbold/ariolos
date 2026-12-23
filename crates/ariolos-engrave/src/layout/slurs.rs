//! Slurs: endpoints at heads or stems, a curve fitted around the notes between, broken slurs at
//! line ends.
//!
//! Rules (Gould, "Slurs"; Ross):
//! - Matching ([`collect`]): ordinary `( … )` and phrasing `\( … \)` pair independently,
//!   in source order per stream and `<< \\ >>`
//!   branch; an event that ends one slur and starts another ends first. `\acciaccatura` and
//!   `\appoggiatura` add a slur from the first grace note to the note after their block (the commands'
//!   meaning in LilyPond's notation).
//! - Direction: an explicit side on the opening mark wins; otherwise [`direction`] takes
//!   a voice of several to its side (voice one above, voice
//!   two below). In a single voice the slur goes opposite the stems when all stems agree and
//!   above when they are mixed; stemless notes count with the stem they would have. A grace
//!   slur in a single voice goes below, under the up-stemmed grace notes, opposite their stems
//!   as any slur.
//! - Ends: at the outer notehead when the stem points away from the slur ([`HEAD_GAP`] from
//!   the head's centre, centred on the head), past the stem end when the stem points towards it
//!   ([`STEM_GAP`]; on a beamed note the tip is the beam's outer edge); a grace slur ends at the
//!   main note's head. Where one slur ends and the next starts, the two ends step apart
//!   ([`MEET_SHIFT`]); a slur end at a tied note steps away from the tie's end and outside it
//!   ([`TIE_NEAR`]): the two ends' centres keep [`TIE_END_GAP`], and such an end is never
//!   moved back towards its note for a staff line. On a note that one tie enters and another
//!   leaves it takes no step along x and stands outside both. A broken slur's open end stands
//!   outside a tie broken with it at the same line end, the two ends' centres [`TIE_END_GAP`]
//!   apart.
//! - Marks: the marks of an end note stand outside the slur, over its end. Where the slur
//!   leaves the note so steeply that they would stand more than [`MARK_PUSH`] from their place
//!   (above its hump), the end stands beyond them instead and they stay at the note
//!   (ornaments and fermatas only from [`ORNAMENT_PUSH`] on). The same holds for
//!   the end at the note of a piece broken at a line end.
//! - Shape: a cubic Bezier over the chord between the ends with two free heights `h1`, `h2`:
//!   `y(t) = chord(t) + h1·3t(1-t)² + h2·3t²(1-t)` (where LilyPond uses a symmetric arc). The
//!   natural shape stands square on the chord, so a slur over a
//!   slanted chord has the arch of a level one, turned with it: over a steep chord the control
//!   points lean back towards the lower end. Whatever the
//!   chord, the curve leaves its first note and reaches its last turning towards it
//!   ([`TURN`]), so it never runs into the higher note still rising. The heights are the
//!   least change from the natural height ([`natural_height`] of the chord's length) and from
//!   each other that keeps every obstacle clear: heads, stems,
//!   beams, flags, accidentals, dots, ties, ledger lines and tuplet numbers between the ends,
//!   each with its own white ([`clearance`]; accidentals the heads' 0.3). Beams, ties and
//!   accidentals count by their outlines (a flat's bowl stands lower than its stem, a sharp's
//!   strokes are slanted), the rest by their boxes; an accidental right next to an end at a
//!   note counts by its box, so the slur passes over the whole sign ([`Pt::lift`]) instead of
//!   dropping into the notch before its head; the end moves out
//!   for it by at most [`END_LIFT_MAX`], so a sign a leap away never takes the end off its
//!   note. Past such a sign the curve climbs steeply: it is level with the sign's corner
//!   [`CORNER_REACH`] before it, and a start right beside the sign steps back along x
//!   ([`SIGN_ASIDE`]), so the slur never runs along the sign's stem. Each obstacle is a
//!   constraint linear in `(h1, h2)`; the quadratic programme is solved by a convex line
//!   search ([`solve`]).
//! - Ends leave their notes only when that buys a much better curve: candidates step outwards
//!   ([`OFFSETS`]), scored by how far the ends moved plus how far the shape is from natural;
//!   the end cost dominates, so a slur over a leap leans towards the high note and keeps its
//!   ends at their notes (LilyPond lifts both ends of a symmetric arc instead). Control points
//!   nearer an end ([`STEEP`]) let a slur rise steeply over a leap right after its start.
//! - With the ends chosen, the heights are fitted once more with a stronger weight against
//!   lopsided shapes ([`BALANCE_MU`]): an obstacle that needs only a moderate lift (a stem
//!   near one end) gets a full, even arc instead of a ramp with a shoulder (Gould: a slur is
//!   an even curve). The leaning fit stays where the balanced one would rise beyond
//!   [`BALANCE_CAP`] times the natural height, as over a leap. Of a round and a flat-topped
//!   balanced arc ([`FLAT_SHARE`]) the lower is taken, so a lift near one end does not dome
//!   the whole slur.
//! - Staff lines: an end inside the staff keeps [`END_LINE_WHITE`] from the lines, and the
//!   middle of the curve does not run along a line ([`APEX_LINE_WHITE`]); both move outwards.
//! - Filled crescent: `slurEndpointThickness` at the ends, `slurMidpointThickness` in the
//!   middle (font defaults), offset along the normals of the end tangents.
//! - Across a line break: one piece per system, to [`SystemView::line_end`] and from
//!   [`SystemView::line_start`], in the slur's direction; the open end starts at the height the
//!   nearest note of the slur in that system would give it.

use std::collections::{HashMap, HashSet};

use crate::dump::item_bounds;
use crate::font::EngravingDefaults;
use crate::ir::{EventKind, GraceKind, Mark, Piece, Side};
use crate::notation::{self, Dir, Notated};
use crate::scene::{Addr, EventPart, Item, PathCmd, Rect, Role, Shape, Target};

use super::marks;
use super::staff_y;
use super::tuplets;
use super::view::{PlacedNote, SystemView};

/// Slurs from one staff to the other.
pub(super) mod cross;

/// Centre of a slur end from the centre of the notehead it starts or ends at. LilyPond leaves
/// half a space of white (its ends measured 1.04 sp from the centre); these sit closer, with
/// 0.3 sp of white (Gould: slurs as close to the heads as possible).
pub const HEAD_GAP: f32 = 0.85;
/// Centre of a slur end past the stem end (or the beam's outer edge) it starts at: 0.25 sp of
/// white, close to the tip as the ends at heads are ([`HEAD_GAP`]).
pub const STEM_GAP: f32 = 0.3;
/// A grace slur that meets its main note on the stem side ends this far before the stem and
/// this far from the head's centre (beside the head rather than over it).
pub const GRACE_STEM_GAP: f32 = 0.25;
pub const GRACE_BESIDE: f32 = 0.45;
/// Centre of a slur end past a rest's outer edge.
pub const REST_GAP: f32 = 0.35;
/// Where one slur ends and the next starts on the same note, each end moves this far aside
/// (Gould: the two slurs must not touch).
pub const MEET_SHIFT: f32 = 0.3;
/// A tie that ends or starts at a slur's end note on the slur's side moves the slur's end
/// [`MEET_SHIFT`] away from it and keeps [`TIE_WHITE`] between the slur's end and the tie's
/// outer edge, so the two curves never run into one line (Gould: the tie lies inside the
/// slur and the two do not touch). "At the note": the tie's end lies within [`TIE_NEAR`].
pub const TIE_NEAR: f32 = 1.2;
pub const TIE_WHITE: f32 = 0.2;
/// Least distance between the centre of a slur's end and the centre of the end of such a tie.
/// The slur's end moves outwards for it and never back towards its note for a staff line.
pub const TIE_END_GAP: f32 = 0.55;
/// How far a tie end may stand on the far side of its note's column (the slur end's x) and
/// still count as that note's: with a tie into the note and one out of it, the slur's end
/// takes no step along x.
pub const TIE_BESIDE: f32 = 0.2;
/// Natural height of the control polygon over a width `w` ([`super::levelling_height`]): it
/// grows by [`RATIO`] per sp at first and levels off at [`HEIGHT_LIMIT`], so short slurs are
/// round and long ones stay flat. The visible apex of a symmetric slur is 3/4 of it. In this
/// form the two values follow LilyPond's default Slur height curve (an arctangent with
/// `height-limit` 2.0 and `ratio` 0.25) within 0.1 sp for slurs up to 64 sp wide.
pub const HEIGHT_LIMIT: f32 = 1.8;
pub const RATIO: f32 = 0.3;
/// A phrasing slur has the same thickness and limiting height, with an arch a quarter fuller,
/// so it starts apart from a slur over the same notes. This follows LilyPond's default
/// PhrasingSlur curve (`ratio` 0.333) within 0.1 sp up to 48 sp wide.
pub const PHRASING_RATIO: f32 = 0.375;
/// White between a phrasing slur and the ordinary slurs it contains.
pub const PHRASING_WHITE: f32 = 0.25;
/// Least control height, so a squeezed slur still curves.
pub const MIN_HEIGHT: f32 = 0.15;
/// Golden-section steps of [`solve`]: the bracket shrinks to 1e-4 of its width.
const GOLDEN_STEPS: usize = 20;
/// Largest control height the fit looks at.
pub const MAX_HEIGHT: f32 = 24.0;
/// Cost of the shape ([`shape_cost`]): each sp a control height rises above natural costs 1
/// (linear, so an obstacle near one end raises that side alone and the slur hugs it), plus
/// `MU·(h1-h2)²` against lopsided slurs (equal heights for an obstacle in the middle) and
/// `EPS·(h-h0)²` for a unique optimum.
pub const MU: f32 = 0.03;
pub const EPS: f32 = 0.02;
/// Outward steps of an end tried by the fit (sp).
pub const OFFSETS: [f32; 7] = [0.0, 0.25, 0.5, 1.0, 1.5, 2.0, 3.0];
/// Cost of moving an end outwards, per sp and per sp squared, against the shape cost (the root
/// of the fit's objective, in sp). An open end at a line break costs half.
pub const END_COST: f32 = 2.5;
pub const END_COST_SQ: f32 = 1.0;
/// Control points at this share of the width from the ends: round for short slurs, flatter
/// tops for long ones.
pub const SHAPE_SHORT: f32 = 0.3;
pub const SHAPE_LONG: f32 = 0.2;
/// Least slope (rise per run) with which a slur leaves its first note and reaches its last.
pub const TURN: f32 = 0.15;
/// The least control share left at an end after the shares lean back over a steep chord.
pub const MIN_SHARE: f32 = 0.05;
/// Control point share at an end that has to rise steeply over a leap, and its cost.
pub const STEEP: f32 = 0.1;
pub const STEEP_COST: f32 = 1.5;
/// Weight against lopsided slurs once the ends are fixed, used while the balanced heights stay
/// under [`BALANCE_CAP`] times the natural height (beyond, the slur leans over a leap).
pub const BALANCE_MU: f32 = 0.3;
pub const BALANCE_CAP: f32 = 2.5;
/// Control share of the flat-topped shape a lifted slur takes when it stands lower than the
/// round arc by at least [`FLAT_GAIN`] (sp): a slur lifted over an accidental or a stem near
/// one end then rises at its ends and runs level instead of doming to twice the height the
/// obstacle needs (round arcs bulged 2.0 and 2.35 sp over two such obstacles).
pub const FLAT_SHARE: f32 = 0.12;
pub const FLAT_GAIN: f32 = 0.1;
/// Obstacles this near an end (in x) belong to the end note, which the end already clears.
pub const END_SKIP: f32 = 0.3;
/// An accidental within [`END_ZONE`] of an end (in x) that stands so far out that the slur would
/// have to leave its note steeper than [`END_RISE`] (rise per run) to clear it (`c''8( ef''8`:
/// the flat's stem reaches 1.9 sp over its head, 0.8 sp after the slur's start) moves the end
/// out as far as that needs: no Bezier of this family climbs two spaces within
/// one and then flattens, so the alternative is an arc towering over the whole slur (Gould:
/// the slur clears the accidental; LilyPond runs through the flat). Notes, however near, are
/// left to the fit, which leans the slur towards the high note of a leap.
pub const END_ZONE: f32 = 2.5;
pub const END_RISE: f32 = 1.0;
/// The farthest an accidental moves an end out. The sign of a note a leap away (`c''8( bf''8`,
/// a low chord slurred to a higher one with a flat) stands spaces beyond the end's own note:
/// following it all the way, the end would leave its note and the slur shrink to a cap over
/// the sign.
/// Beyond this the sign is an obstacle like the high note itself, cleared by the curve.
pub const END_LIFT_MAX: f32 = 0.9;
/// A slur that climbs past the side of a sign its end cannot move out over
/// ([`END_LIFT_MAX`]) is level with the sign's corner this far before it. The white over
/// the sign is measured straight up, so a steep curve would pass the corner at a fraction
/// of that white, along the sign's stem.
pub const CORNER_REACH: f32 = 0.35;
/// The sign's ink this near its edge gives the corner's height.
pub const CORNER_EDGE: f32 = 0.15;
/// A sign of the next note right beside a slur's start that stands farther out than the end
/// may move ([`END_LIFT_MAX`]): the start steps back along x until the sign is [`SIGN_ASIDE`]
/// away, by at most [`SIGN_ASIDE_MAX`] (it stays over its note's head), so the curve has
/// room to rise before the sign.
pub const SIGN_ASIDE: f32 = 1.1;
pub const SIGN_ASIDE_MAX: f32 = 0.4;
/// A slur pushes the marks of its end note (accent, fingering) outwards, over its end. Where
/// it would push the nearest of them more than [`MARK_PUSH`] from its place at the note (it
/// leaves the note steeply, over a leap; measured as the marks stage measures it,
/// `marks::slur_push`), its end stands [`MARK_GAP`] beyond them instead: an accent 6 sp over
/// its note, above the slur's hump, reads as the next note's. The end goes no farther than
/// [`MARK_REACH`] off its note: the marks of a tall stack beyond that stay outside the slur.
/// [`MARK_COLUMN`]: half the width in which a mark may stand, for a first look before the
/// marks are placed ([`MARK_STEPS`] along the curve).
pub const MARK_PUSH: f32 = 1.9;
/// [`MARK_PUSH`] for an ornament or a fermata, which otherwise stand outside every slur.
pub const ORNAMENT_PUSH: f32 = 3.0;
/// [`MARK_REACH`] for the end beyond an ornament or a fermata, which are taller.
pub const ORNAMENT_REACH: f32 = 4.5;
pub const MARK_GAP: f32 = 0.3;
pub const MARK_REACH: f32 = 3.2;
pub const MARK_COLUMN: f32 = 1.0;
const MARK_STEPS: usize = 12;
/// White between a slur and the side of its own end note's head.
pub const OWN_HEAD_WHITE: f32 = 0.2;
/// White between a slur end inside the staff and the nearest staff line, and between the
/// slur's thick middle and a line it would otherwise run along, so the curve never merges
/// with a line; the amount equals LilyPond's slur default `gap-to-staffline-outside`.
pub const END_LINE_WHITE: f32 = 0.1;
/// Farthest an end moves towards its note to get off a line (it keeps 0.15 sp of white).
pub const END_LINE_INWARD: f32 = 0.15;
pub const APEX_LINE_WHITE: f32 = 0.1;
/// Half a staff line (Bravura 0.13).
const LINE_HALF: f32 = 0.065;

/// White between the slur's inner edge and an obstacle, so the slur never seems to touch it.
/// Accidentals keep the heads' white, measured from their outlines: with less, a
/// slur over a flat or sharp looks as if it touched it (the eye reads the sign with its head).
/// The heads' white equals LilyPond's slur default `free-head-distance`.
pub fn clearance(role: Role) -> f32 {
    match role {
        Role::NoteHead | Role::Accidental => 0.3,
        Role::Stem | Role::Beam | Role::Flag | Role::Rest => 0.25,
        _ => 0.2,
    }
}

/// An event in the piece: measure, index into [`crate::ir::Measure::voices`], event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EvRef {
    pub measure: usize,
    pub voice: usize,
    pub event: usize,
}

/// One slur of the piece.
#[derive(Debug, Clone, PartialEq)]
pub struct Slur {
    pub start: EvRef,
    pub end: EvRef,
    /// The events of its stream and branch from start to end, including marked spacers.
    pub events: Vec<EvRef>,
    pub dir: Dir,
    pub staff: usize,
    /// The two staves its notes stand on, upper first, where they are not all on `staff`: drawn
    /// by [`cross`].
    pub cross: Option<(usize, usize)>,
    /// Implied by `\acciaccatura` or `\appoggiatura`: the end sits at the following note's head.
    pub grace: bool,
    /// The independent outer \( … \) spanner, drawn after ordinary slurs.
    pub phrasing: bool,
}

/// Every slur of the piece: written ones in the order their ends are read, then grace slurs.
pub fn collect(piece: &Piece, notated: &Notated) -> Vec<Slur> {
    collect_range(piece, notated, 0, usize::MAX)
}

struct OpenSlur {
    // Stream, branch, phrasing kind.
    key: (usize, u8, bool),
    start: EvRef,
    events: Vec<EvRef>,
}

/// The slurs that touch measures `first..=last` (see [`collect`]). The scan stops after `last`
/// once no slur is open, and only slurs that reach the range are built.
pub fn collect_range(piece: &Piece, notated: &Notated, first: usize, last: usize) -> Vec<Slur> {
    let n = piece.measures.len().min(notated.measures.len());
    let mut out = Vec::new();
    // Open slurs: (stream, branch, kind), start, events. The two kinds pair independently.
    let mut open: Vec<OpenSlur> = Vec::new();
    for mi in 0..n {
        if mi > last && open.is_empty() {
            break;
        }
        for (vi, vm) in piece.measures[mi].voices.iter().enumerate() {
            let pv = vm.voice;
            if open.is_empty()
                && (mi > last || !vm.events.iter().any(|e| e.marks.iter().any(|m| start_side(m, false).or_else(|| start_side(m, true)).is_some())))
            {
                continue;
            }
            for (ei, e) in vm.events.iter().enumerate() {
                if matches!(e.kind, EventKind::Spacer) && !e.marks.iter().any(|m|
                    matches!(m, Mark::SlurStart { .. } | Mark::SlurEnd | Mark::PhrasingStart { .. } | Mark::PhrasingEnd)) {
                    continue;
                }
                let me = EvRef { measure: mi, voice: vi, event: ei };
                for phrasing in [false, true] {
                    let key = (pv, e.sub, phrasing);
                    if let Some(o) = open.iter_mut().find(|o| o.key == key) {
                        o.events.push(me);
                    }
                    if e.marks.contains(&end_mark(phrasing)) {
                        // A branch can close the stream's slur, but never one of the other kind.
                        let found = open.iter().position(|o| o.key == key)
                            .or_else(|| open.iter().position(|o| o.key.0 == pv && o.key.2 == phrasing));
                        if let Some(k) = found {
                            let OpenSlur { start, mut events, .. } = open.remove(k);
                            if events.last() != Some(&me) {
                                events.push(me);
                            }
                            if start != me && mi >= first {
                                out.push(make(piece, notated, start, me, events, false, phrasing));
                            }
                        }
                    }
                    if mi <= last && e.marks.iter().any(|m| start_side(m, phrasing).is_some())
                        && !open.iter().any(|o| o.key == key)
                    {
                        open.push(OpenSlur { key, start: me, events: vec![me] });
                    }
                }
            }
        }
    }
    out.extend(grace_slurs(piece, notated, first, last.min(n.saturating_sub(1))));
    out
}

/// A written slur: (voice, its start as (measure, measure voice, event), the measure of its end;
/// `None` for a slur never closed, which is not drawn).
pub type SlurPair = (usize, (usize, usize, usize), Option<usize>);

/// Every written slur as [`collect_range`] pairs it (including spacers, in source order, an end
/// before a start on one event, a branch closing what the stream opened or the reverse).
pub fn pairs(piece: &Piece) -> Vec<SlurPair> {
    let mut open: Vec<Vec<((u8, bool), usize)>> = vec![Vec::new(); piece.voices.len()];
    let mut out: Vec<SlurPair> = Vec::new();
    for (k, m) in piece.measures.iter().enumerate() {
        for (vi, vm) in m.voices.iter().enumerate() {
            let Some(open) = open.get_mut(vm.voice) else { continue };
            for (ei, e) in vm.events.iter().enumerate() {
                for phrasing in [false, true] {
                    let key = (e.sub, phrasing);
                    if e.marks.contains(&end_mark(phrasing)) {
                        if let Some(i) = open.iter().position(|o| o.0 == key)
                            .or_else(|| open.iter().position(|o| o.0.1 == phrasing))
                        {
                            out[open.remove(i).1].2 = Some(k);
                        }
                    }
                    if e.marks.iter().any(|m| start_side(m, phrasing).is_some()) && !open.iter().any(|o| o.0 == key) {
                        open.push((key, out.len()));
                        out.push((vm.voice, (k, vi, ei), None));
                    }
                }
            }
        }
    }
    out
}

fn start_side(mark: &Mark, phrasing: bool) -> Option<Side> {
    match (phrasing, mark) {
        (false, Mark::SlurStart { side }) | (true, Mark::PhrasingStart { side }) => Some(*side),
        _ => None,
    }
}

fn end_mark(phrasing: bool) -> Mark {
    if phrasing { Mark::PhrasingEnd } else { Mark::SlurEnd }
}

fn make(piece: &Piece, notated: &Notated, start: EvRef, end: EvRef, events: Vec<EvRef>, grace: bool, phrasing: bool) -> Slur {
    let pv = piece.measures[start.measure].voices[start.voice].voice;
    let cross = cross::staves(piece, &events);
    let on_notes = events.iter().map(|r| &piece.measures[r.measure].voices[r.voice].events[r.event]).find(|e| !matches!(e.kind, EventKind::Spacer));
    let staff = on_notes.map_or_else(|| piece.voices.get(pv).map_or(0, |v| v.staff), |e| piece.staff_of(pv, e));
    let forced = (!grace).then(|| piece.measures[start.measure].voices[start.voice].events[start.event]
        .marks.iter().find_map(|m| start_side(m, phrasing))).flatten();
    let dir = match forced {
        Some(Side::Above) => Dir::Up,
        Some(Side::Below) => Dir::Down,
        _ => direction(piece, notated, &events, grace),
    };
    Slur { start, end, events, dir, staff, cross, grace, phrasing }
}

/// The slurs `\acciaccatura` and `\appoggiatura` imply: from the first grace note of a group
/// to the first following event in its branch, including the first note of another grace
/// block. Command boundaries matter even between two blocks of the same kind.
fn grace_slurs(piece: &Piece, notated: &Notated, first: usize, last: usize) -> Vec<Slur> {
    let mut out = Vec::new();
    for mi in first..=last {
        let Some(m) = piece.measures.get(mi) else { break };
        for (vi, vm) in m.voices.iter().enumerate() {
            let evs = &vm.events;
            for group in &vm.grace_groups {
                let Some(start) = evs.get(group.first) else { continue };
                if !matches!(start.grace, Some(GraceKind::Acciaccatura | GraceKind::Appoggiatura))
                    || matches!(start.kind, EventKind::Spacer)
                {
                    continue;
                }
                let Some(end) = (group.last + 1..evs.len()).find(|&i| evs[i].sub == start.sub) else { continue };
                if matches!(evs[end].kind, EventKind::Spacer) {
                    continue;
                }
                let events: Vec<_> = (group.first..=end)
                    .filter(|&i| evs[i].sub == start.sub && !matches!(evs[i].kind, EventKind::Spacer))
                    .map(|event| EvRef { measure: mi, voice: vi, event })
                    .collect();
                let end = EvRef { measure: mi, voice: vi, event: end };
                out.push(make(piece, notated, events[0], end, events, true, false));
            }
        }
    }
    out
}

/// Direction of a slur over `events` (see the module documentation).
pub fn direction(piece: &Piece, notated: &Notated, events: &[EvRef], grace: bool) -> Dir {
    let note = |r: &EvRef| notated.measures.get(r.measure).and_then(|m| m.voices.get(r.voice)).and_then(|v| v.events.get(r.event));
    if let Some(d) = events.iter().filter_map(note).find_map(|e| e.voice_dir) {
        return d;
    }
    if grace {
        return Dir::Down;
    }
    let is_grace = |r: &&EvRef| piece.measures[r.measure].voices[r.voice].events[r.event].grace.is_some();
    let main: Vec<&EvRef> = events.iter().filter(|r| !is_grace(r)).collect();
    let list: Vec<&EvRef> = if main.is_empty() { events.iter().collect() } else { main };
    let (mut up, mut down) = (0, 0);
    for r in list {
        let Some(en) = note(r) else { continue };
        let notation::Item::Chord(heads) = &en.item else { continue };
        if heads.is_empty() {
            continue;
        }
        let stem = en.stem.unwrap_or_else(|| {
            // The stem a stemless note would have: away from its farthest head.
            let top = heads.iter().map(|h| h.pos).max().unwrap_or(0);
            let bottom = heads.iter().map(|h| h.pos).min().unwrap_or(0);
            if top.max(0) >= (-bottom).max(0) {
                Dir::Down
            } else {
                Dir::Up
            }
        });
        match stem {
            Dir::Up => up += 1,
            Dir::Down => down += 1,
        }
    }
    if up > 0 && down == 0 {
        Dir::Down
    } else {
        Dir::Up
    }
}

// ------------------------------------------------------------------------------------------
// Drawing
// ------------------------------------------------------------------------------------------

/// Items to add to the system, each with its staff set, in staff coordinates.
pub fn draw(view: &SystemView) -> Vec<Item> {
    let ctx = view.ctx;
    let slurs = collect_range(ctx.piece, ctx.notated, view.first, view.last);
    let slurs: Vec<&Slur> = slurs.iter().collect();
    if slurs.is_empty() {
        return Vec::new();
    }
    let staves: Vec<usize> = slurs.iter().map(|s| s.staff).collect();
    let mut geo = Geometry::new(view, &staves);
    let d = ctx.font.defaults();
    let inner = inner_curves(view, &geo, &slurs, d);
    let mut out = Vec::new();
    for phrasing in [false, true] {
        for slur in slurs.iter().filter(|slur| slur.phrasing == phrasing && slur.cross.is_none()) {
            let up = slur.dir == Dir::Up;
            // Another slur ends where this one starts, or starts where it ends, on the same side.
            let meet_start = slurs.iter().any(|o| o.phrasing == phrasing && o.end == slur.start && (o.dir == Dir::Up) == up);
            let meet_end = slurs.iter().any(|o| o.phrasing == phrasing && o.start == slur.end && (o.dir == Dir::Up) == up);
            let Some(curve) = inner.get(&(slur.start, slur.phrasing)).copied()
                .or_else(|| place(view, &geo, slur, meet_start, meet_end, d)) else { continue };
            out.push(item_of(view, slur, curve.path(d)));
        }
        if !phrasing && slurs.iter().any(|s| s.phrasing) {
            // A phrasing slur clears every ordinary curve, including its endpoints.
            geo.add_slurs(&out);
        }
    }
    out
}

/// The drawn item of a slur, on the slur's staff.
fn item_of(view: &SystemView, slur: &Slur, cmds: Vec<PathCmd>) -> Item {
    let ctx = view.ctx;
    let a = slur.start;
    let element = ctx.elements.get(a.measure).and_then(|m| m.get(a.voice)).and_then(|v| v.get(a.event)).copied().flatten();
    // A written slur is its `(` on the first note; the slur a grace note implies is derived
    // from that note.
    let addr = if slur.grace {
        Addr { derived: true, ..ctx.event_addr(a.measure, a.voice, a.event, EventPart::Whole) }
    } else {
        ctx.mark_addr(a.measure, a.voice, a.event, |m| start_side(m, slur.phrasing).is_some())
    };
    Item { shape: Shape::Path { cmds }, role: Role::Slur, element, staff: Some(slur.staff as u16), addr }
}

/// What the slurs need from the drawn system: notes by event, stem ends, ink per staff.
#[derive(Clone)]
struct Geometry<'a> {
    font: &'a crate::font::Font,
    notes: HashMap<(usize, usize, usize), PlacedNote<'a>>,
    /// Drawn stem per element: x, upper end, lower end.
    stems: HashMap<u32, (f32, f32, f32)>,
    /// Ink per staff, by left edge.
    ink: Vec<Vec<Ink>>,
    /// Both ends of every tie per staff.
    tie_ends: Vec<Vec<TieEnd>>,
}

/// One end of a drawn tie.
#[derive(Debug, Clone, Copy)]
struct TieEnd {
    x: f32,
    /// The outer edge of the end.
    y: f32,
    /// The middle of the end, between its outer and inner edge.
    mid: f32,
    /// -1 for a tie above its notes.
    side: f32,
    /// 1 when the tie runs to the right of this end (its start), -1 when to the left.
    body: f32,
}

/// One drawn thing a slur must clear.
#[derive(Clone)]
struct Ink {
    b: Rect,
    role: Role,
    element: Option<u32>,
    /// The outline of a beam, a tie or an accidental (one polygon per contour), for its exact
    /// edge; empty: the box.
    polygons: Vec<Vec<(f32, f32)>>,
}

/// Forced sides can point into the gap between voices. Foreign heads and stems are then
/// the far wall of that gap, not obstacles the curve must climb over. Try progressively
/// flatter curves, retaining only candidates whose *filled outlines* clear both walls and
/// every other curve. This preserves the association with their own heads instead of
/// lifting the endpoints beyond a different voice.
fn inner_curves(view: &SystemView, geo: &Geometry, slurs: &[&Slur], d: &EngravingDefaults) -> HashMap<(EvRef, bool), Curve> {
    let inward = |slur: &&Slur| {
        !slur.grace && view.ctx.notated.measures[slur.start.measure].voices[slur.start.voice]
            .events[slur.start.event].voice_dir.is_some_and(|dir| dir != slur.dir)
    };
    let inside: Vec<_> = slurs.iter().copied().filter(inward).collect();
    if inside.is_empty() {
        return HashMap::new();
    }
    let elements = |slur: &Slur| {
        let vm = &view.ctx.piece.measures[slur.start.measure].voices[slur.start.voice];
        let sub = vm.events[slur.start.event].sub;
        view.notes.iter().filter(|n| {
            let other = &view.ctx.piece.measures[n.measure].voices[n.voice];
            other.voice == vm.voice && other.events[n.event].sub == sub
        }).filter_map(|n| n.element).collect::<HashSet<_>>()
    };
    let known: HashSet<_> = view.notes.iter().filter_map(|n| n.element).collect();
    let own: Vec<_> = inside.iter().map(|s| elements(s)).collect();
    let local: Vec<_> = own.iter().map(|own| Geometry {
        font: geo.font, notes: geo.notes.clone(), stems: geo.stems.clone(), tie_ends: geo.tie_ends.clone(),
        ink: geo.ink.iter().map(|ink| ink.iter().filter(|ink|
            ink.element.is_none_or(|e| !known.contains(&e) || own.contains(&e))).cloned().collect()).collect(),
    }).collect();
    for scale in [1.0, 0.7, 0.45, 0.25, 0.12, 0.0] {
        let curves: Vec<_> = inside.iter().enumerate().filter_map(|(i, slur)| {
            let meet_start = slurs.iter().any(|other| other.phrasing == slur.phrasing && other.end == slur.start && other.dir == slur.dir);
            let meet_end = slurs.iter().any(|other| other.phrasing == slur.phrasing && other.start == slur.end && other.dir == slur.dir);
            place_ratio(view, &local[i], slur, (meet_start, meet_end), d, scale, false).map(|curve| (i, curve, flatten_steps(&curve.path(d), 64)))
        }).collect();
        if curves.is_empty() {
            return HashMap::new();
        }
        // Reproduce the actual two drawing passes: a non-inward phrasing curve must see
        // exactly the ordinary curves that will be drawn, including the candidate inside.
        let mut stage = geo.clone();
        let mut fixed = Vec::new();
        for phrasing in [false, true] {
            let mut normal = Vec::new();
            for slur in slurs.iter().copied().filter(|s| s.phrasing == phrasing) {
                let candidate = curves.iter().find(|(i, _, _)| inside[*i].start == slur.start && inside[*i].phrasing == phrasing);
                let curve = if let Some((_, curve, _)) = candidate {
                    Some(*curve)
                } else {
                    let meet_start = slurs.iter().any(|o| o.phrasing == phrasing && o.end == slur.start && o.dir == slur.dir);
                    let meet_end = slurs.iter().any(|o| o.phrasing == phrasing && o.start == slur.end && o.dir == slur.dir);
                    place(view, &stage, slur, meet_start, meet_end, d)
                };
                if let Some(curve) = curve {
                    if candidate.is_none() {
                        fixed.push((slur.staff, flatten_steps(&curve.path(d), 64)));
                    }
                    if !phrasing {
                        normal.push((slur.staff, curve));
                    }
                }
            }
            for (staff, curve) in normal {
                stage.add_curve(staff, &curve, d);
            }
        }
        let clear = curves.iter().all(|(i, _, path)| {
            let slur = inside[*i];
            let mut foreign = geo.ink.get(slur.staff).into_iter().flatten()
                .filter(|ink| ink.element.is_some_and(|e| known.contains(&e) && !own[*i].contains(&e)));
            foreign.all(|ink| {
                let rect = [(ink.b.x0, ink.b.y0), (ink.b.x1, ink.b.y0), (ink.b.x1, ink.b.y1), (ink.b.x0, ink.b.y1)];
                if ink.polygons.is_empty() {
                    outlines_clear(path, &rect, clearance(ink.role))
                } else {
                    ink.polygons.iter().all(|other| outlines_clear(path, other, clearance(ink.role)))
                }
            }) && fixed.iter().filter(|(staff, _)| *staff == slur.staff)
                .all(|(_, other)| outlines_clear(path, other, PHRASING_WHITE))
        }) && curves.iter().enumerate().all(|(k, (i, _, path))| curves[k + 1..].iter()
            .filter(|(j, _, _)| inside[*i].staff == inside[*j].staff)
            .all(|(_, _, other)| outlines_clear(path, other, PHRASING_WHITE)));
        if clear {
            return curves.into_iter().map(|(i, curve, _)| ((inside[i].start, inside[i].phrasing), curve)).collect();
        }
    }
    HashMap::new()
}

/// Whether two filled outlines keep white vertically wherever their x ranges overlap.
/// Vertices plus a dense grid cover narrow heads as well as the curves' middle and ends.
fn outlines_clear(a: &[(f32, f32)], b: &[(f32, f32)], white: f32) -> bool {
    let lo = a.iter().map(|p| p.0).fold(f32::INFINITY, f32::min).max(b.iter().map(|p| p.0).fold(f32::INFINITY, f32::min));
    let hi = a.iter().map(|p| p.0).fold(f32::NEG_INFINITY, f32::max).min(b.iter().map(|p| p.0).fold(f32::NEG_INFINITY, f32::max));
    if lo > hi {
        return true;
    }
    let mut xs = (0..=128).map(|k| lo + (hi - lo) * k as f32 / 128.0)
        .chain(a.iter().chain(b).map(|p| p.0).filter(|x| *x >= lo && *x <= hi));
    xs.all(|x| {
        let Some((at, ab)) = polygon_edge(a, x, -1.0).zip(polygon_edge(a, x, 1.0)) else { return true };
        let Some((bt, bb)) = polygon_edge(b, x, -1.0).zip(polygon_edge(b, x, 1.0)) else { return true };
        ab + white <= bt || bb + white <= at
    })
}

impl<'a> Geometry<'a> {
    fn add_curve(&mut self, staff: usize, curve: &Curve, d: &EngravingDefaults) {
        let cmds = curve.path(d);
        let shape = Shape::Path { cmds: cmds.clone() };
        if let Some(ink) = self.ink.get_mut(staff) {
            ink.push(Ink { b: item_bounds(&shape, self.font), role: Role::Slur,
                element: None, polygons: vec![flatten_steps(&cmds, 32)] });
            ink.sort_by(|a, b| a.b.x0.total_cmp(&b.b.x0));
        }
    }

    /// Collects the ink of the staves in `staves` only.
    fn new(view: &SystemView<'a>, staves: &[usize]) -> Geometry<'a> {
        let font = view.ctx.font;
        let notes = view.notes.iter().map(|n| ((n.measure, n.voice, n.event), *n)).collect();
        let mut stems = HashMap::new();
        // Accidental outlines in glyph units, each read once.
        let mut outlines: HashMap<u32, Vec<Vec<(f32, f32)>>> = HashMap::new();
        let mut ink: Vec<Vec<Ink>> = Vec::with_capacity(view.drawn.len());
        let mut tie_ends: Vec<Vec<TieEnd>> = vec![Vec::new(); view.drawn.len()];
        for (k, items) in view.drawn.iter().enumerate() {
            let mut list = Vec::new();
            if staves.contains(&k) {
                for it in items {
                    // Shared ledger lines and beams carry no element, but their source target
                    // still names the voice that owns their ink.
                    let element = it.element.or(match it.addr.target {
                        Target::Event { element, .. } => Some(element),
                        _ => None,
                    });
                    if let (Role::Tie, Shape::Path { cmds }) = (it.role, &it.shape) {
                        // The crescent starts at one end's outer edge, its first curve ends at
                        // the other end's, the line runs to that end's inner edge.
                        if let [PathCmd::Move(x0, y0), PathCmd::Cubic(.., x1, y1), PathCmd::Line(_, y1i), rest @ ..] = cmds.as_slice() {
                            let side = if y1 < y1i { -1.0 } else { 1.0 };
                            // The inner curve runs back to the first end's inner edge.
                            let y0i = if let Some(PathCmd::Cubic(.., y)) = rest.first() { *y } else { *y0 };
                            tie_ends[k].push(TieEnd { x: *x0, y: *y0, mid: (y0 + y0i) / 2.0, side, body: 1.0 });
                            tie_ends[k].push(TieEnd { x: *x1, y: *y1, mid: (y1 + y1i) / 2.0, side, body: -1.0 });
                        }
                        // Its exact outline, for the slurs over it.
                        let polygons = vec![flatten(cmds)];
                        list.push(Ink { b: item_bounds(&it.shape, font), role: it.role, element, polygons });
                        continue;
                    }
                    if matches!(it.role, Role::StaffLine | Role::BarLine | Role::Slur | Role::Text | Role::Tuplet) {
                        continue;
                    }
                    if let (Role::Stem, Some(e), Shape::Line { x0, y0, y1, .. }) = (it.role, it.element, &it.shape) {
                        stems.insert(e, (*x0, y0.min(*y1), y0.max(*y1)));
                    }
                    let polygons = match &it.shape {
                        Shape::Polygon { points } => vec![points.clone()],
                        &Shape::Glyph { code, x, y, scale } if it.role == Role::Accidental => outlines
                            .entry(code)
                            .or_insert_with(|| contours(&font.outline(code)))
                            .iter()
                            .map(|c| c.iter().map(|&(px, py)| (x + px * scale, y + py * scale)).collect())
                            .collect(),
                        _ => Vec::new(),
                    };
                    list.push(Ink { b: item_bounds(&it.shape, font), role: it.role, element, polygons });
                }
            }
            ink.push(list);
        }
        // Tuplet numbers and brackets are drawn after the slurs, but where they go depends on
        // the notes only, so the slurs can make room for them (the numbers stand inside the
        // slur, by their notes).
        for (staff, b) in tuplets::obstacles(view) {
            if let Some(list) = ink.get_mut(staff).filter(|_| staves.contains(&staff)) {
                list.push(Ink { b, role: Role::Tuplet, element: None, polygons: Vec::new() });
            }
        }
        for list in &mut ink {
            list.sort_by(|a, b| a.b.x0.total_cmp(&b.b.x0));
        }
        Geometry { font, notes, stems, ink, tie_ends }
    }

    /// Ordinary slur outlines become obstacles only for the second, phrasing pass.
    fn add_slurs(&mut self, items: &[Item]) {
        for it in items {
            let (Some(staff), Shape::Path { cmds }) = (it.staff, &it.shape) else { continue };
            if let Some(ink) = self.ink.get_mut(staff as usize) {
                ink.push(Ink { b: item_bounds(&it.shape, self.font), role: Role::Slur,
                    element: None, polygons: vec![flatten_steps(cmds, 32)] });
            }
        }
        for ink in &mut self.ink {
            ink.sort_by(|a, b| a.b.x0.total_cmp(&b.b.x0));
        }
    }

    /// Endpoints at the same notes also need white: fitting ignores the short end zones.
    fn clear_slurs(&self, staff: usize, x: f32, mut y: f32, s: f32, half: f32) -> (f32, bool) {
        let mut moved = false;
        for ink in self.ink.get(staff).into_iter().flatten().filter(|ink| ink.role == Role::Slur) {
            if x < ink.b.x0 - END_SKIP || x > ink.b.x1 + END_SKIP {
                continue;
            }
            let at = x.clamp(ink.b.x0 + 1e-4, ink.b.x1 - 1e-4);
            let edge = ink.polygons.iter().filter_map(|p| polygon_edge(p, at, s))
                .reduce(|a, b| if s < 0.0 { a.min(b) } else { a.max(b) });
            if let Some(edge) = edge {
                let target = edge + s * (PHRASING_WHITE + half);
                if s * (target - y) > 0.0 {
                    y = target;
                    moved = true;
                }
            }
        }
        (y, moved)
    }

    /// A slur end at (x, y) on side `s` moved clear of the ties that end or start at the same
    /// note on the same side: [`MEET_SHIFT`] away from the tie along x, and outwards until the
    /// slur's end keeps [`TIE_WHITE`] from every such tie end's outer edge and the ends' centres
    /// [`TIE_END_GAP`]. A note that one tie enters and another leaves gets no step along x (it
    /// would move the end towards the other tie): the end stays over the note, outside both.
    fn clear_tie(&self, staff: usize, x: f32, y: f32, s: f32, end_half: f32) -> (f32, f32, bool) {
        let near = self.ties_near(staff, x, y, s);
        let Some(first) = near.first() else {
            return (x, y, false);
        };
        // A tie end belongs to this note when its tie runs away from the note's column.
        let at_note = |body: f32| near.iter().any(|t| t.body == body && t.body * (t.x - x) > -TIE_BESIDE);
        let x = if at_note(1.0) && at_note(-1.0) { x } else { x - first.body * MEET_SHIFT };
        (x, outside_ties(&near, x, y, s, end_half), true)
    }

    /// The open end of a broken slur at x (a line's start or end) moved outwards clear of the
    /// ties broken there with it, as [`Geometry::clear_tie`] does at a note but with no step
    /// along x: the open ends of both stand at the line's edge, so only height parts them.
    fn clear_open(&self, staff: usize, x: f32, y: f32, s: f32, end_half: f32) -> (f32, bool) {
        let near = self.ties_near(staff, x, y, s);
        (outside_ties(&near, x, y, s, end_half), !near.is_empty())
    }

    /// The ends of the ties on side `s` of `staff` that a slur end at (x, y) keeps clear of:
    /// within [`TIE_NEAR`] along the staff and near the end's height.
    fn ties_near(&self, staff: usize, x: f32, y: f32, s: f32) -> Vec<&TieEnd> {
        self.tie_ends
            .get(staff)
            .map(|ends| ends.iter().filter(|t| t.side == s && (t.x - x).abs() <= TIE_NEAR && (t.y - y).abs() < 0.9).collect())
            .unwrap_or_default()
    }

    fn note(&self, r: EvRef) -> Option<&PlacedNote<'a>> {
        self.notes.get(&(r.measure, r.voice, r.event))
    }

    /// Where a slur on side `s` (-1 above) touches a note: (x, y).
    fn attachment(&self, n: &PlacedNote, s: f32, head_only: bool) -> (f32, f32) {
        let note = n.note;
        let sc = note.scale;
        if let Some(stem) = note.stem.filter(|st| !head_only && (st.dir == Dir::Up) == (s < 0.0)) {
            let (x, top, bottom) = n
                .element
                .and_then(|e| self.stems.get(&e).copied())
                .unwrap_or((n.x + stem.x, stem.tip_y.min(stem.base_y), stem.tip_y.max(stem.base_y)));
            let tip = if s < 0.0 { top } else { bottom };
            return (x, tip + s * STEM_GAP * sc);
        }
        let outer = if s < 0.0 { note.heads.iter().max_by_key(|h| h.pos) } else { note.heads.iter().min_by_key(|h| h.pos) };
        if let Some(h) = outer {
            if let Some(stem) = note.stem.filter(|st| (st.dir == Dir::Up) == (s < 0.0)) {
                // A grace slur meets a main note whose stem is on its side: it ends beside the
                // head, before the stem (only a down stem stands on the head's left).
                if stem.dir == Dir::Down {
                    return (n.x + stem.x - stem.thickness / 2.0 - GRACE_STEM_GAP, staff_y(h.pos as f32) + s * GRACE_BESIDE);
                }
            }
            return (n.x + h.x + h.width / 2.0, staff_y(h.pos as f32) + s * HEAD_GAP * sc);
        }
        if let Some(r) = &note.rest {
            let b = item_bounds(&Shape::Glyph { code: r.glyph, x: n.x + r.x, y: staff_y(r.pos as f32), scale: sc }, self.font);
            let edge = if s < 0.0 { b.y0 } else { b.y1 };
            return ((b.x0 + b.x1) / 2.0, edge + s * REST_GAP);
        }
        (n.x, if s < 0.0 { -1.5 } else { 5.5 })
    }

    /// Obstacle points on `staff` between x `a` and `b` for a slur on side `s`: x, the
    /// obstacle's outer edge, its white. Items of the elements in `skip` (the end notes) give
    /// no stems or flags, and their heads need less white.
    fn obstacles(&self, staff: usize, a: f32, b: f32, s: f32, skip: &[u32]) -> Vec<Pt> {
        obstacles_in(self.ink.get(staff).into_iter().flatten(), a, b, s, skip)
    }
}

/// [`Geometry::obstacles`] of the ink in `list`, which is ordered by left edge.
fn obstacles_in<'i>(list: impl Iterator<Item = &'i Ink>, a: f32, b: f32, s: f32, skip: &[u32]) -> Vec<Pt> {
    let mut out = Vec::new();
    for ink in list {
        if ink.b.x0 > b {
            break;
        }
        if ink.b.x1 < a {
            continue;
        }
        let own = ink.element.is_some_and(|e| skip.contains(&e));
        if own && matches!(ink.role, Role::Stem | Role::Flag | Role::GraceSlash) {
            continue;
        }
        // An end's own head: the slur arrives over it steeply after a leap.
        let c = if own && ink.role == Role::NoteHead { OWN_HEAD_WHITE }
            else if ink.role == Role::Slur { PHRASING_WHITE } else { clearance(ink.role) };
        let edge = |r: &Rect| if s < 0.0 { r.y0 } else { r.y1 };
        let (xa, xb) = (ink.b.x0.max(a), ink.b.x1.min(b));
        if ink.role == Role::Accidental {
            // An end next to the sign moves out over it as a whole: its box.
            let y = edge(&ink.b);
            out.push(Pt { x: xa, y, c, lift: true });
            out.push(Pt { x: xb, y, c, lift: true });
        }
        if !ink.polygons.is_empty() {
            // The edge is linear between the vertices: they and the ends of the range give it
            // exactly. Of points closer than OUTLINE_STEP the outermost stands for them.
            let mut xs = vec![xa, xb];
            xs.extend(ink.polygons.iter().flatten().map(|p| p.0).filter(|&x| x > xa && x < xb));
            xs.sort_by(f32::total_cmp);
            let mut kept: Vec<Pt> = Vec::new();
            for x in xs {
                let edges = ink.polygons.iter().filter_map(|poly| polygon_edge(poly, x, s));
                let Some(y) = (if s < 0.0 { edges.reduce(f32::min) } else { edges.reduce(f32::max) }) else { continue };
                match kept.last_mut() {
                    Some(k) if x - k.x < OUTLINE_STEP => {
                        if s * (y - k.y) > 0.0 {
                            *k = Pt { x, y, c, lift: false };
                        }
                    }
                    _ => kept.push(Pt { x, y, c, lift: false }),
                }
            }
            out.extend(kept);
        } else if ink.role == Role::NoteHead && ink.b.x1 - ink.b.x0 > 0.6 {
            // An oval: its outer edge is nearer the centre at the sides than its box.
            let w = ink.b.x1 - ink.b.x0;
            let y = edge(&ink.b);
            for (f, dy) in [(0.12, 0.17), (0.5, 0.0), (0.88, 0.17)] {
                let x = ink.b.x0 + w * f;
                if x >= a && x <= b {
                    out.push(Pt { x, y: y - s * dy * (ink.b.y1 - ink.b.y0), c, lift: false });
                }
            }
        } else {
            let y = edge(&ink.b);
            out.push(Pt { x: xa, y, c, lift: false });
            if xb > xa {
                out.push(Pt { x: xb, y, c, lift: false });
            }
        }
    }
    out
}

/// Least x distance between two outline points of one obstacle the fit looks at.
const OUTLINE_STEP: f32 = 0.04;

/// A glyph outline as polygons, one per contour (see [`flatten`]); the edge of a contour never
/// runs to the start of the next, as it would in one polygon of all of them.
fn contours(cmds: &[PathCmd]) -> Vec<Vec<(f32, f32)>> {
    let mut out: Vec<Vec<(f32, f32)>> = Vec::new();
    let mut start = 0;
    for (i, c) in cmds.iter().enumerate() {
        if i > start && matches!(c, PathCmd::Move(..)) {
            out.push(flatten(&cmds[start..i]));
            start = i;
        }
    }
    if start < cmds.len() {
        out.push(flatten(&cmds[start..]));
    }
    out.retain(|p| p.len() > 2);
    out
}

/// A path as a polygon: its on-curve points, with each cubic sampled in eight steps.
fn flatten(cmds: &[PathCmd]) -> Vec<(f32, f32)> {
    flatten_steps(cmds, 8)
}

fn flatten_steps(cmds: &[PathCmd], steps: usize) -> Vec<(f32, f32)> {
    let mut out = Vec::new();
    let mut cur = (0.0f32, 0.0f32);
    for c in cmds {
        match *c {
            PathCmd::Move(x, y) | PathCmd::Line(x, y) => {
                cur = (x, y);
                out.push(cur);
            }
            PathCmd::Cubic(ax, ay, bx, by, x, y) => {
                for i in 1..=steps {
                    let t = i as f32 / steps as f32;
                    let u = 1.0 - t;
                    let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
                    out.push((
                        w[0] * cur.0 + w[1] * ax + w[2] * bx + w[3] * x,
                        w[0] * cur.1 + w[1] * ay + w[2] * by + w[3] * y,
                    ));
                }
                cur = (x, y);
            }
            PathCmd::Close => {}
        }
    }
    out
}

/// The outer edge (`s` = -1: top) of a polygon at x (the outermost of its edges there).
fn polygon_edge(poly: &[(f32, f32)], x: f32, s: f32) -> Option<f32> {
    let mut best: Option<f32> = None;
    let n = poly.len();
    for i in 0..n {
        let (p, q) = (poly[i], poly[(i + 1) % n]);
        let (lo, hi) = if p.0 <= q.0 { (p, q) } else { (q, p) };
        if x < lo.0 - 1e-4 || x > hi.0 + 1e-4 {
            continue;
        }
        let y = if (hi.0 - lo.0).abs() < 1e-6 {
            if s < 0.0 {
                lo.1.min(hi.1)
            } else {
                lo.1.max(hi.1)
            }
        } else {
            lo.1 + (hi.1 - lo.1) * (x - lo.0) / (hi.0 - lo.0)
        };
        best = Some(match best {
            None => y,
            Some(b) if s < 0.0 => b.min(y),
            Some(b) => b.max(y),
        });
    }
    best
}

/// An obstacle point: x, the obstacle's outer edge (staff y), the white it needs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pt {
    pub x: f32,
    pub y: f32,
    pub c: f32,
    /// A corner of an accidental's box: an end next to it moves out over the sign as a whole
    /// ([`END_ZONE`]) instead of climbing, and the curve clears the box there. Elsewhere the
    /// sign's outline is the obstacle. Measured on the outline next to an end, the end would
    /// stay low and the curve drop into the notch between the sign and its head in a hook.
    pub lift: bool,
}

/// A slur's centre line: ends, control x shares from each end, heights over the chord, side.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Curve {
    pub x0: f32,
    pub y0: f32,
    pub x3: f32,
    pub y3: f32,
    pub a1: f32,
    pub a2: f32,
    pub h1: f32,
    pub h2: f32,
    /// -1 above the notes, 1 below.
    pub s: f32,
}

impl Curve {
    /// Control points of the centre line.
    pub fn controls(&self) -> [(f32, f32); 4] {
        let w = self.x3 - self.x0;
        let dy = self.y3 - self.y0;
        [
            (self.x0, self.y0),
            (self.x0 + self.a1 * w, self.y0 + dy / 3.0 + self.s * self.h1),
            (self.x3 - self.a2 * w, self.y0 + 2.0 * dy / 3.0 + self.s * self.h2),
            (self.x3, self.y3),
        ]
    }

    /// Point of the centre line at parameter t.
    pub fn at(&self, t: f32) -> (f32, f32) {
        let w = self.x3 - self.x0;
        let x = self.x0 + w * xshare(t, self.a1, self.a2);
        let y = self.y0 + (self.y3 - self.y0) * t + self.s * (self.h1 * b1(t) + self.h2 * b2(t));
        (x, y)
    }

    /// The filled crescent.
    pub fn path(&self, d: &EngravingDefaults) -> Vec<PathCmd> {
        let p = self.controls();
        let (e, c) = thickness(d);
        let normal = |a: (f32, f32), b: (f32, f32)| -> (f32, f32) {
            let (vx, vy) = (b.0 - a.0, b.1 - a.1);
            let len = (vx * vx + vy * vy).sqrt();
            if len < 1e-6 {
                return (0.0, self.s);
            }
            let (nx, ny) = (-vy / len, vx / len);
            if ny * self.s >= 0.0 {
                (nx, ny)
            } else {
                (-nx, -ny)
            }
        };
        let n1 = normal(p[0], p[1]);
        let n2 = normal(p[2], p[3]);
        let off = |q: (f32, f32), n: (f32, f32), k: f32| (q.0 + n.0 * k, q.1 + n.1 * k);
        let o = [off(p[0], n1, e), off(p[1], n1, c), off(p[2], n2, c), off(p[3], n2, e)];
        let i = [off(p[0], n1, -e), off(p[1], n1, -c), off(p[2], n2, -c), off(p[3], n2, -e)];
        vec![
            PathCmd::Move(o[0].0, o[0].1),
            PathCmd::Cubic(o[1].0, o[1].1, o[2].0, o[2].1, o[3].0, o[3].1),
            PathCmd::Line(i[3].0, i[3].1),
            PathCmd::Cubic(i[2].0, i[2].1, i[1].0, i[1].1, i[0].0, i[0].1),
            PathCmd::Close,
        ]
    }
}

/// Half the end thickness and the control offset that gives half the middle thickness (a
/// cubic with ends offset by e and controls by c is offset by e/4 + 3c/4 in the middle).
fn thickness(d: &EngravingDefaults) -> (f32, f32) {
    let e = d.slur_endpoint_thickness / 2.0;
    let c = (d.slur_midpoint_thickness / 2.0 - e / 4.0) * 4.0 / 3.0;
    (e, c)
}

/// Half the crescent's thickness at t.
fn half_thickness(t: f32, e: f32, c: f32) -> f32 {
    e * ((1.0 - t).powi(3) + t.powi(3)) + c * (b1(t) + b2(t))
}

/// Highest point of the centre line over its chord for control heights `h1`, `h2`.
fn bulge(h1: f32, h2: f32) -> f32 {
    (1..32).map(|k| k as f32 / 32.0).map(|t| h1 * b1(t) + h2 * b2(t)).fold(0.0, f32::max)
}

fn b1(t: f32) -> f32 {
    3.0 * t * (1.0 - t) * (1.0 - t)
}

fn b2(t: f32) -> f32 {
    3.0 * t * t * (1.0 - t)
}

/// Share of the width at parameter t for control x shares a1, a2 from the ends.
fn xshare(t: f32, a1: f32, a2: f32) -> f32 {
    b1(t) * a1 + b2(t) * (1.0 - a2) + t * t * t
}

/// Parameter t at a share u of the width (monotone for shares up to 1/2).
fn t_at(u: f32, a1: f32, a2: f32) -> f32 {
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..16 {
        let mid = (lo + hi) / 2.0;
        if xshare(mid, a1, a2) < u {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    (lo + hi) / 2.0
}

/// Natural control height for a width (see [`HEIGHT_LIMIT`]).
pub fn natural_height(w: f32) -> f32 {
    natural_height_ratio(w, RATIO)
}

fn natural_height_ratio(w: f32, ratio: f32) -> f32 {
    super::levelling_height(w, ratio, HEIGHT_LIMIT)
}

/// Control x share for a width: [`SHAPE_SHORT`] up to 3 sp, [`SHAPE_LONG`] from 10 sp.
pub fn shape_share(w: f32) -> f32 {
    let f = ((w - 3.0) / 7.0).clamp(0.0, 1.0);
    SHAPE_SHORT + (SHAPE_LONG - SHAPE_SHORT) * f
}

/// One constraint `b1·h1 + b2·h2 >= d`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Con {
    pub b1: f32,
    pub b2: f32,
    pub d: f32,
}

/// The shape cost of control heights `h1`, `h2` against their targets `t1`, `t2` (see [`MU`]).
pub fn shape_cost(h1: f32, h2: f32, t1: f32, t2: f32) -> f32 {
    shape_cost_mu(h1, h2, t1, t2, MU)
}

/// [`shape_cost`] with another weight against lopsided slurs.
pub fn shape_cost_mu(h1: f32, h2: f32, t1: f32, t2: f32, mu: f32) -> f32 {
    let (u, v) = (h1 - t1, h2 - t2);
    u.abs() + v.abs() + mu * (u - v).powi(2) + EPS * (u * u + v * v)
}

/// Minimises [`shape_cost`] subject to the constraints and both heights at least
/// [`MIN_HEIGHT`]; returns the heights and the cost. For a fixed `h1` the best `h2` is the larger
/// of the least feasible one (a maximum of lines, convex in `h1`) and the unconstrained one
/// (closed form), so the cost along `h1` is convex (a partial minimum of a convex function over
/// a convex set) and a golden-section search finds it.
pub fn solve(cons: &[Con], t1: f32, t2: f32) -> (f32, f32, f32) {
    solve_mu(cons, t1, t2, MU)
}

/// [`solve`] for [`shape_cost_mu`].
pub fn solve_mu(cons: &[Con], t1: f32, t2: f32, mu: f32) -> (f32, f32, f32) {
    let (t1, t2) = (t1.max(MIN_HEIGHT), t2.max(MIN_HEIGHT));
    let ok = |h1: f32, h2: f32| cons.iter().all(|c| c.b1 * h1 + c.b2 * h2 >= c.d - 1e-5);
    if ok(t1, t2) {
        return (t1, t2, 0.0);
    }
    // The h2 that minimises the cost for a given h1, ignoring the constraints.
    let free = |h1: f32| {
        let v = h1 - t1;
        let k = 2.0 * (mu + EPS);
        let up = (2.0 * mu * v - 1.0) / k;
        let down = (2.0 * mu * v + 1.0) / k;
        t2 + if up > 0.0 {
            up
        } else if down < 0.0 {
            down
        } else {
            0.0
        }
    };
    let h2_of = |h1: f32| {
        let least = cons.iter().filter(|c| c.b2 > 1e-6).map(|c| (c.d - c.b1 * h1) / c.b2).fold(MIN_HEIGHT, f32::max);
        least.max(free(h1))
    };
    let cost = |h1: f32| {
        // Constraints without an h2 term bound h1 alone.
        let short = cons.iter().filter(|c| c.b2 <= 1e-6).map(|c| (c.d - c.b1 * h1).max(0.0)).fold(0.0, f32::max);
        shape_cost_mu(h1, h2_of(h1), t1, t2, mu) + 1e4 * short
    };
    let hi = cons.iter().filter(|c| c.b1 > 1e-6).map(|c| c.d / c.b1).fold(t1.max(t2), f32::max).min(MAX_HEIGHT) + 0.1;
    let (mut lo, mut hi) = (MIN_HEIGHT, hi);
    let g = 0.618_034f32;
    let mut x1 = hi - g * (hi - lo);
    let mut x2 = lo + g * (hi - lo);
    let (mut f1, mut f2) = (cost(x1), cost(x2));
    for _ in 0..GOLDEN_STEPS {
        if f1 <= f2 {
            hi = x2;
            x2 = x1;
            f2 = f1;
            x1 = hi - g * (hi - lo);
            f1 = cost(x1);
        } else {
            lo = x1;
            x1 = x2;
            f1 = f2;
            x2 = lo + g * (hi - lo);
            f2 = cost(x2);
        }
    }
    let h1 = (lo + hi) / 2.0;
    let h2 = h2_of(h1);
    (h1, h2, shape_cost_mu(h1, h2, t1, t2, mu))
}

/// Moves a slur end inside the staff off the lines (`s` = -1: up) until it keeps
/// [`END_LINE_WHITE`] from every staff line: outwards, or (`inward`) towards its note when
/// that is the shorter way and at most [`END_LINE_INWARD`].
fn clear_lines(y: f32, s: f32, end_half: f32, inward: bool) -> f32 {
    let need = LINE_HALF + end_half + END_LINE_WHITE;
    for l in 0..=4 {
        let l = l as f32;
        if (y - l).abs() < need {
            let out = l + s * need;
            let back = l - s * need;
            return if inward && (back - y).abs() < (out - y).abs() && (back - y).abs() <= END_LINE_INWARD { back } else { out };
        }
    }
    y
}

/// One end of a slur in this system: base attachment, whether it is a note (`false` for
/// the open end of a broken slur), whether it stands outside the end of a tie at that note
/// (it then never moves back towards the note) and whether it stands beyond the note's marks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EndSpec {
    pub x: f32,
    pub y: f32,
    pub note: bool,
    pub tie: bool,
    /// It stands beyond the marks of its note ([`MARK_PUSH`]): it never moves back towards
    /// the note either, and no sign moves it farther out ([`END_LIFT_MAX`]).
    pub marks: bool,
}

/// The best curve between two ends over the obstacles (see the module documentation).
pub fn fit(start: EndSpec, end: EndSpec, s: f32, pts: &[Pt], d: &EngravingDefaults) -> Curve {
    fit_ratio(start, end, s, pts, d, RATIO)
}

fn fit_ratio(start: EndSpec, end: EndSpec, s: f32, pts: &[Pt], d: &EngravingDefaults, ratio: f32) -> Curve {
    let (e, c) = thickness(d);
    // A sign right beside the start that the end cannot move out over: the start steps back.
    let aside = pts
        .iter()
        .map(|p| (p, p.x - start.x))
        .filter(|&(p, dx)| start.note && !start.marks && p.lift && dx > 0.0 && dx < SIGN_ASIDE && s * (p.y - start.y) + p.c + e - END_RISE * dx > END_LIFT_MAX)
        .map(|(_, dx)| SIGN_ASIDE - dx)
        .fold(0.0, f32::max)
        .min(SIGN_ASIDE_MAX);
    let start = EndSpec { x: start.x - aside, ..start };
    let x0 = start.x;
    let x3 = end.x.max(x0 + 0.5);
    let w = x3 - x0;
    let all: Vec<Pt> = pts.iter().copied().filter(|p| p.x > x0 + END_SKIP && p.x < x3 - END_SKIP).collect();
    // The curve clears accidentals by their outlines, except next to an end at a note, where it
    // clears the sign's box: it passes over the whole sign instead of dropping into the notch
    // between the sign and its head.
    let near_end = |p: &Pt| (start.note && p.x - x0 < END_ZONE) || (end.note && x3 - p.x < END_ZONE);
    let mut pts: Vec<Pt> = all.iter().copied().filter(|p| !p.lift || near_end(p)).collect();
    // How far a sign's corner next to an end at a note asks that end to move out (END_ZONE).
    let need = |me: &EndSpec, inward: f32, p: &Pt| -> Option<f32> {
        let dx = (p.x - me.x) * inward;
        (me.note && p.lift && dx > 0.0 && dx < END_ZONE).then_some(s * (p.y - me.y) + p.c + e - END_RISE * dx)
    };
    // A sign the end cannot move out over is passed steeply: the curve is level with its
    // corner CORNER_REACH before it. The corner is the sign's ink at that edge (a sharp's
    // strokes end below its box), its box where the outline has no point there.
    for (me, inward) in [(&start, 1.0), (&end, -1.0)] {
        for p in all.iter().filter(|p| need(me, inward, p).is_some_and(|n| n > END_LIFT_MAX)) {
            let x = p.x - inward * CORNER_REACH;
            if x > x0 + END_SKIP && x < x3 - END_SKIP {
                let ink = all.iter().filter(|q| !q.lift && q.c == p.c && (0.0..CORNER_EDGE).contains(&((q.x - p.x) * inward)));
                let y = ink.map(|q| q.y).reduce(|a, b| if s * (b - a) < 0.0 { b } else { a }).unwrap_or(p.y);
                pts.push(Pt { x, y, c: 0.0, lift: false });
            }
        }
    }
    // Ends at notes move out over an accidental right next to them; the moved end is the
    // end's base, so the offsets below cost from there.
    let lift = |me: &EndSpec, inward: f32| -> f32 {
        if me.marks {
            return 0.0;
        }
        all.iter().filter_map(|p| need(me, inward, p)).fold(0.0, f32::max).min(END_LIFT_MAX)
    };
    let start = EndSpec { y: start.y + s * lift(&start, 1.0), ..start };
    let end = EndSpec { y: end.y + s * lift(&end, -1.0), ..end };
    // The natural arc stands square on the chord, so it has the same arch at any slope:
    // control points at a share of the chord's length along it and the natural height
    // along its normal. Over a steep chord they lean back towards the lower end; written in
    // this curve's terms (x shares, heights over the chord's thirds) that is a shift of the
    // shares and two different target heights.
    let dy = end.y - start.y;
    let len = (w * w + dy * dy).sqrt();
    let h0 = natural_height_ratio(len, ratio);
    let a = shape_share(len);
    let nx = -s * dy / len * h0;
    let skew = s * dy * (a - 1.0 / 3.0);
    let (n1, n2) = (h0 * w / len + skew, h0 * w / len - skew);
    let shares = |a1: f32, a2: f32| ((a1 + nx / w).clamp(MIN_SHARE, 0.5), (a2 - nx / w).clamp(MIN_SHARE, 0.5));
    let end_cost = |o: f32, note: bool| (END_COST * o.abs() + END_COST_SQ * o * o) * if note { 1.0 } else { 0.5 };
    // Target heights: natural at a note; at the open end of a broken slur, the height that
    // makes the curve leave the system level with that end (it continues on the next line)
    // instead of turning back as if it ended there.
    let open = |me: &EndSpec, other: &EndSpec| (s * (me.y - other.y) / 3.0).clamp(0.3 * h0, h0);
    // At a note the curve leaves its start away from the note and reaches its end coming
    // towards it, by at least TURN, however steep the chord: a slur that is still rising
    // when it reaches the higher note seems to run into its head.
    let (s1, s2) = shares(a, a);
    let (n1, n2) = (n1.max(-s * dy / 3.0 + TURN * s1 * w), n2.max(s * dy / 3.0 + TURN * s2 * w));
    let (t1, t2) = match (start.note, end.note) {
        (true, true) => (n1, n2),
        (false, true) => (open(&start, &end), n2),
        (true, false) => (n1, open(&end, &start)),
        (false, false) => (0.6 * h0, 0.6 * h0),
    };
    // Per obstacle for control shares a1, a2: parameter, basis values, half thickness there.
    let prepare = |a1: f32, a2: f32| -> Vec<(f32, f32, f32, f32, Pt)> {
        pts.iter()
            .map(|p| {
                let t = t_at((p.x - x0) / w, a1, a2);
                (t, b1(t), b2(t), half_thickness(t, e, c), *p)
            })
            .collect()
    };
    // The least heights for given ends and shares, and their shape cost.
    let heights = |pre: &[(f32, f32, f32, f32, Pt)], y0: f32, y3: f32, mu: f32| -> (f32, f32, f32) {
        let cons: Vec<Con> = pre
            .iter()
            .filter_map(|&(t, k1, k2, half, p)| {
                let lin = y0 + (y3 - y0) * t;
                let dd = p.c + half - s * (lin - p.y);
                (dd > MIN_HEIGHT * (k1 + k2)).then_some(Con { b1: k1, b2: k2, d: dd })
            })
            .collect();
        solve_mu(&cons, t1, t2, mu)
    };
    let starts: Vec<(f32, f32)> = OFFSETS.iter().map(|&o| {
        let y = clear_lines(start.y + s * o, s, e, !(start.tie || start.marks));
        (y, end_cost(s * (y - start.y), start.note))
    }).collect();
    let ends: Vec<(f32, f32)> = OFFSETS.iter().map(|&o| {
        let y = clear_lines(end.y + s * o, s, e, !(end.tie || end.marks));
        (y, end_cost(s * (y - end.y), end.note))
    }).collect();
    // First the ends: the cheapest pair over the round and the steep shapes.
    let variants = [(a, a, 0.0), (STEEP, a, STEEP_COST), (a, STEEP, STEEP_COST), (STEEP, STEEP, 2.0 * STEEP_COST)];
    let mut best: Option<(f32, Curve)> = None;
    'outer: for (vi, &(a1, a2, vcost)) in variants.iter().enumerate() {
        let (a1, a2) = shares(a1, a2);
        // The steep shapes only help a slur that had to rise far above its natural height.
        if vi > 0 && best.is_some_and(|(_, cv)| cv.h1.max(cv.h2) < 2.0 * h0.max(t1).max(t2)) {
            break;
        }
        let pre = prepare(a1, a2);
        for &(y0, c0) in &starts {
            for &(y3, c3) in &ends {
                let base = c0 + c3 + vcost;
                if best.is_some_and(|(b, _)| base >= b) {
                    continue;
                }
                let (h1, h2, q) = heights(&pre, y0, y3, MU);
                let score = base + q;
                if best.is_none_or(|(b, _)| score < b) {
                    best = Some((score, Curve { x0, y0, x3, y3, a1, a2, h1, h2, s }));
                }
                if vi == 0 && q == 0.0 && c0 + c3 == 0.0 {
                    // Nothing in the way and both ends at their notes.
                    break 'outer;
                }
            }
        }
    }
    let Some((_, mut curve)) = best else {
        let (a1, a2) = shares(a, a);
        return keep_off_lines(Curve { x0, y0: start.y, x3, y3: end.y, a1, a2, h1: t1, h2: t2, s }, d);
    };
    // Then, with the ends fixed, a balanced arc where the obstacle asks only for a moderate
    // lift: the lean that carries a slur over a leap looks like a ramp with a shoulder there.
    // Of the round arc and a flat-topped one ([`FLAT_SHARE`]), the lower: an obstacle near an
    // end lifts a round arc twice as high in its middle.
    if (curve.h1 - curve.h2).abs() > 0.05 {
        let mut pick: Option<(f32, Curve)> = None;
        for (a1, a2) in [(curve.a1, curve.a2), shares(FLAT_SHARE, FLAT_SHARE)] {
            let (h1, h2, _) = heights(&prepare(a1, a2), curve.y0, curve.y3, BALANCE_MU);
            if h1.max(h2) > BALANCE_CAP * t1.max(t2) {
                continue;
            }
            let b = bulge(h1, h2);
            if pick.is_none_or(|(pb, _)| b < pb - FLAT_GAIN) {
                pick = Some((b, Curve { a1, a2, h1, h2, ..curve }));
            }
        }
        if let Some((_, c)) = pick {
            curve = c;
        }
    }
    keep_off_lines(curve, d)
}

/// Raises a curve whose thick middle would run along a staff line, so that the line passes
/// beneath its apex with [`APEX_LINE_WHITE`] of white (higher heights only add clearance).
pub fn keep_off_lines(mut cv: Curve, d: &EngravingDefaults) -> Curve {
    let need = LINE_HALF + d.slur_midpoint_thickness / 2.0 + APEX_LINE_WHITE;
    // The apex: the outermost point of the centre line.
    let (mut t, mut y) = (0.5, cv.at(0.5).1);
    for i in 0..=40 {
        let ti = i as f32 / 40.0;
        let yi = cv.at(ti).1;
        if cv.s * yi > cv.s * y {
            (t, y) = (ti, yi);
        }
    }
    // Only an apex inside the staff (or on an outer line) runs along a line.
    if let Some(l) = (0..=4).map(|l| l as f32).find(|&l| (y - l).abs() < need) {
        // Outwards, beyond the line: higher heights only add clearance.
        let target = l + cv.s * need;
        let delta = cv.s * (target - y);
        let k = b1(t) + b2(t);
        if delta > 0.0 && k > 0.05 {
            cv.h1 += delta / k;
            cv.h2 += delta / k;
        }
    }
    cv
}

/// The open end of a broken slur: as far out as the nearest note on this line or the nearest
/// note on the other line needs; above or below the staff without either.
fn outermost(near: Option<f32>, across: Option<f32>, s: f32) -> f32 {
    match (near, across) {
        (Some(a), Some(b)) => if s < 0.0 { a.min(b) } else { a.max(b) },
        (Some(a), None) | (None, Some(a)) => a,
        (None, None) => if s < 0.0 { -1.5 } else { 5.5 },
    }
}

/// `y` moved outwards (side `s`) until a slur end at x keeps [`TIE_WHITE`] from the outer edge
/// of every tie end in `near` and [`TIE_END_GAP`] between the two ends' centres.
fn outside_ties(near: &[&TieEnd], x: f32, y: f32, s: f32, end_half: f32) -> f32 {
    let outer = |y: f32, need: f32| if s * (y - need) < 0.0 { need } else { y };
    let mut y = y;
    for t in near {
        y = outer(y, t.y + s * (TIE_WHITE + end_half));
        let dx = (x - t.x).abs();
        if dx < TIE_END_GAP {
            y = outer(y, t.mid + s * (TIE_END_GAP * TIE_END_GAP - dx * dx).sqrt());
        }
    }
    y
}

/// Where a slur on side `s` would touch a note of another system, from its notation alone:
/// its outer head, or its stem end at the usual length (3.5 sp, reaching the middle line from
/// outside the staff) when the stem points towards the slur.
fn estimate(view: &SystemView, r: EvRef, s: f32) -> Option<f32> {
    let en = view.ctx.notated.measures.get(r.measure)?.voices.get(r.voice)?.events.get(r.event)?;
    let notation::Item::Chord(heads) = &en.item else { return None };
    let pos = if s < 0.0 { heads.iter().map(|h| h.pos).max()? } else { heads.iter().map(|h| h.pos).min()? };
    let y = staff_y(pos as f32);
    match en.stem {
        Some(d) if (d == Dir::Up) == (s < 0.0) => {
            let tip = if s < 0.0 { (y - 3.5).min(2.0) } else { (y + 3.5).max(2.0) };
            Some(tip + s * STEM_GAP)
        }
        _ => Some(y + s * HEAD_GAP),
    }
}

/// An invisible event still has a rhythmic position. Interpolate only when no other voice
/// supplies a column there; its duration must not move the slur to a later rest or note.
fn spacer_x(view: &SystemView, r: EvRef) -> Option<f32> {
    let mp = view.measure(r.measure)?;
    let event = &view.ctx.piece.measures[r.measure].voices[r.voice].events[r.event];
    if !matches!(event.kind, EventKind::Spacer) {
        return None;
    }
    let columns = &view.ctx.cols[r.measure];
    if let Some(ci) = columns.columns.iter().position(|c| c.grace == 0 && c.onset == event.onset) {
        return mp.cols.get(ci).copied();
    }
    let t = super::frac_f64(event.onset);
    let mut prev = (0.0, mp.start);
    let mut next = (columns.length, mp.end);
    for (ci, c) in columns.columns.iter().enumerate().filter(|(_, c)| c.grace == 0) {
        if c.time <= t {
            prev = (c.time, mp.cols[ci]);
        } else {
            next = (c.time, mp.cols[ci]);
            break;
        }
    }
    Some(if next.0 <= prev.0 { prev.1 } else { prev.1 + (next.1 - prev.1) * ((t - prev.0) / (next.0 - prev.0)) as f32 })
}

/// The curve of one slur in this system, `None` when nothing of it is here.
fn place(view: &SystemView, geo: &Geometry, slur: &Slur, meet_start: bool, meet_end: bool, d: &EngravingDefaults) -> Option<Curve> {
    place_ratio(view, geo, slur, (meet_start, meet_end), d, 1.0, true)
}

fn place_ratio(view: &SystemView, geo: &Geometry, slur: &Slur, meet: (bool, bool), d: &EngravingDefaults, ratio_scale: f32, outer_fallback: bool) -> Option<Curve> {
    let (meet_start, meet_end) = meet;
    let s = if slur.dir == Dir::Up { -1.0 } else { 1.0 };
    let half = d.slur_endpoint_thickness / 2.0;
    let here = |r: &EvRef| (view.first..=view.last).contains(&r.measure);
    let start = if here(&slur.start) { geo.note(slur.start) } else { None };
    let end = if here(&slur.end) { geo.note(slur.end) } else { None };
    // The slur's notes in this system, for the open ends of a broken slur.
    let placed: Vec<&PlacedNote> = slur.events.iter().filter(|r| here(r)).filter_map(|r| geo.note(*r)).collect();
    // A pair containing only spacers has no visible musical attachment. It is nevertheless
    // closed, so it must not produce the unterminated warning used for an unmatched mark.
    if !slur.events.iter().any(|r| !matches!(view.ctx.piece.measures[r.measure].voices[r.voice].events[r.event].kind, EventKind::Spacer)) {
        return None;
    }
    if start.is_none() && end.is_none() && placed.is_empty() && !here(&slur.start) && !here(&slur.end)
        && !(slur.start.measure < view.first && slur.end.measure > view.last) {
        return None;
    }
    let mut a = match start {
        Some(n) => {
            let (x, y) = geo.attachment(n, s, false);
            let (tx, y, tie) = geo.clear_tie(slur.staff, x, y, s, half);
            EndSpec { x: if tie { tx } else { x + if meet_start { MEET_SHIFT } else { 0.0 } }, y, note: true, tie, marks: false }
        }
        None if here(&slur.start) => {
            let x = spacer_x(view, slur.start)?;
            let near = placed.first().map(|n| geo.attachment(n, s, false).1)
                .or_else(|| slur.events.iter().find_map(|r| estimate(view, *r, s)));
            EndSpec { x, y: outermost(near, None, s), note: true, tie: false, marks: false }
        }
        None => {
            let near = placed.first().map(|n| {
                let (x, y) = geo.attachment(n, s, false);
                geo.clear_tie(slur.staff, x, y, s, half).1
            });
            let across = slur.events.iter().rev().find(|r| r.measure < view.first).and_then(|r| estimate(view, *r, s));
            let (y, tie) = geo.clear_open(slur.staff, view.line_start, outermost(near, across, s), s, half);
            EndSpec { x: view.line_start, y, note: false, tie, marks: false }
        }
    };
    let mut b = match end {
        Some(n) => {
            let (x, y) = geo.attachment(n, s, slur.grace);
            let (tx, y, tie) = geo.clear_tie(slur.staff, x, y, s, half);
            EndSpec { x: if tie { tx } else { x - if meet_end { MEET_SHIFT } else { 0.0 } }, y, note: true, tie, marks: false }
        }
        None if here(&slur.end) => {
            let x = spacer_x(view, slur.end)?;
            let near = placed.last().map(|n| geo.attachment(n, s, false).1)
                .or_else(|| slur.events.iter().rev().find_map(|r| estimate(view, *r, s)));
            EndSpec { x, y: outermost(near, None, s), note: true, tie: false, marks: false }
        }
        None => {
            let near = placed.last().map(|n| {
                let (x, y) = geo.attachment(n, s, false);
                geo.clear_tie(slur.staff, x, y, s, half).1
            });
            let across = slur.events.iter().find(|r| r.measure > view.last).and_then(|r| estimate(view, *r, s));
            let (y, tie) = geo.clear_open(slur.staff, view.line_end, outermost(near, across, s), s, half);
            EndSpec { x: view.line_end, y, note: false, tie, marks: false }
        }
    };
    if b.x - a.x < 0.6 {
        // Ends that met too closely: spread them around their middle.
        let m = (a.x + b.x) / 2.0;
        a.x = m - 0.3;
        b.x = m + 0.3;
    }
    if outer_fallback && !slur.grace && view.ctx.notated.measures[slur.start.measure].voices[slur.start.voice]
        .events[slur.start.event].voice_dir.is_some_and(|dir| dir != slur.dir) {
        // If no inner corridor fits, an outside curve must also clear foreign ink in the
        // normally skipped end zones. Otherwise it climbs through the simultaneous head.
        let vm = &view.ctx.piece.measures[slur.start.measure].voices[slur.start.voice];
        let sub = vm.events[slur.start.event].sub;
        let foreign: HashSet<_> = view.notes.iter().filter(|n| {
            let other = &view.ctx.piece.measures[n.measure].voices[n.voice];
            other.voice != vm.voice || other.events[n.event].sub != sub
        }).filter_map(|n| n.element).collect();
        for end in [&mut a, &mut b] {
            for ink in geo.ink.get(slur.staff).into_iter().flatten().filter(|ink|
                ink.element.is_some_and(|e| foreign.contains(&e))
                && ink.b.x0 <= end.x + END_SKIP && ink.b.x1 >= end.x - END_SKIP) {
                let edge = if s < 0.0 { ink.b.y0 } else { ink.b.y1 };
                let target = edge + s * (clearance(ink.role) + half);
                if s * (target - end.y) > 0.0 {
                    end.y = target;
                    end.tie = true;
                }
            }
        }
    }
    if slur.phrasing {
        for end in [&mut a, &mut b] {
            let (y, moved) = geo.clear_slurs(slur.staff, end.x, end.y, s, half);
            end.y = y;
            // Like a tie clearance, this bound may move only outward for staff lines.
            end.tie |= moved;
        }
    }
    let ratio = (if slur.phrasing { PHRASING_RATIO } else { RATIO }) * ratio_scale;
    let skip: Vec<u32> = [start, end].iter().flatten().filter_map(|n| n.element).collect();
    let pts = geo.obstacles(slur.staff, a.x, b.x, s, &skip);
    let cv = fit_ratio(a, b, s, &pts, d, ratio);
    if slur.grace {
        return Some(cv);
    }
    // Marks on an end note stand outside the slur, over its end. Where the slur leaves that
    // note so steeply that they would stand spaces away, over its hump, the end stands
    // beyond them instead and they keep their place at the note.
    let mut moved = false;
    for (note, me, t) in [(start, &mut a, 0.0), (end, &mut b, 1.0)] {
        let Some(n) = note else { continue };
        // How far the slur rises over the columns x0..x1 beside this end, as the marks see it:
        // in the steps of their outline, a step counting whole where it reaches the columns.
        // The whole curve: a short piece at a line break is within a mark's width of its note
        // for more than half its length.
        let over = |x0: f32, x1: f32| {
            let at = |k: usize| cv.at((t - k as f32 / MARK_STEPS as f32).abs());
            (0..MARK_STEPS)
                .map(|k| (at(k), at(k + 1)))
                .filter(|(p, q)| p.0.min(q.0) <= x1 && p.0.max(q.0) >= x0)
                .map(|(p, q)| (s * (p.1 - cv.at(t).1)).max(s * (q.1 - cv.at(t).1)))
                .fold(0.0, f32::max)
        };
        // A first look, before the marks are placed: over a flat start nothing is pushed far
        // (0.6: more than the slur's thickness and the marks' padding, for marks that start
        // beside the end).
        if s * (cv.at(t).1 - me.y) + over(me.x - MARK_COLUMN, me.x + MARK_COLUMN) < MARK_PUSH - 0.6 {
            continue;
        }
        let boxes = marks::end_scripts(view, n, slur.dir);
        let Some((m, ornament)) = boxes.first() else { continue };
        // How far the slur pushes the nearest mark, measured on the slur's outline as the
        // marks stage measures it (an estimate from the centre line misses the outline's step
        // at the mark's edge, by up to 0.8 sp on a steep piece).
        let pushed = marks::slur_push(view.ctx.font, &Shape::Path { cmds: cv.path(d) }, *m, slur.dir);
        if pushed <= if *ornament { ORNAMENT_PUSH } else { MARK_PUSH } {
            continue;
        }
        // Beyond as many of the marks, from the note outwards, as keep the end in reach.
        let beyond = |(m, _): &(Rect, bool)| (if s < 0.0 { m.y0 } else { m.y1 }) + s * (MARK_GAP + half);
        if let Some(y) = boxes.iter().map(|m| (beyond(m), if m.1 { ORNAMENT_REACH } else { MARK_REACH })).take_while(|(y, reach)| s * (y - me.y) <= *reach).map(|m| m.0).last().filter(|y| s * (y - me.y) > 0.0) {
            *me = EndSpec { y, marks: true, ..*me };
            moved = true;
        }
    }
    Some(if moved { fit_ratio(a, b, s, &pts, d, ratio) } else { cv })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font::path_bounds;

    #[test]
    fn pairs_follow_the_drawing() {
        let src = |music: &str| {
            format!(
                "\\version \"2.26.0\"\n\\language \"english\"\n\\header {{ tagline = ##f }}\nm.1 = {{ {music} }}\nm.2 = {{ c''1 }}\n\
                 m = {{ \\clef treble \\key c \\major \\time 4/4 \\m.1 | \\m.2 | \\bar \"|.\" }}\n\\score {{ \\new Staff \\m \\layout {{}} }}\n"
            )
        };
        let pairs_of = |music: &str| pairs(&crate::front::build(&src(music)).unwrap().0).into_iter().map(|p| (p.1 .2, p.2)).collect::<Vec<_>>();
        // Closed (an end before a start on one event), and one never closed.
        assert_eq!(pairs_of("c''4( d''4) e''4( f''4"), [(0, Some(0)), (2, None)]);
        assert_eq!(pairs_of("c''4( d''4)( e''4 f''4)"), [(0, Some(0)), (1, Some(0))]);
        // A branch closes what the stream opened.
        assert_eq!(pairs_of("c''4( d''4 << { e''4) f''4 } \\\\ { c''2 } >>"), [(0, Some(0))]);
        // Invisible attachments still open and close the written span.
        assert_eq!(pairs_of("c''4 s4( d''4) r4"), [(1, Some(0))]);
        assert_eq!(pairs_of("c''4( s4) d''4 r4"), [(0, Some(0))]);
    }

    #[test]
    fn heights_grow_and_saturate() {
        assert!(natural_height(2.0) < natural_height(6.0));
        assert!(natural_height(6.0) < natural_height(20.0));
        assert!(natural_height(1000.0) <= HEIGHT_LIMIT);
        // The natural curve: a 10 sp slur rises about 1.05 sp at its apex.
        assert!((0.75 * natural_height(10.0) - 1.05).abs() < 0.05);
    }

    #[test]
    fn solve_keeps_natural_height_when_free_and_leans_towards_an_obstacle() {
        let (h1, h2, q) = solve(&[], 1.0, 1.0);
        assert!((h1 - 1.0).abs() < 1e-6 && (h2 - 1.0).abs() < 1e-6 && q == 0.0);
        // An obstacle at t = 0.25 needing 1.5 above the chord: the near side rises.
        let t: f32 = 0.25;
        let con = Con { b1: b1(t), b2: b2(t), d: 1.5 };
        let (h1, h2, best) = solve(&[con], 1.0, 1.0);
        assert!(con.b1 * h1 + con.b2 * h2 >= con.d - 1e-3, "{h1} {h2}");
        assert!(h1 > h2 + 1.0, "leans towards the obstacle: {h1} {h2}");
        // The optimum: no cheaper feasible point nearby.
        for da in [-0.05f32, 0.0, 0.05] {
            for db in [-0.05f32, 0.0, 0.05] {
                let (a, b) = (h1 + da, h2 + db);
                if con.b1 * a + con.b2 * b >= con.d {
                    assert!(shape_cost(a, b, 1.0, 1.0) >= best - 1e-3, "{a} {b}");
                }
            }
        }
        // In the middle both heights rise together.
        let mid = Con { b1: b1(0.5), b2: b2(0.5), d: 1.5 };
        let (h1, h2, _) = solve(&[mid], 1.0, 1.0);
        assert!((h1 - h2).abs() < 0.05 && mid.b1 * h1 + mid.b2 * h2 >= 1.5 - 1e-3, "{h1} {h2}");
    }

    #[test]
    fn x_shares_invert() {
        for &(a1, a2) in &[(0.3, 0.3), (0.1, 0.25), (0.2, 0.1)] {
            for i in 1..10 {
                let u = i as f32 / 10.0;
                let t = t_at(u, a1, a2);
                assert!((xshare(t, a1, a2) - u).abs() < 1e-4);
            }
        }
    }

    #[test]
    fn crescent_has_the_font_thicknesses() {
        let d = EngravingDefaults::default();
        let cv = Curve { x0: 0.0, y0: 5.0, x3: 8.0, y3: 5.0, a1: 0.25, a2: 0.25, h1: 1.2, h2: 1.2, s: 1.0 };
        let p = cv.path(&d);
        let b = path_bounds(&p).unwrap();
        // Below the notes: the apex 3/4 of the height, plus half the middle thickness.
        assert!((b.y1 - (5.0 + 0.9 + d.slur_midpoint_thickness / 2.0)).abs() < 0.03, "{b:?}");
        assert!(b.y0 >= 5.0 - d.slur_endpoint_thickness / 2.0 - 1e-3, "{b:?}");
    }

    #[test]
    fn a_slur_over_a_high_note_keeps_its_ends_and_clears_it() {
        let d = EngravingDefaults::default();
        // Ends at y 4 and 3 (above low notes), a head at x 3 reaching up to y -2.5.
        let pts = [Pt { x: 2.5, y: -2.5, c: 0.3, lift: false }, Pt { x: 3.6, y: -2.5, c: 0.3, lift: false }];
        let a = EndSpec { x: 0.0, y: 4.0, note: true, tie: false, marks: false };
        let b = EndSpec { x: 14.0, y: 3.0, note: true, tie: false, marks: false };
        let cv = fit(a, b, -1.0, &pts, &d);
        assert!((cv.y0 - 4.0).abs() <= 1.0, "start floats: {cv:?}");
        assert!((cv.y3 - 3.0).abs() <= 0.5, "end floats: {cv:?}");
        let (e, c) = thickness(&d);
        for p in pts {
            let t = t_at((p.x - cv.x0) / (cv.x3 - cv.x0), cv.a1, cv.a2);
            let inner = cv.at(t).1 + half_thickness(t, e, c);
            assert!(inner <= p.y - p.c + 0.02, "{p:?}: inner edge {inner}");
        }
    }

    /// Whether the inner edge of a fitted curve clears a point obstacle by its white.
    fn clears(cv: &Curve, p: Pt, d: &EngravingDefaults) -> bool {
        let (e, c) = thickness(d);
        let t = t_at((p.x - cv.x0) / (cv.x3 - cv.x0), cv.a1, cv.a2);
        let inner = cv.at(t).1 - cv.s * half_thickness(t, e, c);
        cv.s * (inner - p.y) >= p.c - 0.02
    }

    #[test]
    fn a_lift_near_one_end_gives_a_flat_top() {
        // Above: level ends 16 sp apart, a flat's stem 2.4 sp in reaching
        // 1.2 sp over them. A round arc carries that lift into a dome over the whole slur (2.1
        // sp over the chord); the flat-topped shape rises at the end and stands lower, no higher
        // than the leaning fit's ramp (1.7).
        let d = EngravingDefaults::default();
        let a = EndSpec { x: 0.0, y: 0.0, note: true, tie: false, marks: false };
        let b = EndSpec { x: 16.0, y: 0.0, note: true, tie: false, marks: false };
        let p = Pt { x: 2.4, y: -1.2, c: 0.2, lift: false };
        let cv = fit(a, b, -1.0, &[p], &d);
        assert!(clears(&cv, p, &d), "{cv:?}");
        assert!((cv.y0 - a.y).abs() < 0.3 && (cv.y3 - b.y).abs() < 0.3, "ends float: {cv:?}");
        let top = bulge(cv.h1, cv.h2);
        assert!(cv.a1 < 0.15 && cv.a2 < 0.15 && top < 1.8, "domes: {top} {cv:?}");
    }

    #[test]
    fn a_moderate_obstacle_near_one_end_gives_a_balanced_arc() {
        // g'2( a'4 b'4) above: ends at the g' stem tip and the b' head, the a' stem tip
        // between them near the end. The leaning fit alone raises only the near side (a ramp
        // with a shoulder); the balanced fit raises both, the near one a little more.
        let d = EngravingDefaults::default();
        let a = EndSpec { x: 0.0, y: -0.8, note: true, tie: false, marks: false };
        let b = EndSpec { x: 8.7, y: 1.15, note: true, tie: false, marks: false };
        let p = Pt { x: 5.6, y: -1.0, c: 0.25, lift: false };
        let cv = fit(a, b, -1.0, &[p], &d);
        assert!(clears(&cv, p, &d), "{cv:?}");
        // The arc's highest point over its chord lies near the middle, a little towards the
        // obstacle (the leaning fit puts it at the obstacle, 64 % of the width).
        let apex = (0..=100)
            .map(|k| cv.at(k as f32 / 100.0))
            .map(|(x, y)| ((x - cv.x0) / (cv.x3 - cv.x0), cv.y0 + (cv.y3 - cv.y0) * (x - cv.x0) / (cv.x3 - cv.x0) - y))
            .fold((0.0, f32::NEG_INFINITY), |m, v| if v.1 > m.1 { v } else { m });
        assert!((0.45..=0.6).contains(&apex.0), "balanced arc, apex at {:.2} of the width: {cv:?}", apex.0);
        assert!((cv.y0 - a.y).abs() < 1e-3 && (cv.y3 - 1.215).abs() < 1e-3, "ends at their notes: {cv:?}");
    }

    #[test]
    fn a_leap_keeps_the_lean() {
        // A high note right after the start (c'8 c'''8 ...) needs far more than the natural
        // height; the balanced fit would lift the whole slur, so the lean stays.
        let d = EngravingDefaults::default();
        let a = EndSpec { x: 0.0, y: 4.15, note: true, tie: false, marks: false };
        let b = EndSpec { x: 16.0, y: -0.3, note: true, tie: false, marks: false };
        let pts = [Pt { x: 2.6, y: -2.6, c: 0.3, lift: false }, Pt { x: 3.7, y: -2.6, c: 0.3, lift: false }];
        let cv = fit(a, b, -1.0, &pts, &d);
        for p in pts {
            assert!(clears(&cv, p, &d), "{cv:?}");
        }
        assert!(cv.h1 > 2.0 * cv.h2, "leans to the high note: {cv:?}");
        assert!((cv.y0 - a.y).abs() <= 1.0 && (cv.y3 - b.y).abs() <= 0.25, "ends near their notes: {cv:?}");
    }

    #[test]
    fn a_steep_chord_still_curves() {
        // A slur over a two-note leap (a4 a''4): the natural height is measured square to the
        // chord, so it bulges at least as much as a flat slur of the same length, its control
        // points lean back towards the low end, and it reaches the high note coming down
        // towards it instead of still rising.
        let d = EngravingDefaults::default();
        let a = EndSpec { x: 0.0, y: 1.7, note: true, tie: false, marks: false };
        let b = EndSpec { x: 4.0, y: -1.85, note: true, tie: false, marks: false };
        let cv = fit(a, b, -1.0, &[], &d);
        let p = cv.controls();
        assert!(p[1].1 < p[0].1 && p[3].1 > p[2].1, "leaves upwards, arrives downwards: {p:?}");
        let len = (4.0f32 * 4.0 + 3.55 * 3.55).sqrt();
        let (ux, uy) = (4.0 / len, -3.55 / len);
        let bulge = (0..=40)
            .map(|k| {
                let (x, y) = cv.at(k as f32 / 40.0);
                // Distance from the chord, positive on the slur's side (above).
                (y - cv.y0) * ux - (x - cv.x0) * uy
            })
            .map(|v| -v)
            .fold(f32::NEG_INFINITY, f32::max);
        let want = 0.75 * natural_height(len);
        assert!(bulge >= 0.9 * want && bulge <= 1.6 * want, "bulge {bulge:.2}, natural {want:.2}: {cv:?}");
        assert!(cv.a1 < cv.a2, "control points lean back towards the low start: {cv:?}");
    }

    #[test]
    fn ends_and_apex_stay_off_the_lines() {
        let d = EngravingDefaults::default();
        for i in 0..40 {
            let y = -0.5 + i as f32 * 0.125;
            for s in [-1.0f32, 1.0] {
                let a = EndSpec { x: 0.0, y, note: true, tie: false, marks: false };
                let b = EndSpec { x: 6.0, y, note: true, tie: false, marks: false };
                let cv = fit(a, b, s, &[], &d);
                for yy in [cv.y0, cv.y3] {
                    let white = (0..=4).map(|l| (yy - l as f32).abs()).fold(f32::INFINITY, f32::min);
                    assert!(white >= LINE_HALF + d.slur_endpoint_thickness / 2.0 + END_LINE_WHITE - 1e-4, "end {yy} from {y}");
                }
                let apex = (0..=40).map(|k| cv.at(k as f32 / 40.0).1).fold(f32::NAN, |m, v| if m.is_nan() || s * v > s * m { v } else { m });
                let white = (0..=4).map(|l| (apex - l as f32).abs()).fold(f32::INFINITY, f32::min);
                assert!(white >= LINE_HALF + d.slur_midpoint_thickness / 2.0 + APEX_LINE_WHITE - 0.01, "apex {apex} from {y} {s}");
            }
        }
    }
}
