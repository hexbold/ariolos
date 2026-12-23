//! Trill spans have their own voice/branch pairing and lane: dynamics never terminate them.
//! Each system fragment is horizontal, outside the ink of notes, scripts and slurs. Only
//! the first has a trill sign; whole wiggle glyphs stop short of the ending column/bar line.

use super::columns::{MeasureColumns, NoteLayout};
use super::outside::{out_range, place_lane, y_of, LaneItem, LaneStyle, Outline};
use super::system::LINE_END_GAP;
use super::view::SystemView;
use crate::font::{Anchor, Font};
use crate::ir::{Mark, Piece, Side};
use crate::notation::Dir;
use crate::scene::{EventPart, Item, Rect, Role, Shape};
use crate::smufl::{ORNAMENT_TRILL, WIGGLE_ARPEGGIATO_UP};
use std::collections::BTreeMap;

/// White before the stop column and between the trill sign and its first wave.
pub const END_GAP: f32 = 0.5;
pub const SIGN_GAP: f32 = 0.25;
/// Clearance from scripts, notes and curves. A continuous trill must remain readable
/// across the entire span, not merely at its start note.
pub const INK_GAP: f32 = 0.35;
const STYLE: LaneStyle = LaneStyle {
    pad: INK_GAP,
    staff_pad: 0.5,
    hpad: 0.15,
    gap: 0.5,
    weight: 1.0,
    beta: f32::INFINITY,
    apart: 0.0,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct At {
    pub measure: usize,
    pub voice: usize,
    pub event: usize,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Trill {
    pub voice: usize,
    pub staff: usize,
    pub start: At,
    pub mark: usize,
    pub end: Option<At>,
    pub side: Side,
}

/// Stops precede starts on one event, irrespective of their written order. Separate
/// voices and inline branches never close one another's trill. The gate diagnoses a
/// stop without a start or a second start without a stop; the renderer remains total.
pub fn collect(piece: &Piece) -> Vec<Trill> {
    let mut out: Vec<Trill> = Vec::new();
    let mut open: BTreeMap<(usize, u8), usize> = BTreeMap::new();
    let mut combined = vec![false; piece.staves.len()];
    for target in piece.staves.iter().filter_map(|s| s.merged_into) {
        if let Some(flag) = combined.get_mut(target) {
            *flag = true;
        }
    }
    for (k, m) in piece.measures.iter().enumerate() {
        for (vi, vm) in m.voices.iter().enumerate() {
            let Some(voice) = piece.voices.get(vm.voice) else {
                continue;
            };
            // Only combined players can change their printed layer during a
            // span. They cannot also have written inline polyphony.
            let combined = combined.get(voice.staff).copied().unwrap_or(false);
            for (ei, e) in vm.events.iter().enumerate() {
                if e.marks.is_empty() {
                    continue;
                }
                let key = (vm.voice, if combined { 0 } else { e.sub });
                let at = At {
                    measure: k,
                    voice: vi,
                    event: ei,
                };
                if e.marks.contains(&Mark::TrillEnd) {
                    if let Some(index) = open.remove(&key) {
                        out[index].end = Some(at);
                    }
                }
                for (mark, mk) in e.marks.iter().enumerate() {
                    if let Mark::TrillStart { side } = mk {
                        let std::collections::btree_map::Entry::Vacant(slot) = open.entry(key)
                        else {
                            continue;
                        };
                        slot.insert(out.len());
                        out.push(Trill {
                            voice: vm.voice,
                            staff: e.staff.unwrap_or(voice.staff),
                            start: at,
                            mark,
                            end: None,
                            side: *side,
                        });
                    }
                }
            }
        }
    }
    out
}

fn direction(s: Side) -> Dir {
    if s == Side::Below {
        Dir::Down
    } else {
        Dir::Up
    }
}
fn wiggle(font: &Font) -> (Rect, f32) {
    let bounds = font
        .bbox(WIGGLE_ARPEGGIATO_UP)
        .unwrap_or(Rect::new(-0.132, -0.476, 1.168, 0.0));
    let step = font
        .anchor(WIGGLE_ARPEGGIATO_UP, Anchor::RepeatOffset)
        .map_or(1.0, |a| a.0)
        .max(0.1);
    (bounds, step)
}
fn sign(font: &Font) -> Rect {
    font.bbox(ORNAMENT_TRILL)
        .unwrap_or(Rect::new(0.0, -1.56, 2.084, 0.04))
}
fn two_waves(font: &Font) -> f32 {
    let (b, step) = wiggle(font);
    b.x1 - b.x0 + step
}
/// Minimum ink width of a label with two whole waves; rods make this possible before draw.
pub fn min_width(font: &Font) -> f32 {
    let b = sign(font);
    b.x1 - b.x0 + SIGN_GAP + two_waves(font)
}
fn sign_left(note: &NoteLayout, font: &Font) -> f32 {
    let (left, right) = note
        .heads
        .iter()
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), h| {
            (a.min(h.x), b.max(h.x + h.width))
        });
    let centre = if left.is_finite() {
        (left + right) / 2.0
    } else {
        0.6
    };
    let b = sign(font);
    centre - (b.x1 - b.x0) / 2.0
}

/// Only the endpoint measures require rods. Index each span at most twice
/// for all spacing variants, even if it runs for hundreds of measures.
pub(super) fn by_measure(trills: &[Trill]) -> BTreeMap<usize, Vec<&Trill>> {
    let mut endpoints = BTreeMap::<usize, Vec<&Trill>>::new();
    for tr in trills {
        endpoints.entry(tr.start.measure).or_default().push(tr);
        if let Some(end) = tr.end.filter(|e| e.measure != tr.start.measure) {
            endpoints.entry(end.measure).or_default().push(tr);
        }
    }
    endpoints
}

#[derive(Default)]
pub struct Rods {
    pub between: Vec<(usize, usize, f32)>,
    pub starts: Vec<(usize, f32)>,
    pub ends: Vec<(Option<usize>, f32)>,
}
fn column(cols: &MeasureColumns, at: At) -> Option<(usize, &NoteLayout)> {
    cols.columns.iter().enumerate().find_map(|(ci, c)| {
        c.notes
            .iter()
            .find(|n| n.voice == at.voice && n.event == at.event)
            .map(|n| (ci, n))
    })
}
/// A grace preceding the stop is a distinct event, even when both share
/// the first beat. In that case the trill runs *over* the grace.
fn first_in_bar(piece: &Piece, at: At) -> bool {
    let events = &piece.measures[at.measure].voices[at.voice].events;
    let e = &events[at.event];
    e.onset.is_zero() && !events[..at.event].iter().any(|prev| prev.sub == e.sub)
}

/// The closing column and the white to keep before it, shared by spacing
/// and drawing. At a restart the new sign can project left of its note.
/// Keep the waves clear of that sign so both trills share the same row.
fn end_column(
    piece: &Piece,
    cols: &MeasureColumns,
    at: At,
    side: Side,
    font: &Font,
) -> Option<(usize, f32)> {
    let event = &piece.measures[at.measure].voices[at.voice].events[at.event];
    if let Some((ci, n)) = column(cols, at) {
        let restart = event.marks.iter().any(
            |m| matches!(m, Mark::TrillStart {side: next} if direction(*next) == direction(side)),
        );
        let gap = if restart {
            END_GAP + (-sign_left(n, font)).max(0.0) + 0.02
        } else {
            END_GAP
        };
        return Some((ci, gap));
    }
    // A combined-away stop is a spacer at its printed twin's column.
    cols.columns
        .iter()
        .position(|c| c.onset == event.onset && c.grace_before == event.grace_before)
        .map(|ci| (ci, END_GAP))
}

/// Start-to-stop room within a measure and room to its bar line for a continuing span.
/// A closing fragment also has room for two waves before its stop column.
pub fn rods(
    piece: &Piece,
    k: usize,
    cols: &MeasureColumns,
    trills: &[&Trill],
    font: &Font,
) -> Rods {
    let mut out = Rods::default();
    for tr in trills {
        if tr.start.measure == k {
            let Some((a, n)) = column(cols, tr.start) else {
                continue;
            };
            let width = sign_left(n, font) + min_width(font);
            if let Some(end) = tr.end.filter(|end| end.measure == k) {
                if let Some((b, gap)) =
                    end_column(piece, cols, end, tr.side, font).filter(|(b, _)| *b > a)
                {
                    out.between.push((a, b, width + gap));
                }
            } else {
                // The last system ends LINE_END_GAP before the final bar line.
                out.ends.push((Some(a), width + LINE_END_GAP));
            }
        } else if let Some(end) = tr.end.filter(|end| end.measure == k) {
            if !first_in_bar(piece, end) {
                if let Some((b, gap)) = end_column(piece, cols, end, tr.side, font) {
                    out.starts.push((b, two_waves(font) + gap));
                }
            }
        }
    }
    out
}

/// Rightward ink needed if a system ends in this measure.
pub fn reach(
    k: usize,
    cols: &MeasureColumns,
    trills: &[&Trill],
    font: &Font,
) -> Vec<(super::breaking::ReachFrom, f32)> {
    trills
        .iter()
        .filter(|t| t.start.measure == k)
        .filter_map(|t| {
            let (col, n) = column(cols, t.start)?;
            Some((
                super::breaking::ReachFrom::Column(col),
                sign_left(n, font) + min_width(font),
            ))
        })
        .collect()
}

fn endpoint_x(view: &SystemView, at: At, side: Side) -> Option<f32> {
    let (ci, gap) = end_column(
        view.ctx.piece,
        view.ctx.columns(at.measure),
        at,
        side,
        view.ctx.font,
    )?;
    Some(*view.measure(at.measure)?.cols.get(ci)? - gap)
}

struct Fragment {
    trill: Trill,
    sign_x: Option<f32>,
    wave_x: f32,
    count: usize,
    bounds: Rect,
}

/// Trill-lane items, placed after scripts and before ottava and dynamics. `outlines`
/// includes the scripts already placed by marks::Stage and gains the trill ink here.
pub fn draw(view: &SystemView, outlines: &mut [Outline]) -> Vec<Item> {
    if view.ctx.trills.is_empty() {
        return Vec::new();
    }
    let font = view.ctx.font;
    let piece = view.ctx.piece;
    let mut fragments = Vec::new();
    let (b, step) = wiggle(font);
    let sign = sign(font);
    for &trill in view.ctx.trills {
        if trill.start.measure > view.last {
            break;
        }
        if trill.end.is_some_and(|end| end.measure < view.first) {
            continue;
        }
        let bar_end = trill
            .end
            .is_some_and(|end| end.measure > trill.start.measure && first_in_bar(piece, end));
        // A stop on the first note of the next system belongs to the preceding bar line.
        if bar_end && trill.end.is_some_and(|end| end.measure == view.first) {
            continue;
        }
        let starts = trill.start.measure >= view.first;
        let x0 = if starts {
            let Some(n) = view.note(trill.start.measure, trill.start.voice, trill.start.event)
            else {
                continue;
            };
            n.x + sign_left(n.note, font)
        } else {
            view.line_start
        };
        let x1 = match trill.end.filter(|end| end.measure <= view.last) {
            Some(end) if bar_end => view
                .measure(end.measure.saturating_sub(1))
                .map_or(view.line_end, |m| m.bar_x),
            Some(end) => endpoint_x(view, end, trill.side).unwrap_or(view.line_end),
            None => view.line_end,
        };
        if x1 <= x0 {
            continue;
        }
        let sign_x = starts.then_some(x0 - sign.x0);
        let wave_x = sign_x.map_or(x0, |x| x + sign.x1 + SIGN_GAP) - b.x0;
        // Only the first and last segment determine a horizontal run's bounds.
        // Generate the glyphs once, after finding the lane's baseline.
        let count = (((x1 - wave_x - b.x1 + 1e-4) / step).floor() + 1.0) as usize;
        let mut bounds = sign_x.map(|x| sign.translate(x, 0.0));
        if count > 0 {
            let mut run = b.translate(wave_x, 0.0);
            run.x1 += (count - 1) as f32 * step;
            bounds = Some(bounds.map_or(run, |r| r.union(&run)));
        }
        if let Some(bounds) = bounds {
            fragments.push(Fragment {
                trill,
                sign_x,
                wave_x,
                count,
                bounds,
            });
        }
    }
    let mut out = Vec::new();
    for (staff, outline) in outlines.iter_mut().enumerate() {
        for side in [Dir::Up, Dir::Down] {
            let group: Vec<_> = fragments
                .iter()
                .filter(|f| f.trill.staff == staff && direction(f.trill.side) == side)
                .collect();
            let items: Vec<_> = group
                .iter()
                .enumerate()
                .map(|(i, f)| {
                    let (near, far) = out_range(&f.bounds, side);
                    LaneItem {
                        x0: f.bounds.x0,
                        x1: f.bounds.x1,
                        near,
                        far,
                        staff_near: near,
                        chain: i,
                        nudge: 0.0,
                        word: false,
                    }
                })
                .collect();
            let bottom = piece
                .staves
                .get(staff)
                .map_or(4.0, |s| s.lines.saturating_sub(1) as f32);
            let placed = place_lane(
                outline,
                side,
                if side == Dir::Down { bottom } else { 0.0 },
                &items,
                &STYLE,
            );
            for (f, p) in group.into_iter().zip(placed) {
                let tr = f.trill;
                let element =
                    view.ctx
                        .event_element(tr.start.measure, tr.start.voice, tr.start.event);
                let addr = view.ctx.event_addr(
                    tr.start.measure,
                    tr.start.voice,
                    tr.start.event,
                    EventPart::Mark(tr.mark as u16),
                );
                let mut glyph = |code, x: f32| {
                    out.push(Item {
                        shape: Shape::Glyph {
                            code,
                            x: x + p.dx,
                            y: y_of(p.base, side),
                            scale: 1.0,
                        },
                        role: Role::Articulation,
                        element,
                        staff: Some(staff as u16),
                        addr,
                    });
                };
                if let Some(x) = f.sign_x {
                    glyph(ORNAMENT_TRILL, x);
                }
                for n in 0..f.count {
                    glyph(WIGGLE_ARPEGGIATO_UP, f.wave_x + n as f32 * step);
                }
            }
        }
    }
    out
}
