//! The start of a system: the system start bar, braces and brackets (the delimiters), and the
//! instrument and group names left of them.
//!
//! Horizontal layout is fixed per piece and per name set (long names on the first system,
//! short names after), so it is known before line breaking: [`Labels::width`] is what the
//! labels take of the line ([`super::layout`] shrinks each system's line by it). The vertical
//! positions follow the stacked staves ([`Labels::draw`]).
//!
//! Delimiters ([`BRACE_PADDING`], [`BRACKET_PADDING`], [`NAME_GAP`] and [`COLLAPSE_HEIGHT`] are
//! LilyPond's defaults for the system start brace and bracket and for instrument names): the
//! system start bar centred on the staff start; a brace
//! [`BRACE_PADDING`] left of the bar, a bracket
//! [`BRACKET_PADDING`] left of it, `bracketThickness` wide with the font's curled tips; a group
//! inside another one gets its delimiter nearer the staves, the outer one goes further left. A
//! group lower than [`COLLAPSE_HEIGHT`] (one staff) gets none.
//!
//! Names: the text size ([`LABEL_SIZE`]), [`NAME_GAP`] left of the leftmost delimiter,
//! right-aligned, each centred vertically on what it names: a staff name on its staff, a piano
//! or harp name (on its `PianoStaff`) on its staves, a group name on the group.
//!
//! Columns: one per nesting level, [`COLUMN_GAP`] apart. Staff names and piano names are column
//! 0; a group name stands in the column after the innermost labels inside it. So a group name
//! can never share x with the names of its own staves. LilyPond puts every name in one column,
//! so a group name centred on an odd number of staves lands on the middle staff's name. Inside
//! a column, labels are kept in order and at least [`LABEL_SPACING`] apart.
//!
//! Group names stand horizontally in their own column. Rotated names would take less of the
//! line, but the scene's text cannot be rotated yet.
//!
//! A system that hides staves ([`super::visibility`]) draws the delimiters over the shown staves
//! of their groups (one shown staff is below [`COLLAPSE_HEIGHT`], so it gets none), each name
//! while a staff it names is shown, centred on those staves, and the system start bar only over
//! two or more staves. The horizontal layout stays the piece's.
//!
//! A combined player pair ([`crate::combine`]) is one staff: the merged staff has no name, and
//! the shown staff's name ("Flutes 1.2") is derived, since no source name says it.

use crate::font::{path_bounds, transform_path, Font};
use crate::ir::{GroupKind, Piece};
use crate::pdf::text_width_em;
use crate::scene::{Addr, Item, NamePart, Role, Shape, Target, TextAnchor, TextStyle};
use crate::text;
use crate::smufl::{BRACE, BRACKET_BOTTOM, BRACKET_TOP};

/// Size of instrument and group names: the text size (10.96 pt at a 20 pt staff, as
/// [`super::pages::TEXT_SIZE`]), one size for the page's plain texts.
pub const LABEL_SIZE: f32 = 2.2;
/// White between a name's right edge and the leftmost delimiter (LilyPond's
/// `InstrumentName.padding`).
pub const NAME_GAP: f32 = 0.3;
/// White between two label columns: about four word spaces, so a group name centred on an odd
/// number of staves, on the baseline of its middle staff's name, does not read as one phrase
/// with it ("Percussion  Bass Drum").
pub const COLUMN_GAP: f32 = 2.0;
/// White between a bracket and what stands right of it (LilyPond's
/// `SystemStartBracket.padding`).
pub const BRACKET_PADDING: f32 = 0.8;
/// White between a brace and what stands right of it (LilyPond's `SystemStartBrace.padding`).
pub const BRACE_PADDING: f32 = 0.3;
/// A delimiter is drawn only for groups at least this high, so never for a group of one staff
/// (LilyPond's `collapse-height`).
pub const COLLAPSE_HEIGHT: f32 = 5.0;
/// How far a bracket's straight part reaches beyond the outer staff lines before its tips
/// (reason open).
pub const BRACKET_OVERSHOOT: f32 = 0.08;
/// Least white between two labels of one column.
pub const LABEL_SPACING: f32 = 0.5;
/// Height of a single staff, and the least distance between top lines that a delimiter's width
/// is estimated with before the staves are stacked.
const STAFF_HEIGHT: f32 = 4.0;
const ESTIMATE_DISTANCE: f32 = 9.0;


/// One delimiter: a group's brace or bracket, its right edge and width.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Delimiter {
    /// Index into [`Piece::groups`].
    pub group: usize,
    pub kind: GroupKind,
    /// x of its right edge (staff start at 0).
    pub right: f32,
    /// Width as estimated for the horizontal layout (a brace grows with its height).
    pub width: f32,
}

/// A name and where it goes.
#[derive(Debug, Clone, PartialEq)]
pub struct Label {
    pub text: String,
    /// First and last staff of what it names.
    pub first: usize,
    pub last: usize,
    /// 0 for staff, piano and harp names, more for group names.
    pub column: usize,
    /// x of its right edge.
    pub right: f32,
    pub width: f32,
    /// Its staff for the scene item: the first staff it names.
    pub staff: usize,
    /// What it names in the source: a staff's or a group's long or short name.
    pub target: Target,
}

/// The labels and delimiters of one system.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Labels {
    pub delimiters: Vec<Delimiter>,
    pub labels: Vec<Label>,
    /// Left edge of the system start bar (0 without one).
    pub bar_left: f32,
    /// Room the names take left of the staff start: from the left edge of the leftmost label
    /// to the staff start. 0 without names (delimiters then stand in the margin).
    pub width: f32,
}

/// Width of a text at [`LABEL_SIZE`] in the output's text face.
pub fn text_width(text: &str) -> f32 {
    text_width_em(text, TextStyle::Regular) * LABEL_SIZE
}

/// Ink above and below the baseline of a label (its glyph outlines in the text font), so its
/// ink, not its box, can be centred on its staves: a box would centre ascenders and
/// descenders that a name may not have.
pub fn text_ink(text: &str) -> (f32, f32) {
    let e = text::extent(text, LABEL_SIZE, TextStyle::Regular);
    (e.ascent, e.descent)
}

/// Does group `outer` contain group `inner` (by staves; equal spans: the earlier one is
/// outside, as [`Piece::groups`] lists outer groups first)?
fn contains(piece: &Piece, outer: usize, inner: usize) -> bool {
    let (a, b) = (&piece.groups[outer], &piece.groups[inner]);
    outer != inner && a.first <= b.first && b.last <= a.last && (a.first < b.first || b.last < a.last || outer < inner)
}

/// The groups that get a delimiter: valid staff ranges of more than one staff.
fn drawn(piece: &Piece, g: usize) -> bool {
    let gr = &piece.groups[g];
    gr.first < gr.last && gr.last < piece.staves.len()
}

/// Estimated width of a brace spanning `staves` staves (Emmentaler: its nearest size scaled;
/// a font with one brace: stretched, at most 3.6 times as wide).
fn brace_width(font: &Font, staves: usize) -> f32 {
    let h = (staves.max(1) - 1) as f32 * ESTIMATE_DISTANCE + STAFF_HEIGHT;
    if !font.brace_sizes().is_empty() {
        let code = font.brace_glyph(h);
        return font.bbox(code).map_or(1.0, |b| (b.x1 - b.x0) * h / (b.y1 - b.y0).max(0.1));
    }
    path_bounds(&font.outline(BRACE)).map_or(1.0, |b| {
        let sy = h / (b.y1 - b.y0).max(0.1);
        (b.x1 - b.x0) * sy.min(3.6)
    })
}

impl Labels {
    /// The horizontal layout of a system's start: long names (`short` false, the first
    /// system) or short names.
    pub fn new(piece: &Piece, font: &Font, short: bool) -> Labels {
        let d = font.defaults();
        let staves = piece.staves.len();
        let bar_left = if staves > 1 { -d.thin_barline_thickness / 2.0 } else { 0.0 };

        // ---- delimiters, inner groups first: each stands left of every delimiter inside it
        let mut order: Vec<usize> = (0..piece.groups.len()).filter(|&g| drawn(piece, g)).collect();
        order.sort_by_key(|&g| (piece.groups[g].last - piece.groups[g].first, std::cmp::Reverse(g)));
        let mut delimiters: Vec<Delimiter> = Vec::new();
        for &g in &order {
            let gr = &piece.groups[g];
            let (padding, width) = match gr.kind {
                GroupKind::Brace => (BRACE_PADDING, brace_width(font, gr.last - gr.first + 1)),
                GroupKind::Bracket | GroupKind::ChoirBracket => (BRACKET_PADDING, d.bracket_thickness),
            };
            let inner_left = delimiters
                .iter()
                .filter(|dl| contains(piece, g, dl.group))
                .map(|dl| dl.right - dl.width)
                .fold(bar_left, f32::min);
            delimiters.push(Delimiter { group: g, kind: gr.kind, right: inner_left - padding, width });
        }
        let leftmost = delimiters.iter().map(|dl| dl.right - dl.width).fold(bar_left, f32::min);

        // ---- names and their columns
        let name = |n: &Option<String>, s: &Option<String>| -> Option<String> {
            let t = if short { s } else { n };
            t.as_deref().map(str::trim).filter(|t| !t.is_empty()).map(str::to_string)
        };
        let part = if short { NamePart::Short } else { NamePart::Name };
        let mut labels: Vec<Label> = Vec::new();
        // A staff merged into another (a combined pair) is never shown.
        for (s, st) in piece.staves.iter().enumerate().filter(|(_, st)| st.merged_into.is_none()) {
            if let Some(text) = name(&st.name, &st.short_name) {
                let target = Target::Staff { staff: s as u16, part };
                labels.push(Label { width: text_width(&text), text, first: s, last: s, column: 0, right: 0.0, staff: s, target });
            }
        }
        // Groups by size, inner first, so a group's column follows the labels inside it.
        let mut by_size: Vec<usize> = (0..piece.groups.len()).filter(|&g| piece.groups[g].last < staves).collect();
        by_size.sort_by_key(|&g| (piece.groups[g].last - piece.groups[g].first, std::cmp::Reverse(g)));
        for g in by_size {
            let gr = &piece.groups[g];
            let Some(text) = name(&gr.name, &gr.short_name) else { continue };
            let inside: Vec<&Label> = labels.iter().filter(|l| gr.first <= l.first && l.last <= gr.last).collect();
            // A piano or harp name (on a brace whose staves have no names) names a part.
            let column = if inside.is_empty() { 0 } else { 1 + inside.iter().map(|l| l.column).max().unwrap_or(0) };
            let target = Target::Group { group: g as u16, part };
            labels.push(Label { width: text_width(&text), text, first: gr.first, last: gr.last, column, right: 0.0, staff: gr.first, target });
        }
        let columns = labels.iter().map(|l| l.column + 1).max().unwrap_or(0);
        let mut right = leftmost - NAME_GAP;
        let mut left = 0.0f32;
        for c in 0..columns {
            let w = labels.iter().filter(|l| l.column == c).map(|l| l.width).fold(0.0, f32::max);
            for l in labels.iter_mut().filter(|l| l.column == c) {
                l.right = right;
            }
            left = right - w;
            right = left - COLUMN_GAP;
        }
        let width = if labels.is_empty() { 0.0 } else { -left };
        Labels { delimiters, labels, bar_left, width }
    }

    /// The system start bar, the delimiters and the names for staves whose top lines are at
    /// `tops` (system coordinates, by staff number; `None` for a staff the system does not show;
    /// the top shown staff at 0), as scene items. The system start bar gets the address `start`
    /// (derived from the system's first measure); a delimiter is derived from its group, a name
    /// is its staff's or group's (derived on a staff that carries a combined pair).
    pub fn draw(&self, piece: &Piece, font: &Font, tops: &[Option<f32>], start: Addr) -> Vec<Item> {
        let d = font.defaults();
        let lt = d.staff_line_thickness;
        let staves = tops.len();
        let mut items = Vec::new();
        // The shown staves among `first..=last`: the first one, its top line and the last one's
        // bottom line.
        let span = |first: usize, last: usize| -> Option<(usize, f32, f32)> {
            let (a, top) = (first..=last).find_map(|s| tops.get(s).copied().flatten().map(|t| (s, t)))?;
            let bottom = (first..=last).rev().find_map(|s| tops.get(s).copied().flatten())? + STAFF_HEIGHT;
            Some((a, top, bottom))
        };
        let Some((_, _, last_bottom)) = staves.checked_sub(1).and_then(|last| span(0, last)) else {
            return items;
        };
        let item = |shape: Shape, role: Role, staff: Option<u16>, addr: Addr| Item { shape, role, element: None, staff, addr };
        if tops.iter().flatten().count() > 1 {
            let w = d.thin_barline_thickness;
            let x = self.bar_left + w / 2.0;
            items.push(item(Shape::Line { x0: x, y0: -lt / 2.0, x1: x, y1: last_bottom + lt / 2.0, width: w }, Role::SystemBar, None, start));
        }
        // Delimiters with their real heights; a brace that came out wider than estimated
        // pushes the names left by as much.
        let mut shift = 0.0f32;
        for dl in &self.delimiters {
            let g = &piece.groups[dl.group];
            if g.last >= staves {
                continue;
            }
            let Some((_, top, bottom)) = span(g.first, g.last) else { continue };
            let (y0, y1) = (top - lt / 2.0, bottom + lt / 2.0);
            if y1 - y0 < COLLAPSE_HEIGHT {
                continue;
            }
            let group = Addr::derived(Target::Group { group: dl.group as u16, part: NamePart::Whole });
            match dl.kind {
                GroupKind::Brace => {
                    if let Some((shape, w)) = brace(font, dl.right, y0, y1) {
                        shift = shift.max(w - dl.width);
                        items.push(item(shape, Role::Brace, None, group));
                    }
                }
                GroupKind::Bracket | GroupKind::ChoirBracket => {
                    let t = d.bracket_thickness;
                    let cx = dl.right - t / 2.0;
                    let (top, foot) = (y0 - BRACKET_OVERSHOOT, y1 + BRACKET_OVERSHOOT);
                    items.push(item(Shape::Line { x0: cx, y0: top, x1: cx, y1: foot, width: t }, Role::Bracket, None, group));
                    items.push(item(Shape::Glyph { code: BRACKET_TOP, x: cx - t / 2.0, y: top, scale: 1.0 }, Role::Bracket, None, group));
                    items.push(item(Shape::Glyph { code: BRACKET_BOTTOM, x: cx - t / 2.0, y: foot, scale: 1.0 }, Role::Bracket, None, group));
                }
            }
        }

        // Names: centred on the shown staves they name, kept apart inside their column; each on
        // the first of those staves.
        let mut placed: Vec<(usize, f32, f32, &Label, usize)> = Vec::new(); // (column, ink top, ink bottom, label, staff)
        let mut order: Vec<(&Label, usize, f32)> = self
            .labels
            .iter()
            .filter(|l| l.last < staves)
            .filter_map(|l| span(l.first, l.last).map(|(s, top, bottom)| (l, s, (top + bottom) / 2.0)))
            .collect();
        order.sort_by(|a, b| (a.0.column, a.2).partial_cmp(&(b.0.column, b.2)).unwrap_or(std::cmp::Ordering::Equal));
        for (l, staff, centre) in order {
            let (up, down) = text_ink(&l.text);
            let mut top = centre - (up + down) / 2.0;
            if let Some(&(_, _, prev_bottom, _, _)) = placed.iter().rev().find(|p| p.0 == l.column) {
                top = top.max(prev_bottom + LABEL_SPACING);
            }
            placed.push((l.column, top, top + up + down, l, staff));
        }
        let combined = |t: &Target| match *t {
            Target::Staff { staff, .. } => piece.staves.iter().any(|st| st.merged_into == Some(usize::from(staff))),
            _ => false,
        };
        for (_, top, _, l, staff) in placed {
            let (up, _) = text_ink(&l.text);
            let shape = Shape::Text {
                text: l.text.clone(),
                x: l.right - shift,
                y: top + up,
                size: LABEL_SIZE,
                style: TextStyle::Regular,
                anchor: TextAnchor::End,
            };
            let addr = if combined(&l.target) { Addr::derived(l.target) } else { Addr::of(l.target) };
            items.push(item(shape, Role::InstrumentName, Some(staff as u16), addr));
        }
        items
    }
}

/// A brace from `y0` to `y1` with its right edge at `right`, and its width.
fn brace(font: &Font, right: f32, y0: f32, y1: f32) -> Option<(Shape, f32)> {
    let h = (y1 - y0).max(0.1);
    if !font.brace_sizes().is_empty() {
        // A font with braces in many sizes (Emmentaler): the size nearest the group's height,
        // scaled the last few per cent, so its strokes keep about their drawn weight.
        let code = font.brace_glyph(h);
        let b = font.bbox(code)?;
        let sc = h / (b.y1 - b.y0).max(0.1);
        let shape = Shape::Glyph { code, x: right - b.x1 * sc, y: y1 - b.y1 * sc, scale: sc };
        return Some((shape, (b.x1 - b.x0) * sc));
    }
    // One brace outline (Bravura): stretched to the group's height.
    let outline = font.outline(BRACE);
    let b = path_bounds(&outline)?;
    let sy = h / (b.y1 - b.y0).max(0.1);
    let sx = sy.min(3.6);
    let dx = right - b.x1 * sx;
    let dy = y1 - b.y1 * sy;
    Some((Shape::Path { cmds: transform_path(&outline, sx, sy, dx, dy) }, (b.x1 - b.x0) * sx))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A score of `staves` one-bar staves (streams `a`, `b`, ...) laid out by `tree`, which
    /// shows staff `k` as `{k}` (with its names) inside groups written around them.
    fn piece(staves: usize, tree: &str) -> Piece {
        let mut src = String::from("\\version \"2.26.0\"\n\\language \"english\"\n\\header { tagline = ##f }\n");
        let names: Vec<String> = (0..staves).map(|k| ((b'a' + k as u8) as char).to_string()).collect();
        for n in &names {
            src.push_str(&format!("{n}.1 = {{ c'1 }}\n"));
        }
        for n in &names {
            src.push_str(&format!("{n} = {{ \\clef treble \\key c \\major \\time 4/4 \\{n}.1 | \\bar \"|.\" }}\n"));
        }
        let mut t = tree.to_string();
        for (k, n) in names.iter().enumerate() {
            t = t.replace(&format!("{{{k}}}"), &format!("\\new Staff \\with {{ instrumentName = \"Staff {k}\" shortInstrumentName = \"S{k}\" midiInstrument = \"violin\" }} \\{n}"));
        }
        src.push_str(&format!("\\score {{ {t} \\layout {{}} \\midi {{}} }}\n"));
        crate::front::build(&src).unwrap_or_else(|e| panic!("{e}\n{src}")).0
    }

    fn font() -> &'static Font {
        crate::DEFAULT_FONT.font()
    }

    #[test]
    fn group_names_get_their_own_column() {
        let p = piece(
            4,
            "<< \\new StaffGroup \\with { instrumentName = \"Winds\" shortInstrumentName = \"W.\" } << {0} {1} {2} >> {3} >>",
        );
        let l = Labels::new(&p, font(), false);
        let staff: Vec<&Label> = l.labels.iter().filter(|x| x.column == 0).collect();
        let group: Vec<&Label> = l.labels.iter().filter(|x| x.column == 1).collect();
        assert_eq!((staff.len(), group.len()), (4, 1), "{l:?}");
        // One right edge per column, the group's left of every staff name.
        assert!(staff.iter().all(|x| (x.right - staff[0].right).abs() < 1e-6));
        let left0 = staff.iter().map(|x| x.right - x.width).fold(f32::INFINITY, f32::min);
        assert!((group[0].right - (left0 - COLUMN_GAP)).abs() < 1e-4, "{l:?}");
        // The names take the room from the staff start to the group name's left edge.
        assert!((l.width - (group[0].width - group[0].right)).abs() < 1e-4);
        // The bracket stands BRACKET_PADDING left of the system bar, names NAME_GAP left of it.
        let br = l.delimiters[0];
        assert!((br.right - (l.bar_left - BRACKET_PADDING)).abs() < 1e-5);
        assert!((staff[0].right - (br.right - br.width - NAME_GAP)).abs() < 1e-5);
        // Short names on later systems, a narrower column.
        let s = Labels::new(&p, font(), true);
        assert!(s.labels.iter().any(|x| x.text == "W.") && s.width < l.width);
    }

    #[test]
    fn piano_names_name_parts_and_nested_groups_stand_further_left() {
        // A harp (brace, its name on the group) inside a named string group inside a named
        // orchestra group.
        let p = piece(
            4,
            "\\new StaffGroup \\with { instrumentName = \"Orchestra\" } << {0} \\new StaffGroup \\with { instrumentName = \"Strings\" } << \\new PianoStaff \\with { instrumentName = \"Harp\" midiInstrument = \"orchestral harp\" } << \\new Staff \\b \\new Staff \\c >> {3} >> >>",
        );
        let l = Labels::new(&p, font(), false);
        let col = |t: &str| l.labels.iter().find(|x| x.text == t).map(|x| x.column);
        assert_eq!(col("Harp"), Some(0));
        assert_eq!(col("Staff 0"), Some(0));
        assert_eq!(col("Strings"), Some(1));
        assert_eq!(col("Orchestra"), Some(2));
        // Delimiters: the brace nearest the staves, the inner bracket left of it, the outer
        // bracket left of both.
        let right = |kind: GroupKind, first: usize| {
            l.delimiters.iter().find(|d| d.kind == kind && p.groups[d.group].first == first).map(|d| (d.right, d.width)).unwrap()
        };
        let brace = right(GroupKind::Brace, 1);
        let inner = right(GroupKind::Bracket, 1);
        let outer = right(GroupKind::Bracket, 0);
        assert!((brace.0 - (l.bar_left - BRACE_PADDING)).abs() < 1e-5);
        assert!((inner.0 - (brace.0 - brace.1 - BRACKET_PADDING)).abs() < 1e-5);
        assert!((outer.0 - (inner.0 - inner.1 - BRACKET_PADDING)).abs() < 1e-5);
        // Columns never share x.
        for a in &l.labels {
            for b in &l.labels {
                if a.column < b.column {
                    assert!(b.right < a.right - a.width, "{} and {} share x", a.text, b.text);
                }
            }
        }
    }

    #[test]
    fn no_names_no_room_and_one_staff_no_delimiter() {
        let p = piece(2, "\\new StaffGroup << \\new Staff \\a \\new Staff \\b >>");
        let l = Labels::new(&p, font(), false);
        assert!(l.labels.is_empty() && l.width == 0.0 && l.delimiters.len() == 1);
        let one = piece(2, "<< \\new StaffGroup << {0} >> {1} >>");
        assert!(Labels::new(&one, font(), false).delimiters.is_empty());
    }

    #[test]
    fn ink_of_names() {
        // TeX Gyre Schola: capitals 0.722 em high, p descends 0.2 em, round letters overshoot.
        let (up, down) = text_ink("Timpani");
        assert!((up - 0.722 * LABEL_SIZE).abs() < 0.08 && (down - 0.2 * LABEL_SIZE).abs() < 0.05, "{up} {down}");
        assert!(text_ink("Flute").1 < 0.05);
        assert!(text_ink("oe").0 < text_ink("Oe").0 - 0.4);
        assert!(text_width("Double Basses") > text_width("Flute"));
    }
}
