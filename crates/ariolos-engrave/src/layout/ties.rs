//! Ties: which heads they join, their direction, end points and crescent shape.
//!
//! Rules (Gould, "Ties"; Ross):
//! - Direction ([`TieLink::dir`]): in a voice of several, the voice's side. A single note
//!   curves away from its stem; without a stem, away from the middle line (up on it). Of the
//!   tied heads of a chord the upper half curves up and the lower half down, the middle one of
//!   an odd number away from the stem; a chord with one tied head ties it like a single note,
//!   as no other tie needs its space. Crossed voices whose ties sound together, the upper
//!   voice's head at most a fifth below the lower voice's: the two ties would curve into each
//!   other and cross, so they and the ties beyond them in their chords take the sides of one
//!   chord's ties, the upper head's above and the lower head's below ([`uncross`]). Where only one of
//!   them ties, its voice's side would curve it into the other voice's head: it takes the side
//!   a chord's tie would; a chord all of whose ties take its voice's side turns them all, so
//!   they run between its heads.
//! - Neither the ends nor the thick middle of a tie touch a staff line: 0.15 sp of white
//!   between its middle and the lines and 0.1 at its ends ([`APEX_WHITE`], [`END_WHITE`], plus
//!   half the font's line and tie thicknesses).
//!   - An outer tie (single notes, and the outermost tie of a chord on its side) on a note
//!     whose next line in the tie's direction is a staff line stays in the space next to its
//!     heads: a note on a line puts the tie beside the heads, a quarter space into the space it
//!     curves into, across the gap between them, or out of the staff over
//!     or under the heads when that gap is short ([`MIN_BESIDE`]) and the next line is the
//!     staff's outer line; a note in a space puts it beyond the line its heads touch.
//!   - Otherwise (outside the staff) the tie runs over or under the heads, 0.6 sp from their
//!     centres.
//!   - An inner chord tie runs between the heads: on a line it moves a quarter space into
//!     its side's space, in a space it starts a tenth of a space on the far side of the
//!     heads' centre, so its arch stays in that space. Each tie of a chord thus has its own
//!     space and they never collide. Where another voice's head stands beside it at that
//!     height (crossed voices a second apart, [`uncross`]), its end moves past that head and
//!     its dot; where a sign stands there (of that voice's chord, or of another head of its
//!     own), its end stops before the sign; the spacing keeps it its least length from where
//!     it starts, after its chord's dots ([`heads_beside`], [`rods`]).
//!   - The arch is lowered where the space ends ([`path`]), unless the middle would lose more
//!     than a quarter of its height ([`RAISE_BELOW`]): then an outer tie moves its ends out
//!     within their space until its middle clears the line beyond: a tie lying along a line
//!     would merge with it, while ends and middle in spaces and flanks crossing the line read
//!     clearly.
//! - A tie never starts on a dot, its own chord's or another voice's: it moves after it. A tie too short to read gets longer over
//!   its heads where it runs over them. Nor does it cross another voice's stem beside the head
//!   it starts from or ends on: it starts after that stem or ends before it ([`stem_beside`]);
//!   a stem of a later note under it stays crossed. It does so only where it stays attached:
//!   keeping its least length after the stem, a half broken at a line end or start (which has
//!   only its one head) moving only past a stem right at its end ([`HALF_STEM_MOVE`]), and
//!   not where a tie of that stem's note curving towards it ([`ties_towards`]) and it, or
//!   another tie of its chord, moved past the stems would lie on each other ([`keeps_path`]).
//!   Elsewhere it keeps its path from its head and crosses the stem: a tie attached to its heads
//!   reads as a tie, a stub away from them, or two ties lying on each other, do not.
//! - Shape: a filled crescent from two cubic curves, `tieEndpointThickness` at the ends and
//!   `tieMidpointThickness` in the middle; the visible arch grows with length and saturates,
//!   so short ties stay shallow and long ones do not tower: 3/4 of [`height`], which rises by
//!   [`RATIO`] per sp at first and levels off at [`HEIGHT_LIMIT`]: a 1.3 sp tie rises 0.3 sp,
//!   a 3.9 sp tie 0.55, an 11 sp tie 0.67.
//! - Across a line break: two halves, to the end of the first system and from the start of
//!   the next, in the same direction and at the same height.

use ariolos_score::frac::Frac;

use crate::font::{path_bounds, EngravingDefaults, Font};
use crate::ir::{EventKind, Mark, Measure, Piece, Side};
use crate::notation::{self, Dir, Notated};
use crate::scene::{PathCmd, Rect};

use super::columns::{Column, MeasureColumns, NoteLayout};
use super::staff_y;
use super::system::TIE_ACCIDENTAL_GAP;

/// Limit and first slope of the tie curve's control height ([`height`]; the visible arch is
/// 3/4 of it). In this form the two values follow LilyPond's default Tie height curve (an
/// arctangent with `height-limit` 1.0 and `ratio` 0.333) within 0.1 sp at every width. The
/// tallest arch (0.675) of a tie whose ends stand at a line's height keeps [`APEX_WHITE`]
/// under the next line with the thickest font's tie and staff line (0.22 and 0.13).
pub const HEIGHT_LIMIT: f32 = 0.9;
pub const RATIO: f32 = 0.4;
/// White between a staff line and the tie's middle, and its ends; the clearances add half the
/// font's staff line and tie thicknesses ([`apex_clearance`], [`end_clearance`]).
pub const APEX_WHITE: f32 = 0.15;
pub const END_WHITE: f32 = 0.1;
/// An outer tie inside the staff whose arch would keep less than this share of its natural
/// height in its space has its ends moved out instead, so its middle clears the line beyond.
pub const RAISE_BELOW: f32 = 0.75;
/// An outer tie over or under its heads (outside the staff): distance of its ends from the
/// heads' centres, and where along the heads it starts and ends (shares of the head width),
/// up and down: noteheads lean, so an upward tie starts further right.
pub const OUTER_DY: f32 = 0.6;
pub const OUTER_X_UP: (f32, f32) = (0.85, 0.25);
pub const OUTER_X_DOWN: (f32, f32) = (0.75, 0.15);
/// An outer tie on a line note inside the staff: distance of its ends from the line, and the
/// white between them and the heads, whose gap it spans, so the arch has the rest of the
/// space.
pub const BESIDE_DY: f32 = 0.25;
pub const BESIDE_GAP: f32 = 0.15;
/// A tie across the gap between line notes shorter than this goes beyond the next line instead,
/// over or under the heads, where it can be longer, when that line is the staff's outer line.
pub const MIN_BESIDE: f32 = 1.5;
/// An outer tie on a space note beyond the line its heads touch: distance past that line and
/// where along the heads it runs.
pub const BEYOND_DY: f32 = 0.25;
pub const BEYOND_X: (f32, f32) = (0.6, 0.4);
/// Horizontal gap of an inner tie's ends from the heads; vertical offset of an inner tie on
/// a line (into its space) and in a space (towards the far side, so the arch stays inside).
/// The gap equals LilyPond's `Tie` default `note-head-gap`.
pub const INNER_GAP: f32 = 0.2;
pub const INNER_LINE_DY: f32 = 0.25;
pub const INNER_SPACE_DY: f32 = -0.1;
/// Shortest tie; a shorter one over its heads reaches further over them.
pub const MIN_LENGTH: f32 = 1.2;
/// White between the dots of a tie's first chord and the tie, which starts after them
/// ([`dots_before`]).
pub const DOT_GAP: f32 = 0.12;
/// How far past a tie's start another note's dot stands at most for the tie to start after it
/// ([`dots_beside`]): a head moved right by a second, and its dot. A dot further on belongs to
/// a later moment.
const DOT_REACH: f32 = 3.0;
/// Room between a chord and the signs of the head its tie ends on ([`rods`]): the tie stops
/// before the signs and still reads as a tie.
pub const SIGN_ROOM: f32 = 1.2;
/// How far past its head's centre, on its own side, the end of a tie can run ([`in_path`]).
pub const END_REACH: f32 = 1.5;
/// Lowest visible arch, so a tie squeezed into a space still reads as a curve.
pub const MIN_ARCH: f32 = 0.1;
/// Farthest apart, in staff positions, that the tied heads of two crossed voices change the
/// sides of their ties ([`uncross`]): up to a fifth the two curves meet or cross.
pub const CROSSED_MAX: i32 = 4;
/// White kept between the end of an inner tie and another voice's head beside it
/// ([`heads_beside`]).
pub const BESIDE_HEAD_PAD: f32 = 0.1;
/// White between another voice's stem and the end of a tie that starts after it or ends before
/// it ([`stem_beside`]).
pub const STEM_GAP: f32 = 0.15;
/// The half of a tie broken at a line end or start moves past another voice's stem
/// ([`stem_beside`]) by less than this only, about a head's width: past a stem right at its
/// end, after its own head or dot, but not past another note's head as well, where it would
/// meet no head of its own and read as that note's.
pub const HALF_STEM_MOVE: f32 = 1.0;

/// An event in the piece: measure, index into [`crate::ir::Measure::voices`], event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NoteRef {
    pub measure: usize,
    pub voice: usize,
    pub event: usize,
}

/// A tie from one head to another (head indices are IR chord indices); `to` is `None` for a
/// tie that leads nowhere (nothing is drawn for it).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TieLink {
    pub from: NoteRef,
    pub from_head: usize,
    pub to: Option<(NoteRef, usize)>,
    /// The tie's direction, from [`direction`] over the ties that leave the same chord (a
    /// chord with one tied head ties it like a single note, away from the stem).
    pub dir: Dir,
    /// A side written on the source head takes precedence over automatic voice separation.
    forced: Option<Dir>,
    /// A clef interrupting the tie requires two horizontal halves.
    pub(super) across_clef: bool,
    /// Distance in staff steps to a tie of this chord explicitly facing this one.
    facing_steps: Option<i32>,
}

/// Every tie of the piece, from the notation's "tied" flags on the receiving heads: the
/// source is the previous main event of the same voice and branch, or the last one of the
/// same voice and branch in the previous measure.
pub fn collect(piece: &Piece, notated: &Notated, n: usize) -> Vec<TieLink> {
    let mut out = Vec::new();
    for mi in 0..n {
        let m = &piece.measures[mi];
        let Some(mn) = notated.measures.get(mi) else { continue };
        for (vi, vm) in m.voices.iter().enumerate() {
            let Some(vn) = mn.voices.get(vi) else { continue };
            for (ei, e) in vm.events.iter().enumerate() {
                if e.grace.is_some() {
                    continue;
                }
                let Some(notation::Item::Chord(heads)) = vn.events.get(ei).map(|x| &x.item) else { continue };
                for (hi, h) in heads.iter().enumerate() {
                    if !h.tied {
                        continue;
                    }
                    let EventKind::Chord(ir_heads) = &e.kind else { continue };
                    let sound = ir_heads[hi].sound;
                    // Previous main event in the same voice and branch.
                    let prev = vm.events[..ei].iter().rposition(|p| p.sub == e.sub && p.grace.is_none());
                    let source = match prev {
                        Some(p) => Some(NoteRef { measure: mi, voice: vi, event: p }),
                        None if mi > 0 => {
                            let pm = &piece.measures[mi - 1];
                            pm.voices.iter().position(|v| v.voice == vm.voice).and_then(|pvi| {
                                pm.voices[pvi]
                                    .events
                                    .iter()
                                    .rposition(|p| p.sub == e.sub && p.grace.is_none())
                                    .map(|p| NoteRef { measure: mi - 1, voice: pvi, event: p })
                            })
                        }
                        None => None,
                    };
                    let Some(src) = source else { continue };
                    let sev = &piece.measures[src.measure].voices[src.voice].events[src.event];
                    let EventKind::Chord(sh) = &sev.kind else { continue };
                    if let Some(k) = sh.iter().position(|x| x.tie && x.sound == sound) {
                        let to = Some((NoteRef { measure: mi, voice: vi, event: ei }, hi));
                        let forced = match sh[k].tie_side {
                            Side::Above => Some(Dir::Up),
                            Side::Below => Some(Dir::Down),
                            Side::Auto => None,
                        };
                        let staff = piece.staff_of(vm.voice, e);
                        let across_clef = {
                            let changes = |measure: &Measure, a, b| {
                                measure.clef_changes.iter().any(|c| c.staff == staff && a < c.onset && c.onset <= b)
                            };
                            if src.measure == mi {
                                changes(m, sev.onset, e.onset)
                            } else {
                                let previous = &piece.measures[src.measure];
                                changes(previous, sev.onset, previous.length)
                                    || m.staves.get(staff).is_some_and(|s| s.clef_change)
                                    || m.clef_changes.iter().any(|c| c.staff == staff && c.onset.is_zero())
                            }
                        };
                        let link = TieLink { from: src, from_head: k, to, dir: Dir::Up, forced, across_clef, facing_steps: None };
                        if !out.iter().any(|l: &TieLink| l.from == link.from && l.from_head == k && l.to == to) {
                            out.push(link);
                        }
                    }
                }
            }
        }
    }
    // Directions per starting chord, over its tied heads only.
    for i in 0..out.len() {
        let from = out[i].from;
        let Some(en) = notated.measures.get(from.measure).and_then(|m| m.voices.get(from.voice)).and_then(|v| v.events.get(from.event)) else {
            continue;
        };
        let notation::Item::Chord(heads) = &en.item else { continue };
        let pos_of = |h: usize| heads.get(h).map_or(0, |x| x.pos);
        let mut tied: Vec<(i32, usize)> = out.iter().filter(|l| l.from == from).map(|l| (pos_of(l.from_head), l.from_head)).collect();
        let marks = &piece.measures[from.measure].voices[from.voice].events[from.event].marks;
        for mark in marks {
            if let Mark::LaissezVibrer { head, .. } = mark {
                tied.extend(heads.iter().enumerate().filter(|(i, _)| head.is_none_or(|k| k as usize == *i))
                    .map(|(i, h)| (h.pos, i)));
            }
        }
        tied.sort_unstable();
        tied.dedup();
        let me = (pos_of(out[i].from_head), out[i].from_head);
        let rank = tied.iter().position(|&t| t == me).unwrap_or(0);
        out[i].dir = out[i].forced.unwrap_or_else(|| direction(en.stem, en.voice_dir, me.0, rank, tied.len()));
    }
    uncross(piece, notated, &mut out);
    // The lower and upper notes can have ties explicitly facing each other.
    // Allocate each half of the available space, preserving both written directions.
    for i in 0..out.len() {
        let l = out[i];
        if l.forced.is_none() { continue; }
        let notation::Item::Chord(heads) = &notated.measures[l.from.measure].voices[l.from.voice].events[l.from.event].item else { continue };
        let mut nearest = l.facing_steps;
        for other in out.iter_mut().filter(|o| o.from == l.from && o.dir != l.dir) {
            let steps = (heads[other.from_head].pos - heads[l.from_head].pos) * l.dir.sign();
            if (1..=4).contains(&steps) {
                other.facing_steps = Some(other.facing_steps.map_or(steps, |old| old.min(steps)));
                nearest = Some(nearest.map_or(steps, |old| old.min(steps)));
            }
        }
        out[i].facing_steps = nearest;
    }
    out
}

/// Crossed voices ([`CROSSED_MAX`]): where the ties of two voices of one staff sound together,
/// the one curving up on the lower head and the one curving down on the upper head, they turn
/// apart: the lower head's down, the upper head's up. Their chords' ties beyond them turn
/// with them, so the two chords tie like one. So the ties never cross, lie on each other or run
/// through the other voice's head, and their stubs at a line start never draw an X before a
/// sign. A tie alone of such a pair, or the ties of a chord, turn away from the other voice's
/// untied head they would curve into. `links` in the order of [`collect`].
fn uncross(piece: &Piece, notated: &Notated, links: &mut [TieLink]) {
    struct End {
        staff: usize,
        measure: usize,
        onset: Frac,
        pos: i32,
    }
    let end = |r: NoteRef, head: usize| -> Option<End> {
        let vm = piece.measures.get(r.measure)?.voices.get(r.voice)?;
        let e = vm.events.get(r.event)?;
        let (onset, staff) = (e.onset, piece.staff_of(vm.voice, e));
        let notation::Item::Chord(heads) = &notated.measures.get(r.measure)?.voices.get(r.voice)?.events.get(r.event)?.item else { return None };
        Some(End { staff, measure: r.measure, onset, pos: heads.get(head)?.pos })
    };
    let ends: Vec<Option<(End, End)>> = links.iter().map(|l| end(l.from, l.from_head).zip(l.to.and_then(|(r, h)| end(r, h)))).collect();
    let voiced: Vec<Dir> = links.iter().map(|l| l.dir).collect();
    let mut chords: Vec<Vec<usize>> = Vec::new();
    let mut chord_of: std::collections::HashMap<NoteRef, usize> = std::collections::HashMap::new();
    for (i, l) in links.iter().enumerate() {
        let c = *chord_of.entry(l.from).or_insert_with(|| {
            chords.push(Vec::new());
            chords.len() - 1
        });
        chords[c].push(i);
    }
    let forced: Vec<bool> = chords.iter().map(|c| c.iter().any(|&i| links[i].forced.is_some())).collect();
    let mut turned = vec![false; links.len()];
    for i in 0..links.len() {
        let Some((from_i, to_i)) = &ends[i] else { continue };
        for j in i + 1..links.len() {
            let Some((from_j, to_j)) = &ends[j] else { continue };
            // Ties are listed by the measure they end in: one that sounds with tie `i` ends at
            // most a measure later.
            if to_j.measure > to_i.measure + 1 {
                break;
            }
            let at = |e: &End| (e.measure, e.onset);
            let together = from_i.staff == from_j.staff && at(from_i) < at(to_j) && at(from_j) < at(to_i);
            let (ci, cj) = (chord_of[&links[i].from], chord_of[&links[j].from]);
            if !together || ci == cj || voiced[i] == voiced[j] || forced[ci] || forced[cj] {
                continue;
            }
            // The crossed pair: the lower head's tie curves up, the upper head's down.
            let (lower, upper) = if voiced[i] == Dir::Up { (i, j) } else { (j, i) };
            let pos = |i: usize| ends[i].as_ref().map_or(0, |e| e.0.pos);
            if !(1..=CROSSED_MAX).contains(&(pos(upper) - pos(lower))) {
                continue;
            }
            for (tie, dir) in [(lower, Dir::Down), (upper, Dir::Up)] {
                for &k in &chords[chord_of[&links[tie].from]] {
                    if (pos(k) - pos(tie)) * if dir == Dir::Up { 1 } else { -1 } >= 0 {
                        links[k].dir = dir;
                        turned[k] = true;
                    }
                }
            }
        }
    }
    // Where only one voice ties: the ties of a chord, all on one side (or the tie of a single
    // note), whose outermost tie on that side curves into an untied head of another voice
    // standing beside it at its start or its end, at most [`CROSSED_MAX`] away, with none beyond
    // the outermost tie on the other side, take the other side: the upper head of the crossed
    // pair ties above, the lower one below. The chord's ties then run between its heads, as a
    // chord's ties do.
    for chord in &chords {
        let dir = links[chord[0]].dir;
        if chord.iter().any(|&i| links[i].forced.is_some() || turned[i] || ends[i].is_none() || links[i].dir != dir) {
            continue;
        }
        let s = if dir == Dir::Up { 1 } else { -1 };
        let pos = |i: usize| ends[i].as_ref().map_or(0, |e| e.0.pos);
        let (Some(&outer), Some(&inner)) = (chord.iter().max_by_key(|&&i| s * pos(i)), chord.iter().min_by_key(|&&i| s * pos(i))) else { continue };
        // Whether an untied head of another voice stands within [`CROSSED_MAX`] beyond the
        // head of tie `i`, at its start or end, on the side `sign` (1: the tie's).
        let beside = |i: usize, sign: i32| {
            let Some((from_i, to_i)) = &ends[i] else { return false };
            [(links[i].from, from_i), (links[i].to.map_or(links[i].from, |t| t.0), to_i)]
                .into_iter()
                .any(|(r, at)| untied_beside(piece, notated, r, at.staff).into_iter().any(|q| (1..=CROSSED_MAX).contains(&(sign * s * (q - at.pos)))))
        };
        if beside(outer, 1) && !beside(inner, -1) {
            let flipped = if dir == Dir::Up { Dir::Down } else { Dir::Up };
            for &i in chord {
                links[i].dir = flipped;
            }
        }
    }
}

/// Staff positions of the heads at the moment of event `r` of other voices of staff `staff`
/// (or other `<< \\ >>` branches of its own) that no tie starts or ends at ([`uncross`]).
fn untied_beside(piece: &Piece, notated: &Notated, r: NoteRef, staff: usize) -> Vec<i32> {
    let Some(m) = piece.measures.get(r.measure) else { return Vec::new() };
    let Some(e) = m.voices.get(r.voice).and_then(|vm| vm.events.get(r.event)) else { return Vec::new() };
    let mut out = Vec::new();
    for (vi, vm) in m.voices.iter().enumerate() {
        for (ei, o) in vm.events.iter().enumerate() {
            if piece.staff_of(vm.voice, o) != staff || (vi == r.voice && o.sub == e.sub) || o.grace.is_some() || o.onset != e.onset {
                continue;
            }
            let EventKind::Chord(ir) = &o.kind else { continue };
            let Some(notation::Item::Chord(heads)) = notated.measures.get(r.measure).and_then(|mn| mn.voices.get(vi)).and_then(|v| v.events.get(ei)).map(|x| &x.item) else {
                continue;
            };
            out.extend(heads.iter().zip(ir).filter(|(h, x)| !h.tied && !x.tie).map(|(h, _)| h.pos));
        }
    }
    out
}

/// Whether a tie in direction `dir` from or to head `r` (index into `n.heads`, bottom up) is the
/// outermost tie on its side of the chord, or the tie of a single note: it runs over or beside
/// its heads; every other runs between them.
pub fn is_outer(n: &NoteLayout, r: usize, dir: Dir) -> bool {
    let count = n.heads.len();
    count == 1 || (dir == Dir::Up && r + 1 == count) || (dir == Dir::Down && r == 0)
}

/// The right edge, in column x plus `cx`, of the dots a tie from head `r` of `n` (index into
/// `n.heads`) in direction `dir` starts after: all of its chord's for a tie between the heads,
/// those on its side within a step of its head for an outer one; `None` where none is in its
/// way.
pub fn dots_before(n: &NoteLayout, r: usize, dir: Dir, cx: f32) -> Option<f32> {
    let h = n.heads.get(r)?;
    if n.dots.is_empty() {
        return None;
    }
    let side_ok = |p: i32| if dir == Dir::Up { p > h.pos } else { p < h.pos };
    let relevant = !is_outer(n, r, dir) || n.dots.iter().any(|d| side_ok(d.pos) && (d.pos - h.pos).abs() <= 1);
    relevant.then(|| n.dots.iter().map(|d| cx + d.x + 0.4 * n.scale).fold(f32::NEG_INFINITY, f32::max))
}

/// An inner tie's end runs beside its head at the head's height ([`end_point`]). Where ink of
/// another note of the column stands there, the end moves past it instead of running through
/// it: at the start, a head of another voice right of the tied head and that head's dot
/// (crossed voices a second apart, the tied head of one voice's chord facing the other voice);
/// at the end, such a head left of the end head, and the signs of heads at or left of it (that
/// voice's chord, or another head of the tie's own chord). The signs at the end head's own
/// position and those of a chord right of it are [`signs_left`]'s. Returns, in column x, the
/// right edge of what stands right of the head a tie starts from (`at_start`), else the left
/// edge of what stands left of the head it ends on; `None` for an outer tie or where nothing
/// stands in the end's path: its height and half a space towards its arch, with
/// [`BESIDE_HEAD_PAD`] of white.
pub fn heads_beside(column: &[NoteLayout], n: &NoteLayout, head: usize, dir: Dir, at_start: bool) -> Option<f32> {
    let r = n.heads.iter().position(|h| h.index == head)?;
    if is_outer(n, r, dir) {
        return None;
    }
    let h = n.heads[r];
    let s = if dir == Dir::Up { -1.0 } else { 1.0 };
    let y = staff_y(h.pos as f32);
    let on_line = (y - y.round()).abs() < 1e-3;
    let y = y + s * if on_line { INNER_LINE_DY } else { INNER_SPACE_DY };
    let (top, bottom) = (y.min(y + s * 0.5), y.max(y + s * 0.5));
    let meets = |y0: f32, y1: f32| y1 + BESIDE_HEAD_PAD > top && y0 - BESIDE_HEAD_PAD < bottom;
    let mut edge: Option<f32> = None;
    let mut add = |x: f32| edge = Some(edge.map_or(x, |e| if at_start { e.max(x) } else { e.min(x) }));
    for o in column.iter().filter(|o| o.staff == n.staff) {
        if (o.voice, o.event) != (n.voice, n.event) {
            for g in &o.heads {
                let gy = staff_y(g.pos as f32);
                if !meets(gy - 0.5, gy + 0.5) {
                    continue;
                }
                if at_start && g.x > h.x + 0.1 {
                    add(g.x + g.width);
                } else if !at_start && g.x < h.x - 0.1 {
                    add(g.x);
                }
            }
            // A dot: a disc 0.4 sp wide from its x, as a tie's own dots are counted
            // (`draw_tie` in [`super::system`]).
            for d in o.dots.iter().filter(|d| at_start && d.x > h.x + 0.1) {
                let dy = staff_y(d.pos as f32);
                if meets(dy - 0.2 * o.scale, dy + 0.2 * o.scale) {
                    add(d.x + 0.4 * o.scale);
                }
            }
        }
        for a in o.accidentals.iter().filter(|a| !at_start && a.pos != h.pos && a.bounds.x0 < h.x) {
            let right_of = o.heads.iter().any(|g| g.index == a.head && g.x > h.x + 0.1);
            if !right_of && meets(a.bounds.y0, a.bounds.y1) {
                add(a.bounds.x0);
            }
        }
    }
    edge
}

/// Whether the end of a tie in direction `dir` on a head at staff y `y` runs through the
/// heights of `sign` (a sign's box, staff y). For the signs of a chord moved right of the
/// tied head's chord (crossed voices), which stand left of both chords.
pub fn in_path(y: f32, dir: Dir, sign: &Rect) -> bool {
    let far = y + if dir == Dir::Up { -END_REACH } else { END_REACH };
    sign.y0 < y.max(far) && sign.y1 > y.min(far)
}

/// The signs a tie ending on head `head` of `to` stops before, among the notes of its
/// column: those at the head's staff position (its own, and that of a head of another
/// alteration beside it), and those of a chord standing right of the head that lie in the
/// tie's path ([`in_path`]). Returns their left edge in column x.
pub fn signs_left(column: &[NoteLayout], to: &NoteLayout, head: usize, dir: Dir) -> Option<f32> {
    let h = to.heads.iter().find(|h| h.index == head)?;
    let y = staff_y(h.pos as f32);
    let left = column
        .iter()
        .filter(|o| o.staff == to.staff)
        .flat_map(|o| o.accidentals.iter().map(move |a| (o, a)))
        .filter(|(o, a)| a.pos == h.pos || (o.heads.iter().any(|g| g.index == a.head && g.x > h.x + 0.1) && in_path(y, dir, &a.bounds)))
        .map(|(_, a)| a.bounds.x0)
        .fold(f32::INFINITY, f32::min);
    left.is_finite().then_some(left)
}

/// Another voice's stem beside the head a tie starts from or ends on, in that head's column,
/// standing in the tie's path: right of where it starts (`at_start`), else left of where it
/// ends, within the tie's ends (`ink.x0..ink.x1`, column x), its height meeting the tie's ink
/// (`ink.y0..ink.y1`, staff y). That happens where crossed voices stand a second to a fifth
/// apart and the other voice's head stands beside the tied one. The stems of notes `skip` names
/// are left out: those whose ties the tie would lie on there ([`keeps_path`]). Returns, in
/// column x, the right edge of the rightmost such stem at the start, else the left edge of the
/// leftmost at the end: the tie starts after it, or ends before it, with [`STEM_GAP`] of white
/// ([`rods`] keeps its least length inside a bar; where the tie would not stay attached, the
/// drawing keeps its path from its head, across the stem, [`keeps_stem_move`]). A stem of a
/// later moment under the tie is not beside it: the tie crosses it.
pub fn stem_beside(column: &[NoteLayout], n: &NoteLayout, ink: &Rect, at_start: bool, skip: impl Fn(&NoteLayout) -> bool) -> Option<f32> {
    let mut edge: Option<f32> = None;
    for o in column.iter().filter(|o| o.staff == n.staff && (o.voice, o.event) != (n.voice, n.event)) {
        let Some(st) = &o.stem else { continue };
        let half = st.thickness / 2.0;
        let (lo, hi) = (st.base_y.min(st.tip_y), st.base_y.max(st.tip_y));
        if hi < ink.y0 || lo > ink.y1 || st.x + half <= ink.x0 || st.x - half >= ink.x1 || skip(o) {
            continue;
        }
        edge = Some(match (edge, at_start) {
            (None, true) => st.x + half,
            (None, false) => st.x - half,
            (Some(e), true) => e.max(st.x + half),
            (Some(e), false) => e.min(st.x - half),
        });
    }
    edge
}

/// The right edge, in column x, of another note's dots standing where a tie starts ([`stem_beside`]'s
/// `ink`, within [`DOT_REACH`] of its start): a dot that crossed voices a second apart set
/// below or above their own head stands in the tie's path. The tie starts after it, as after its
/// own chord's dots ([`dots_before`]).
fn dots_beside(column: &[NoteLayout], n: &NoteLayout, ink: &Rect) -> Option<f32> {
    column
        .iter()
        .filter(|o| o.staff == n.staff && (o.voice, o.event) != (n.voice, n.event))
        .flat_map(|o| o.dots.iter().map(move |dot| (dot, 0.2 * o.scale)))
        .filter(|(dot, half)| {
            let y = staff_y(dot.pos as f32);
            dot.x + 2.0 * half > ink.x0 && dot.x < ink.x0 + DOT_REACH && y + half + DOT_GAP > ink.y0 && y - half - DOT_GAP < ink.y1
        })
        .map(|(dot, half)| dot.x + 2.0 * half)
        .reduce(f32::max)
}

/// Whether a tie takes the ends `moved` (x0, x1) that another voice's stem beside its head gives
/// it ([`stem_beside`]) instead of `unmoved`, its path from its heads: only where it stays
/// attached, keeping its least length ([`MIN_LENGTH`]) after the stem and, as the half of a tie
/// broken at a line end or start (`whole` false), which has only its one head, moving less
/// than [`HALF_STEM_MOVE`]. Elsewhere it keeps its path and crosses the stem: a stub away from
/// its head reads as a stray mark, a tie through a stem still reads as a tie.
pub fn keeps_stem_move(unmoved: (f32, f32), moved: (f32, f32), whole: bool) -> bool {
    let shift = (moved.0 - unmoved.0).max(unmoved.1 - moved.1);
    moved.1 - moved.0 >= MIN_LENGTH - 1e-3 && (whole || shift < HALF_STEM_MOVE)
}

/// The ties that leave event `at` (`at_start`) or end on it, with the head of `at` each starts
/// from or ends on. `links` are the piece's ties ([`collect`]).
fn at_moment(links: &[TieLink], at: NoteRef, at_start: bool) -> impl Iterator<Item = (&TieLink, usize)> {
    // [`collect`] lists the ties by the measure they end in: one leaving `at` ends there or a
    // measure later.
    let ending = |l: &TieLink| l.to.map_or(0, |t| t.0.measure);
    let last = if at_start { at.measure + 1 } else { at.measure };
    let near = &links[links.partition_point(|l| ending(l) < at.measure)..links.partition_point(|l| ending(l) <= last)];
    near.iter().filter_map(move |l| if at_start { (l.from == at).then_some((l, l.from_head)) } else { l.to.filter(|t| t.0 == at).map(|t| (l, t.1)) })
}

/// The ties of a chord at one moment: those leaving event `at` (`at_start`), or those ending on
/// it.
pub fn chord_ties(links: &[TieLink], at: NoteRef, at_start: bool) -> impl Iterator<Item = &TieLink> {
    at_moment(links, at, at_start).map(|(l, _)| l)
}

/// The ties of note `o`, standing in the column of measure `measure` where a tie in direction
/// `dir` starts (`at_start`) or ends on a head at staff position `pos`, that curve at that
/// moment towards that tie: they leave `o` there (or end on it) from a head at most
/// [`CROSSED_MAX`] beyond `pos` on the tie's side, curving back towards it. Crossed voices whose ties keep their
/// voices' sides ([`uncross`] does not turn them where one voice ties a chord's two heads).
/// `links` are the piece's ties ([`collect`]).
pub fn ties_towards<'a>(links: &'a [TieLink], o: &'a NoteLayout, measure: usize, at_start: bool, pos: i32, dir: Dir) -> impl Iterator<Item = &'a TieLink> {
    let at = NoteRef { measure, voice: o.voice, event: o.event };
    let s = if dir == Dir::Up { 1 } else { -1 };
    at_moment(links, at, at_start)
        .filter(move |(l, h)| l.dir != dir && o.heads.iter().any(|g| g.index == *h && (1..=CROSSED_MAX).contains(&(s * (g.pos - pos)))))
        .map(|(l, _)| l)
}

/// Whether two ties lie on each other: the span they share is most (over three quarters) of the
/// shorter one's, and their ink boxes meet in height. Two ties that cross, their ends a head
/// apart, share less; the ties of a chord stand in spaces of their own, and so do crossed
/// voices' ties that curve towards each other from heads a line apart or further.
pub fn lie_on_each_other(a: &Rect, b: &Rect) -> bool {
    let shared = a.x1.min(b.x1) - a.x0.max(b.x0);
    shared > 0.75 * (a.x1 - a.x0).min(b.x1 - b.x0) && a.y0 < b.y1 && b.y0 < a.y1
}

/// Whether a tie keeps its path across the stem of another voice's note beside its start or
/// end ([`stem_beside`]) rather than moving past it: where a tie of that note that curves
/// towards it (`towards`, [`ties_towards`]) and a tie of its own chord there (`chord`,
/// [`chord_ties`]: itself or another), both drawn with the stem rule (`ruled`: their ink
/// boxes, `None` where not drawn), would lie on each other ([`lie_on_each_other`]). Moved past
/// the stems, those two would lie on each other between them, each away from one of its heads;
/// a tie through a stem still reads as a tie. The chord's other ties keep their paths with it,
/// so its ties end together at its heads: that stem is crossed either way. Where no two such
/// ties would lie on each other (the other voice's tie in another space, or arching over the
/// tied head), the tie moves past the stem.
pub fn keeps_path<'a>(towards: impl Iterator<Item = &'a TieLink>, chord: impl Iterator<Item = &'a TieLink>, ruled: impl Fn(&TieLink) -> Option<Rect>) -> bool {
    let towards: Vec<(Dir, Rect)> = towards.filter_map(|m| ruled(m).map(|b| (m.dir, b))).collect();
    if towards.is_empty() {
        return false;
    }
    chord.filter_map(|c| ruled(c).map(|b| (c.dir, b))).any(|(dir, b)| towards.iter().any(|(m_dir, m)| *m_dir != dir && lie_on_each_other(&b, m)))
}

/// The ink box of a tie from `(x0, y0)` to `(x1, y1)` curving towards `dir` ([`path`]).
pub fn ink(x0: f32, y0: f32, x1: f32, y1: f32, dir: Dir, d: &EngravingDefaults) -> Rect {
    path_bounds(&path(x0, y0, x1, y1, dir, d)).unwrap_or(Rect { x0, y0: y0.min(y1), x1, y1: y0.max(y1) })
}

/// A tied note as placed: the notes of its column, the note, the column's x.
#[derive(Debug, Clone, Copy)]
pub struct Placed<'a> {
    pub column: &'a [NoteLayout],
    pub note: &'a NoteLayout,
    pub cx: f32,
}

/// A written repeat or let-ring tie has one note and a fixed short reach. Store its
/// column-relative geometry once so spacing and the drawn curve agree at line breaks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HalfTie {
    pub staff: usize,
    pub voice: usize,
    pub event: usize,
    /// Written repeat or let-ring mark, or the starting head of a tie interrupted by a clef.
    pub source: HalfSource,
    pub dir: Dir,
    pub x0: f32,
    pub x1: f32,
    pub y: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HalfSource {
    Mark(u16),
    Tie(NoteRef, u16),
}

const HALF_LENGTH: f32 = 1.75;

fn half_mark(mark: &Mark) -> Option<(bool, Side, Option<u16>)> {
    match mark {
        Mark::RepeatTie { side, head } => Some((true, *side, *head)),
        Mark::LaissezVibrer { side, head } => Some((false, *side, *head)),
        _ => None,
    }
}

pub(super) fn place_half_ties(m: &Measure, mn: &notation::MeasureNotation, col: &mut Column, staff: usize, font: &Font,
    incoming: impl Fn(usize, usize, usize) -> Option<Dir>) {
    let d = font.defaults();
    for n in col.notes.iter().filter(|n| n.staff == staff && !n.heads.is_empty()) {
        let event = &m.voices[n.voice].events[n.event];
        if !event.marks.iter().any(|mark| half_mark(mark).is_some()) {
            continue;
        }
        let EventKind::Chord(heads) = &event.kind else { continue };
        let en = &mn.voices[n.voice].events[n.event];
        let notation::Item::Chord(printed) = &en.item else { continue };
        for left in [true, false] {
            // Each head belongs either to its own written mark or to the chord-wide one.
            let marked: Vec<_> = n.heads.iter().map(|h| {
                let mut whole = None;
                for (k, mark) in event.marks.iter().enumerate() {
                    let Some((incoming, side, member)) = half_mark(mark) else { continue };
                    if incoming != left { continue; }
                    if member == Some(h.index as u16) { return Some((k, side)); }
                    if member.is_none() { whole = Some((k, side)); }
                }
                whole
            }).collect();
            let participates = |r: usize| {
                let i = n.heads[r].index;
                marked[r].is_some() || if left { printed[i].tied } else { heads[i].tie }
            };
            let count = (0..n.heads.len()).filter(|&r| participates(r)).count();
            let mut rank = 0;
            for (r, h) in n.heads.iter().enumerate() {
                if !participates(r) { continue; }
                let automatic = direction(en.stem, en.voice_dir, h.pos, rank, count);
                rank += 1;
                let Some((mark, side)) = marked[r] else { continue };
                if !left && heads[h.index].tie { continue; }
                // A repeat tie and a real incoming tie are separate written signs. Put an
                // automatic repeat on the free side of its head. An explicitly requested
                // common side takes a second lane so the two crescents remain distinguishable.
                let full = if left && printed[h.index].tied { incoming(n.voice, n.event, h.index) } else { None };
                let dir = match (side, full) {
                    (Side::Above, _) | (Side::Auto, Some(Dir::Down)) => Dir::Up,
                    (Side::Below, _) | (Side::Auto, Some(Dir::Up)) => Dir::Down,
                    (Side::Auto, None) => automatic,
                };
                let s = if dir == Dir::Up { -1.0 } else { 1.0 };
                let length = HALF_LENGTH * n.scale;
                let end = TieEnd {
                    x0: h.x, x1: h.x + h.width, y: staff_y(h.pos as f32),
                    outer: is_outer(n, r, dir), dots_x1: None,
                };
                let (_, y, _) = end_point(&end, !left, s, false);
                let y = if end.outer { raised(y, s, length, d) } else { y };
                // The short arc stays beside the head, inside the long arc.
                // Its tip starts on the far side of the centre so the short
                // arch still reads in the written direction.
                let y = if full == Some(dir) { end.y - s * 0.4 * n.scale } else { y };
                let beside = heads_beside(&col.notes, n, h.index, dir, !left);
                let (x0, x1) = if left {
                    let mut end = h.x.min(beside.unwrap_or(h.x)) - INNER_GAP;
                    if let Some(sign) = signs_left(&col.notes, n, h.index, dir) {
                        end = end.min(sign - TIE_ACCIDENTAL_GAP);
                    }
                    (end - length, end)
                } else {
                    let right = h.x + h.width;
                    let mut start = right.max(beside.unwrap_or(right)) + INNER_GAP;
                    if let Some(last_dot) = n.dots.iter().map(|dot| dot.x).reduce(f32::max) {
                        let width = super::columns::bbox(font, crate::smufl::AUGMENTATION_DOT, n.scale).x1;
                        start = start.max(last_dot + width + DOT_GAP);
                    }
                    (start, start + length)
                };
                col.extents[staff].add(ink(x0, y, x1, y, dir, d));
                col.half_ties.push(HalfTie { staff, voice: n.voice, event: n.event, source: HalfSource::Mark(mark as u16), dir, x0, x1, y });
            }
        }
    }
}

/// A held pitch may jump several staff positions at a clef. Give each head the
/// same local end as at a system break. Reserve both arcs in the columns *before*
/// placing the clef, including the space before a restated accidental.
pub(super) fn place_clef_halves(k: usize, columns: &mut [Column], links: &[TieLink], d: &EngravingDefaults) {
    // Links are ordered by target. The source can be at most one measure earlier.
    let target = |l: &TieLink| l.to.map_or(l.from.measure, |(at, _)| at.measure);
    let lo = links.partition_point(|l| target(l) < k);
    let hi = links.partition_point(|l| target(l) <= k + 1);
    let mut halves = Vec::new();
    for link in links[lo..hi].iter().filter(|l| l.across_clef) {
        let Some((end, _)) = link.to else { continue };
        for (start, at) in [(true, link.from), (false, end)] {
            if at.measure != k { continue; }
            let Some((ci, col, n)) = columns.iter().enumerate().find_map(|(i, c)| {
                c.notes.iter().find(|n| n.voice == at.voice && n.event == at.event).map(|n| (i, c, n))
            }) else { continue };
            let p = Placed { column: &col.notes, note: n, cx: 0.0 };
            let extent = col.extents[n.staff];
            let room = HALF_LENGTH + BESIDE_GAP;
            let Some((x0, y, x1, _)) = drawn_ends(link, start.then_some(p), (!start).then_some(p),
                extent.left - room, extent.right + room, d, |_, _| false) else { continue };
            halves.push((ci, HalfTie {
                staff: n.staff, voice: n.voice, event: n.event, dir: link.dir, x0, x1, y,
                source: HalfSource::Tie(link.from, link.from_head as u16),
            }));
        }
    }
    // Chord members share the same starting extent.
    for (ci, half) in halves {
        let col = &mut columns[ci];
        col.extents[half.staff].add(ink(half.x0, half.y, half.x1, half.y, half.dir, d));
        col.half_ties.push(half);
    }
}

/// The ends `(x0, y0, x1, y1)` of tie `l` as drawn (x as the columns' `cx`, staff y), from
/// `from` to `to`; `None` for the half of a tie broken at a line, which begins at `line_start`
/// or ends at `line_end`. [`endpoints`]; an inner tie's end past another voice's head, dot or
/// sign beside it ([`heads_beside`]); its end before the signs there ([`signs_left`]); past
/// another voice's stem beside its heads where it stays attached ([`stem_beside`],
/// [`keeps_stem_move`]), except the stems of the notes `keep(note, at_start)` names. `None`
/// where neither head is drawn.
pub fn drawn_ends(l: &TieLink, from: Option<Placed>, to: Option<Placed>, line_start: f32, line_end: f32, d: &EngravingDefaults, keep: impl Fn(&NoteLayout, bool) -> bool) -> Option<(f32, f32, f32, f32)> {
    let to_head = l.to.map_or(0, |t| t.1);
    // Direction from the starting note when it is here, else from the ending one.
    let (dir_note, head_index) = match (&from, &to) {
        (Some(p), _) => (p.note, l.from_head),
        (None, Some(p)) => (p.note, to_head),
        _ => return None,
    };
    if !dir_note.heads.iter().any(|h| h.index == head_index) {
        return None;
    }
    let dir = l.dir;
    let end_of = |p: &Placed, index: usize, start: bool| -> Option<TieEnd> {
        let r = p.note.heads.iter().position(|h| h.index == index)?;
        let h = p.note.heads[r];
        let dots_x1 = if start { dots_before(p.note, r, dir, p.cx) } else { None };
        Some(TieEnd { x0: p.cx + h.x, x1: p.cx + h.x + h.width, y: staff_y(h.pos as f32), outer: is_outer(p.note, r, dir), dots_x1 })
    };
    let start = from.as_ref().and_then(|p| end_of(p, l.from_head, true));
    let end = to.as_ref().and_then(|p| end_of(p, to_head, false));
    if start.is_none() && end.is_none() {
        return None;
    }
    let (mut x0, mut y0, mut x1, mut y1) = endpoints(start, end, dir, line_start, line_end, d);
    if l.facing_steps.is_some() {
        // Attach beside the head, just outside the shared space. The two
        // arches can then face inwards without crossing at their widest point.
        let offset = dir.sign() as f32 * END_WHITE;
        y0 = start.or(end)?.y + offset;
        y1 = end.or(start)?.y + offset;
    }
    // An inner tie's end moves past another voice's head and dot standing beside it at its
    // height, and stops before a sign there ([`heads_beside`]); the spacing keeps the tie its
    // least length ([`rods`]).
    if let Some(p) = &from {
        if let Some(right) = heads_beside(p.column, p.note, l.from_head, dir, true) {
            x0 = x0.max(p.cx + right + INNER_GAP);
            x1 = x1.max(x0 + 0.3);
        }
    }
    if let Some(p) = &to {
        if let Some(left) = heads_beside(p.column, p.note, to_head, dir, false) {
            x1 = x1.min(p.cx + left - INNER_GAP).max(x0 + 0.3);
        }
        // A tie ends before the signs at its end head's staff position (its own, and that of
        // a head of another alteration beside it): the sign printed again at a line start
        // ([`super::columns::line_start_notation`]), a forced one, or the signs of a tied head
        // beside a struck one; and before the signs of crossed voices in its path
        // ([`signs_left`]). It always stops before the sign, so it never crosses it.
        if let Some(left) = signs_left(p.column, p.note, to_head, dir) {
            x1 = x1.min(p.cx + left - TIE_ACCIDENTAL_GAP).max(x0 + 0.3);
        }
    }
    // A tie starts after, or ends before, another voice's stem beside its head that it would
    // cross (crossed voices, the other head standing beside the tied one); the spacing keeps it
    // its least length inside a bar ([`stem_beside`], [`rods`]). Only where it stays attached
    // ([`keeps_stem_move`]): keeping its least length after the stem, and a half of a tie broken
    // at a line end or start, which has only its one head, moving only past a stem right at its
    // end. Elsewhere the tie keeps its path from its head and crosses the stem.
    let ink_at = |x0: f32, x1: f32, cx: f32| {
        let b = ink(x0, y0, x1, y1, dir, d);
        Rect { x0: x0 - cx, y0: b.y0, x1: x1 - cx, y1: b.y1 }
    };
    if let Some(p) = &from {
        if let Some(right) = dots_beside(p.column, p.note, &ink_at(x0, x1, p.cx)) {
            x0 = x0.max(p.cx + right + DOT_GAP);
            x1 = x1.max(x0 + 0.3);
        }
    }
    let unmoved = (x0, x1);
    if let Some(p) = &from {
        if let Some(right) = stem_beside(p.column, p.note, &ink_at(x0, x1, p.cx), true, |o| keep(o, true)) {
            x0 = x0.max(p.cx + right + STEM_GAP);
            x1 = x1.max(x0 + 0.3);
        }
    }
    if let Some(p) = &to {
        if let Some(left) = stem_beside(p.column, p.note, &ink_at(x0, x1, p.cx), false, |o| keep(o, false)) {
            x1 = x1.min(p.cx + left - STEM_GAP).max(x0 + 0.3);
        }
    }
    if (x0, x1) != unmoved && !keeps_stem_move(unmoved, (x0, x1), from.is_some() && to.is_some()) {
        (x0, x1) = unmoved;
    }
    Some((x0, y0, x1, y1))
}

/// Rods `(column, column, least distance)` of measure `k` for [`super::spacing::add_rods`]: a
/// tie inside the measure that stops before signs ([`signs_left`]: a forced one, those of a
/// tied head beside a struck one, those of crossed voices) keeps [`SIGN_ROOM`] between where
/// it starts (its chord, or past another voice's head or dot beside it) and the signs; an inner
/// tie whose end moves past another note's head, dot or sign ([`heads_beside`]) keeps
/// [`MIN_LENGTH`] from where it starts (after its chord's dots too, [`dots_before`]), so it
/// never shrinks to a stub between a dot and a sign; so does a tie that starts after, or ends
/// before, another voice's stem beside its head ([`stem_beside`]), from its ends as drawn, and
/// the room before the signs counts from after that stem.
/// `links` are the piece's ties ([`collect`]), for their directions; `d` the font's defaults.
pub fn rods(piece: &Piece, k: usize, mn: &notation::MeasureNotation, cols: &MeasureColumns, links: &[TieLink], d: &EngravingDefaults) -> Vec<(usize, usize, f32)> {
    let Some(m) = piece.measures.get(k) else { return Vec::new() };
    let find = |vi: usize, ei: usize| {
        cols.columns.iter().enumerate().find_map(|(ci, c)| c.notes.iter().find(|n| n.voice == vi && n.event == ei).map(|n| (ci, n)))
    };
    // The ties that end in this measure ([`collect`] lists them by that measure).
    let ending = |l: &TieLink| l.to.map_or(0, |t| t.0.measure);
    let here = &links[links.partition_point(|l| ending(l) < k)..links.partition_point(|l| ending(l) <= k)];
    let mut out = Vec::new();
    for (vi, vm) in m.voices.iter().enumerate() {
        for (ei, e) in vm.events.iter().enumerate() {
            let Some(notation::Item::Chord(heads)) = mn.voices.get(vi).and_then(|v| v.events.get(ei)).map(|x| &x.item) else {
                continue;
            };
            if e.grace.is_some() || !heads.iter().any(|h| h.tied) {
                continue;
            }
            let Some(prev) = vm.events[..ei].iter().rposition(|p| p.sub == e.sub && p.grace.is_none()) else { continue };
            let (Some((ca, from)), Some((cb, to))) = (find(vi, prev), find(vi, ei)) else { continue };
            let at = NoteRef { measure: k, voice: vi, event: ei };
            // The ties into this event, with the head each ends on.
            let mine: Vec<(&TieLink, usize)> =
                here.iter().filter(|l| !l.across_clef && l.from.measure == k).filter_map(|l| l.to.filter(|t| t.0 == at).map(|(_, hi)| (l, hi))).collect();
            let right = from.heads.iter().map(|h| h.x + h.width).chain(from.dots.iter().map(|d| d.x + 0.4 * from.scale)).fold(0.0, f32::max);
            for &(l, hi) in &mine {
                // Past another voice's stem beside either end ([`stem_beside`]): from where the
                // tie starts after it to where it ends before one, its least length.
                let stems = stems_beside(&cols.columns[ca].notes, from, &cols.columns[cb].notes, to, l, links, d);
                if let Some((x0, x1)) = stems {
                    out.push((ca, cb, x0 - x1 + MIN_LENGTH));
                }
                let start = heads_beside(&cols.columns[ca].notes, from, l.from_head, l.dir, true);
                // The room before the signs counts from where the tie starts: past another
                // voice's head, dot or stem beside it.
                if let Some(left) = signs_left(&cols.columns[cb].notes, to, hi, l.dir) {
                    let x0 = stems.map_or(right, |(x0, _)| x0.max(right));
                    out.push((ca, cb, start.map_or(x0, |x| x.max(x0)) + SIGN_ROOM - left));
                }
                // An inner tie whose end moves past another note's ink beside it keeps its least
                // length ([`heads_beside`]).
                let end = heads_beside(&cols.columns[cb].notes, to, hi, l.dir, false);
                if start.is_none() && end.is_none() {
                    continue;
                }
                let (Some(ra), Some(b)) = (from.heads.iter().position(|h| h.index == l.from_head), to.heads.iter().find(|h| h.index == hi)) else { continue };
                let a = from.heads[ra];
                // Where it starts as drawn: after its chord's dots too ([`dots_before`]).
                let x0 = start.map_or(a.x + a.width, |x| x.max(a.x + a.width)) + INNER_GAP;
                let x0 = dots_before(from, ra, l.dir, 0.0).map_or(x0, |d| x0.max(d + DOT_GAP));
                let x1 = end.map_or(b.x, |x| x.min(b.x)) - INNER_GAP;
                out.push((ca, cb, x0 - x1 + MIN_LENGTH));
            }
        }
    }
    out
}

/// Where tie `l` starts (`from`, among the notes `ca` of its column, in column x) and ends
/// (`to`, among `cb`, in its column's x) where another voice's stem beside either end stands in
/// its path ([`stem_beside`]): after that stem, or before it, with [`STEM_GAP`], and after
/// another note's dots at its start ([`dots_beside`]); `None` where none stands there. The tie's ends are those drawn with the columns far apart, and its height
/// the highest arch, so [`rods`] keeps the room wherever the drawing moves the tie. The stems it
/// keeps crossing ([`keeps_path`]) are judged on the ties joining the two columns, drawn with
/// the stem rule where the columns stand as far apart as keeps this tie, past every stem, its
/// least length: where the room would bind, the drawing judges the same. A tie of the other
/// note to or from another column does not count here (the room is kept). `links` are the
/// piece's ties.
fn stems_beside(ca: &[NoteLayout], from: &NoteLayout, cb: &[NoteLayout], to: &NoteLayout, l: &TieLink, links: &[TieLink], d: &EngravingDefaults) -> Option<(f32, f32)> {
    /// Where the end column stands from the start column for the ends' shape.
    const FAR: f32 = 100.0;
    let (dir, (to_ref, th)) = (l.dir, l.to?);
    let end_of = |n: &NoteLayout, head: usize, cx: f32, start: bool| -> Option<(TieEnd, i32)> {
        let r = n.heads.iter().position(|h| h.index == head)?;
        let h = n.heads[r];
        let dots_x1 = if start { dots_before(n, r, dir, cx) } else { None };
        Some((TieEnd { x0: cx + h.x, x1: cx + h.x + h.width, y: staff_y(h.pos as f32), outer: is_outer(n, r, dir), dots_x1 }, h.pos))
    };
    let ((a, pa), (b, pb)) = (end_of(from, l.from_head, 0.0, true)?, end_of(to, th, FAR, false)?);
    let (x0, y0, x1, y1) = endpoints(Some(a), Some(b), dir, 0.0, 0.0, d);
    let x1 = x1 - FAR;
    let reach = if dir == Dir::Up { -1.0 } else { 1.0 } * (0.75 * HEIGHT_LIMIT + d.tie_midpoint_thickness / 2.0);
    let (top, bottom) = ((y0.min(y1) - d.tie_endpoint_thickness).min(y0 + reach), (y0.max(y1) + d.tie_endpoint_thickness).max(y0 + reach));
    let dots = dots_beside(ca, from, &Rect { x0, y0: top, x1: x1 + FAR, y1: bottom });
    let x0 = dots.map_or(x0, |right| x0.max(right + DOT_GAP));
    let moved = |keep: &dyn Fn(&NoteLayout, bool) -> bool| {
        let start = stem_beside(ca, from, &Rect { x0, y0: top, x1: x1 + FAR, y1: bottom }, true, |o| keep(o, true));
        let end = stem_beside(cb, to, &Rect { x0: x0 - FAR, y0: top, x1, y1: bottom }, false, |o| keep(o, false));
        if start.is_none() && end.is_none() && dots.is_none() {
            return None;
        }
        Some((start.map_or(x0, |r| x0.max(r + STEM_GAP)), end.map_or(x1, |l| x1.min(l - STEM_GAP))))
    };
    let ruled = moved(&|_, _| false)?;
    // The end column where the tie, past every stem, keeps exactly its least length.
    let dist = ruled.0 - ruled.1 + MIN_LENGTH;
    let placed = |at_end: bool, r: NoteRef| {
        let (column, cx) = if at_end { (cb, dist) } else { (ca, 0.0) };
        let note = column.iter().find(|n| r.measure == l.from.measure && (n.voice, n.event) == (r.voice, r.event))?;
        Some(Placed { column, note, cx })
    };
    let shape = |m: &TieLink| {
        let (a, b) = (placed(false, m.from)?, placed(true, m.to?.0)?);
        drawn_ends(m, Some(a), Some(b), 0.0, dist, d, |_, _| false).map(|(x0, y0, x1, y1)| ink(x0, y0, x1, y1, m.dir, d))
    };
    let keep = |o: &NoteLayout, at_start: bool| {
        let (at, pos) = if at_start { (l.from, pa) } else { (to_ref, pb) };
        keeps_path(ties_towards(links, o, at.measure, at_start, pos, dir), chord_ties(links, at, at_start), shape)
    };
    moved(&keep)
}

/// Direction of a tie from a head. `rank` is the head's index from the bottom of its chord
/// and `count` the chord's size.
pub fn direction(stem: Option<Dir>, voice: Option<Dir>, pos: i32, rank: usize, count: usize) -> Dir {
    if let Some(v) = voice {
        return v;
    }
    let away_from_stem = |s: Option<Dir>| match s {
        Some(Dir::Up) => Dir::Down,
        Some(Dir::Down) => Dir::Up,
        None if pos < 0 => Dir::Down,
        None => Dir::Up,
    };
    if count <= 1 {
        return away_from_stem(stem);
    }
    let twice = 2 * rank + 1;
    match twice.cmp(&count) {
        std::cmp::Ordering::Less => Dir::Down,
        std::cmp::Ordering::Greater => Dir::Up,
        std::cmp::Ordering::Equal => match stem {
            Some(Dir::Up) => Dir::Down,
            _ => Dir::Up,
        },
    }
}

/// One end of a tie: the head's box in system x and staff y, and the right edge of its dots.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TieEnd {
    pub x0: f32,
    pub x1: f32,
    pub y: f32,
    /// Outermost tie on its side of the chord (or a single note).
    pub outer: bool,
    /// Right edge of the head's dots when the dots stand on the tie's side.
    pub dots_x1: Option<f32>,
}

/// Distance from a staff line's centre that the middle of a tie's centre line keeps.
pub fn apex_clearance(d: &EngravingDefaults) -> f32 {
    APEX_WHITE + d.staff_line_thickness / 2.0 + d.tie_midpoint_thickness / 2.0
}

/// Distance from a staff line's centre that a tie's end keeps.
pub fn end_clearance(d: &EngravingDefaults) -> f32 {
    END_WHITE + d.staff_line_thickness / 2.0 + d.tie_endpoint_thickness / 2.0
}

/// Whether staff y `y` is a line of the five-line staff.
fn staff_line(y: f32) -> bool {
    (y - y.round()).abs() < 1e-3 && (-1e-3..=4.0 + 1e-3).contains(&y)
}

/// Where an outer tie runs relative to its heads.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Place {
    /// Over or under the heads, outside the staff.
    Over,
    /// Beside the heads in the space next to a line note.
    Beside,
    /// Beyond the line a space note touches.
    Beyond,
}

fn place_of(y: f32, s: f32) -> Place {
    let on_line = (y - y.round()).abs() < 1e-3;
    if on_line && staff_line(y + s) {
        Place::Beside
    } else if !on_line && staff_line(y + s * 0.5) {
        Place::Beyond
    } else {
        Place::Over
    }
}

/// x and y of one end of a tie (`s` = -1 for up).
fn end_point(e: &TieEnd, at_start: bool, s: f32, beyond_line: bool) -> (f32, f32, Place) {
    let w = e.x1 - e.x0;
    let pick = |p: (f32, f32)| e.x0 + w * if at_start { p.0 } else { p.1 };
    if !e.outer {
        let x = if at_start { e.x1 + INNER_GAP } else { e.x0 - INNER_GAP };
        let on_line = (e.y - e.y.round()).abs() < 1e-3;
        let dy = if on_line { INNER_LINE_DY } else { INNER_SPACE_DY };
        return (x, e.y + s * dy, Place::Beside);
    }
    let place = place_of(e.y, s);
    // Beyond the next line only when that is the staff's outer line: the tie leaves the staff.
    if beyond_line && place == Place::Beside && !staff_line(e.y + 2.0 * s) {
        return (pick(BEYOND_X), e.y + s * (1.0 + BEYOND_DY), Place::Beyond);
    }
    match place {
        Place::Beside => (if at_start { e.x1 + BESIDE_GAP } else { e.x0 - BESIDE_GAP }, e.y + s * BESIDE_DY, place),
        Place::Beyond => (pick(BEYOND_X), e.y + s * (0.5 + BEYOND_DY), place),
        Place::Over => (pick(if s < 0.0 { OUTER_X_UP } else { OUTER_X_DOWN }), e.y + s * OUTER_DY, place),
    }
}

/// End points (x0, y0, x1, y1) of a tie. `start` or `end` is `None` for the halves of a tie
/// broken across systems; `line_start` / `line_end` give the x where those halves begin or end.
pub fn endpoints(start: Option<TieEnd>, end: Option<TieEnd>, dir: Dir, line_start: f32, line_end: f32, d: &EngravingDefaults) -> (f32, f32, f32, f32) {
    let s = if dir == Dir::Up { -1.0 } else { 1.0 };
    let mut a = start.map(|e| end_point(&e, true, s, false));
    let mut b = end.map(|e| end_point(&e, false, s, false));
    if let (Some(p), Some(q), Some(e0), Some(e1)) = (a, b, start, end) {
        if p.2 == Place::Beside && q.2 == Place::Beside && e0.outer && e1.outer && q.0 - p.0 < MIN_BESIDE {
            a = Some(end_point(&e0, true, s, true));
            b = Some(end_point(&e1, false, s, true));
        }
    }
    let (mut x0, mut y0) = a.map_or((line_start, 0.0), |p| (p.0, p.1));
    if let Some(d) = start.and_then(|e| e.dots_x1) {
        x0 = x0.max(d + DOT_GAP);
    }
    let (mut x1, mut y1) = b.map_or((line_end, y0), |p| (p.0, p.1));
    if a.is_none() {
        y0 = y1;
    }
    if b.is_none() {
        y1 = y0;
    }
    // Both ends at the height of the end further out, so a tie between equal notes is level.
    let y = if s < 0.0 { y0.min(y1) } else { y0.max(y1) };
    if (y0 - y1).abs() < 0.3 {
        (y0, y1) = (y, y);
    }
    // Too short: reach further over heads the tie runs over (never into a dot or a head).
    if x1 - x0 < MIN_LENGTH {
        let over = |p: Option<(f32, f32, Place)>| p.is_some_and(|p| p.2 != Place::Beside);
        let missing = MIN_LENGTH - (x1 - x0);
        if over(b) {
            let e = end.unwrap_or(TieEnd { x0: x1, x1, y, outer: true, dots_x1: None });
            x1 = (x1 + missing / 2.0).min(e.x0 + 0.5 * (e.x1 - e.x0)).max(x1);
        }
        if over(a) && start.is_some_and(|e| e.dots_x1.is_none()) {
            let e = start.unwrap_or(TieEnd { x0, x1: x0, y, outer: true, dots_x1: None });
            x0 = (x0 - (MIN_LENGTH - (x1 - x0))).max(e.x0 + 0.5 * (e.x1 - e.x0)).min(x0);
        }
    }
    let x1 = x1.max(x0 + 0.6);
    // A long outer tie in the staff: its ends move out in their space rather than flatten it.
    let outer = |e: Option<TieEnd>| e.is_none_or(|e| e.outer);
    if outer(start) && outer(end) && (y0 - y1).abs() < 1e-4 {
        y0 = raised(y0, s, x1 - x0, d);
        y1 = y0;
    }
    (x0, y0, x1, y1)
}

/// The end height of an outer tie at staff y `y` (`s` = -1 for up) and `width`: unchanged when
/// its natural arch fits its space or loses less than [`RAISE_BELOW`] there; else moved out,
/// no further than the end clearance from the next line, so that the middle clears that line
/// by the apex clearance (and the line after it). Unchanged when that is not possible.
fn raised(y: f32, s: f32, width: f32, d: &EngravingDefaults) -> f32 {
    let natural = 0.75 * height(width);
    let Some(room) = arch_room(y, s, d) else { return y };
    if natural <= room || room >= RAISE_BELOW * natural {
        return y;
    }
    let (ac, ec) = (apex_clearance(d), end_clearance(d));
    let line = y + s * (room + ac);
    let target = line + s * ac - s * natural;
    let limit = line - s * ec;
    if s * (target - y) <= 0.0 || s * (limit - target) < 0.0 {
        return y;
    }
    let apex = target + s * natural;
    let beyond = line + s;
    if staff_line(beyond) && s * (beyond - apex) < ac {
        return y;
    }
    target
}

/// Room for the arch of a tie whose ends are at staff y `y` (`s` = -1 for up): up to the
/// next staff line in its direction, `None` outside the staff.
fn arch_room(y: f32, s: f32, d: &EngravingDefaults) -> Option<f32> {
    (0..=4)
        .map(|l| l as f32)
        .filter(|&l| s * (l - y) > 0.0)
        .map(|l| (l - y).abs() - apex_clearance(d))
        .min_by(f32::total_cmp)
}

/// Height of the tie's centre line control polygon for a width (the visible apex is 3/4 of
/// it).
pub fn height(width: f32) -> f32 {
    super::levelling_height(width, RATIO, HEIGHT_LIMIT)
}

/// Visible arch of a tie's centre line (from the ends to the middle): 3/4 of [`height`]; when
/// that middle comes within the apex clearance of a staff line, lowered so it keeps its
/// clearance from the next staff line (`s` = -1 for up).
pub fn arch(width: f32, y0: f32, y1: f32, s: f32, d: &EngravingDefaults) -> f32 {
    let natural = 0.75 * height(width);
    let y = if s < 0.0 { y0.min(y1) } else { y0.max(y1) };
    let apex = y + s * natural;
    let ac = apex_clearance(d);
    if (0..=4).all(|l| (l as f32 - apex).abs() >= ac - 1e-4) {
        return natural;
    }
    match arch_room(y, s, d) {
        Some(room) => natural.min(room.max(MIN_ARCH)),
        None => natural,
    }
}

/// The filled crescent of a tie from (x0, y0) to (x1, y1) curving towards `dir`; staff y
/// (0 on the top line), so the arch can stay off the lines.
pub fn path(x0: f32, y0: f32, x1: f32, y1: f32, dir: Dir, d: &EngravingDefaults) -> Vec<PathCmd> {
    crescent((x0, y0), (x1, y1), dir, d, f32::INFINITY)
}

impl TieLink {
    pub(super) fn path(&self, x0: f32, y0: f32, x1: f32, y1: f32, d: &EngravingDefaults) -> Vec<PathCmd> {
        let max_arch = self.facing_steps.map_or(f32::INFINITY, |n| {
            // Each tie gets half the inter-head distance. Leave white between
            // the thick middles and include the offset of the two endpoints.
            n as f32 * 0.25 + END_WHITE - (d.tie_midpoint_thickness + APEX_WHITE) * 0.5
        });
        crescent((x0, y0), (x1, y1), self.dir, d, max_arch)
    }
}

fn crescent((x0, y0): (f32, f32), (x1, y1): (f32, f32), dir: Dir, d: &EngravingDefaults, max_arch: f32) -> Vec<PathCmd> {
    let s = if dir == Dir::Up { -1.0 } else { 1.0 };
    let w = (x1 - x0).abs();
    let a = arch(w, y0, y1, s, d).min(max_arch);
    let te = d.tie_endpoint_thickness;
    let tm = d.tie_midpoint_thickness;
    // A symmetric cubic with ends at offset e and controls at offset c peaks at e/4 + 3c/4.
    let e_out = te / 2.0;
    let c_out = ((a + tm / 2.0) - e_out / 4.0) * 4.0 / 3.0;
    let e_in = -te / 2.0;
    let c_in = ((a - tm / 2.0) - e_in / 4.0) * 4.0 / 3.0;
    let inset = (w * 0.3).min(1.5);
    let (ax, bx) = (x0 + inset, x1 - inset);
    vec![
        PathCmd::Move(x0, y0 + s * e_out),
        PathCmd::Cubic(ax, y0 + s * c_out, bx, y1 + s * c_out, x1, y1 + s * e_out),
        PathCmd::Line(x1, y1 + s * e_in),
        PathCmd::Cubic(bx, y1 + s * c_in, ax, y0 + s * c_in, x0, y0 + s * e_in),
        PathCmd::Close,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font::path_bounds;

    #[test]
    fn directions() {
        assert_eq!(direction(Some(Dir::Up), None, -3, 0, 1), Dir::Down);
        assert_eq!(direction(Some(Dir::Down), None, 3, 0, 1), Dir::Up);
        assert_eq!(direction(None, None, 0, 0, 1), Dir::Up);
        assert_eq!(direction(None, None, -1, 0, 1), Dir::Down);
        assert_eq!(direction(Some(Dir::Up), Some(Dir::Up), -3, 0, 1), Dir::Up);
        // Chords: lower half down, upper half up, middle away from the stem.
        assert_eq!(direction(Some(Dir::Up), None, -6, 0, 3), Dir::Down);
        assert_eq!(direction(Some(Dir::Up), None, -4, 1, 3), Dir::Down);
        assert_eq!(direction(Some(Dir::Up), None, -2, 2, 3), Dir::Up);
        assert_eq!(direction(Some(Dir::Down), None, 0, 1, 4), Dir::Down);
        assert_eq!(direction(Some(Dir::Down), None, 2, 2, 4), Dir::Up);
    }

    #[test]
    fn a_chord_with_one_tie_ties_it_like_a_single_note() {
        let src = "\\version \"2.26.0\"\n\\language \"english\"\n\\header { title = \"T\" tagline = ##f }\n\
            m.1 = { <c'' e''~ g''>2 <c'' e'' g''>2 }\nm.2 = { <c' e'~ g'~>2 <c' e' g'>2 }\n\
            m = { \\clef treble \\key c \\major \\time 4/4 \\m.1 | \\m.2 | \\bar \"|.\" }\n\
            \\score { \\new Staff \\m \\layout {} \\midi {} }\n";
        let (piece, _) = crate::front::build(src).unwrap();
        let links = collect(&piece, &crate::notation::notate(&piece), piece.measures.len());
        let dirs: Vec<Dir> = links.iter().map(|l| l.dir).collect();
        // Stem down: the lone middle tie curves up; stem up: e' and g' split, e' down, g' up.
        assert_eq!(dirs, [Dir::Up, Dir::Down, Dir::Up]);
    }

    #[test]
    fn crossed_voices_tie_like_a_chord() {
        // First voice (stems up) under the second: a third, a fifth, an octave; not crossed;
        // two ties leaving the lower chord.
        let bars = [("bf'2~ bf'2", "d''2~ d''2"), ("g'2~ g'2", "d''2~ d''2"), ("c'2~ c'2", "c''2~ c''2"), ("d''2~ d''2", "bf'2~ bf'2"), ("<g' bf'>2~ <g' bf'>2", "d''2~ d''2")];
        let mut src = String::from("\\version \"2.26.0\"\n\\language \"english\"\n\\header { title = \"T\" tagline = ##f }\n");
        for (i, (up, lo)) in bars.iter().enumerate() {
            src += &format!("up.{} = {{ {up} }}\nlo.{} = {{ {lo} }}\n", i + 1, i + 1);
        }
        let list = |v: &str| (1..=bars.len()).map(|i| format!("\\{v}.{i} |")).collect::<Vec<_>>().join(" ");
        src += &format!("upPart = {{ \\voiceOne \\clef treble \\key c \\major \\time 4/4 {} \\bar \"|.\" }}\n", list("up"));
        src += &format!("loPart = {{ \\voiceTwo \\clef treble \\key c \\major \\time 4/4 {} \\bar \"|.\" }}\n", list("lo"));
        src += "\\score { \\new Staff << \\new Voice = \"upPart\" \\upPart \\new Voice = \"loPart\" \\loPart >> \\layout {} \\midi {} }\n";
        let (piece, _) = crate::front::build(&src).unwrap();
        let links = collect(&piece, &crate::notation::notate(&piece), piece.measures.len());
        // Per measure: the first voice's ties, then the second voice's.
        let dirs = |m: usize| -> Vec<Dir> {
            let mut of: Vec<&TieLink> = links.iter().filter(|l| l.from.measure == m).collect();
            of.sort_by_key(|l| piece.measures[m].voices[l.from.voice].voice);
            of.iter().map(|l| l.dir).collect()
        };
        assert_eq!(dirs(0), [Dir::Down, Dir::Up]);
        assert_eq!(dirs(1), [Dir::Down, Dir::Up]);
        assert_eq!(dirs(2), [Dir::Up, Dir::Down]);
        assert_eq!(dirs(3), [Dir::Up, Dir::Down]);
        assert_eq!(dirs(4), [Dir::Down, Dir::Down, Dir::Up]);
    }

    #[test]
    fn crescent_shape() {
        let d = EngravingDefaults::default();
        // Below the staff (y 5): the natural arch.
        let p = path(0.0, 5.0, 4.0, 5.0, Dir::Down, &d);
        let b = path_bounds(&p).unwrap();
        let h = height(4.0);
        assert!(b.y0 >= 5.0 - d.tie_endpoint_thickness / 2.0 - 1e-4, "{b:?}");
        assert!((b.y1 - (5.0 + 0.75 * h + d.tie_midpoint_thickness / 2.0)).abs() < 0.02, "{b:?} h {h}");
        assert!(height(2.0) < height(6.0) && height(100.0) <= HEIGHT_LIMIT);
    }

    fn head(x0: f32, y: f32) -> TieEnd {
        TieEnd { x0, x1: x0 + 1.3, y, outer: true, dots_x1: None }
    }

    fn fonts() -> [&'static EngravingDefaults; 2] {
        [crate::font::emmentaler().defaults(), crate::font::bravura().defaults()]
    }

    /// Lowest white between the tie's ink and any staff line it lies between.
    fn ink_to_lines(x0: f32, y0: f32, x1: f32, y1: f32, dir: Dir, d: &EngravingDefaults) -> f32 {
        let b = path_bounds(&path(x0, y0, x1, y1, dir, d)).unwrap();
        let h = d.staff_line_thickness / 2.0;
        (0..=4)
            .map(|l| l as f32)
            .map(|l| if l <= b.y0 { b.y0 - (l + h) } else if l >= b.y1 { (l - h) - b.y1 } else { -1.0 })
            .fold(f32::INFINITY, f32::min)
    }

    #[test]
    fn arch_heights_meet_their_targets() {
        // A tie one notehead long rises 0.3 sp; the arch grows with the length and levels off.
        assert!((0.75 * height(1.3) - 0.3).abs() < 0.01, "{}", 0.75 * height(1.3));
        for (w, rise) in [(3.9, 0.55), (11.0, 0.67)] {
            assert!((0.75 * height(w) - rise).abs() < 0.01, "{w}: {}", 0.75 * height(w));
        }
        // The tallest arch from a line's height keeps its white under the next line.
        for d in fonts() {
            let top = 0.75 * HEIGHT_LIMIT + d.tie_midpoint_thickness / 2.0;
            assert!(top <= 1.0 - d.staff_line_thickness / 2.0 - APEX_WHITE + 1e-4, "{top}");
        }
    }

    #[test]
    fn ties_stay_off_the_staff_lines() {
        // Every staff position from below to above the staff, both directions, half notes
        // 4 sp apart, whole notes 8 sp apart and a tie over a bar of 15 sp: the ends and the
        // thick middle keep their clearances from the lines; a tie that keeps its natural arch
        // in its space touches no line at all.
        for d in fonts() {
            let (ac, ec) = (apex_clearance(d), end_clearance(d));
            for pos in -8..=8 {
                let y = 2.0 - pos as f32 * 0.5;
                for dir in [Dir::Up, Dir::Down] {
                    let s = if dir == Dir::Up { -1.0 } else { 1.0 };
                    for gap in [4.0, 8.0, 15.0] {
                        let (x0, y0, x1, y1) = endpoints(Some(head(0.0, y)), Some(head(gap, y)), dir, 0.0, 0.0, d);
                        assert!((y0 - y1).abs() < 1e-5);
                        let inside = (0.0..=4.0).contains(&y0);
                        let end_white = (0..=4).map(|l| (l as f32 - y0).abs()).fold(f32::INFINITY, f32::min);
                        assert!(end_white >= ec - 1e-4 || !inside, "pos {pos} {dir:?}: end {y0}");
                        let a = arch(x1 - x0, y0, y1, s, d);
                        let mid = y0 + s * a;
                        let mid_white = (0..=4).map(|l| (l as f32 - mid).abs()).fold(f32::INFINITY, f32::min);
                        assert!(mid_white >= ac - 1e-3 || arch_room(y0, s, d).is_none(), "pos {pos} {dir:?} gap {gap}: middle {mid}");
                        if arch_room(y0, s, d).is_some_and(|r| a <= r + 1e-4) {
                            assert!(ink_to_lines(x0, y0, x1, y1, dir, d) >= 0.09, "pos {pos} {dir:?} gap {gap}");
                        }
                        // Never flattened by more than RAISE_BELOW unless it could not move out.
                        let natural = 0.75 * height(x1 - x0);
                        let moved = (y0 - end_point(&head(0.0, y), true, s, false).1).abs() > 1e-4;
                        if moved {
                            assert!((a - natural).abs() < 1e-4, "pos {pos} {dir:?} gap {gap}: raised but flattened");
                        }
                        // On its side of the heads and near them; a raised tie at most a space
                        // and a quarter off the heads' centres.
                        assert!(s * (y0 - y) > 0.2 && s * (y0 - y) < if moved { 1.25 } else { 0.8 }, "pos {pos} {dir:?} gap {gap}: {y0}");
                        assert!(x1 - x0 >= MIN_LENGTH - 1e-4, "pos {pos} {dir:?}: {x0} {x1}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_long_tie_on_a_space_note_arches_over_the_line() {
        // c'' (third space) tied up over 11 sp, as in the piano fixture: LilyPond's tie peaks
        // 0.3 sp above the top line (measured); this one keeps its natural arch and clears the top
        // line by the apex clearance instead of flattening under it.
        for d in fonts() {
            let (x0, y0, x1, y1) = endpoints(Some(head(0.0, 1.5)), Some(head(12.0, 1.5)), Dir::Up, 0.0, 0.0, d);
            let a = arch(x1 - x0, y0, y1, -1.0, d);
            assert!((a - 0.75 * height(x1 - x0)).abs() < 1e-4);
            let mid = y0 - a;
            assert!(mid <= -apex_clearance(d) + 1e-3 && mid > -0.6, "{mid}");
            assert!(y0 > end_clearance(d) - 1e-4 && y0 < 1.0 - end_clearance(d) + 1e-4, "{y0}");
        }
        // A half-note tie (4 sp) on the same note stays in its space, a little flatter.
        let d = fonts()[0];
        let (x0, y0, x1, y1) = endpoints(Some(head(0.0, 1.5)), Some(head(4.0, 1.5)), Dir::Up, 0.0, 0.0, d);
        assert!((y0 - 0.75).abs() < 1e-4 && arch(x1 - x0, y0, y1, -1.0, d) < 0.75 * height(x1 - x0));
    }

    #[test]
    fn short_line_note_ties_leave_the_staff() {
        // g' (second line) tied down between quarters 2.6 sp apart: the gap between the heads
        // is too short, so the tie goes under the bottom line and under the heads, off the line.
        let d = fonts()[0];
        let (x0, y0, x1, _) = endpoints(Some(head(0.0, 3.0)), Some(head(2.6, 3.0)), Dir::Down, 0.0, 0.0, d);
        assert!(y0 > 4.0 + end_clearance(d) - 1e-4 && x1 - x0 > MIN_BESIDE, "{x0} {y0} {x1}");
        // b' (middle line): the next line is inside the staff, the tie stays beside the heads.
        let (_, y0, _, _) = endpoints(Some(head(0.0, 2.0)), Some(head(2.6, 2.0)), Dir::Up, 0.0, 0.0, d);
        assert!((y0 - (2.0 - BESIDE_DY)).abs() < 1e-4, "{y0}");
        // Half notes 4 sp apart: beside the heads, across their gap.
        let (x0, y0, x1, _) = endpoints(Some(head(0.0, 3.0)), Some(head(4.0, 3.0)), Dir::Down, 0.0, 0.0, d);
        assert!((y0 - (3.0 + BESIDE_DY)).abs() < 1e-4 && (x0 - (1.3 + BESIDE_GAP)).abs() < 1e-4 && (x1 - (4.0 - BESIDE_GAP)).abs() < 1e-4);
    }

    #[test]
    fn inner_ties_sit_between_heads() {
        let inner = |y: f32| TieEnd { outer: false, ..head(0.0, y) };
        // b' on the middle line, tie up: between the heads, a quarter space into the space.
        let d = fonts()[0];
        let (x0, y0, x1, _) = endpoints(Some(inner(2.0)), Some(TieEnd { x0: 4.0, x1: 5.3, ..inner(2.0) }), Dir::Up, 0.0, 0.0, d);
        assert!((y0 - 1.75).abs() < 1e-5 && x0 > 1.3 && x1 < 4.0);
        assert!(ink_to_lines(x0, y0, x1, y0, Dir::Up, d) >= 0.09);
        // A long inner tie never moves out of its space (the next tie of the chord is there).
        let (x0, y0, x1, _) = endpoints(Some(inner(2.0)), Some(TieEnd { x0: 14.0, x1: 15.3, ..inner(2.0) }), Dir::Up, 0.0, 0.0, d);
        assert!((y0 - 1.75).abs() < 1e-5 && ink_to_lines(x0, y0, x1, y0, Dir::Up, d) >= 0.09);
    }

    #[test]
    fn short_ties_reach_over_their_heads() {
        // Two heads 1.6 sp apart below the staff: the tie reaches over both heads.
        let (x0, _, x1, _) = endpoints(Some(head(0.0, 5.0)), Some(head(1.6, 5.0)), Dir::Down, 0.0, 0.0, fonts()[0]);
        assert!(x1 - x0 >= MIN_LENGTH - 1e-4, "{x0} {x1}");
        assert!(x0 >= 0.65 - 1e-4 && x1 <= 1.6 + 0.65 + 1e-4);
    }

    #[test]
    fn a_tie_moves_past_a_stem_only_where_it_stays_attached() {
        // A whole tie past the other voice's head and stem (1.5), keeping its least length or
        // not.
        assert!(keeps_stem_move((0.15, 3.0), (1.65, 3.0), true));
        assert!(!keeps_stem_move((0.15, 2.2), (1.65, 2.2), true));
        // The half at a line end past a stem right after its dot (0.64, as in a combined flute
        // staff), and past the other voice's head as well (1.3), long or short.
        assert!(keeps_stem_move((0.0, 43.0), (0.64, 43.0), false));
        assert!(!keeps_stem_move((0.0, 2.75), (1.31, 2.75), false));
        assert!(!keeps_stem_move((0.0, 1.95), (1.31, 1.95), false));
        // A half at a line start, ending before a stem right at its head or before the other
        // voice's head and stem.
        assert!(keeps_stem_move((0.0, 3.0), (0.0, 2.4), false));
        assert!(!keeps_stem_move((0.0, 6.8), (0.0, 4.7), false));
        // A half moved a little that would keep less than its least length.
        assert!(!keeps_stem_move((0.0, 1.6), (0.64, 1.6), false));
    }

    #[test]
    fn halves_of_a_broken_tie() {
        let d = fonts()[0];
        let (x0, y0, x1, y1) = endpoints(Some(head(10.0, 5.0)), None, Dir::Down, 0.0, 20.0, d);
        assert!(x1 == 20.0 && (y0 - y1).abs() < 1e-6 && x0 > 10.0);
        let (x0, y0, _, y1) = endpoints(None, Some(head(10.0, 5.0)), Dir::Down, 2.0, 20.0, d);
        assert!(x0 == 2.0 && (y0 - y1).abs() < 1e-6);
    }
}
