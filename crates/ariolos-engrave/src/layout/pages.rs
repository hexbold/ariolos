//! Page breaking and page items.
//!
//! Between systems: at least [`SYSTEM_GAP`] from the last staff's bottom line to the next
//! system's top line, and at least [`SYSTEM_PADDING`] between their ink: 12 between middle
//! lines, more than the 9 between the staves of one system, so each system reads as one
//! (the amounts are LilyPond's `system-system-spacing` defaults: 12, least 8, padding 1,
//! stretchability 60).
//!
//! Page breaks: a dynamic programme over system ends (Renz asks for a full last page). Every
//! page but the
//! last spreads its leftover height evenly over its gaps (at most [`MAX_EXTRA_GAP`] or one
//! system's height each) and pays the square of that extra gap measured in
//! [`STRETCH_SHARE`] of the page's mean system pitch. A full page costs nothing. The last page
//! keeps the spacing of the page before it (or the plain gaps when it is the only page) and
//! pays [`WIDOW_WEIGHT`] times the square of what it lacks to [`LAST_PAGE_FILL`], and
//! [`LONE_SYSTEM`] when it holds a single system, so a widow page is avoided when the pages
//! before can give it systems without spreading much. A page before the last pays for its
//! white whether it holds one system or several, so a last page of one short system stays
//! where sharing would leave a page before it spread out or alone (2 + 3 + 1, not 2 + 2 + 2
//! with pages 2 and 3 spread; on a title page as on any other).
//!
//! The fewest pages win, then the fewest pages with squeezed staves, then the cost. To save a
//! page, a page first squeezes the gaps
//! between its systems (at most [`MAX_SQUEEZE`] each); when that is not enough and it holds
//! several systems, the staves inside them move together too, down to the squeezed minimum
//! distances (`system::SQUEEZED_STAFF_DISTANCE`) and never nearer than their ink and their
//! marks allow ([`SystemBlock::squeeze_room`]), so a score takes a page fewer where its staves
//! can come that close without a collision. The staves move only where the systems take more
//! than one page as they are, and [`paginate`] draws every such page before it keeps it.
//!
//! Page 1 carries the title block, every `\header` field (with LilyPond's meaning) on a line
//! of its own kind, at the place a reader looks for it, lines without text left out:
//!
//! | line | centred | left | right |
//! |---|---|---|---|
//! | 1 | dedication | | |
//! | 2 | title (bold, large) | | |
//! | 3 | subtitle (bold) | | |
//! | 4 | subsubtitle (bold, small) | | |
//! | 5 | | poet | composer |
//! | 6 | | meter | arranger |
//! | 7 | | piece | opus |
//!
//! Sizes are steps of 2^(1/6) from the text size, in the text font (`text.rs`, whose glyph
//! outlines give the block's ink); the sizes and the baseline distances below were measured
//! on LilyPond 2.26's title pages, their reasons are open. Line 7 (LilyPond's score title: a
//! suite's movement title) follows the lines above by ink ([`PIECE_PADDING`]). The left and
//! right texts start at the page margins; where the two of a line would meet
//! ([`SIDE_GAP`]) the right one takes a line of its own below. A text wider than the page's
//! lines is wrapped at its spaces onto even lines of its own kind ([`wrap`]; LilyPond lets it
//! run off the page), and a word wider than a line alone is set smaller to fit it. The copyright
//! stands centred at the foot of page 1, its last line's ink on the bottom margin, and the
//! systems of that page end [`FOOT_PADDING`] above it ([`foot_room`]). On a squeezed page 1
//! the room above the block gives as one more gap ([`MAX_TITLE_LIFT`]), so the squeeze is
//! not taken from the gaps between systems alone.
//!
//! The endless view is one strip as wide and as tall as its single system plus a margin.

use std::collections::HashMap;

use crate::ir::Header;
use crate::scene::{Addr, HeaderField, Item, Page, Rect, Role, Shape, Target, TextAnchor, TextStyle};
use crate::text;

use super::system::{Skyline, SystemBlock};
use super::PageMetrics;

pub const SYSTEM_GAP: f32 = 8.0;
/// Least distance from the last staff's bottom line to the next system's top line on a
/// squeezed page: a staff's height of white (8 between middle lines), so squeezed systems
/// still read apart.
pub const SYSTEM_MIN_GAP: f32 = 4.0;
pub const SYSTEM_PADDING: f32 = 1.0;
/// Most space added to a gap when a page spreads its leftover height: half of the
/// plain 12 sp between middle lines (stretch capped at 1.5 times the basic distance, so
/// systems do not float apart). A page that would need more
/// keeps the rest as white at its foot. LilyPond itself has no cap (its pages of four piano
/// systems open gaps of 16 to 17 sp, of two systems over 23).
pub const MAX_EXTRA_GAP: f32 = 6.0;
/// How a page shares its leftover height: each gap between systems takes [`SYSTEM_STRETCH`]
/// parts, each gap between two staves of a system its own stretchability
/// ([`super::system::staff_gap`]: 5 inside a group, 9 after a group and between ungrouped
/// staves). A page of several systems so spreads almost only between systems, which keeps
/// each system compact and the systems apart; a page of one orchestral system spreads its
/// staves, the gaps between families most (one orchestral score: staves 14.4 sp apart
/// instead of 9).
pub const SYSTEM_STRETCH: f32 = 60.0;
/// Most space added between two staves of a system: half of the plain 9 sp, as
/// [`MAX_EXTRA_GAP`] is half of the plain distance between systems, so staves do not float
/// apart either.
pub const MAX_EXTRA_STAFF: f32 = 4.5;
/// Most a gap is squeezed below its plain distance when that saves a page: a quarter of the
/// plain gap, which keeps single staves at least 10 sp apart (top line to top line), more
/// than the 9 sp between the staves of one system, so systems still read apart.
pub const MAX_SQUEEZE: f32 = 2.0;
/// An extra gap of this share of the mean system pitch (top line to top line) costs 1. A
/// quarter: a page spread by a third of a pitch reads loose, so it pays about 1.8; a widow
/// page costs more still.
pub const STRETCH_SHARE: f32 = 0.25;
/// A last page filled less than this (natural height over the page's height for systems)
/// counts as a widow page.
pub const LAST_PAGE_FILL: f32 = 0.3;
/// A last page with a single small system costs about three pages stretched by half a pitch.
pub const WIDOW_WEIGHT: f32 = 48.0;
/// A last page holding one system (after other pages), whatever its height: about what a page
/// before it pays when it is spread by a third of a system's pitch in each gap, so the pages
/// before take a system from the last one only where that spreads them little (no rank of its
/// own above the cost: a lone short system on the last page is no fault where the other
/// breakings leave a page before it spread out or alone).
pub const LONE_SYSTEM: f32 = 1.5;
/// Staves that could give less than this in all are left alone: nothing a page could gain.
pub const MIN_STAFF_SQUEEZE: f32 = 0.05;
/// How often [`paginate`] draws the systems of a page with squeezed staves at most, to find
/// how much they must give.
const STAFF_SQUEEZE_ROUNDS: usize = 3;
/// The text size at a 20 pt staff (10.96 pt, 2.2 sp): the composer's size. The title is four
/// steps larger (2^(4/6), 17.39 pt), the subtitle one step (2^(1/6), 12.30 pt), both bold:
/// the title is read first, the subtitle second. The steps are those of LilyPond's default
/// title block.
pub const TEXT_SIZE: f32 = 2.2;
pub const TITLE_SIZE: f32 = 3.49;
pub const SUBTITLE_SIZE: f32 = 2.47;
pub const COMPOSER_SIZE: f32 = TEXT_SIZE;
/// The subsubtitle: one step smaller than the text (2^(-1/6), 9.76 pt), bold, below the
/// subtitle in rank; the step of LilyPond's default title block.
pub const SUBSUBTITLE_SIZE: f32 = 1.96;
/// From the top margin to the title's baseline, and from one title line's baseline to the
/// next: 3.5 to the subtitle and 3.45 to the composer.
pub const TITLE_BASELINE: f32 = 6.55;
pub const SUBTITLE_SKIP: f32 = 3.5;
pub const COMPOSER_SKIP: f32 = 3.45;
/// From baseline to baseline between the other lines of the block: dedication to title,
/// subtitle to subsubtitle, the poet and composer line to the meter and arranger line, and to
/// the right text of a line that was split.
pub const LINE_SKIP: f32 = 3.5;
/// From the top margin to the dedication's baseline when it is the first line: its ink starts
/// where the title's would (the title then [`LINE_SKIP`] lower than the dedication).
pub const DEDICATION_BASELINE: f32 = 5.55;
/// White between the ink of the lines above and the ink of the piece and opus line, by the
/// letters of both; reason open.
pub const PIECE_PADDING: f32 = 0.5;
/// Least white between the left and the right text of one line (poet and composer, meter and
/// arranger, piece and opus). With less, the right text goes to a line of its own below, so
/// the two never print over each other (LilyPond lets the right one run off the page).
pub const SIDE_GAP: f32 = 2.0;
/// White between the lowest ink of page 1's systems and the copyright line's ink, so the
/// copyright never touches the music; the amount: reason open.
pub const FOOT_PADDING: f32 = 1.0;
/// White between the title block's lowest ink and the first system's highest ink, wherever
/// that is across the line; reason open.
pub const TITLE_PADDING: f32 = 0.5;
/// Most the title block rises when page 1 is squeezed (and so frees room for its systems):
/// the block takes the page's squeeze level, as one more gap ([`level_for`]), up to this, so
/// the squeeze is shared by the room above the title and the gaps between systems alike.
pub const MAX_TITLE_LIFT: f32 = MAX_SQUEEZE;
/// Margin around the endless strip.
pub const ENDLESS_MARGIN: f32 = 3.0;

/// The title block of page 1 in page coordinates, and the y where the first system's ink may
/// start: [`TITLE_PADDING`] under the block's lowest ink (the top margin when there is none).
pub fn title_block(header: &Header, pm: &PageMetrics) -> (Vec<Item>, f32) {
    title_block_lifted(header, pm, 0.0)
}

/// One text of a title line.
struct TitleText<'a> {
    text: &'a str,
    field: HeaderField,
    size: f32,
    style: TextStyle,
    anchor: TextAnchor,
}

impl<'a> TitleText<'a> {
    fn item(&self, x: f32, y: f32) -> Item {
        Item {
            shape: Shape::Text { text: self.text.to_string(), x, y, size: self.size, style: self.style, anchor: self.anchor },
            role: Role::Title,
            element: None,
            staff: None,
            addr: Addr::of(Target::Header(self.field)),
        }
    }

    fn width(&self) -> f32 {
        text::measure(self.text, self.size, self.style)
    }

    /// Ink above the baseline.
    fn ascent(&self) -> f32 {
        text::extent(self.text, self.size, self.style).ascent
    }

    /// The same text on a line of its own: the words of `self.text` from byte `a` to byte `b`.
    fn part(&self, a: usize, b: usize) -> TitleText<'a> {
        TitleText { text: &self.text[a..b], ..*self }
    }
}

/// From one baseline to the next of a text wrapped onto several lines at the text size, in
/// proportion at other sizes; reason open.
pub const WRAP_SKIP: f32 = 3.0;

pub(super) fn wrap_skip(size: f32) -> f32 {
    WRAP_SKIP * size / TEXT_SIZE
}

/// A text on lines no wider than `width`: as it is when it fits, else broken at its spaces
/// onto as few even lines as fit ([`text::even_lines`]). A word
/// wider than `width` alone is set smaller until it fits.
fn wrap<'a>(t: TitleText<'a>, width: f32) -> Vec<TitleText<'a>> {
    if t.width() <= width {
        return vec![t];
    }
    let words = text::words(t.text);
    text::even_lines(words.len(), |a, b| t.part(words[a].0, words[b].1).width(), width)
        .into_iter()
        .map(|(k, end)| {
            let mut line = t.part(words[k].0, words[end].1);
            let w = line.width();
            if w > width {
                line.size *= width / w;
            }
            line
        })
        .collect()
}

/// A centred field of the block wrapped to `width`, one line of texts per line; empty without
/// the field.
fn centred(header: &Header, field: HeaderField, size: f32, style: TextStyle, width: f32) -> Vec<Vec<TitleText<'_>>> {
    let t = header.text(field).map(|text| TitleText { text, field, size, style, anchor: TextAnchor::Middle });
    t.map_or_else(Vec::new, |t| wrap(t, width).into_iter().map(|t| vec![t]).collect())
}

/// The line of a left and a right field at the text size, as lines of texts, each marked when
/// it continues a wrapped text: none without both, one when they fit side by side with
/// [`SIDE_GAP`] between them on a line `width` wide, else the left one and under it the right
/// one, each wrapped to `width`.
fn sides(header: &Header, left: HeaderField, right: HeaderField, width: f32) -> Vec<(bool, Vec<TitleText<'_>>)> {
    let side = |field, anchor| header.text(field).map(|text| TitleText { text, field, size: TEXT_SIZE, style: TextStyle::Regular, anchor });
    match (side(left, TextAnchor::Start), side(right, TextAnchor::End)) {
        (Some(l), Some(r)) if l.width() + r.width() + SIDE_GAP <= width => vec![(false, vec![l, r])],
        (l, r) => l.into_iter().chain(r).flat_map(|t| wrap(t, width).into_iter().enumerate().map(|(k, t)| (k > 0, vec![t]))).collect(),
    }
}

/// The title block raised by `lift` (a squeezed page 1, [`MAX_TITLE_LIFT`]).
fn title_block_lifted(header: &Header, pm: &PageMetrics, lift: f32) -> (Vec<Item>, f32) {
    use HeaderField as F;
    let mut items = Vec::new();
    let mut y = pm.top - lift;
    let (left, right) = (pm.left, pm.width - pm.right);
    let centre = pm.left + (pm.width - pm.left - pm.right) / 2.0;
    let place = |items: &mut Vec<Item>, line: &[TitleText], y: f32| {
        for t in line {
            let x = match t.anchor {
                TextAnchor::Start => left,
                TextAnchor::Middle => centre,
                TextAnchor::End => right,
            };
            items.push(t.item(x, y));
        }
    };
    // Lines 1 to 6: (baseline when it is the first line, skip from the line above, texts). A
    // wrapped field's further lines follow its first by its own size.
    let width = right - left;
    let mut lines = Vec::new();
    for (first, skip, field, size, style) in [
        (DEDICATION_BASELINE, LINE_SKIP, F::Dedication, TEXT_SIZE, TextStyle::Regular),
        (TITLE_BASELINE, LINE_SKIP, F::Title, TITLE_SIZE, TextStyle::Bold),
        (TITLE_BASELINE, SUBTITLE_SKIP, F::Subtitle, SUBTITLE_SIZE, TextStyle::Bold),
        (TITLE_BASELINE, LINE_SKIP, F::Subsubtitle, SUBSUBTITLE_SIZE, TextStyle::Bold),
    ] {
        for (k, line) in centred(header, field, size, style, width).into_iter().enumerate() {
            lines.push((first, if k == 0 { skip } else { wrap_skip(size) }, line));
        }
    }
    let skip = |cont: bool| if cont { wrap_skip(TEXT_SIZE) } else { LINE_SKIP };
    for (k, (cont, line)) in sides(header, F::Poet, F::Composer, width).into_iter().enumerate() {
        lines.push((TITLE_BASELINE, if k == 0 { COMPOSER_SKIP } else { skip(cont) }, line));
    }
    for (cont, line) in sides(header, F::Meter, F::Arranger, width) {
        lines.push((TITLE_BASELINE, skip(cont), line));
    }
    for (first, skip, line) in &lines {
        if line.is_empty() {
            continue;
        }
        y += if items.is_empty() { *first } else { *skip };
        place(&mut items, line, y);
    }
    // Line 7, piece and opus: under the ink of the lines above (a wrapped text's further lines
    // under its first).
    for (cont, line) in sides(header, F::Piece, F::Opus, width) {
        if items.is_empty() {
            y += TITLE_BASELINE;
        } else if cont {
            y += wrap_skip(TEXT_SIZE);
        } else {
            let above = items.iter().filter_map(title_ink).map(|b| b.y1).fold(y, f32::max);
            y = above + PIECE_PADDING + line.iter().map(TitleText::ascent).fold(0.0, f32::max);
        }
        place(&mut items, &line, y);
    }
    if items.is_empty() {
        return (items, pm.top);
    }
    let bottom = items.iter().filter_map(title_ink).map(|b| b.y1).fold(y, f32::max);
    (items, bottom + TITLE_PADDING)
}

/// The copyright of page 1 wrapped to the page's lines, as its lines stand with the last
/// one's baseline at y 0: each text and its baseline, and the ink above the first baseline
/// and below the last. Empty without a copyright.
fn foot_text<'a>(header: &'a Header, pm: &PageMetrics) -> (Vec<(TitleText<'a>, f32)>, f32, f32) {
    let Some(text) = header.text(HeaderField::Copyright) else { return (Vec::new(), 0.0, 0.0) };
    let t = TitleText { text, field: HeaderField::Copyright, size: TEXT_SIZE, style: TextStyle::Regular, anchor: TextAnchor::Middle };
    let parts = wrap(t, pm.width - pm.left - pm.right);
    let k = parts.len();
    let lines: Vec<(TitleText, f32)> = parts.into_iter().enumerate().map(|(i, t)| (t, -WRAP_SKIP * (k - 1 - i) as f32)).collect();
    let ascent = lines.first().map_or(0.0, |(t, y)| t.ascent() - y);
    let descent = lines.last().map_or(0.0, |(t, _)| text::extent(t.text, t.size, t.style).descent);
    (lines, ascent, descent)
}

/// The room page 1 keeps free above its bottom margin for the copyright: its ink and
/// [`FOOT_PADDING`] above it; 0 without a copyright.
pub fn foot_room(header: &Header, pm: &PageMetrics) -> f32 {
    match foot_text(header, pm) {
        (lines, ascent, descent) if !lines.is_empty() => ascent + descent + FOOT_PADDING,
        _ => 0.0,
    }
}

/// The copyright lines of page 1: centred, the lowest ink of the last on the bottom margin of
/// a page `height` tall.
fn foot_lines(header: &Header, pm: &PageMetrics, height: f32) -> Vec<Item> {
    let (lines, _, descent) = foot_text(header, pm);
    let centre = pm.left + (pm.width - pm.left - pm.right) / 2.0;
    lines.iter().map(|(t, y)| t.item(centre, height - pm.bottom - descent + y)).collect()
}

/// Ink box of a title line in page coordinates: horizontally its advance from the anchored
/// start, vertically the ink of its glyphs in the text font ([`text::bounds`]).
fn title_ink(it: &Item) -> Option<Rect> {
    let Shape::Text { text, x, y, size, style, anchor } = &it.shape else { return None };
    Some(text::bounds(text, *x, *y, *size, *style, *anchor))
}

/// The spring above the title block of page 1 as one more gap of the page: it may give up to
/// [`MAX_TITLE_LIFT`] when the page squeezes, never more than lifts the block's ink to the top
/// margin. `None` without a title block.
fn title_gap(header: &Header, pm: &PageMetrics) -> Option<Gap> {
    let (items, _) = title_block(header, pm);
    let top = items.iter().filter_map(title_ink).map(|b| b.y0).fold(f32::INFINITY, f32::min);
    if !top.is_finite() {
        return None;
    }
    let lift = MAX_TITLE_LIFT.min(top - pm.top).max(0.0);
    Some(Gap { basic: lift, min: 0.0 })
}


/// Vertical extents of a system, all that page breaking needs.
#[derive(Debug, Clone, PartialEq)]
pub struct SystemHeight {
    /// Ink above the first staff's top line.
    pub above: f32,
    /// Lowest ink below the first staff's top line.
    pub below: f32,
    /// The last staff's bottom line below the first staff's top line.
    pub lines_bottom: f32,
    /// x of the system's origin on the page (the first system is indented).
    pub x: f32,
    /// Stretchability of each gap between its staves (empty for one staff).
    pub stretch: Vec<f32>,
    /// How much shorter the system gets with its staves at their least distances
    /// ([`SystemBlock::squeeze_room`]): its last staff and all ink under it rise by that
    /// much. 0 when they have nothing to give or may not move.
    pub squeeze: f32,
    /// The system's skyline (system coordinates); `None` treats the system as its box.
    pub sky: Option<Skyline>,
}

impl SystemHeight {
    /// A system that is only its box (tests, estimates).
    pub fn boxed(above: f32, below: f32, lines_bottom: f32) -> SystemHeight {
        SystemHeight { above, below, lines_bottom, x: 0.0, stretch: Vec::new(), squeeze: 0.0, sky: None }
    }

    /// The system as it is drawn: its staves stay where they are ([`SystemHeight::squeeze`] 0).
    pub fn of(b: &SystemBlock, x: f32) -> SystemHeight {
        SystemHeight {
            above: b.above,
            below: b.below,
            lines_bottom: b.lines_bottom,
            x,
            stretch: b.stretch().to_vec(),
            squeeze: 0.0,
            sky: Some(b.sky.clone()),
        }
    }
}

/// What the staves of a system give to save a page: [`SystemBlock::squeeze_room`], or nothing
/// below [`MIN_STAFF_SQUEEZE`].
fn staff_room(b: &SystemBlock) -> f32 {
    Some(b.squeeze_room()).filter(|&r| r > MIN_STAFF_SQUEEZE).unwrap_or(0.0)
}

/// The spring between two consecutive systems, origin to origin (first top line to first top
/// line): its plain length and the least it may be squeezed to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gap {
    /// Plain distance: [`SYSTEM_GAP`] from the last staff's bottom line, or more where the ink
    /// needs it.
    pub basic: f32,
    /// Least distance: [`SYSTEM_MIN_GAP`] from the bottom line, and [`SYSTEM_PADDING`] of white
    /// between the two systems' skylines.
    pub min: f32,
}

impl Gap {
    /// The distance after a page's change `level` ([`PagePlan::extra`]): stretched by it when
    /// positive, squeezed by it but never below the minimum when negative.
    pub fn at(&self, level: f32) -> f32 {
        if level >= 0.0 {
            self.basic + level
        } else {
            (self.basic + level).max(self.min)
        }
    }
}

/// Least white between the ink of `a` and the ink of `b` placed under it: the clearance of
/// their skylines (bin by bin, so a low note of one meets only what stands above or below it
/// in the other), or of their boxes when a skyline is missing.
fn ink_distance(a: &SystemHeight, b: &SystemHeight) -> f32 {
    match (&a.sky, &b.sky) {
        (Some(sa), Some(sb)) => {
            let c = sa.clearance_shifted(sb, b.x - a.x);
            if c.is_finite() {
                c
            } else {
                a.below + b.above
            }
        }
        _ => a.below + b.above,
    }
}

/// The spring between system `a` and the system `b` under it.
pub fn gap(a: &SystemHeight, b: &SystemHeight) -> Gap {
    let ink = ink_distance(a, b) + SYSTEM_PADDING;
    let basic = (a.lines_bottom + SYSTEM_GAP).max(ink);
    Gap { basic, min: (a.lines_bottom + SYSTEM_MIN_GAP).max(ink).max(basic - MAX_SQUEEZE) }
}

/// Plain distance between the origins (first top lines) of two consecutive systems.
pub fn system_distance(a: &SystemHeight, b: &SystemHeight) -> f32 {
    gap(a, b).basic
}

/// The change per gap ([`PagePlan::extra`]) that makes gaps of these plain lengths grow by
/// `delta` in all (negative: shrink). Stretching is even; squeezing takes the same amount
/// from every gap until a gap reaches its minimum, the rest from the others, so no gap is
/// squeezed more than it must. `NEG_INFINITY` when they cannot shrink that far.
pub fn level_for(gaps: &[Gap], delta: f32) -> f32 {
    if gaps.is_empty() {
        return if delta >= -1e-4 { 0.0 } else { f32::NEG_INFINITY };
    }
    if delta >= 0.0 {
        return delta / gaps.len() as f32;
    }
    let need = -delta;
    let mut slack: Vec<f32> = gaps.iter().map(|g| (g.basic - g.min).max(0.0)).collect();
    slack.sort_by(f32::total_cmp);
    let total: f32 = slack.iter().sum();
    if need > total + 1e-4 {
        return f32::NEG_INFINITY;
    }
    // Water filling: the gaps with less slack than the level give all of it.
    let mut done = 0.0;
    for (k, &s) in slack.iter().enumerate() {
        let rest = (slack.len() - k) as f32;
        if done + s * rest >= need {
            return -(need - done) / rest;
        }
        done += s;
    }
    -slack.last().copied().unwrap_or(0.0)
}

/// One page of a page breaking: systems `first..=last`, the change to each gap between them
/// (added space when positive, squeezing when negative: [`Gap::at`]), the force that
/// spreads the staves of each system ([`staff_extra`],
/// [`super::system::SystemBlock::restack`]), and what the staves of its systems give in all
/// on a page whose gaps at their least are not enough ([`SystemHeight::squeeze`], shared by
/// what each system can give; 0 on a page of one system, which [`paginate`] fits itself).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PagePlan {
    pub first: usize,
    pub last: usize,
    pub extra: f32,
    pub staff_force: f32,
    pub staff_squeeze: f32,
}

/// Space added to a gap between two staves of stretchability `stretch` at a page's force
/// (sp per part of stretchability), at most [`MAX_EXTRA_STAFF`].
pub fn staff_extra(force: f32, stretch: f32) -> f32 {
    (force.max(0.0) * stretch.max(0.0)).min(MAX_EXTRA_STAFF)
}

/// The space a gap between systems takes at force `f`, up to its cap.
fn spread(f: f32) -> f32 {
    (SYSTEM_STRETCH * f).min(MAX_EXTRA_GAP)
}

/// The least force that spreads `leftover` over `gaps` gaps between systems and the gaps
/// between staves of the given stretchabilities (the caps may leave some of it).
fn force_for(leftover: f32, gaps: usize, staff_gaps: &[f32]) -> f32 {
    let used = |f: f32| spread(f) * gaps as f32 + staff_gaps.iter().map(|&s| staff_extra(f, s)).sum::<f32>();
    let least = staff_gaps.iter().copied().filter(|&s| s > 0.0).fold(f32::INFINITY, f32::min);
    let top = if least.is_finite() { (MAX_EXTRA_GAP / SYSTEM_STRETCH).max(MAX_EXTRA_STAFF / least) } else { MAX_EXTRA_GAP / SYSTEM_STRETCH };
    if leftover <= 0.0 || gaps + staff_gaps.len() == 0 {
        return 0.0;
    }
    if used(top) <= leftover {
        return top;
    }
    let (mut lo, mut hi) = (0.0f32, top);
    for _ in 0..40 {
        let mid = (lo + hi) / 2.0;
        if used(mid) < leftover {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

/// Page breaks for systems of the given heights. `first_top` is where systems may start on
/// page 1 (below the title block), `top` on the other pages, `bottom` where they must end;
/// `title` is the spring above page 1's title block, which squeezes with the page's gaps
/// ([`MAX_TITLE_LIFT`]; its [`PagePlan::extra`] is then the level for both).
///
/// The fewest pages on which the systems fit, squeezed down to their minimum distances if
/// need be (a slight squeeze costs less than a page turn): first the gaps between systems, then the
/// staves inside them ([`SystemHeight::squeeze`]; such a page has every gap at its least).
/// Among those, the fewest that squeeze their staves; among those, the cheapest: a page that
/// is not the last pays for spreading its leftover height (for its white when it holds one
/// system) or for squeezing, the last page for being a widow ([`LAST_PAGE_FILL`],
/// [`LONE_SYSTEM`]).
pub fn break_pages(heights: &[SystemHeight], first_top: f32, top: f32, bottom: f32, title: Option<Gap>) -> Vec<PagePlan> {
    let n = heights.len();
    if n == 0 {
        return Vec::new();
    }
    let gaps: Vec<Gap> = (1..n).map(|k| gap(&heights[k - 1], &heights[k])).collect();
    // The springs of a page: its gaps; when it squeezes, on page 1 also the one above the
    // title.
    let springs = |a: usize, b: usize, squeeze: bool| -> Vec<Gap> {
        let mut v = gaps[a..b].to_vec();
        if a == 0 && squeeze {
            v.extend(title);
        }
        v
    };
    let title_slack = title.map_or(0.0, |g| g.basic - g.min);
    // prefix[k], least[k]: sums of the plain and of the least distances between systems 0..k.
    let mut prefix = vec![0.0f32; n];
    let mut least = vec![0.0f32; n];
    for k in 1..n {
        prefix[k] = prefix[k - 1] + gaps[k - 1].basic;
        least[k] = least[k - 1] + gaps[k - 1].min;
    }
    // give[k]: what the staves of systems 0..k can give in all.
    let mut give = vec![0.0f32; n + 1];
    for k in 0..n {
        give[k + 1] = give[k] + heights[k].squeeze.max(0.0);
    }
    let staves_give = |a: usize, b: usize| give[b + 1] - give[a];
    let natural = |a: usize, b: usize| heights[a].above + prefix[b] - prefix[a] + heights[b].below;
    // The least height of a page of several systems: its gaps at their least and its staves
    // at theirs. The last staff of a system and all ink under it rise by what its staves
    // give, so the system and the gap after it get shorter by as much.
    let tightest = |a: usize, b: usize| {
        heights[a].above + least[b] - least[a] + heights[b].below - if a == 0 { title_slack } else { 0.0 } - staves_give(a, b)
    };
    let room = |a: usize| bottom - if a == 0 { first_top } else { top };
    // Mean distance from one system to the next on a page (its height and the plain gap).
    let pitch = |a: usize, b: usize| (natural(a, b) + SYSTEM_GAP) / (b - a + 1) as f32;
    // The change per gap that fills the page exactly (squeezing when negative), and what the
    // staves of its systems give in all where the gaps at their least are not enough: every
    // gap is then at its least.
    let fill = |a: usize, b: usize| -> (f32, f32) {
        let need = room(a) - natural(a, b);
        let springs = springs(a, b, need < 0.0);
        if springs.is_empty() {
            return (0.0, 0.0);
        }
        let slack = |g: &Gap| (g.basic - g.min).max(0.0);
        let short = -need - springs.iter().map(slack).sum::<f32>();
        if a == b || short <= 1e-4 || staves_give(a, b) <= 0.0 {
            return (level_for(&springs, need), 0.0);
        }
        (-MAX_SQUEEZE, short)
    };
    // A page's squeeze as a change per gap: its level, and the share of their room its staves
    // give counted as one more [`MAX_SQUEEZE`].
    let squeeze = |a: usize, b: usize| -> f32 {
        let (level, staves) = fill(a, b);
        level.min(0.0) - if staves > 0.0 { MAX_SQUEEZE * staves / staves_give(a, b).max(staves) } else { 0.0 }
    };
    let share = |x: f32, a: usize, b: usize| x / (STRETCH_SHARE * pitch(a, b));
    // Cost of a page that is not the last: its change per gap (its leftover when it holds one
    // system) in shares of the pitch.
    let page_cost = |a: usize, b: usize| -> f32 {
        let e = if a == b {
            (room(a) - natural(a, b)).max(0.0)
        } else {
            let (level, _) = fill(a, b);
            if level < 0.0 {
                squeeze(a, b)
            } else {
                level
            }
        };
        let e = share(e, a, b);
        e * e
    };
    let last_cost = |a: usize, b: usize| -> f32 {
        let e = share(squeeze(a, b), a, b);
        let mut c = e * e;
        if a > 0 {
            let short = (LAST_PAGE_FILL - natural(a, b) / room(a).max(1.0)).max(0.0);
            c += WIDOW_WEIGHT * short * short + if a == b { LONE_SYSTEM } else { 0.0 };
        }
        c
    };
    // A page that takes room from its staves.
    let tight = |a: usize, b: usize| usize::from(fill(a, b).1 > 0.0);

    // best[j]: (pages, pages with squeezed staves, cost) of systems 0..j on whole pages, the
    // fewest first; from[j]: first system of the page ending at j - 1.
    let mut best = vec![(usize::MAX, 0usize, f32::INFINITY); n + 1];
    let mut from = vec![0usize; n + 1];
    best[0] = (0, 0, 0.0);
    for j in 1..=n {
        let b = j - 1;
        for a in (0..=b).rev() {
            if a < b && tightest(a, b) > room(a) + 1e-3 {
                break;
            }
            if best[a].0 == usize::MAX {
                continue;
            }
            let cost = best[a].2 + if j == n { last_cost(a, b) } else { page_cost(a, b) };
            let c = (best[a].0 + 1, best[a].1 + tight(a, b), cost);
            let (key, now) = ((c.0, c.1), (best[j].0, best[j].1));
            if key < now || (key == now && c.2 < best[j].2) {
                best[j] = c;
                from[j] = a;
            }
        }
    }
    let mut pages = Vec::new();
    let mut j = n;
    while j > 0 {
        pages.push(PagePlan { first: from[j], last: j - 1, extra: 0.0, staff_force: 0.0, staff_squeeze: 0.0 });
        j = from[j];
    }
    pages.reverse();
    // Full pages spread their leftover over the gaps between systems and between staves
    // (SYSTEM_STRETCH and each gap's own, capped) or squeeze the gaps between systems, then
    // the staves, where it does not fit; the last page takes the force of the page before it
    // when that fits, so it looks like the page before it, and squeezes as it must.
    let count = pages.len();
    let mut force = 0.0f32;
    for k in 0..count {
        let (a, b) = (pages[k].first, pages[k].last);
        let (fit, staves) = fill(a, b);
        // Not even the least distances fit (a system taller than the page): all at the least.
        let fit = if fit.is_finite() { fit } else { -1.0e6 };
        let squeezed_before = k > 0 && pages[k - 1].extra < 0.0;
        if fit < 0.0 || (k + 1 == count && squeezed_before) {
            // Squeezed, or a last page after a squeezed one: as squeezed as that, or as it must.
            pages[k].extra = if k + 1 == count && squeezed_before { pages[k - 1].extra.min(fit) } else { fit };
            pages[k].staff_squeeze = staves;
            force = 0.0;
            continue;
        }
        let staff_gaps: Vec<f32> = (a..=b).flat_map(|i| heights[i].stretch.iter().copied()).collect();
        let own = force_for(room(a) - natural(a, b), b - a, &staff_gaps);
        let f = if k + 1 < count {
            own
        } else if k > 0 {
            force.min(own)
        } else {
            0.0
        };
        pages[k].extra = spread(f);
        pages[k].staff_force = f;
        force = f;
    }
    pages
}

/// The page breaks for systems of these heights (page 1 under the title block). [`paginate`]
/// makes them from [`heights`], and where that takes more than one page, again with what the
/// staves can give ([`SystemHeight::squeeze`]).
pub fn plan(heights: &[SystemHeight], pm: &PageMetrics, header: &Header) -> Vec<PagePlan> {
    let (_, title_end) = title_block(header, pm);
    // Page 1 also loses the room of its copyright line. Only each page's room counts in the
    // breaks, so that room is taken at the top here.
    break_pages(heights, title_end + foot_room(header, pm), pm.top, pm.height - pm.bottom, title_gap(header, pm))
}

/// The heights of drawn systems with their staves where they are.
pub fn heights(blocks: &[SystemBlock], pm: &PageMetrics, indents: [f32; 2]) -> Vec<SystemHeight> {
    blocks.iter().enumerate().map(|(k, b)| SystemHeight::of(b, pm.left + indents[usize::from(k > 0)])).collect()
}

/// Distributes systems over pages. `indents` is how far the staves of the first system and of
/// the others start right of the left margin ([`super::indents`]).
///
/// A system taller than its page, alone on it, has its staves squeezed until it fits
/// ([`SystemBlock::squeeze`]: down to the least distances its ink allows, below the plain
/// 9 sp); where even that is not enough, until their ink nearly touches, with a
/// warning `layout.overfull` (LilyPond squeezes on, into the ink). A system that still
/// reaches below the bottom margin by more than [`PAGE_GROW_MIN`] gets a page longer by that
/// much, so no staff is cut off: the page keeps its width and the system every position, and
/// the warning says how much longer the page is.
pub fn paginate(blocks: Vec<SystemBlock>, pm: &PageMetrics, header: &Header, indents: [f32; 2]) -> (Vec<Page>, Vec<crate::Error>) {
    let (pages, warnings, _) = paginate_report(blocks, pm, header, indents);
    (pages, warnings)
}

/// A page whose lone system is taller than the page at its least distances: what
/// `layout.overfull` reports, as numbers for the fit ([`super::fit`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageShort {
    /// Page index from 0.
    pub page: usize,
    /// How much taller than the page the system is with its staves at their least distances
    /// (sp): the number `layout.overfull` prints.
    pub short_sp: f32,
    /// The page's height between its margins (sp).
    pub room_sp: f32,
}

/// What a squeezed system may still reach below the bottom margin before its page is made
/// longer ([`paginate`]): float residues of the squeeze stay on a page of the paper's size.
pub const PAGE_GROW_MIN: f32 = 0.05;

/// [`paginate`] with the pages that are short, one per `layout.overfull` warning.
pub fn paginate_report(
    blocks: Vec<SystemBlock>,
    pm: &PageMetrics,
    header: &Header,
    indents: [f32; 2],
) -> (Vec<Page>, Vec<crate::Error>, Vec<PageShort>) {
    let left = |k: usize| pm.left + indents[usize::from(k > 0)];
    let title_gap = title_gap(header, pm);
    let (plans, mut squeezed) = settle(&blocks, pm, header, indents);
    let title = plans.first().map_or_else(|| title_block(header, pm).0, |p| titled(p, pm, header, title_gap).0);
    let mut pages: Vec<Page> = Vec::with_capacity(plans.len().max(1));
    let mut warnings = Vec::new();
    let mut short = Vec::new();
    let mut blocks = blocks.into_iter();
    for plan in &plans {
        let mut page = Page { width: pm.width, height: pm.height, items: Vec::new(), systems: Vec::new() };
        if pages.is_empty() {
            page.items = title.clone();
        }
        let (page_top, page_bottom) = frame(plan, pm, header, title_gap);
        // Staves spread apart: the gap to the next system is measured on the new skyline.
        let mut on_page: Vec<SystemBlock> = blocks.by_ref().take(plan.last - plan.first + 1).map(|b| b.restack(plan.staff_force)).collect();
        if plan.first == plan.last {
            if let Some(b) = on_page.pop() {
                let (fitted, warning, by, below) = fit_page(b, page_top, page_bottom, pages.len());
                on_page.push(fitted);
                if below > PAGE_GROW_MIN {
                    page.height = pm.height + below;
                }
                if warning.is_some() {
                    short.push(PageShort { page: pages.len(), short_sp: by, room_sp: pm.height - pm.top - pm.bottom });
                }
                warnings.extend(warning);
            }
        } else if let Some((drawn, _)) = squeezed.remove(&plan.first) {
            on_page = drawn;
        }
        let mut y = page_top;
        let mut prev: Option<SystemHeight> = None;
        for (k, b) in (plan.first..).zip(on_page) {
            let h = SystemHeight::of(&b, left(k));
            y += match &prev {
                Some(p) => gap(p, &h).at(plan.extra),
                None => b.above,
            };
            let mut sys = b.system;
            sys.origin = (left(k), y);
            page.systems.push(sys);
            prev = Some(h);
        }
        pages.push(page);
    }
    if pages.is_empty() {
        pages.push(Page { width: pm.width, height: pm.height, items: title, systems: Vec::new() });
    }
    // The copyright at the foot of page 1, however long that page was made.
    let first = &mut pages[0];
    first.items.extend(foot_lines(header, pm, first.height));
    (pages, warnings, short)
}

/// The title block of page 1 for its plan: a squeezed page 1 lifts it by its squeeze level.
fn titled(plan: &PagePlan, pm: &PageMetrics, header: &Header, title_gap: Option<Gap>) -> (Vec<Item>, f32) {
    let lift = match title_gap {
        Some(g) if plan.extra < 0.0 => g.basic - g.at(plan.extra),
        _ => 0.0,
    };
    title_block_lifted(header, pm, lift)
}

/// Where the ink of systems may start and must end on the page of `plan`: page 1 starts under
/// its title block and ends above its copyright line.
fn frame(plan: &PagePlan, pm: &PageMetrics, header: &Header, title_gap: Option<Gap>) -> (f32, f32) {
    if plan.first > 0 {
        return (pm.top, pm.height - pm.bottom);
    }
    (titled(plan, pm, header, title_gap).1, pm.height - pm.bottom - foot_room(header, pm))
}

/// `heights` of `blocks` with what the staves of each system can give
/// ([`SystemHeight::squeeze`]): the pages [`plan`] finds for them are the fewest [`paginate`]
/// could reach.
pub fn squeezable(blocks: &[SystemBlock], heights: &[SystemHeight]) -> Vec<SystemHeight> {
    heights.iter().zip(blocks).map(|(h, b)| SystemHeight { squeeze: staff_room(b), ..h.clone() }).collect()
}

/// How [`paginate`] sets one page ([`count`]): what a line breaking's pages cost for how they are
/// set beside their number ([`super::paged_systems`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageLoad {
    /// The share of what its staves could give ([`SystemBlock::squeeze_room`]) that they give
    /// to save a page: 0 where they stay, 1 at their least distances.
    pub moved: f32,
    /// How far its distances between neighbouring staves, from one system to the next and
    /// between the staves of each system, stand from their plain ones in all (sp): positive
    /// where the page spreads, negative where it squeezes.
    pub change: f32,
    /// The white left at its foot beyond what those distances may spread (sp), on a page before
    /// the last; 0 on the last page, whose white only ends the piece.
    pub white: f32,
    /// How many such distances it has: 0 on a page of one system of one staff.
    pub distances: usize,
}

/// The pages [`paginate`] gives some systems ([`count`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Count {
    pub pages: usize,
    /// How each page is set, in order.
    pub loads: Vec<PageLoad>,
}

/// How many pages [`paginate`] gives these systems, their staves moved together where that
/// saves a page, and how each page is set.
pub fn count(blocks: &[SystemBlock], pm: &PageMetrics, header: &Header, indents: [f32; 2]) -> Count {
    let (plans, squeezed) = settle(blocks, pm, header, indents);
    let heights = heights(blocks, pm, indents);
    let title_gap = title_gap(header, pm);
    let loads = plans
        .iter()
        .enumerate()
        .map(|(k, p)| {
            let systems = &heights[p.first..=p.last];
            let gaps: Vec<Gap> = systems.windows(2).map(|w| gap(&w[0], &w[1])).collect();
            let moved = squeezed.get(&p.first).map_or(0.0, |(_, share)| *share);
            let staves: f32 = if moved > 0.0 {
                -moved * blocks[p.first..=p.last].iter().map(staff_room).sum::<f32>()
            } else {
                systems.iter().flat_map(|h| &h.stretch).map(|&s| staff_extra(p.staff_force, s)).sum()
            };
            let change = gaps.iter().map(|g| g.at(p.extra) - g.basic).sum::<f32>() + staves;
            let white = if k + 1 < plans.len() && change >= 0.0 {
                let (top, bottom) = frame(p, pm, header, title_gap);
                let natural = systems[0].above + gaps.iter().map(|g| g.basic).sum::<f32>() + systems[systems.len() - 1].below;
                (bottom - top - natural - change).max(0.0)
            } else {
                0.0
            };
            let distances = gaps.len() + systems.iter().map(|h| h.stretch.len()).sum::<usize>();
            PageLoad { moved, change, white, distances }
        })
        .collect();
    Count { pages: plans.len(), loads }
}

/// The systems of each page that moves its staves together, drawn so, by the page's first
/// system, with the share of their room the staves give.
type Squeezed<'a> = HashMap<usize, (Vec<SystemBlock<'a>>, f32)>;

/// The page plans [`paginate`] keeps for these systems, and the systems of each page that
/// moves its staves together, drawn so (by the page's first system), with the share of their
/// room the staves give.
///
/// Staves that move together may save a page, so only where the systems take more than one
/// as they are. Every page that moves its staves is drawn here; one that does not fit as
/// drawn (the plan counts on the lowest ink rising with the last staff) keeps its staves where
/// they are, and the pages are broken again.
fn settle<'a>(blocks: &[SystemBlock<'a>], pm: &PageMetrics, header: &Header, indents: [f32; 2]) -> (Vec<PagePlan>, Squeezed<'a>) {
    let left = |k: usize| pm.left + indents[usize::from(k > 0)];
    let title_gap = title_gap(header, pm);
    let mut heights = heights(blocks, pm, indents);
    let mut plans = plan(&heights, pm, header);
    let mut squeezed: Squeezed = HashMap::new();
    if plans.len() > 1 {
        for (h, b) in heights.iter_mut().zip(blocks) {
            h.squeeze = staff_room(b);
        }
        let mut pending = heights.iter().any(|h| h.squeeze > 0.0);
        while pending {
            plans = plan(&heights, pm, header);
            squeezed.clear();
            pending = false;
            for p in plans.iter().filter(|p| p.staff_squeeze > 0.0 && p.first < p.last) {
                let (top, bottom) = frame(p, pm, header, title_gap);
                match squeeze_staves(&blocks[p.first..=p.last], p, top, bottom, &left) {
                    Some(drawn) => {
                        squeezed.insert(p.first, drawn);
                    }
                    None => {
                        heights[p.first..=p.last].iter_mut().for_each(|h| h.squeeze = 0.0);
                        pending = true;
                    }
                }
            }
        }
    }
    (plans, squeezed)
}

/// The systems of a page whose gaps at their least are not enough, with their staves closer
/// by `plan.staff_squeeze` in all, each system giving by what it can
/// ([`SystemBlock::squeeze_room`], so none goes overfull), and the share of that room they
/// give. The page is measured as drawn, on the new skylines; what it still lacks is taken in
/// a further round, up to all the staves have. `None` when it does not fit even so
/// ([`PAGE_GROW_MIN`]).
fn squeeze_staves<'a>(blocks: &[SystemBlock<'a>], plan: &PagePlan, top: f32, bottom: f32, left: &dyn Fn(usize) -> f32) -> Option<(Vec<SystemBlock<'a>>, f32)> {
    let rooms: Vec<f32> = blocks.iter().map(staff_room).collect();
    let all: f32 = rooms.iter().sum();
    let end = |blocks: &[SystemBlock]| -> f32 {
        let hs: Vec<SystemHeight> = (plan.first..).zip(blocks).map(|(k, b)| SystemHeight::of(b, left(k))).collect();
        let gaps: f32 = hs.windows(2).map(|w| gap(&w[0], &w[1]).at(plan.extra)).sum();
        top + hs.first().map_or(0.0, |h| h.above) + gaps + hs.last().map_or(0.0, |h| h.below)
    };
    let mut total = plan.staff_squeeze.min(all);
    for _ in 0..STAFF_SQUEEZE_ROUNDS {
        let share = |r: f32| if total >= all { r } else { total * r / all };
        let drawn: Vec<SystemBlock<'a>> = blocks.iter().zip(&rooms).map(|(b, &r)| if r > 0.0 { b.clone().squeeze(share(r)) } else { b.clone() }).collect();
        let over = end(&drawn) - bottom;
        if over <= PAGE_GROW_MIN {
            return Some((drawn, if all > 0.0 { (total / all).min(1.0) } else { 1.0 }));
        }
        if total >= all {
            break;
        }
        total = (total + over).min(all);
    }
    None
}

/// A system alone on page `page` (from 0) whose ink starts at `top`: squeezed until it ends
/// above `bottom` (the bottom margin, on page 1 the room of the copyright line above it;
/// [`SystemBlock::squeeze`]), with a warning when its staves had to go below those distances
/// or it still does not fit, by how much it is taller than the page with its staves at their
/// least distances (sp; 0 without a warning), and how far it still reaches below `bottom` (sp).
fn fit_page<'a>(b: SystemBlock<'a>, top: f32, bottom: f32, page: usize) -> (SystemBlock<'a>, Option<crate::Error>, f32, f32) {
    let excess = |b: &SystemBlock| top + b.above + b.below - bottom;
    if excess(&b) <= 1e-3 {
        return (b, None, 0.0, 0.0);
    }
    // Squeezing the gaps moves the lowest ink up by about as much; a few rounds settle what a
    // low note of a middle staff leaves.
    let mut total = 0.0;
    let mut out = b.clone();
    for _ in 0..4 {
        let e = excess(&out);
        if e <= 1e-3 {
            break;
        }
        total += e;
        out = b.clone().squeeze(total);
    }
    let (first, last) = out.labels;
    let left = excess(&out).max(0.0);
    let by = out.overfull + left;
    let warning = (out.overfull > 1e-3 || left > 1e-3).then(|| {
        let mut msg = format!(
            "the system of bars {first}-{last} is {by:.1} sp taller than the page with its staves at their least distances: squeezed {:.1} sp closer",
            out.overfull
        );
        if left > PAGE_GROW_MIN {
            msg.push_str(&format!("; the page is made {left:.1} sp longer to hold it"));
        }
        crate::Error::new("layout.overfull", msg).at(format!("page {}", page + 1))
    });
    let by = if warning.is_some() { by } else { 0.0 };
    (out, warning, by, left)
}

/// The endless view: one strip holding the systems side by side (normally one).
pub fn endless(blocks: Vec<SystemBlock>) -> Vec<Page> {
    let mut page = Page::default();
    let mut x = ENDLESS_MARGIN;
    let mut height = 2.0 * ENDLESS_MARGIN + 4.0;
    let mut width = 2.0 * ENDLESS_MARGIN;
    for b in blocks {
        // Room for the names, or for braces and brackets when there are none.
        let lead = b.label_width.max(2.0);
        let mut sys = b.system;
        sys.origin = (x + lead, ENDLESS_MARGIN + b.above);
        height = height.max(2.0 * ENDLESS_MARGIN + b.above + b.below);
        x += lead + b.width + 2.0;
        width = width.max(x + ENDLESS_MARGIN);
        page.systems.push(sys);
    }
    page.width = width;
    page.height = height;
    vec![page]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::Rect;

    fn staff() -> SystemHeight {
        SystemHeight::boxed(2.0, 6.0, 4.0)
    }

    /// Room for `k` single-staff systems at the plain distance (12 sp each).
    fn room_for(k: usize) -> f32 {
        let h = staff();
        h.above + (k - 1) as f32 * system_distance(&h, &h) + h.below + 0.5
    }

    /// A five-staff system whose staves can give `give` in all.
    fn tall(give: f32) -> SystemHeight {
        SystemHeight { squeeze: give, ..SystemHeight::boxed(2.0, 40.0, 36.0) }
    }

    fn counts(pages: &[PagePlan]) -> Vec<usize> {
        pages.iter().map(|p| p.last - p.first + 1).collect()
    }

    /// Height used by a page of plain staves.
    fn used(p: &PagePlan) -> f32 {
        let g = gap(&staff(), &staff());
        staff().above + (p.last - p.first) as f32 * g.at(p.extra) + staff().below
    }

    #[test]
    fn squeezes_rather_than_adding_a_page() {
        // Twelve fit a page at the plain distance, thirteen squeezed by about a space a gap.
        let hs = vec![staff(); 13];
        let pages = break_pages(&hs, 0.0, 0.0, room_for(12), None);
        assert_eq!(counts(&pages), vec![13]);
        let g = gap(&staff(), &staff());
        assert!(pages[0].extra < -0.5 && g.at(pages[0].extra) >= g.min, "{pages:?}");
        assert!(used(&pages[0]) <= room_for(12) + 1e-3);
        // Squeezing stops at MAX_SQUEEZE a gap: fifteen need a second page.
        assert_eq!(break_pages(&vec![staff(); 15], 0.0, 0.0, room_for(12), None).len(), 2);
    }

    #[test]
    fn a_squeezed_first_page_lifts_its_title() {
        // Thirteen systems where twelve fit: page 1 squeezes its gaps and the spring above its
        // title by one level, so each gap gives less.
        let hs = vec![staff(); 13];
        let title = Gap { basic: MAX_TITLE_LIFT, min: 0.0 };
        let with = break_pages(&hs, 0.0, 0.0, room_for(12), Some(title));
        let without = break_pages(&hs, 0.0, 0.0, room_for(12), None);
        assert_eq!(counts(&with), vec![13]);
        assert!(with[0].extra < 0.0 && with[0].extra > without[0].extra, "{with:?} {without:?}");
        let lift = title.basic - title.at(with[0].extra);
        assert!((lift + with[0].extra).abs() < 1e-5, "{lift}");
        // A page at its plain spacing keeps its title where it is.
        assert_eq!(break_pages(&vec![staff(); 5], 0.0, 0.0, room_for(12), Some(title))[0].extra, 0.0);
    }

    #[test]
    fn staves_squeeze_to_save_a_page_after_the_gaps() {
        // Five-staff systems whose staves can give 4 sp each. The page misses three of them
        // by 3 sp more than their two gaps give: the staves give the rest.
        let g = gap(&tall(4.0), &tall(4.0));
        let tight = tall(4.0).above + 2.0 * g.min + tall(4.0).below;
        let pages = break_pages(&vec![tall(4.0); 6], 0.0, 0.0, tight - 3.0, None);
        assert_eq!(counts(&pages), vec![3, 3]);
        assert_eq!(g.at(pages[0].extra), g.min, "{pages:?}");
        assert!((pages[0].staff_squeeze - 3.0).abs() < 1e-3, "{pages:?}");
        // While the gaps give enough, the staves stay where they are.
        let pages = break_pages(&vec![tall(4.0); 6], 0.0, 0.0, tight + 1.0, None);
        assert_eq!(counts(&pages), vec![3, 3]);
        assert!(pages[0].extra < 0.0 && pages.iter().all(|p| p.staff_squeeze == 0.0), "{pages:?}");
        // The staves give no more than they have (12 sp on a page of three), and nothing on
        // systems that have none to give.
        assert_eq!(break_pages(&vec![tall(4.0); 6], 0.0, 0.0, tight - 12.5, None).len(), 3);
        assert_eq!(break_pages(&vec![tall(0.0); 6], 0.0, 0.0, tight - 3.0, None).len(), 3);
    }

    #[test]
    fn staves_stay_where_as_many_pages_hold_the_systems_without() {
        // Four systems fit a page only with their staves closer. Six share two pages 3 + 3 at
        // their plain staff distances, though spreading three over a page costs more than
        // squeezing four.
        let g = gap(&tall(4.0), &tall(4.0));
        let room = tall(4.0).above + 3.0 * g.min + tall(4.0).below - 3.0;
        let pages = break_pages(&vec![tall(4.0); 6], 0.0, 0.0, room, None);
        assert_eq!(counts(&pages), vec![3, 3]);
        assert!(pages.iter().all(|p| p.staff_squeeze == 0.0), "{pages:?}");
        // Seven need one page of four: one page squeezes its staves, not both.
        let pages = break_pages(&vec![tall(4.0); 7], 0.0, 0.0, room, None);
        assert_eq!(pages.len(), 2);
        assert_eq!(pages.iter().filter(|p| p.staff_squeeze > 0.0).count(), 1, "{pages:?}");
    }

    #[test]
    fn a_lone_last_system_stays_where_sharing_would_spread_a_page() {
        // Page 1 holds two systems under its title, the others three: six systems take three
        // pages. Pages 2 and 3 holding two each would leave page 2 a third empty or spread;
        // the last page keeps one system (2 + 3 + 1).
        let hs = vec![staff(); 6];
        let pages = break_pages(&hs, 12.0, 0.0, room_for(3), None);
        assert_eq!(counts(&pages), vec![2, 3, 1]);
        // Two a page and five systems: one page holds a single system whatever the breaks,
        // and cost puts it last.
        assert_eq!(counts(&break_pages(&vec![staff(); 5], 0.0, 0.0, room_for(2), None)), vec![2, 2, 1]);
        // Where the page before gives one system and spreads little, it does (`no_widow_page`).
    }

    /// A box of one system that fills `fill` of a page `room` tall, its ink well below its last
    /// staff (the gap after it is set by its ink).
    fn filling(fill: f32, room: f32) -> SystemHeight {
        SystemHeight::boxed(2.0, fill * room - 2.0, 0.6 * fill * room)
    }

    #[test]
    fn no_page_before_the_last_is_left_to_a_system_that_could_share() {
        // A full system, then one of 51 % of a page and four of 45 %. Four pages either way:
        // 1 + 2 + 2 + 1 leaves the last page short, 1 + 1 + 2 + 2 leaves page 2 to the 51 %
        // system that shares a page with its neighbour in the other breaking. The last page
        // keeps the short one, as last pages may be short.
        let room = 100.5;
        let (b, c) = (filling(0.51, room), filling(0.45, room));
        assert!(b.above + system_distance(&b, &c) + c.below <= room, "the two share a page");
        let hs = vec![filling(0.9, room), b, c.clone(), c.clone(), c.clone(), c];
        assert_eq!(counts(&break_pages(&hs, 0.0, 0.0, room, None)), vec![1, 2, 2, 1]);
    }

    #[test]
    fn the_title_page_keeps_two_systems_that_share_it() {
        // Three systems of 45 % of a later page, whose two fill the title page (with its title
        // lifted): the same system fills half the title page and less than half a later one.
        // Page 1 holds two and the last page one, not page 1 one with its staves spread and
        // the last page two.
        let (top, bottom) = (10.0, 100.0);
        let h = filling(0.453, bottom);
        let title = Gap { basic: MAX_TITLE_LIFT, min: 0.0 };
        let two = h.above + system_distance(&h, &h) + h.below;
        assert!(two > bottom - top && two - MAX_TITLE_LIFT <= bottom - top, "two fit page 1 only with the title lifted");
        assert!(h.above + h.below >= 0.5 * (bottom - top) && h.above + h.below < 0.5 * bottom);
        let pages = break_pages(&vec![h; 3], top, 0.0, bottom, Some(title));
        assert_eq!(counts(&pages), vec![2, 1]);
    }

    #[test]
    fn a_lone_system_is_not_traded_for_an_emptier_page() {
        // Two small systems, one of half a page, one that fills 46 % of a page and one that
        // fills a page. The fourth stands alone on its page either way or shares it with the
        // third; that would leave page 1 to the two small ones, a fifth full. So it stays.
        let (half, lone, full) = (SystemHeight::boxed(2.0, 48.0, 46.0), SystemHeight::boxed(2.0, 44.0, 42.0), SystemHeight::boxed(2.0, 96.0, 94.0));
        let room = 100.5;
        assert!(half.above + system_distance(&half, &lone) + lone.below <= room, "the two could share a page");
        let hs = vec![staff(), staff(), half, lone, full];
        assert_eq!(counts(&break_pages(&hs, 0.0, 0.0, room, None)), vec![3, 1, 1]);
    }

    #[test]
    fn a_system_that_fills_its_page_is_not_a_lone_one() {
        // Three small systems and one that fills most of a page: the tall one keeps its page
        // rather than pulling a small one over, which would leave page 1 half empty.
        let tall = SystemHeight::boxed(2.0, 70.0, 68.0);
        let hs = vec![staff(), staff(), staff(), tall.clone()];
        let room = 86.0;
        assert!(staff().above + system_distance(&staff(), &tall) + tall.below <= room, "a small one fits beside it");
        assert_eq!(counts(&break_pages(&hs, 0.0, 0.0, room, None)), vec![3, 1]);
    }

    #[test]
    fn no_widow_page() {
        // Fifteen need two pages; the last page gets more than a widow's share and keeps the
        // spacing of the page before.
        let hs = vec![staff(); 15];
        let pages = break_pages(&hs, 0.0, 0.0, room_for(12), None);
        assert_eq!(pages.len(), 2);
        assert!(pages[1].last - pages[1].first + 1 >= 3, "{pages:?}");
        assert!(pages[0].extra > 0.0 && (pages[1].extra - pages[0].extra).abs() < 1e-4, "{pages:?}");
    }

    #[test]
    fn full_pages_stay_full() {
        // 30 systems, 12 a page: 12 + 12 + 6 needs neither stretching nor squeezing.
        let hs = vec![staff(); 30];
        let pages = break_pages(&hs, 0.0, 0.0, room_for(12), None);
        assert_eq!(counts(&pages), vec![12, 12, 6]);
        assert!(pages[0].extra.abs() < 0.1 && pages[1].extra.abs() < 0.1);
    }

    #[test]
    fn one_page_keeps_plain_gaps_and_every_page_fits() {
        let hs = vec![staff(); 5];
        let pages = break_pages(&hs, 10.0, 0.0, 10.0 + room_for(12), None);
        assert_eq!(pages, vec![PagePlan { first: 0, last: 4, extra: 0.0, staff_force: 0.0, staff_squeeze: 0.0 }]);
        let hs = vec![staff(); 40];
        let bottom = room_for(11);
        for (k, p) in break_pages(&hs, 8.0, 0.0, bottom, None).iter().enumerate() {
            let top = if k == 0 { 8.0 } else { 0.0 };
            assert!(top + used(p) <= bottom + 1e-3, "{p:?}");
        }
    }

    #[test]
    fn stretching_is_capped() {
        // Two tall systems, then one that needs a page of its own: the first page would need
        // 66 sp more in its one gap to reach its foot and adds only MAX_EXTRA_GAP.
        let tall = SystemHeight::boxed(2.0, 30.0, 25.0);
        let huge = SystemHeight::boxed(2.0, 120.0, 115.0);
        let room = 2.0 + 3.0 * system_distance(&tall, &tall) + 30.0 + 0.5;
        let pages = break_pages(&[tall.clone(), tall, huge], 0.0, 0.0, room, None);
        assert_eq!(counts(&pages), vec![2, 1]);
        assert!((pages[0].extra - MAX_EXTRA_GAP).abs() < 1e-4, "{pages:?}");
    }

    #[test]
    fn skylines_let_systems_interleave() {
        // A low note at the left of one system and a high note at the right of the next: their
        // boxes need 15 sp from top line to top line, their skylines only the plain 12.
        let mut a = Skyline::empty(0.0, 20.0);
        a.add(Rect::new(0.0, 0.0, 20.0, 4.0));
        a.add(Rect::new(2.0, 4.0, 3.0, 9.0));
        let mut b = Skyline::empty(0.0, 20.0);
        b.add(Rect::new(0.0, 0.0, 20.0, 4.0));
        b.add(Rect::new(10.0, -5.0, 11.0, 0.0));
        let ha = SystemHeight { above: 0.0, below: 9.0, lines_bottom: 4.0, x: 0.0, stretch: Vec::new(), squeeze: 0.0, sky: Some(a) };
        let hb = SystemHeight { above: 5.0, below: 4.0, lines_bottom: 4.0, x: 0.0, stretch: Vec::new(), squeeze: 0.0, sky: Some(b.clone()) };
        assert!((system_distance(&ha, &hb) - 12.0).abs() < 1e-4);
        let boxed = SystemHeight { sky: None, ..ha.clone() };
        assert!((system_distance(&boxed, &hb) - 15.0).abs() < 1e-4);
        // Moved right by 8 sp the high note comes under the low one: 9 + 1 + 5.
        let shifted = SystemHeight { x: -8.0, sky: Some(b), ..hb };
        assert!((system_distance(&ha, &shifted) - 15.0).abs() < 0.2, "{}", system_distance(&ha, &shifted));
    }

    #[test]
    fn squeezing_takes_evenly_until_a_gap_is_tight() {
        let gaps = [Gap { basic: 12.0, min: 11.5 }, Gap { basic: 12.0, min: 10.0 }, Gap { basic: 12.0, min: 10.0 }];
        // 2.5 in all: the first gives its 0.5, the others 1.0 each.
        let l = level_for(&gaps, -2.5);
        assert!((l + 1.0).abs() < 1e-4, "{l}");
        let total: f32 = gaps.iter().map(|g| g.basic - g.at(l)).sum();
        assert!((total - 2.5).abs() < 1e-4);
        assert!(level_for(&gaps, -5.0).is_infinite());
        assert!((level_for(&gaps, 3.0) - 1.0).abs() < 1e-6);
    }
}
