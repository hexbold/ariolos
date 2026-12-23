//! Written octave brackets: staff state persists, written repetitions restart, and every
//! system piece retains the source target of the setting that opened it.

use ariolos_score::frac::Frac;

use crate::dump::item_bounds;
use crate::font::Font;
use crate::ir::{EventKind, Piece};
use crate::notation::Dir;
use crate::scene::{Addr, Item, MeasurePart, Role, Shape, Target, TextAnchor, TextStyle};
use crate::text;

use super::breaking::ReachFrom;
use super::columns::MeasureColumns;
use super::outside::{out_range, Outline};
use super::view::SystemView;

/// Size of the number: the text size.
pub const SIZE: f32 = 2.2;
/// White between the last head and the hook after it: half a space, clear of an up stem at
/// the head's edge. The number's ink starts at the left edge of the first head.
pub const END_PAD: f32 = 0.5;
/// Least distance of the line from the staff: in the middle of the second ledger space, so
/// the dashes never lie at a ledger line's height over notes inside the staff.
pub const STAFF_PAD: f32 = 2.5;
/// White between the bracket and the ink under it, as for a volta bracket.
pub const INK_PAD: f32 = super::voltas::PADDING;
/// Dash and gap of the line are equal, half a space each.
pub const DASH: f32 = 0.5;
pub const PERIOD: f32 = 1.0;
const NUMBER_GAP: f32 = 0.3;

/// Length of the hook at the end: as far towards the staff as the number reaches from the
/// line it is centred on.
pub fn hook(level: i8) -> f32 {
    let b = number_bounds(level);
    (b.y1 - b.y0) / 2.0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Moment {
    pub measure: usize,
    pub onset: Frac,
    /// Negative remaining grace duration; None is the state before all bar-start graces.
    pub grace: Option<Frac>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub staff: usize,
    pub level: i8,
    pub start: Moment,
    pub end: Moment,
    pub target: Target,
}

/// Cached once with the piece's layout data; empty states never reach the drawing pass.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparedSpan {
    pub span: Span,
    pub first: Moment,
    pub last: Moment,
}

pub fn prepare(piece: &Piece) -> Vec<PreparedSpan> {
    collect(piece)
        .into_iter()
        .filter_map(|span| {
            note_range(piece, &span).map(|(first, last)| PreparedSpan { span, first, last })
        })
        .collect()
}

/// A new written setting closes the preceding bracket even when its level is unchanged.
/// Empty spans have no notes and are suppressed by drawing, without losing the last setting.
pub fn collect(piece: &Piece) -> Vec<Span> {
    let mut out = Vec::new();
    for staff in 0..piece.staves.len() {
        let mut open: Option<Span> = None;
        for (k, m) in piece.measures.iter().enumerate() {
            let Some(attrs) = m.staves.get(staff) else {
                continue;
            };
            let current = open.as_ref().map_or(0, |s| s.level);
            let mut settings = Vec::new();
            if attrs.ottava_change || attrs.ottava != current {
                settings.push((
                    Frac::ZERO,
                    None,
                    attrs.ottava,
                    MeasurePart::Ottava(staff as u16),
                ));
            }
            settings.extend(
                m.ottava_changes
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| c.staff == staff)
                    .map(|(i, c)| {
                        (
                            c.onset,
                            Some(before(c.grace_before)),
                            c.level,
                            MeasurePart::OttavaChange {
                                staff: staff as u16,
                                change: i as u16,
                            },
                        )
                    }),
            );
            settings.sort_by_key(|s| (s.0, s.1));
            for (onset, grace, level, part) in settings {
                let at = Moment {
                    measure: k,
                    onset,
                    grace,
                };
                if let Some(mut previous) = open.take() {
                    previous.end = at;
                    out.push(previous);
                }
                if level != 0 {
                    open = Some(Span {
                        staff,
                        level,
                        start: at,
                        end: at,
                        target: Target::Measure {
                            label: m.label,
                            part,
                        },
                    });
                }
            }
        }
        if let Some(mut last) = open {
            last.end = Moment {
                measure: piece.measures.len(),
                onset: Frac::ZERO,
                grace: None,
            };
            out.push(last);
        }
    }
    out
}

pub fn number(level: i8) -> &'static str {
    if level.abs() == 2 {
        "15"
    } else {
        "8"
    }
}

fn number_bounds(level: i8) -> crate::scene::Rect {
    text::bounds(
        number(level),
        0.0,
        0.0,
        SIZE,
        TextStyle::BoldItalic,
        TextAnchor::Start,
    )
}

fn event_moment(piece: &Piece, measure: usize, voice: usize, event: usize) -> Moment {
    let e = &piece.measures[measure].voices[voice].events[event];
    Moment {
        measure,
        onset: e.onset,
        grace: Some(before(e.grace_before)),
    }
}

fn before(remaining: Frac) -> Frac {
    remaining.checked_mul(Frac::int(-1)).unwrap_or(Frac::ZERO)
}

/// The first and last pitched onset, so leading or trailing rests never acquire a bracket
/// merely because the state was already set (or remains open after the last note).
fn note_range(piece: &Piece, span: &Span) -> Option<(Moment, Moment)> {
    let mut first = None;
    let mut last = None;
    for k in span.start.measure..piece.measures.len().min(span.end.measure + 1) {
        for (vi, vm) in piece.measures[k].voices.iter().enumerate() {
            if piece
                .voices
                .get(vm.voice)
                .is_none_or(|v| v.staff != span.staff)
            {
                continue;
            }
            for (ei, e) in vm.events.iter().enumerate() {
                let at = event_moment(piece, k, vi, ei);
                if at < span.start
                    || at >= span.end
                    || !matches!(&e.kind, EventKind::Chord(heads) if !heads.is_empty())
                {
                    continue;
                }
                first = Some(first.map_or(at, |p: Moment| p.min(at)));
                last = Some(last.map_or(at, |p: Moment| p.max(at)));
            }
        }
    }
    first.zip(last)
}

/// Draw after articulations and before text/dynamics, in staff coordinates. Open line ends
/// have no hook; the following system repeats the number, linked to the original command.
pub fn draw(view: &SystemView, outlines: &mut [Outline]) -> Vec<Item> {
    let mut out = Vec::new();
    let font = view.ctx.font;
    for prepared in view.ctx.ottavas {
        let PreparedSpan { span, first, last } = prepared;
        if last.measure < view.first || first.measure > view.last {
            continue;
        }
        let own: Vec<_> = view
            .notes
            .iter()
            .filter(|n| {
                let at = event_moment(view.ctx.piece, n.measure, n.voice, n.event);
                n.staff == span.staff
                    && at >= span.start
                    && at < span.end
                    && !n.note.heads.is_empty()
            })
            .collect();
        let begins = first.measure >= view.first;
        let ends = last.measure <= view.last;
        let x0 = if begins {
            own.iter()
                .filter(|n| event_moment(view.ctx.piece, n.measure, n.voice, n.event) == *first)
                .flat_map(|n| n.note.heads.iter().map(move |h| n.x + h.x))
                .reduce(f32::min)
                .unwrap_or(view.line_start)
        } else {
            view.line_start
        };
        let right = if ends {
            own.iter()
                .filter(|n| event_moment(view.ctx.piece, n.measure, n.voice, n.event) == *last)
                .flat_map(|n| n.note.heads.iter().map(move |h| n.x + h.x + h.width))
                .reduce(f32::max)
                .unwrap_or(view.line_end)
                + END_PAD
        } else {
            view.line_end
        };
        let bounds = number_bounds(span.level);
        // Ink, rather than the italic advance, fixes the number's visible left edge.
        let text_x = x0 - bounds.x0;
        let text_y = -(bounds.y0 + bounds.y1) / 2.0;
        let dash_start = text_x + bounds.x1 + NUMBER_GAP;
        let x1 = right.max(dash_start + DASH);
        let side = if span.level > 0 { Dir::Up } else { Dir::Down };
        let sign = if side == Dir::Up { -1.0 } else { 1.0 };
        let width = font.defaults().octave_line_thickness;
        let mut shapes = vec![Shape::Text {
            text: number(span.level).into(),
            x: text_x,
            y: text_y,
            size: SIZE,
            style: TextStyle::BoldItalic,
            anchor: TextAnchor::Start,
        }];
        let mut x = dash_start;
        while x < x1 {
            shapes.push(Shape::Line {
                x0: x,
                y0: 0.0,
                x1: (x + DASH).min(x1),
                y1: 0.0,
                width,
            });
            x += PERIOD;
        }
        if ends {
            shapes.push(Shape::Line {
                x0: x1,
                y0: 0.0,
                x1,
                y1: -sign * hook(span.level),
                width,
            });
        }
        let Some(outline) = outlines.get_mut(span.staff) else {
            continue;
        };
        let staff_edge = if side == Dir::Up { 0.0 } else { 4.0 };
        let mut outer = sign * staff_edge + STAFF_PAD;
        for shape in &shapes {
            let b = item_bounds(shape, font);
            if let Some(edge) = outline.edge(b.x0, b.x1, side) {
                outer = outer.max(edge + INK_PAD - out_range(&b, side).0);
            }
        }
        let y = sign * outer;
        for mut shape in shapes {
            match &mut shape {
                Shape::Text { y: at, .. } => *at += y,
                Shape::Line { y0, y1, .. } => {
                    *y0 += y;
                    *y1 += y;
                }
                _ => unreachable!(),
            }
            outline.add_shape(&shape, font);
            out.push(Item {
                shape,
                role: Role::Ottava,
                element: None,
                staff: Some(span.staff as u16),
                addr: Addr::of(span.target),
            });
        }
    }
    out
}

/// Number room at a system end. The first pitched column after a written setting is the
/// anchor, including a setting in a preceding rest-only bar or a continued system.
pub fn line_end_reach(piece: &Piece, k: usize, cols: &MeasureColumns, font: &Font) -> Vec<(ReachFrom, f32)> {
    let Some(m) = piece.measures.get(k) else {
        return Vec::new();
    };
    if m.staves.iter().all(|s| s.ottava == 0) && m.ottava_changes.iter().all(|c| c.level == 0) {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (staff, attrs) in m.staves.iter().enumerate() {
        let mut settings = vec![(Frac::ZERO, None, attrs.ottava)];
        settings.extend(
            m.ottava_changes
                .iter()
                .filter(|c| c.staff == staff)
                .map(|c| (c.onset, Some(before(c.grace_before)), c.level)),
        );
        settings.sort_by_key(|s| (s.0, s.1));
        for (i, &(onset, grace, level)) in settings.iter().enumerate().filter(|(_, s)| s.2 != 0) {
            let end = settings
                .get(i + 1)
                .map_or((m.length, Some(Frac::ZERO)), |s| (s.0, s.1));
            let Some(ci) = cols.columns.iter().position(|c| {
                c.notes.iter().any(|n| {
                    let at = event_moment(piece, k, n.voice, n.event);
                    n.staff == staff
                        && !n.heads.is_empty()
                        && (at.onset, at.grace) >= (onset, grace)
                        && (at.onset, at.grace) < end
                })
            }) else {
                continue;
            };
            let b = number_bounds(level);
            out.push((
                ReachFrom::Column(ci),
                b.x1 - b.x0 + NUMBER_GAP + DASH + font.defaults().octave_line_thickness,
            ));
        }
    }
    out
}
