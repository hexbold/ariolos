//! SVG output of an engraving: one SVG document per page.
//!
//! Layout of the document, in staff spaces (the `viewBox` unit):
//! - `<defs>` holds every glyph used on the page once, as `<path id="gE0A4">`; each instance is
//!   a `<use>`. The glyph outlines are the same ones the PDF writer uses. The id prefix is the
//!   font's ([`Font::svg_prefix`]: `g` for Bravura, `emm` for Emmentaler), so pages engraved
//!   with different fonts can share one HTML document.
//! - One `<g class="system" data-system="i">` per system; system indices count from the first
//!   system of the piece, so they match the scene dump.
//! - Text ([`TextMode`]): real `<text>` in TeX Gyre Schola (searchable; the page provides the
//!   font), or the font's glyph outlines for files that must look right anywhere
//!   (`<path id="tb36">` in `<defs>` per text glyph used, in em; one `<g>` per text item, scaled
//!   to its size, with a `<use>` per glyph at the x the PDF and the layout use).
//! - Every colour is `currentColor`, so the page follows the CSS `color` of its container.
//! - With [`SvgOptions::ids`] every item carries its role (`class` and `data-role`),
//!   its address (`data-a`, README "Addresses"; `data-derived="1"` on a derived item) and, on
//!   items of a note or rest, its element id (`data-e`). Downloads leave them out.
//! - Numbers have at most three decimals and no trailing zeros, so the output is stable and
//!   diffable.
//! - [`app_page_svg`] is the score view's compact form of the same drawing (its own comment).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use crate::dump::role_name;
use crate::font::Font;
use crate::scene::{Engraving, Item, PathCmd, Role, Shape, System, TextAnchor, TextStyle};
use crate::text::{self, Face};

/// What [`page_svg`] writes around the drawing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SvgOptions {
    /// A complete `.svg` file: XML declaration, and `width`/`height` in millimetres from
    /// [`Engraving::staff_space_mm`]. Off for SVG that is put into an HTML page.
    pub standalone: bool,
    /// Tag items for hit testing: `class` and `data-role` = role, `data-a` = address
    /// (`data-derived="1"` when derived), and `data-e` = element id on items that belong to a
    /// note or rest.
    pub ids: bool,
    pub text: TextMode,
}

/// How [`page_svg`] writes text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextMode {
    /// Real `<text>` with `font-family` [`text::FAMILY`] (then `serif`), weight and style:
    /// searchable and selectable, for a page that serves the font (`@font-face` with
    /// the unmodified files in `fonts/texgyre-schola/`). The root carries
    /// `font-kerning:normal;font-variant-ligatures:none`, so a browser sets the same glyphs
    /// at the same widths as [`text::measure`]; only a text with characters the font lacks
    /// (which the browser takes from another font) gets `textLength`, to keep its measured
    /// width.
    #[default]
    Font,
    /// Glyph outlines: the file needs no font and looks the same in every viewer (downloads,
    /// PNG rendering). Each text item is a `<g aria-label>` with the string.
    Outlines,
}

/// SVG for one page of the engraving. A page index out of range gives an empty drawing.
pub fn page_svg(eng: &Engraving, page: usize, font: &Font, opts: &SvgOptions) -> String {
    write_page(eng, page, font, opts, false)
}

/// The score view's form of a page (`app::Engraved::page_svg`, sent for every page, so it is
/// kept small): for SVG put into an HTML page, every item tagged with its role and
/// address (`data-role`, `data-a`, `data-derived="1"`; no `class` and no `data-e`, as the
/// address holds the element id), text as glyph outlines (the page needs no font). Numbers in
/// staff spaces have two decimals (text outlines, in em, keep three); glyph instances are
/// placed with `x` and `y`; lines take their colour from the root (`stroke="currentColor"`,
/// whose `stroke-width="0"` keeps glyphs and polygons unstroked) and a run of lines with the
/// same address and width (a staff's five lines) is one path.
pub fn app_page_svg(eng: &Engraving, page: usize, font: &Font) -> String {
    write_page(eng, page, font, &SvgOptions { standalone: false, ids: true, text: TextMode::Outlines }, true)
}

fn write_page(eng: &Engraving, page: usize, font: &Font, opts: &SvgOptions, app: bool) -> String {
    let mut out = String::with_capacity(16 * 1024);
    if opts.standalone {
        out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    }
    out.push_str("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 ");
    let Some(pg) = eng.pages.get(page) else {
        out.push_str("0 0\"/>\n");
        return out;
    };
    num(&mut out, pg.width);
    out.push(' ');
    num(&mut out, pg.height);
    out.push('"');
    if opts.standalone {
        let mm = if eng.staff_space_mm > 0.0 {
            eng.staff_space_mm
        } else {
            1.0
        };
        out.push_str(" width=\"");
        num(&mut out, pg.width * mm);
        out.push_str("mm\" height=\"");
        num(&mut out, pg.height * mm);
        out.push_str("mm\"");
    }
    if app {
        out.push_str(" fill=\"currentColor\" stroke=\"currentColor\" stroke-width=\"0\" stroke-linecap=\"butt\"");
    } else {
        out.push_str(" fill=\"currentColor\" stroke-linecap=\"butt\"");
    }

    // Glyph definitions, in code point order; text glyphs (outline mode) after them, by face
    // and glyph id.
    let mut codes = BTreeSet::new();
    let mut text_glyphs: BTreeSet<(Face, u16)> = BTreeSet::new();
    let mut has_text = false;
    let page_items = pg.items.iter();
    let system_items = pg.systems.iter().flat_map(|s| s.items.iter());
    for item in page_items.chain(system_items) {
        match &item.shape {
            Shape::Glyph { code, .. } => {
                codes.insert(*code);
            }
            Shape::Text { text, style, .. } => {
                has_text = true;
                if opts.text == TextMode::Outlines {
                    let face = Face::of(*style);
                    text_glyphs.extend(face.font().run(text).glyphs.iter().map(|g| (face, g.id)));
                }
            }
            _ => {}
        }
    }
    if has_text && opts.text == TextMode::Font {
        out.push_str(" style=\"font-kerning:normal;font-variant-ligatures:none\"");
    }
    out.push_str(">\n");
    let decimals = if app { 2 } else { 3 };
    let mut defined = BTreeSet::new();
    let mut defs = String::new();
    for &code in &codes {
        let outline = font.outline(code);
        if outline.is_empty() {
            continue;
        }
        let _ = write!(defs, "<path id=\"{}{code:04X}\" d=\"", font.svg_prefix());
        path_d_with(&outline, &mut defs, decimals);
        defs.push_str("\"/>\n");
        defined.insert(code);
    }
    let mut text_defined = BTreeSet::new();
    for &(face, id) in &text_glyphs {
        let outline = face.font().glyph_outline(id);
        if outline.is_empty() {
            continue; // spaces and the empty .notdef draw nothing
        }
        let _ = write!(defs, "<path id=\"{}{id}\" d=\"", text_prefix(face));
        path_d(&outline, &mut defs);
        defs.push_str("\"/>\n");
        text_defined.insert((face, id));
    }
    if !defs.is_empty() {
        out.push_str("<defs>\n");
        out.push_str(&defs);
        out.push_str("</defs>\n");
    }

    let w = Writer {
        defined: &defined,
        text_defined: &text_defined,
        ids: opts.ids,
        text: opts.text,
        eng,
        prefix: font.svg_prefix(),
        app,
        decimals,
    };
    if !pg.items.is_empty() {
        out.push_str("<g class=\"page-items\">\n");
        for item in &pg.items {
            w.item(&mut out, item);
        }
        out.push_str("</g>\n");
    }
    let first_system: usize = eng.pages.iter().take(page).map(|p| p.systems.len()).sum();
    for (i, sys) in pg.systems.iter().enumerate() {
        let _ = write!(
            out,
            "<g class=\"system\" data-system=\"{}\" transform=\"translate(",
            first_system + i
        );
        w.num(&mut out, sys.origin.0);
        out.push(' ');
        w.num(&mut out, sys.origin.1);
        out.push_str(")\">\n");
        if app {
            cursor_columns(&mut out, eng, sys, pg.width, font);
            w.items_merged(&mut out, &sys.items);
        } else {
            for item in &sys.items {
                w.item(&mut out, item);
            }
        }
        out.push_str("</g>\n");
    }
    out.push_str("</svg>\n");
    out
}

/// Positions of sounding rhythmic columns in the compact SVG. Use the written
/// measure occurrence (the same index as the measure boxes), since bar
/// variables and their source element IDs can recur at different positions.
fn cursor_columns(out: &mut String, eng: &Engraving, sys: &System, width: f32, font: &Font) {
    if width <= 0.0 { return; }
    let mut bars = vec![BTreeMap::new(); sys.measure_x.len()];
    for item in &sys.items {
        if !matches!(item.role, Role::NoteHead | Role::Rest) { continue; }
        let Shape::Glyph { code, x, scale, .. } = item.shape else { continue };
        // Grace notes share the main note's onset, but are engraved before it.
        if scale == crate::layout::columns::GRACE_SCALE { continue; }
        let Some(onset) = item.element.and_then(|e| eng.elements.get(e as usize)).and_then(|e| e.onset) else {
            continue; // A centred whole-bar rest has no rhythmic column.
        };
        let Some(bounds) = font.bbox(code) else { continue };
        let center = x + scale * (bounds.x0 + bounds.x1) * 0.5;
        let bar = sys.measure_x.partition_point(|&(_, right)| right < center);
        if !sys.measure_x.get(bar).is_some_and(|&(left, _)| left <= center) { continue; }
        // A chord second or colliding voice can have displaced heads. Represent
        // the onset once, midway between its outermost drawn glyph centres.
        let span = bars[bar].entry(onset).or_insert((center, center));
        span.0 = span.0.min(center);
        span.1 = span.1.max(center);
    }
    for (i, columns) in bars.into_iter().enumerate() {
        if columns.is_empty() { continue; }
        let _ = write!(out, "<g data-cursor-k=\"{}\" data-cursor-columns=\"", sys.first_measure + i);
        for (index, (onset, (left, right))) in columns.into_iter().enumerate() {
            if index > 0 { out.push(' '); }
            let page_x = (sys.origin.0 + (left + right) * 0.5) / width;
            let _ = write!(out, "{}:{page_x:.7}", 4.0 * onset.to_f64());
        }
        out.push_str("\"/>\n");
    }
}

/// Id prefix of a text face's glyph definitions (`tb36`: glyph 36 of the bold face).
fn text_prefix(face: Face) -> &'static str {
    match face {
        Face::Regular => "tr",
        Face::Italic => "ti",
        Face::Bold => "tb",
        Face::BoldItalic => "tz",
    }
}

struct Writer<'a> {
    defined: &'a BTreeSet<u32>,
    text_defined: &'a BTreeSet<(Face, u16)>,
    ids: bool,
    text: TextMode,
    eng: &'a Engraving,
    prefix: &'a str,
    /// [`app_page_svg`]'s form.
    app: bool,
    /// Decimals of numbers in staff spaces.
    decimals: u8,
}

impl Writer<'_> {
    fn num(&self, out: &mut String, v: f32) {
        num_with(out, v, self.decimals);
    }

    fn pt(&self, out: &mut String, x: f32, y: f32) {
        self.num(out, x);
        out.push(' ');
        self.num(out, y);
    }

    /// The compact form's items: a run of lines with the same role, address, staff and width as one
    /// path; everything else as [`Writer::item`] writes it.
    fn items_merged(&self, out: &mut String, items: &[Item]) {
        let mut i = 0;
        while i < items.len() {
            let Shape::Line { width, .. } = items[i].shape else {
                self.item(out, &items[i]);
                i += 1;
                continue;
            };
            let same = |it: &Item| {
                matches!(it.shape, Shape::Line { width: w, .. } if w == width)
                    && it.role == items[i].role
                    && it.addr == items[i].addr
                    && it.staff == items[i].staff
                    && it.element == items[i].element
            };
            let run = items[i..].iter().take_while(|it| same(it)).count();
            out.push_str("<path d=\"");
            for it in &items[i..i + run] {
                if let Shape::Line { x0, y0, x1, y1, .. } = it.shape {
                    out.push('M');
                    self.pt(out, x0, y0);
                    out.push('L');
                    self.pt(out, x1, y1);
                }
            }
            out.push_str("\" stroke-width=\"");
            self.num(out, width);
            out.push('"');
            self.tags(out, &items[i]);
            out.push_str("/>\n");
            i += run;
        }
    }

    /// `class`, `data-role`, `data-e`, `data-a` and `data-derived` of an item (with
    /// [`SvgOptions::ids`]).
    fn tags(&self, out: &mut String, item: &Item) {
        if self.ids {
            let role = role_name(item.role);
            if self.app {
                let _ = write!(out, " data-role=\"{role}\"");
            } else {
                let _ = write!(out, " class=\"{role}\" data-role=\"{role}\"");
            }
            if let Some(e) = item.element.and_then(|i| self.eng.elements.get(i as usize)).filter(|_| !self.app) {
                out.push_str(" data-e=\"");
                escape(out, &e.id, true);
                out.push('"');
            }
            if !item.addr.is_none() {
                out.push_str(" data-a=\"");
                let mut a = String::new();
                self.eng.write_address(&mut a, &item.addr.target);
                escape(out, &a, true);
                out.push('"');
                if item.addr.derived {
                    out.push_str(" data-derived=\"1\"");
                }
            }
        }
    }

    /// A text item as glyph outlines: one group placed at the run's start and scaled to the
    /// size, a `<use>` per glyph at its x in em.
    fn text_outlines(&self, out: &mut String, item: &Item) {
        let Shape::Text {
            text,
            x,
            y,
            size,
            style,
            anchor,
        } = &item.shape
        else {
            return;
        };
        let face = Face::of(*style);
        let run = face.font().run(text);
        let x0 = text::start_x(*x, run.width * size, *anchor);
        out.push_str("<g");
        self.tags(out, item);
        out.push_str(" aria-label=\"");
        escape(out, text, true);
        out.push_str("\" transform=\"translate(");
        self.pt(out, x0, *y);
        out.push_str(") scale(");
        num(out, *size);
        out.push_str(")\">");
        for g in &run.glyphs {
            if !self.text_defined.contains(&(face, g.id)) {
                continue;
            }
            let _ = write!(out, "<use href=\"#{}{}\"", text_prefix(face), g.id);
            if g.x != 0.0 {
                out.push_str(" x=\"");
                num(out, g.x);
                out.push('"');
            }
            out.push_str("/>");
        }
        out.push_str("</g>\n");
    }

    fn item(&self, out: &mut String, item: &Item) {
        if self.text == TextMode::Outlines && matches!(item.shape, Shape::Text { .. }) {
            self.text_outlines(out, item);
            return;
        }
        match &item.shape {
            Shape::Glyph { code, x, y, scale } => {
                if !self.defined.contains(code) {
                    // Nothing to draw: the font has no outline for it. The dump lists it.
                    let _ = writeln!(out, "<!-- missing glyph U+{code:04X} -->");
                    return;
                }
                if self.app && *scale == 1.0 {
                    let _ = write!(out, "<use href=\"#{}{code:04X}\" x=\"", self.prefix);
                    self.num(out, *x);
                    out.push_str("\" y=\"");
                    self.num(out, *y);
                    out.push('"');
                } else {
                    let _ = write!(
                        out,
                        "<use href=\"#{}{code:04X}\" transform=\"translate(",
                        self.prefix
                    );
                    self.num(out, *x);
                    out.push(' ');
                    self.num(out, *y);
                    out.push(')');
                    if *scale != 1.0 {
                        out.push_str(" scale(");
                        num(out, *scale);
                        out.push(')');
                    }
                    out.push('"');
                }
            }
            Shape::Line {
                x0,
                y0,
                x1,
                y1,
                width,
            } => {
                out.push_str("<path d=\"M");
                self.pt(out, *x0, *y0);
                out.push('L');
                self.pt(out, *x1, *y1);
                if self.app {
                    out.push_str("\" stroke-width=\"");
                } else {
                    out.push_str("\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"");
                }
                self.num(out, *width);
                out.push('"');
            }
            Shape::Polygon { points } => {
                out.push_str("<polygon points=\"");
                for (i, (x, y)) in points.iter().enumerate() {
                    if i > 0 {
                        out.push(' ');
                    }
                    self.num(out, *x);
                    out.push(',');
                    self.num(out, *y);
                }
                out.push('"');
            }
            Shape::Path { cmds } => {
                out.push_str("<path d=\"");
                path_d_with(cmds, out, self.decimals);
                out.push('"');
            }
            Shape::Text {
                text,
                x,
                y,
                size,
                style,
                anchor,
            } => {
                out.push_str("<text x=\"");
                num(out, *x);
                out.push_str("\" y=\"");
                num(out, *y);
                out.push_str("\" font-size=\"");
                num(out, *size);
                out.push_str("\" font-family=\"");
                out.push_str(text::FAMILY);
                out.push_str(", serif\"");
                match style {
                    TextStyle::Regular => {}
                    TextStyle::Italic => out.push_str(" font-style=\"italic\""),
                    TextStyle::Bold => out.push_str(" font-weight=\"bold\""),
                    TextStyle::BoldItalic => out.push_str(" font-weight=\"bold\" font-style=\"italic\""),
                }
                match anchor {
                    TextAnchor::Start => {}
                    TextAnchor::Middle => out.push_str(" text-anchor=\"middle\""),
                    TextAnchor::End => out.push_str(" text-anchor=\"end\""),
                }
                let run = text::run(text, *style);
                if !run.missing.is_empty() {
                    out.push_str(" textLength=\"");
                    num(out, run.width * size);
                    out.push_str("\" lengthAdjust=\"spacing\"");
                }
                if text.starts_with(' ') || text.ends_with(' ') || text.contains("  ") {
                    out.push_str(" xml:space=\"preserve\"");
                }
            }
        }
        self.tags(out, item);
        if let Shape::Text { text, .. } = &item.shape {
            out.push('>');
            escape(out, text, false);
            out.push_str("</text>\n");
        } else {
            out.push_str("/>\n");
        }
    }
}

/// SVG path data of scene path commands with `decimals` decimals. Commands are single
/// letters directly followed by their numbers; numbers are separated by one space.
fn path_d_with(cmds: &[PathCmd], out: &mut String, decimals: u8) {
    let pt = |out: &mut String, x: f32, y: f32| {
        num_with(out, x, decimals);
        out.push(' ');
        num_with(out, y, decimals);
    };
    for c in cmds {
        match *c {
            PathCmd::Move(x, y) => {
                out.push('M');
                pt(out, x, y);
            }
            PathCmd::Line(x, y) => {
                out.push('L');
                pt(out, x, y);
            }
            PathCmd::Cubic(x1, y1, x2, y2, x, y) => {
                out.push('C');
                pt(out, x1, y1);
                out.push(' ');
                pt(out, x2, y2);
                out.push(' ');
                pt(out, x, y);
            }
            PathCmd::Close => out.push('Z'),
        }
    }
}

/// [`path_d_with`] three decimals.
fn path_d(cmds: &[PathCmd], out: &mut String) {
    path_d_with(cmds, out, 3);
}

/// A number with at most three decimals and no trailing zeros (`-0` and non-finite give `0`).
pub(crate) fn num(out: &mut String, v: f32) {
    num_with(out, v, 3);
}

/// A number with at most `decimals` (1 to 3) decimals and no trailing zeros (`-0` and
/// non-finite give `0`).
fn num_with(out: &mut String, v: f32, decimals: u8) {
    let scale: i64 = 10_i64.pow(u32::from(decimals.clamp(1, 3)));
    // Rounding half away from zero on the exact f64 value of the f32 keeps the result
    // identical on every platform.
    let r = (f64::from(v) * scale as f64).round() as i64;
    if r == 0 {
        out.push('0');
        return;
    }
    if r < 0 {
        out.push('-');
    }
    let a = r.unsigned_abs();
    let (int, frac) = (a / scale as u64, a % scale as u64);
    let _ = write!(out, "{int}");
    if frac != 0 {
        let mut digits = format!("{frac:0width$}", width = usize::from(decimals.clamp(1, 3)));
        while digits.ends_with('0') {
            digits.pop();
        }
        out.push('.');
        out.push_str(&digits);
    }
}

/// XML escaping. Characters that XML 1.0 cannot carry are dropped.
fn escape(out: &mut String, s: &str, attribute: bool) {
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if attribute => out.push_str("&quot;"),
            '\t' | '\n' | '\r' if attribute => {
                let _ = write!(out, "&#{};", c as u32);
            }
            '\t' | '\n' | '\r' => out.push(c),
            c if (c as u32) < 0x20 || c == '\u{FFFE}' || c == '\u{FFFF}' => {}
            c => out.push(c),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font::bravura;
    use crate::scene::{Addr, Element, EventPart, HeaderField, NamePart, Page, Role, System, Target};

    fn n(v: f32) -> String {
        let mut s = String::new();
        num(&mut s, v);
        s
    }

    #[test]
    fn numbers_are_short_and_stable() {
        assert_eq!(n(0.0), "0");
        assert_eq!(n(-0.0), "0");
        assert_eq!(n(1.0), "1");
        assert_eq!(n(0.13), "0.13");
        assert_eq!(n(-1.5), "-1.5");
        assert_eq!(n(2.0004), "2");
        assert_eq!(n(2.0006), "2.001");
        assert_eq!(n(-0.0004), "0");
        assert_eq!(n(123.456_79), "123.457");
        assert_eq!(n(0.05), "0.05");
        assert_eq!(n(f32::NAN), "0");
        assert_eq!(n(0.1 + 0.2), "0.3");
    }

    #[test]
    fn escaping() {
        let mut s = String::new();
        escape(&mut s, "a<b>&\"c\"\u{1}\n", false);
        assert_eq!(s, "a&lt;b&gt;&amp;\"c\"\n");
        let mut s = String::new();
        escape(&mut s, "a\"b\n", true);
        assert_eq!(s, "a&quot;b&#10;");
    }

    fn tiny() -> Engraving {
        let item = |shape, role, element, addr| Item {
            shape,
            role,
            element,
            staff: Some(0),
            addr,
        };
        Engraving {
            pages: vec![Page {
                width: 20.0,
                height: 10.0,
                items: vec![Item {
                    shape: Shape::Text {
                        text: "A & B".into(),
                        x: 10.0,
                        y: 1.0,
                        size: 1.5,
                        style: TextStyle::Italic,
                        anchor: TextAnchor::Middle,
                    },
                    role: Role::Title,
                    element: None,
                    staff: None,
                    addr: Addr::of(Target::Header(HeaderField::Title)),
                }],
                systems: vec![System {
                    origin: (2.0, 3.0),
                    first_measure: 0,
                    last_measure: 0,
                    staves: vec![],
                    staff_tops: vec![0.0],
                    measure_x: vec![],
                    items: vec![
                        item(
                            Shape::Line {
                                x0: 0.0,
                                y0: 0.0,
                                x1: 10.0,
                                y1: 0.0,
                                width: 0.13,
                            },
                            Role::StaffLine,
                            None,
                            Addr::derived(Target::Staff { staff: 0, part: NamePart::Whole }),
                        ),
                        item(
                            Shape::Glyph {
                                code: 0xE0A4,
                                x: 3.0,
                                y: 1.0,
                                scale: 1.0,
                            },
                            Role::NoteHead,
                            Some(0),
                            Addr::of(Target::Event { element: 0, part: EventPart::Head(0) }),
                        ),
                        item(
                            Shape::Glyph {
                                code: 0xE0A4,
                                x: 5.0,
                                y: 1.0,
                                scale: 0.75,
                            },
                            Role::NoteHead,
                            None,
                            Addr::NONE,
                        ),
                        item(
                            Shape::Glyph {
                                code: 0xF8FE,
                                x: 7.0,
                                y: 1.0,
                                scale: 1.0,
                            },
                            Role::Other,
                            None,
                            Addr::NONE,
                        ),
                    ],
                }],
            }],
            elements: vec![Element {
                id: "upper.1:0".into(),
                stream: "upper".into(),
                label: 1,
                index: 0,
                onset: None,
            }],
            staff_space_mm: 1.75,
            warnings: Vec::new(),
        }
    }

    #[test]
    fn structure_of_a_tiny_page() {
        let eng = tiny();
        let opts = SvgOptions {
            standalone: true,
            ids: true,
            text: TextMode::Font,
        };
        let svg = page_svg(&eng, 0, bravura(), &opts);
        assert!(svg.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns="));
        assert!(svg.contains("viewBox=\"0 0 20 10\" width=\"35mm\" height=\"17.5mm\""));
        // Each glyph is defined once however often it is used.
        assert_eq!(svg.matches("<path id=\"gE0A4\"").count(), 1);
        assert_eq!(svg.matches("<use href=\"#gE0A4\"").count(), 2);
        assert!(svg.contains("<g class=\"system\" data-system=\"0\" transform=\"translate(2 3)\">"));
        assert!(svg.contains(
            "transform=\"translate(3 1)\" class=\"note_head\" data-role=\"note_head\" data-e=\"upper.1:0\" data-a=\"n:upper.1:0/h0\"/>"
        ));
        assert!(svg.contains("transform=\"translate(5 1) scale(0.75)\" class=\"note_head\" data-role=\"note_head\"/>"));
        assert!(svg.contains(" class=\"staff_line\" data-role=\"staff_line\" data-a=\"s:0\" data-derived=\"1\"/>"));
        assert!(svg.contains("stroke-width=\"0.13\""));
        assert!(svg.contains(
            "font-family=\"TeX Gyre Schola, serif\" font-style=\"italic\" text-anchor=\"middle\" class=\"title\" data-role=\"title\" data-a=\"h:title\">A &amp; B</text>"
        ));
        assert!(svg.contains(" style=\"font-kerning:normal;font-variant-ligatures:none\">"));
        assert!(!svg.contains("textLength"));
        // Outline mode: no <text>, the glyphs of "A&B" (the space draws nothing) as uses.
        let outlines = page_svg(
            &eng,
            0,
            bravura(),
            &SvgOptions {
                text: TextMode::Outlines,
                ..opts
            },
        );
        assert!(!outlines.contains("<text") && !outlines.contains("font-kerning"));
        assert!(
            outlines.contains("<g class=\"title\" data-role=\"title\" data-a=\"h:title\" aria-label=\"A &amp; B\" transform=\"translate(")
        );
        assert_eq!(outlines.matches("<path id=\"ti").count(), 3, "A, & and B");
        assert_eq!(outlines.matches("<use href=\"#ti").count(), 3);
        assert!(svg.contains("<!-- missing glyph U+F8FE -->"));
        // Without ids and standalone, the extras vanish.
        let plain = page_svg(&eng, 0, bravura(), &SvgOptions::default());
        assert!(
            !plain.contains("<?xml") && !plain.contains(" width=\"") && !plain.contains("data-e") && !plain.contains("data-a")
        );
        assert!(!plain.contains("class=\"note_head\""));
        assert_eq!(page_svg(&eng, 0, bravura(), &opts), svg, "deterministic");
        // Another font, other ids: two engravings can share one HTML page.
        let emm = page_svg(&eng, 0, crate::font::emmentaler(), &opts);
        assert_eq!(emm.matches("<path id=\"emmE0A4\"").count(), 1);
        assert_eq!(emm.matches("<use href=\"#emmE0A4\"").count(), 2);
        assert!(!emm.contains("\"#gE0A4\""));
        assert_eq!(page_svg(&eng, 5, bravura(), &opts), "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 0 0\"/>\n");
    }
}
