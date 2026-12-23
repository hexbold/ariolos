//! Straight glissandi between consecutive written notes of a voice and branch.

use crate::font::Font;
use crate::ir::{Event, EventKind, Mark, Piece};
use crate::scene::{EventPart, Item, Role, Shape};
use crate::Error;
use std::collections::BTreeMap;

use super::columns::{bbox, Column, MeasureColumns, NoteLayout};
use super::spacing::{self, MeasureSpacing};
use super::system::{LINE_END_GAP, MIN_STAFF_DISTANCE};
use super::ties::NoteRef;
use super::view::SystemView;

/// White between a head and the line's end (LilyPond's `Glissando` bound padding).
const NOTE_GAP: f32 = 0.5;
/// Shortest line the spacing keeps room for.
const MIN_LINE: f32 = 1.5;
const THICKNESS: f32 = 0.11;

#[derive(Clone, Copy)]
pub struct Link {
    start: NoteRef,
    end: NoteRef,
    mark: usize,
    /// Signed rise in diatonic steps, independent of changes of clef and octave.
    rise: i32,
}

/// The next event of the voice is the target. A rest, spacer, chord, or missing
/// target is diagnosed at the written command, even across a bar line.
pub fn collect(piece: &Piece) -> (Vec<Link>, Option<Error>) {
    let mut error = None;
    let mut open = BTreeMap::<(usize, u8), (NoteRef, usize)>::new();
    let mut links = Vec::new();
    let bad = |event: &Event| {
        Error::new(
            "music.spanner",
            "write \\glissando between two consecutive single pitched notes of the same voice, not drums",
        )
        .at(format!("{}.{}", event.src.stream, event.src.label))
    };
    for (measure, m) in piece.measures.iter().enumerate() {
        for (voice, vm) in m.voices.iter().enumerate() {
            for (event, e) in vm.events.iter().enumerate() {
                if open.is_empty() && !e.marks.contains(&Mark::Glissando) {
                    continue;
                }
                let key = (vm.voice, e.sub);
                let loc = NoteRef {
                    measure,
                    voice,
                    event,
                };
                let pitch = |e: &Event| match &e.kind {
                    EventKind::Chord(h) if h.len() == 1 => h[0].pitch(),
                    _ => None,
                };
                if let Some((from, mark)) = open.remove(&key) {
                    let source =
                        &piece.measures[from.measure].voices[from.voice].events[from.event];
                    let end = source.onset.checked_add(source.dur);
                    let adjacent = if measure == from.measure {
                        end == Some(e.onset)
                    } else {
                        measure == from.measure + 1
                            && end == Some(piece.measures[from.measure].length)
                            && e.onset.is_zero()
                    };
                    if let Some((a, b)) = pitch(source).zip(pitch(e)).filter(|_| adjacent) {
                        links.push(Link {
                            start: from,
                            end: loc,
                            mark,
                            rise: b.diatonic() - a.diatonic(),
                        });
                    } else {
                        error.get_or_insert_with(|| bad(source));
                    }
                }
                for (mark, _) in e
                    .marks
                    .iter()
                    .enumerate()
                    .filter(|(_, m)| **m == Mark::Glissando)
                {
                    if pitch(e).is_none() || open.insert(key, (loc, mark)).is_some() {
                        error.get_or_insert_with(|| bad(e));
                    }
                }
            }
        }
    }
    if let Some((from, _)) = open.into_values().next() {
        error.get_or_insert_with(|| {
            bad(&piece.measures[from.measure].voices[from.voice].events[from.event])
        });
    }
    (links, error)
}

/// Links are collected in target order. Each starts in that measure or one
/// earlier, so spacing and drawing only need this narrow slice.
fn touching(links: &[Link], first: usize, last: usize) -> impl Iterator<Item = &Link> {
    let lo = links.partition_point(|l| l.end.measure < first);
    let hi = links.partition_point(|l| l.end.measure <= last.saturating_add(1));
    links[lo..hi]
        .iter()
        .filter(move |l| l.start.measure <= last)
}

fn note_edges(n: &NoteLayout, col: &Column, font: &Font) -> Option<(f32, f32)> {
    let h = n.heads.first()?;
    // A mid-bar clef belongs to the target column. Stop before its left
    // edge, leaving it attached to the note it affects.
    let left = n
        .accidentals
        .iter()
        .map(|a| a.bounds.x0)
        .chain(
            col.clefs
                .iter()
                .filter(|c| c.staff == n.staff)
                .map(|c| c.bounds.x0),
        )
        .fold(h.x, f32::min);
    let dot = bbox(font, crate::smufl::AUGMENTATION_DOT, n.scale);
    let right = n
        .dots
        .iter()
        .map(|d| d.x + dot.x1)
        .fold(h.x + h.width, f32::max);
    Some((left - NOTE_GAP, right + NOTE_GAP))
}

/// Reserve the drawn length between heads, or at each system edge when a
/// glissando runs between bars. Changing the line break cannot erase either half.
pub fn space(
    sp: &mut MeasureSpacing,
    k: usize,
    cols: &MeasureColumns,
    links: &[Link],
    font: &Font,
) {
    let find = |r: NoteRef| {
        cols.columns.iter().enumerate().find_map(|(ci, col)| {
            let n = col
                .notes
                .iter()
                .find(|n| n.voice == r.voice && n.event == r.event)?;
            Some((ci, note_edges(n, col, font)?))
        })
    };
    let mut between = Vec::new();
    let mut ends = Vec::new();
    let mut starts = Vec::new();
    for l in touching(links, k, k) {
        match (l.start.measure == k, l.end.measure == k) {
            (true, true) => {
                if let (Some((i, (_, a))), Some((j, (b, _)))) = (find(l.start), find(l.end)) {
                    between.push((i, j, a - b + MIN_LINE));
                }
            }
            (true, false) => {
                if let Some((i, (_, a))) = find(l.start) {
                    ends.push((Some(i), a + MIN_LINE + LINE_END_GAP));
                }
            }
            (false, true) => {
                if let Some((j, (b, _))) = find(l.end) {
                    starts.push((j, MIN_LINE - b));
                }
            }
            _ => {}
        }
    }
    spacing::add_rods_with(sp, &between, 0.0);
    spacing::add_edge_rods(sp, &starts, &ends, 0.0);
}

/// A glissando from one staff to the other, in the coordinates of the upper staff for staves
/// [`MIN_STAFF_DISTANCE`] apart.
pub(super) struct CrossLine {
    pub item: Item,
    pub upper: usize,
    pub lower: usize,
    /// How far each end follows the lower staff: 0 stays with the upper staff.
    pub follow: [f32; 2],
}

pub fn draw(view: &SystemView) -> Vec<Item> {
    lines(view).0
}

/// The glissandi between notes of two staves that no line break or new clef interrupts.
pub(super) fn cross(view: &SystemView) -> Vec<CrossLine> {
    lines(view).1
}

fn lines(view: &SystemView) -> (Vec<Item>, Vec<CrossLine>) {
    let mut out = Vec::new();
    let mut crossing = Vec::new();
    for l in touching(view.ctx.glissandi, view.first, view.last) {
        let locate = |r: NoteRef| view.note(r.measure, r.voice, r.event);
        let head_pos = |r: NoteRef| {
            let ev = view
                .ctx
                .notated
                .measures
                .get(r.measure)?
                .voices
                .get(r.voice)?
                .events
                .get(r.event)?;
            let crate::notation::Item::Chord(heads) = &ev.item else {
                return None;
            };
            Some(super::staff_y(heads.first()?.pos as f32))
        };
        let (Some(y0), Some(y1)) = (head_pos(l.start), head_pos(l.end)) else {
            continue;
        };
        let a = locate(l.start);
        let b = locate(l.end);
        if a.or(b).is_none() {
            continue;
        }
        let endpoints = |p: &super::view::PlacedNote| {
            let h = p.note.heads.first()?;
            let place = view.measure(p.measure)?;
            let index = place.cols.partition_point(|&x| x < p.x);
            let col = view.ctx.columns(p.measure).columns.get(index)?;
            let (left, right) = note_edges(p.note, col, view.ctx.font)?;
            let clef = col.clefs.iter().any(|c| c.staff == p.staff);
            Some((p.x + left, p.x + h.x + h.width / 2.0, p.x + right, clef))
        };
        let staff_of = |r: NoteRef| {
            let vm = &view.ctx.piece.measures[r.measure].voices[r.voice];
            view.ctx.piece.staff_of(vm.voice, &vm.events[r.event])
        };
        let (from, to) = (staff_of(l.start), staff_of(l.end));
        let item = |staff: usize, x0: f32, mut y0: f32, x1: f32, mut y1: f32| {
            // A horizontal glissando would disappear on a staff line.
            if y0 == y1 && (y0 - y0.round()).abs() < 0.001 {
                y0 -= 0.3;
                y1 -= 0.3;
            }
            Item {
                shape: Shape::Line {
                    x0,
                    y0,
                    x1,
                    y1,
                    width: THICKNESS,
                },
                role: Role::Glissando,
                staff: Some(staff as u16),
                element: view
                    .ctx
                    .event_element(l.start.measure, l.start.voice, l.start.event),
                addr: view.ctx.event_addr(
                    l.start.measure,
                    l.start.voice,
                    l.start.event,
                    EventPart::Mark(l.mark as u16),
                ),
            }
        };
        let mut line = |staff: usize, x0: f32, y0: f32, x1: f32, y1: f32| {
            if x1 > x0 {
                out.push(item(staff, x0, y0, x1, y1));
            }
        };
        // At a change of clef, key or time on this staff, leave two readable
        // pieces just as at a system break. The signs between them stay clear.
        let interrupted = l.start.measure != l.end.measure && {
            let pref = &view.ctx.pref[l.end.measure];
            pref.mid_before
                .items
                .iter()
                .chain(&pref.mid_after.items)
                .any(|s| s.staff == from || s.staff == to)
        };
        let end_a = a.and_then(endpoints);
        let end_b = b.and_then(endpoints);
        let half_rise = (-0.25 * l.rise as f32).clamp(-1.25, 1.25);
        if let (Some((_, ac, right, _)), Some((left, bc, _, clef))) = (end_a, end_b) {
            if !interrupted {
                if clef {
                    line(from, right, y0, left, y0 + half_rise);
                    continue;
                }
                if bc <= ac {
                    continue;
                }
                if from != to {
                    // Heads and line ends keep their shares of the way when the staves move.
                    let (upper, lower) = (from.min(to), from.max(to));
                    let share = |x: f32| {
                        let t = (x - ac) / (bc - ac);
                        if from == lower {
                            1.0 - t
                        } else {
                            t
                        }
                    };
                    let y = |x: f32| {
                        y0 + (y1 - y0) * (x - ac) / (bc - ac) + share(x) * MIN_STAFF_DISTANCE
                    };
                    if left > right {
                        crossing.push(CrossLine {
                            item: item(upper, right, y(right), left, y(left)),
                            upper,
                            lower,
                            follow: [share(right), share(left)],
                        });
                    }
                    continue;
                }
                let slope = (y1 - y0) / (bc - ac);
                line(
                    from,
                    right,
                    y0 + (right - ac) * slope,
                    left,
                    y1 - (bc - left) * slope,
                );
                continue;
            }
        }
        // A new clef can make an ascending interval look as though it falls.
        // The two fragments follow the interval, independent of staff position.
        if let (Some((_, _, right, _)), Some(m)) = (end_a, view.measure(l.start.measure)) {
            line(from, right, y0, m.end - LINE_END_GAP, y0 + half_rise);
        }
        if let (Some((left, _, _, _)), Some(m)) = (end_b, view.measure(l.end.measure)) {
            line(to, m.start, y1 - half_rise, left, y1);
        }
    }
    (out, crossing)
}
