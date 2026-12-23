//! PDF output of an engraving: one PDF page per scene page.
//!
//! - Page size is the scene page size times [`Engraving::staff_space_mm`]; 1 mm = 72/25.4 pt.
//! - The content stream starts with one transform that makes the page coordinates the scene's:
//!   staff spaces, y down. Everything after that is written in scene coordinates.
//! - Each glyph used is one Form XObject (a filled outline from [`Font::outline`], the same
//!   geometry as the SVG `<defs>`), drawn with a translate-and-scale per instance.
//! - Text is set in the text font ([`crate::text`], TeX Gyre Schola): each face used is embedded
//!   once as a subset (`subsetter`), written as a Type0 font with Identity-H encoding over a CID
//!   font with the CFF outlines (`CIDFontType0C`, CID = glyph id in the subset), widths (`W`)
//!   from the font's advances and a ToUnicode CMap, so text can be searched and copied. Glyph
//!   positions are [`crate::text::Run`]'s: kerning goes into `TJ` adjustments, so the PDF puts
//!   every glyph where the SVG and the layout put it. A text item with characters the font lacks
//!   carries its string as `/ActualText` (those characters draw as the empty `.notdef`). The
//!   subset's name tag is a hash of its glyphs, so equal input gives equal bytes.
//! - No stream compression and no date, so the output is deterministic.

use std::collections::{BTreeMap, BTreeSet};

use pdf_writer::types::{CidFontType, FontFlags, LineCapStyle, SystemInfo, UnicodeCmap};
use pdf_writer::{Content, Name, Pdf, Rect as PdfRect, Ref, Str, TextStr};
use subsetter::GlyphRemapper;

use crate::font::{path_bounds, Font};
use crate::scene::{Engraving, Item, PathCmd, Shape, TextStyle};
use crate::text::{self, Face};

const PT_PER_MM: f32 = 72.0 / 25.4;

/// The whole engraving as a PDF file.
pub fn to_pdf(eng: &Engraving, font: &Font) -> Vec<u8> {
    let mm = if eng.staff_space_mm > 0.0 {
        eng.staff_space_mm
    } else {
        1.0
    };
    let k = mm * PT_PER_MM; // points per staff space

    let mut next = 1;
    let mut alloc = || {
        let r = Ref::new(next);
        next += 1;
        r
    };
    let catalog_id = alloc();
    let pages_id = alloc();
    let info_id = alloc();

    let mut pdf = Pdf::new();
    pdf.catalog(catalog_id).pages(pages_id);
    pdf.document_info(info_id)
        .producer(TextStr("ariolos-engrave"));

    // The text faces used anywhere, each embedded once as a subset of the glyphs used.
    let mut glyphs: BTreeMap<Face, BTreeMap<u16, char>> = BTreeMap::new();
    for p in &eng.pages {
        for item in p
            .items
            .iter()
            .chain(p.systems.iter().flat_map(|s| s.items.iter()))
        {
            if let Shape::Text { text, style, .. } = &item.shape {
                let face = Face::of(*style);
                let used = glyphs.entry(face).or_default();
                for g in face.font().run(text).glyphs {
                    used.entry(g.id).or_insert(g.ch);
                }
            }
        }
    }
    let mut faces: [Option<TextFace>; 4] = Default::default();
    for (face, used) in &glyphs {
        faces[face.index()] = embed_face(&mut pdf, &mut alloc, *face, used);
    }

    // One form per glyph used anywhere, in code point order.
    let mut codes = BTreeSet::new();
    for p in &eng.pages {
        for item in p
            .items
            .iter()
            .chain(p.systems.iter().flat_map(|s| s.items.iter()))
        {
            if let Shape::Glyph { code, .. } = item.shape {
                codes.insert(code);
            }
        }
    }
    let mut forms: BTreeMap<u32, (Ref, String)> = BTreeMap::new();
    for &code in &codes {
        let outline = font.outline(code);
        let Some(bounds) = path_bounds(&outline) else {
            continue;
        };
        let mut c = Content::new();
        path_ops(&mut c, &outline);
        c.fill_nonzero();
        let bytes = c.finish();
        let id = alloc();
        // A little margin so that no anti-aliased edge is clipped by the box.
        let m = 0.1;
        pdf.form_xobject(id, bytes.as_slice()).bbox(PdfRect::new(
            r3(bounds.x0 - m),
            r3(bounds.y0 - m),
            r3(bounds.x1 + m),
            r3(bounds.y1 + m),
        ));
        forms.insert(code, (id, format!("G{code:04X}")));
    }

    let mut page_ids = Vec::new();
    for page in &eng.pages {
        let page_id = alloc();
        let content_id = alloc();
        page_ids.push(page_id);
        let (w_pt, h_pt) = (page.width * k, page.height * k);

        let mut c = Content::new();
        // Page coordinates are staff spaces with y down: scale, flip, move the origin to the top.
        c.transform([k, 0.0, 0.0, -k, 0.0, h_pt]);
        c.set_line_cap(LineCapStyle::ButtCap);
        let mut used_forms = BTreeSet::new();
        let mut used_fonts = [false; 4];
        let mut ctx = Ctx {
            forms: &forms,
            used_forms: &mut used_forms,
            faces: &faces,
            used_fonts: &mut used_fonts,
        };
        for item in &page.items {
            draw(&mut c, item, &mut ctx);
        }
        for sys in &page.systems {
            c.save_state();
            c.transform([1.0, 0.0, 0.0, 1.0, r3(sys.origin.0), r3(sys.origin.1)]);
            for item in &sys.items {
                draw(&mut c, item, &mut ctx);
            }
            c.restore_state();
        }
        let content = c.finish();
        pdf.stream(content_id, content.as_slice());

        let mut p = pdf.page(page_id);
        p.parent(pages_id)
            .media_box(PdfRect::new(0.0, 0.0, r3(w_pt), r3(h_pt)))
            .contents(content_id);
        let mut res = p.resources();
        if !used_forms.is_empty() {
            let mut xo = res.x_objects();
            for code in &used_forms {
                let (id, name) = &forms[code];
                xo.pair(Name(name.as_bytes()), *id);
            }
        }
        if used_fonts.iter().any(|u| *u) {
            let mut fonts = res.fonts();
            for (i, used) in used_fonts.iter().enumerate() {
                if let (true, Some(f)) = (*used, &faces[i]) {
                    fonts.pair(Name(FONT_NAMES[i].as_bytes()), f.id);
                }
            }
        }
    }

    pdf.pages(pages_id)
        .kids(page_ids.iter().copied())
        .count(page_ids.len() as i32);
    pdf.finish()
}

/// Page resource names of the text faces, in [`Face::ALL`] order.
const FONT_NAMES: [&str; 4] = ["T1", "T2", "T3", "T4"];

/// The CID system of the embedded text fonts: CIDs are glyph ids of the subset.
const IDENTITY: SystemInfo = SystemInfo {
    registry: Str(b"Adobe"),
    ordering: Str(b"Identity"),
    supplement: 0,
};

/// An embedded text face: its Type0 font and the glyph ids of its subset.
struct TextFace {
    id: Ref,
    remap: GlyphRemapper,
}

/// Embeds the glyphs `used` of `face` (glyph id -> the character it shows) as a subset: a
/// Type0 font over a CIDFontType0 with the subset's CFF, widths and a ToUnicode CMap. `None`
/// when the font cannot be subset (then its text is drawn as outlines).
fn embed_face(
    pdf: &mut Pdf,
    alloc: &mut impl FnMut() -> Ref,
    face: Face,
    used: &BTreeMap<u16, char>,
) -> Option<TextFace> {
    let font = face.font();
    let mut remap = GlyphRemapper::new();
    for &gid in used.keys() {
        remap.remap(gid);
    }
    let subset = subsetter::subset(face.otf(), 0, &remap).ok()?;
    let cff = ttf_parser::RawFace::parse(&subset, 0)
        .ok()?
        .table(ttf_parser::Tag::from_bytes(b"CFF "))?
        .to_vec();

    let (type0, cid, descriptor, file, cmap) = (alloc(), alloc(), alloc(), alloc(), alloc());
    let base = format!("{}+{}", subset_tag(face, used), font.postscript_name());
    let base = Name(base.as_bytes());
    pdf.type0_font(type0)
        .base_font(base)
        .encoding_predefined(Name(b"Identity-H"))
        .descendant_font(cid)
        .to_unicode(cmap);
    // Widths in glyph space (1000 per em), CID order = the subset's glyph order.
    let thousand = |em: f32| r3(em * 1000.0);
    let widths: Vec<f32> = remap
        .remapped_gids()
        .map(|gid| thousand(font.advance(gid)))
        .collect();
    let mut c = pdf.cid_font(cid);
    c.subtype(CidFontType::Type0)
        .base_font(base)
        .system_info(IDENTITY)
        .font_descriptor(descriptor)
        .default_width(0.0);
    c.widths().consecutive(0, widths);
    drop(c);

    let m = font.metrics();
    let mut flags = FontFlags::SERIF | FontFlags::NON_SYMBOLIC;
    if face.is_italic() {
        flags |= FontFlags::ITALIC;
    }
    pdf.font_descriptor(descriptor)
        .name(base)
        .flags(flags)
        .bbox(PdfRect::new(
            thousand(m.bbox[0]),
            thousand(m.bbox[1]),
            thousand(m.bbox[2]),
            thousand(m.bbox[3]),
        ))
        .italic_angle(r3(m.italic_angle))
        .ascent(thousand(m.ascender))
        .descent(thousand(m.descender))
        .cap_height(thousand(m.cap_height))
        .x_height(thousand(m.x_height))
        // Readers use StemV only to substitute a font that is not embedded; the usual estimate
        // from the weight class.
        .stem_v(r3(10.0 + 0.244 * (f32::from(m.weight) - 50.0)))
        .font_file3(file);
    pdf.stream(file, &cff)
        .pair(Name(b"Subtype"), Name(b"CIDFontType0C"));

    let mut uni = UnicodeCmap::new(Name(b"Custom"), IDENTITY);
    for (&gid, &ch) in used {
        // `.notdef` stands for every missing character; those items carry /ActualText.
        if gid != 0 {
            if let Some(new) = remap.get(gid) {
                uni.pair(new, ch);
            }
        }
    }
    pdf.cmap(cmap, &uni.finish())
        .name(Name(b"Custom"))
        .system_info(IDENTITY);
    Some(TextFace { id: type0, remap })
}

/// The six capitals before a subset's font name: a hash of the face and its glyphs, so equal
/// documents get equal names and different subsets different ones.
fn subset_tag(face: Face, used: &BTreeMap<u16, char>) -> String {
    // FNV-1a, 64 bit.
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in std::iter::once(face.index() as u16)
        .chain(used.keys().copied())
        .flat_map(u16::to_be_bytes)
    {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    (0..6)
        .map(|i| char::from(b'A' + ((h >> (i * 10)) % 26) as u8))
        .collect()
}

struct Ctx<'a> {
    forms: &'a BTreeMap<u32, (Ref, String)>,
    used_forms: &'a mut BTreeSet<u32>,
    faces: &'a [Option<TextFace>; 4],
    used_fonts: &'a mut [bool; 4],
}

/// One piece of a `TJ` array.
enum Tj {
    Show(Vec<u8>),
    Adjust(f32),
}

fn draw(c: &mut Content, item: &Item, ctx: &mut Ctx) {
    match &item.shape {
        Shape::Glyph { code, x, y, scale } => {
            let Some((_, name)) = ctx.forms.get(code) else {
                return;
            };
            ctx.used_forms.insert(*code);
            c.save_state();
            c.transform([r3(*scale), 0.0, 0.0, r3(*scale), r3(*x), r3(*y)]);
            c.x_object(Name(name.as_bytes()));
            c.restore_state();
        }
        Shape::Line {
            x0,
            y0,
            x1,
            y1,
            width,
        } => {
            c.set_line_width(r3(*width));
            c.move_to(r3(*x0), r3(*y0));
            c.line_to(r3(*x1), r3(*y1));
            c.stroke();
        }
        Shape::Polygon { points } => {
            let mut it = points.iter();
            let Some((x, y)) = it.next() else { return };
            c.move_to(r3(*x), r3(*y));
            for (x, y) in it {
                c.line_to(r3(*x), r3(*y));
            }
            c.close_path();
            c.fill_nonzero();
        }
        Shape::Path { cmds } => {
            path_ops(c, cmds);
            c.fill_nonzero();
        }
        Shape::Text {
            text,
            x,
            y,
            size,
            style,
            anchor,
        } => {
            let face = Face::of(*style);
            let Some(tf) = &ctx.faces[face.index()] else {
                // The face could not be embedded: its glyphs as filled outlines.
                path_ops(c, &text::outline(text, *x, *y, *size, *style, *anchor));
                c.fill_nonzero();
                return;
            };
            let run = face.font().run(text);
            if run.glyphs.is_empty() {
                return;
            }
            ctx.used_fonts[face.index()] = true;
            // Glyphs in runs of CIDs, with an adjustment wherever a glyph does not sit at the
            // end of the previous one's width (kerning); thousandths of an em, positive = left.
            let mut parts = Vec::new();
            let mut cids = Vec::new();
            let mut pen = 0.0f32;
            for g in &run.glyphs {
                let d = g.x - pen;
                if d.abs() > 1e-5 {
                    if !cids.is_empty() {
                        parts.push(Tj::Show(std::mem::take(&mut cids)));
                    }
                    parts.push(Tj::Adjust(r3(-d * 1000.0)));
                }
                let cid = tf.remap.get(g.id).unwrap_or(0);
                cids.extend(cid.to_be_bytes());
                pen = g.x + g.advance;
            }
            if !cids.is_empty() {
                parts.push(Tj::Show(cids));
            }
            let x0 = text::start_x(*x, run.width * size, *anchor);
            let actual = !run.missing.is_empty();
            if actual {
                c.begin_marked_content_with_properties(Name(b"Span"))
                    .properties()
                    .actual_text(TextStr(text));
            }
            c.begin_text();
            c.set_font(Name(FONT_NAMES[face.index()].as_bytes()), r3(*size));
            // The page transform flips y, so flip the text back upright.
            c.set_text_matrix([1.0, 0.0, 0.0, -1.0, r3(x0), r3(*y)]);
            {
                let mut tj = c.show_positioned();
                let mut items = tj.items();
                for p in &parts {
                    match p {
                        Tj::Show(b) => items.show(Str(b)),
                        Tj::Adjust(a) => items.adjust(*a),
                    };
                }
            }
            c.end_text();
            if actual {
                c.end_marked_content();
            }
        }
    }
}

fn path_ops(c: &mut Content, cmds: &[PathCmd]) {
    for cmd in cmds {
        match *cmd {
            PathCmd::Move(x, y) => c.move_to(r3(x), r3(y)),
            PathCmd::Line(x, y) => c.line_to(r3(x), r3(y)),
            PathCmd::Cubic(x1, y1, x2, y2, x, y) => {
                c.cubic_to(r3(x1), r3(y1), r3(x2), r3(y2), r3(x), r3(y))
            }
            PathCmd::Close => c.close_path(),
        };
    }
}

/// Round to three decimals (and -0 to 0), so numbers print short and equal on every platform.
fn r3(v: f32) -> f32 {
    let r = (f64::from(v) * 1000.0).round() / 1000.0;
    if r == 0.0 {
        0.0
    } else {
        r as f32
    }
}

/// Width of `text` in em in the text font ([`text::measure`] at size 1). Kept for the layout,
/// which measures through it.
pub(crate) fn text_width_em(text: &str, style: TextStyle) -> f32 {
    text::measure(text, 1.0, style)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font::bravura;
    use crate::scene::{Page, Role, System, TextAnchor};

    #[test]
    fn widths_are_the_text_fonts() {
        // TeX Gyre Schola Regular: 'A' 722, 'V' 722, kerned by -100 as a pair (GPOS).
        assert_eq!(text_width_em("A", TextStyle::Regular), 0.722);
        assert!((text_width_em("AV", TextStyle::Regular) - 1.344).abs() < 1e-6);
    }

    #[test]
    fn subset_tags_are_stable_capitals() {
        let used: BTreeMap<u16, char> = [(36, 'A'), (68, 'a')].into_iter().collect();
        let t = subset_tag(Face::Bold, &used);
        assert_eq!(t.len(), 6);
        assert!(t.bytes().all(|b| b.is_ascii_uppercase()));
        assert_eq!(t, subset_tag(Face::Bold, &used));
        assert_ne!(t, subset_tag(Face::Regular, &used));
    }

    #[test]
    fn rounding() {
        assert_eq!(r3(0.13), 0.13);
        assert_eq!(r3(-0.0001), 0.0);
        assert!(r3(-0.0001).is_sign_positive());
        assert_eq!(r3(1.23456), 1.235);
    }

    #[test]
    fn two_pages_two_systems() {
        let it = |shape| Item {
            shape,
            role: Role::Other,
            element: None,
            staff: None,
            addr: Default::default(),
        };
        let page = |n: u32| Page {
            width: 40.0,
            height: 20.0,
            items: vec![it(Shape::Text {
                text: format!("p{n}"),
                x: 20.0,
                y: 2.0,
                size: 1.5,
                style: TextStyle::Bold,
                anchor: TextAnchor::Middle,
            })],
            systems: vec![System {
                origin: (3.0, 8.0),
                first_measure: 0,
                last_measure: 0,
                staves: vec![],
                staff_tops: vec![0.0],
                measure_x: vec![],
                items: vec![
                    it(Shape::Glyph {
                        code: 0xE0A4,
                        x: 2.0,
                        y: 2.0,
                        scale: 1.0,
                    }),
                    it(Shape::Line {
                        x0: 0.0,
                        y0: 0.0,
                        x1: 30.0,
                        y1: 0.0,
                        width: 0.13,
                    }),
                ],
            }],
        };
        let eng = Engraving {
            pages: vec![page(1), page(2)],
            elements: vec![],
            staff_space_mm: 2.0,
            warnings: Vec::new(),
        };
        let pdf = to_pdf(&eng, bravura());
        assert!(pdf.starts_with(b"%PDF-"));
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.trim_end().ends_with("%%EOF"));
        // One /Pages node and two /Page leaves.
        assert_eq!(text.matches("/Type /Page").count(), 3);
        assert!(text.contains("/Count 2"));
        // 40 sp * 2 mm = 80 mm = 226.772 pt.
        assert!(text.contains("226.772"), "{text}");
        assert_eq!(to_pdf(&eng, bravura()), pdf, "deterministic");
    }
}
