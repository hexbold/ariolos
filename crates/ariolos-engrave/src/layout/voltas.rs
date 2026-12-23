//! Volta brackets: the numbered endings of a `\repeat volta … \alternative` ([`ir::Repeat`]),
//! above the top staff of the system only (the endings are the same for every staff, so one
//! bracket says it for all): the top staff it shows
//! ([`SystemView::top`]) when resting staves are hidden.
//!
//! The bracket (sizes measured on LilyPond 2.26's output, `tests/fixtures/m4/3.5-repeat-*`;
//! reasons open where none is given):
//! - a horizontal line over the ending's measures with a hook down at its start, carrying the
//!   pass numbers ([`ir::Ending::label`]: "1." "2.", "1.2.", "1.–3.") in the font's number
//!   glyphs at [`TEXT_SCALE`];
//! - a hook at its end only where the bar line closes it: `:|.`, `:|.|:` and `|.`, where the
//!   ending stops; open over a single bar line, `||` and `.|:`, where the music runs on;
//! - the hook at the start stands on the bar line before the ending (its right edge on the
//!   bar line's right edge), or right after the header at a line start; a closing hook is
//!   centred on the thin line of the repeat sign, an open end stops a line thickness into the
//!   bar line; at a line end the bracket runs to the right edge of the last bar line;
//! - an ending broken across a line break goes open to the end of the line and continues
//!   without hook and number after the next line's header ([`CONTINUATION_GAP`]);
//! - the hooks reach [`HOOK`] below the line; the bracket keeps [`PADDING`] above everything
//!   already drawn on the top staff under it and its hooks end at least [`STAFF_CLEARANCE`]
//!   above the top line; the endings of one repeat in one system stand at one height;
//! - a repeat inside another one's repeated music has its endings on a row below the outer
//!   endings wherever they meet ([`draw`]).
//!
//! The count of a repeat played three times or more without endings stands with the texts at
//! its bar line ([`super::marks::repeat_count`]), so a bracket over it clears it.
//!
//! The stage runs after [`super::marks`]: brackets go above texts and dynamics, which belong
//! to notes and stand nearer them, while a bracket spans whole bars. Tempo and rehearsal marks
//! at the same place end up under the bracket, where LilyPond puts them above it.

use crate::font::Font;
use crate::ir::{self, BarLine};
use crate::scene::{Addr, Item, Rect, RepeatPart, Role, Shape, Target};
use crate::smufl::{AUGMENTATION_DOT, TIME_SIG_0};

use super::columns::bbox;
use super::spacing::{bar_pieces, BarPiece};
use super::view::SystemView;
use crate::dump::item_bounds;

/// Line thickness: the font's `repeatEndingLineThickness`.
pub fn thickness(font: &Font) -> f32 {
    font.defaults().repeat_ending_line_thickness
}
/// Hook length below the line's centre (reason open).
pub const HOOK: f32 = 2.05;
/// Number glyphs at this size of the time-signature digits: 1.25 sp high (reason open).
pub const TEXT_SCALE: f32 = 0.63;
/// The white between a bracket number's full stop and the digits beside it, ink to ink
/// ([`text_glyphs`]).
pub const STOP_GAP: f32 = 0.1;
/// From the start hook's centre to the number's left edge (reason open).
pub const TEXT_X: f32 = 0.9;
/// From the line's centre down to the number's baseline (reason open).
pub const TEXT_BASELINE: f32 = 1.73;
/// Least distance of the hook ends above the top staff line (reason open).
pub const STAFF_CLEARANCE: f32 = 1.05;
/// Least white between the bracket (line, hooks, number) and the ink under it.
pub const PADDING: f32 = 0.5;
/// Ink this close beside a hook or the number still counts as under it: little, so a bracket
/// starting right after the clef stays low.
pub const SIDE_PAD: f32 = 0.05;
/// At a line start: header ink to a starting hook's left edge and to the start of a continued
/// bracket (reason open).
pub const START_GAP: f32 = 0.03;
pub const CONTINUATION_GAP: f32 = 0.85;

/// One ending's piece of bracket in this system.
struct Segment {
    /// Index of the ending in its repeat.
    ending: usize,
    /// Left and right end of the line (outer edges).
    x0: f32,
    x1: f32,
    hook_start: bool,
    hook_end: bool,
    /// The number, where the ending starts in this system.
    label: Option<String>,
}

/// The volta brackets of the system (items on its top staff, staff coordinates).
///
/// Repeats stand in rows by nesting: the deepest is placed first, each next one clears the
/// brackets placed before it as it clears the ink under it ([`PADDING`]). So the
/// endings of a repeat inside another's repeated music, which meet the outer endings at one
/// bar line, keep a row of their own below them, and an outer bracket never runs into an
/// inner one's hook.
pub fn draw(view: &SystemView) -> Vec<Item> {
    let ctx = view.ctx;
    let piece = ctx.piece;
    let n = ctx.cols.len();
    if piece.repeats.is_empty() || n == 0 || view.measures.is_empty() {
        return Vec::new();
    }
    let (first, last) = (view.first, view.last);
    let font = ctx.font;
    let thick = thickness(font);
    // Ink already drawn on the top staff, then every bracket placed here.
    let mut under: Vec<Rect> = view.drawn.get(view.top).map_or(Vec::new(), |its| {
        its.iter().map(|i| item_bounds(&i.shape, font)).collect()
    });
    let label_width = |s: &str| {
        text_glyphs(view, s, 0.0, 0.0)
            .iter()
            .map(|(_, b)| b.x1)
            .fold(0.0f32, f32::max)
    };
    // Each repeat's items, written out in the piece's order of repeats.
    let mut by_repeat: Vec<Vec<Item>> = vec![Vec::new(); piece.repeats.len()];
    for ri in nesting_order(&piece.repeats) {
        let mut out = Vec::new();
        let r = &piece.repeats[ri];
        let segs: Vec<Segment> = r
            .endings
            .iter()
            .enumerate()
            .filter(|(_, e)| e.first <= last && e.last >= first)
            .filter_map(|(j, e)| segment(view, j, e))
            .collect();
        let staff = Some(view.top as u16);
        if !segs.is_empty() {
            // Height: the line's centre (staff y, top line 0, y down), the highest any of the
            // repeat's segments here needs, so its endings in this system stand at one height.
            let mut y = -STAFF_CLEARANCE - HOOK;
            for s in &segs {
                let text = s.label.as_ref().map(|l| {
                    (
                        s.x0 + thick / 2.0 + TEXT_X,
                        s.x0 + thick / 2.0 + TEXT_X + label_width(l),
                    )
                });
                for b in &under {
                    let over = |a: f32, c: f32| b.x1 > a - SIDE_PAD && b.x0 < c + SIDE_PAD;
                    if !over(s.x0, s.x1) {
                        continue;
                    }
                    let mut depth = thick / 2.0;
                    if (s.hook_start && over(s.x0, s.x0 + thick))
                        || (s.hook_end && over(s.x1 - thick, s.x1))
                    {
                        depth = HOOK;
                    }
                    if let Some((t0, t1)) = text {
                        if over(t0, t1) {
                            depth = depth.max(TEXT_BASELINE);
                        }
                    }
                    y = y.min(b.y0 - PADDING - depth);
                }
            }
            for s in &segs {
                // Every piece of the bracket, also its continuation on the next line, is the
                // ending's.
                let addr = Addr::of(Target::Repeat {
                    repeat: ri as u16,
                    part: RepeatPart::Ending(s.ending as u16),
                });
                let mut push = |shape: Shape| {
                    out.push(Item {
                        shape,
                        role: Role::Volta,
                        element: None,
                        staff,
                        addr,
                    })
                };
                push(Shape::Line {
                    x0: s.x0,
                    y0: y,
                    x1: s.x1,
                    y1: y,
                    width: thick,
                });
                let top = y - thick / 2.0;
                if s.hook_start {
                    let x = s.x0 + thick / 2.0;
                    push(Shape::Line {
                        x0: x,
                        y0: top,
                        x1: x,
                        y1: y + HOOK,
                        width: thick,
                    });
                }
                if s.hook_end {
                    let x = s.x1 - thick / 2.0;
                    push(Shape::Line {
                        x0: x,
                        y0: top,
                        x1: x,
                        y1: y + HOOK,
                        width: thick,
                    });
                }
                if let Some(l) = &s.label {
                    let x = s.x0 + thick / 2.0 + TEXT_X;
                    for (shape, _) in text_glyphs(view, l, x, y + TEXT_BASELINE) {
                        push(shape);
                    }
                }
            }
        }
        under.extend(out.iter().map(|i| item_bounds(&i.shape, font)));
        by_repeat[ri] = out;
    }
    by_repeat.into_iter().flatten().collect()
}

/// The repeats in the order their rows are placed: the most deeply nested first (the number
/// of other repeats whose measures hold all of its own), then later ones first, as a repeat
/// comes after the ones that enclose it in [`ir::Piece::repeats`].
fn nesting_order(repeats: &[ir::Repeat]) -> Vec<usize> {
    let span = |r: &ir::Repeat| (r.first, r.endings.last().map_or(r.body_last, |e| e.last));
    let depth = |i: usize| {
        let (a, b) = span(&repeats[i]);
        repeats
            .iter()
            .enumerate()
            .filter(|&(j, o)| j != i && o.first <= a && b <= span(o).1)
            .count()
    };
    let mut order: Vec<usize> = (0..repeats.len()).collect();
    order.sort_by_key(|&i| (std::cmp::Reverse(depth(i)), std::cmp::Reverse(i)));
    order
}

/// Where the piece of ending `e` lies in this system.
fn segment(view: &SystemView, ending: usize, e: &ir::Ending) -> Option<Segment> {
    let ctx = view.ctx;
    let font = ctx.font;
    let thick = thickness(font);
    let (first, last) = (view.first, view.last);
    let n = ctx.cols.len();
    // The bar line after measure k: its left edge, kind and pieces.
    let bar = |k: usize| -> Option<(f32, BarLine)> { Some((view.measure(k)?.bar_x, ctx.bar_after(k, last))) };
    let right_edge = |k: usize| -> Option<f32> {
        let (x, kind) = bar(k)?;
        Some(x + bar_pieces(kind, font).1)
    };

    let starts_here = e.first >= first;
    let x0 = if starts_here && e.first > first {
        right_edge(e.first - 1)? - thick
    } else {
        let header = header_end(view);
        if starts_here {
            header + START_GAP
        } else {
            header + CONTINUATION_GAP
        }
    };

    let ends_here = e.last <= last;
    let (x1, hook_end) = if !ends_here {
        (right_edge(last)?, false)
    } else {
        let (bx, kind) = bar(e.last)?;
        let closes = matches!(kind, BarLine::RepeatEnd | BarLine::RepeatBoth | BarLine::Final);
        if e.last == last || e.last + 1 >= n {
            (right_edge(e.last)?, closes)
        } else if closes {
            let (pieces, _) = bar_pieces(kind, font);
            let thin = pieces.iter().find(|p| p.0 == BarPiece::Thin).map_or(0.0, |p| p.1 + p.2 / 2.0);
            (bx + thin + thick / 2.0, true)
        } else {
            (bx + thick, false)
        }
    };
    if x1 <= x0 + thick {
        return None;
    }
    Some(Segment {
        ending,
        x0,
        x1,
        hook_start: starts_here,
        hook_end,
        label: starts_here.then(|| e.label()),
    })
}

/// Right end of the ink of the line's header (clef, key, time, a starting repeat sign).
fn header_end(view: &SystemView) -> f32 {
    let ctx = view.ctx;
    let font = ctx.font;
    let Some(p) = ctx.pref.get(view.first) else { return view.line_start };
    let mut end = p
        .line_start
        .items
        .iter()
        .map(|it| it.x + bbox(font, it.code, it.scale).x1)
        .fold(0.0f32, f32::max);
    if let Some((bx, kind)) = p.line_start_bar {
        end = end.max(bx + bar_pieces(kind, font).1);
    }
    end
}

/// The glyphs of a bracket's number with its left edge at `x` and baseline at `y`: digits
/// are the time-signature digits, the full stop the augmentation dot at about the size of the
/// number font's own (Emmentaler's `period` and `dots.dot` are the same round dot, 0.46 and
/// 0.45 sp), an en dash a short line. A full stop and the digits beside it stand [`STOP_GAP`]
/// apart, ink to ink: they are separate signs, and Emmentaler's digits carry no side bearing
/// (a digit's advance ends at its ink), so set by their advances they would touch. Each with
/// its box.
fn text_glyphs(view: &SystemView, text: &str, x: f32, y: f32) -> Vec<(Shape, crate::scene::Rect)> {
    let font = view.ctx.font;
    let mut out = Vec::new();
    let mut pen = x;
    let digit_scale = TEXT_SCALE;
    let dot_scale = TEXT_SCALE * 1.03;
    // The ink's right edge of the glyph before, when a digit or a full stop.
    let mut ink_right: Option<f32> = None;
    let mut after_stop = false;
    for ch in text.chars() {
        match ch {
            '0'..='9' => {
                let code = TIME_SIG_0 + ch.to_digit(10).unwrap_or(0);
                let b = bbox(font, code, digit_scale);
                if let Some(r) = ink_right.filter(|_| after_stop) {
                    pen = pen.max(r + STOP_GAP - b.x0);
                }
                let gy = y - b.y1;
                out.push((Shape::Glyph { code, x: pen, y: gy, scale: digit_scale }, b.translate(pen, gy)));
                ink_right = Some(pen + b.x1);
                after_stop = false;
                let adv = font.advance(code) * digit_scale;
                pen += if adv > 0.0 { adv } else { b.x1 };
            }
            '.' => {
                let b = bbox(font, AUGMENTATION_DOT, dot_scale);
                let mut gx = pen - b.x0;
                if let Some(r) = ink_right {
                    gx = gx.max(r + STOP_GAP - b.x0);
                }
                let gy = y - b.y1;
                out.push((Shape::Glyph { code: AUGMENTATION_DOT, x: gx, y: gy, scale: dot_scale }, b.translate(gx, gy)));
                pen = gx + b.x1;
                ink_right = Some(pen);
                after_stop = true;
            }
            _ => {
                // En dash between a run's first and last pass, at mid digit height.
                let (w, gap) = (0.45, 0.08);
                let h = bbox(font, TIME_SIG_0 + 1, digit_scale);
                let dy = y - (h.y1 - h.y0) / 2.0;
                let (a, c) = (pen + gap, pen + gap + w);
                out.push((
                    Shape::Line { x0: a, y0: dy, x1: c, y1: dy, width: 0.1 },
                    crate::scene::Rect::new(a, dy - 0.05, c, dy + 0.05),
                ));
                pen = c + gap;
                ink_right = None;
                after_stop = false;
            }
        }
    }
    out
}
