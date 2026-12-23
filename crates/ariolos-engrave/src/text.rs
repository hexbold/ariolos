//! Text font: TeX Gyre Schola 2.005 (GUST Font License; `fonts/texgyre-schola/README.md`), a
//! Century Schoolbook design, drawn for legibility in school books, which suits the small
//! texts of a score.
//!
//! Every writer measures and draws text through this module, so the layout, the scene dump, the
//! PDF and both SVG modes agree on every width and every glyph position:
//! - A string becomes one glyph per character, found by code point in the face's `cmap`. Its
//!   width is the sum of the glyph advances plus pair kerning from the GPOS `kern` feature
//!   (script `latn`, else `DFLT`; lookups in index order, as HarfBuzz applies them). No
//!   ligatures, no mark positioning, no complex scripts: what a browser draws with
//!   `font-kerning: normal; font-variant-ligatures: none`.
//! - A character the face lacks (Cyrillic, CJK, most symbols) is drawn as the empty `.notdef`
//!   glyph with the face's average character width (OS/2 `xAvgCharWidth`) and listed in
//!   [`Run::missing`], so callers can report it.
//! - Tabs and line breaks count as spaces; other control characters are dropped.
//! - Units: functions on [`TextFont`] and [`Run`] work in em with y UP (the font's own
//!   orientation); the free functions take a size (sp per em) and answer in sp with y DOWN,
//!   like [`crate::scene`].

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use ttf_parser::gpos::{PairAdjustment, PositioningSubtable, ValueRecord};
use ttf_parser::{GlyphId, Tag};

use crate::scene::{PathCmd, Rect, TextAnchor, TextStyle};

const REGULAR_OTF: &[u8] = include_bytes!("../fonts/texgyre-schola/texgyreschola-regular.otf");
const ITALIC_OTF: &[u8] = include_bytes!("../fonts/texgyre-schola/texgyreschola-italic.otf");
const BOLD_OTF: &[u8] = include_bytes!("../fonts/texgyre-schola/texgyreschola-bold.otf");
const BOLD_ITALIC_OTF: &[u8] =
    include_bytes!("../fonts/texgyre-schola/texgyreschola-bolditalic.otf");

/// The family name, as SVG `font-family` and CSS `@font-face` use it.
pub const FAMILY: &str = "TeX Gyre Schola";

/// One of the four faces of the text font.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Face {
    Regular,
    Italic,
    Bold,
    BoldItalic,
}

impl Face {
    pub const ALL: [Face; 4] = [Face::Regular, Face::Italic, Face::Bold, Face::BoldItalic];

    /// The face a scene text style is drawn in.
    pub fn of(style: TextStyle) -> Face {
        match style {
            TextStyle::Regular => Face::Regular,
            TextStyle::Italic => Face::Italic,
            TextStyle::Bold => Face::Bold,
            TextStyle::BoldItalic => Face::BoldItalic,
        }
    }

    /// The unmodified OpenType file.
    pub fn otf(self) -> &'static [u8] {
        match self {
            Face::Regular => REGULAR_OTF,
            Face::Italic => ITALIC_OTF,
            Face::Bold => BOLD_OTF,
            Face::BoldItalic => BOLD_ITALIC_OTF,
        }
    }

    pub fn is_bold(self) -> bool {
        matches!(self, Face::Bold | Face::BoldItalic)
    }

    pub fn is_italic(self) -> bool {
        matches!(self, Face::Italic | Face::BoldItalic)
    }

    /// Position in [`Face::ALL`].
    pub fn index(self) -> usize {
        self as usize
    }

    /// The parsed face (parsed once, on first use).
    pub fn font(self) -> &'static TextFont {
        static FONTS: [OnceLock<TextFont>; 4] = [const { OnceLock::new() }; 4];
        FONTS[self.index()].get_or_init(|| {
            TextFont::parse(self)
                .expect("the embedded TeX Gyre Schola files are valid (checked by text::tests)")
        })
    }
}

/// Face-wide metrics in em, y up (descender negative), from the font's tables.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Metrics {
    /// Ascender and descender of `hhea` (the line box the font declares; Schola's reach the
    /// accented capitals).
    pub ascender: f32,
    pub descender: f32,
    /// Typographic ascender and descender (OS/2).
    pub typo_ascender: f32,
    pub typo_descender: f32,
    /// Height of flat capitals and of the lower-case x (OS/2).
    pub cap_height: f32,
    pub x_height: f32,
    /// Degrees, counter-clockwise from vertical (`post`): negative for an italic leaning right.
    pub italic_angle: f32,
    /// The font's bounding box (`head`): x0, y0, x1, y1.
    pub bbox: [f32; 4],
    /// Width given to a character the face has no glyph for: OS/2 `xAvgCharWidth`.
    pub fallback_advance: f32,
    /// OS/2 weight class (400 regular, 700 bold).
    pub weight: u16,
}

/// A parsed face of the text font.
pub struct TextFont {
    face: Face,
    ttf: ttf_parser::Face<'static>,
    upem: f32,
    /// GPOS lookups of the `kern` feature, in the order they apply.
    kern: Vec<u16>,
    metrics: Metrics,
    postscript_name: String,
    /// Ink boxes per glyph id in font units (y up), filled on demand.
    boxes: Mutex<HashMap<u16, Option<[i16; 4]>>>,
}

impl std::fmt::Debug for TextFont {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TextFont")
            .field("face", &self.face)
            .field("name", &self.postscript_name)
            .finish()
    }
}

/// One glyph of a [`Run`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glyph {
    /// Glyph id in the face; 0 (`.notdef`, empty) for a character the face lacks.
    pub id: u16,
    /// The character it shows (after tabs and line breaks became spaces).
    pub ch: char,
    /// Where the glyph's origin sits, em from the start of the run (kerning included).
    pub x: f32,
    /// The glyph's own advance in em (fallback width for a missing glyph), without kerning.
    pub advance: f32,
}

/// A string laid out in one face, in em.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Run {
    pub glyphs: Vec<Glyph>,
    /// Advance width with kerning.
    pub width: f32,
    /// Characters the face has no glyph for, each once, in order of appearance.
    pub missing: Vec<char>,
}

impl TextFont {
    fn parse(face: Face) -> Option<TextFont> {
        let ttf = ttf_parser::Face::parse(face.otf(), 0).ok()?;
        let upem = f32::from(ttf.units_per_em());
        let em = |v: i16| f32::from(v) / upem;
        let b = ttf.global_bounding_box();
        // OS/2 xAvgCharWidth: an int16 right after the table's version (ttf-parser has no
        // accessor for it).
        let avg = ttf
            .raw_face()
            .table(Tag::from_bytes(b"OS/2"))
            .and_then(|t| t.get(2..4))
            .map(|b| i16::from_be_bytes([b[0], b[1]]))
            .filter(|w| *w > 0)
            .unwrap_or((upem / 2.0) as i16);
        let metrics = Metrics {
            ascender: em(ttf.ascender()),
            descender: em(ttf.descender()),
            typo_ascender: em(ttf.typographic_ascender().unwrap_or(ttf.ascender())),
            typo_descender: em(ttf.typographic_descender().unwrap_or(ttf.descender())),
            cap_height: em(ttf.capital_height().unwrap_or((0.7 * upem) as i16)),
            x_height: em(ttf.x_height().unwrap_or((0.47 * upem) as i16)),
            italic_angle: ttf.italic_angle(),
            bbox: [em(b.x_min), em(b.y_min), em(b.x_max), em(b.y_max)],
            fallback_advance: em(avg),
            weight: ttf.weight().to_number(),
        };
        let postscript_name = ttf
            .names()
            .into_iter()
            .find(|n| n.name_id == ttf_parser::name_id::POST_SCRIPT_NAME && n.is_unicode())
            .and_then(|n| n.to_string())
            .unwrap_or_else(|| format!("TeXGyreSchola-{face:?}"));
        let kern = kern_lookups(&ttf);
        Some(TextFont {
            face,
            ttf,
            upem,
            kern,
            metrics,
            postscript_name,
            boxes: Mutex::new(HashMap::new()),
        })
    }

    pub fn face(&self) -> Face {
        self.face
    }

    pub fn units_per_em(&self) -> f32 {
        self.upem
    }

    pub fn metrics(&self) -> &Metrics {
        &self.metrics
    }

    /// PostScript name from the name table (`TeXGyreSchola-Bold`).
    pub fn postscript_name(&self) -> &str {
        &self.postscript_name
    }

    /// The glyph id of a character, if the face has one.
    pub fn glyph(&self, ch: char) -> Option<u16> {
        self.ttf.glyph_index(ch).map(|g| g.0).filter(|g| *g != 0)
    }

    /// Advance of a glyph in em; the fallback width for `.notdef`.
    pub fn advance(&self, id: u16) -> f32 {
        self.advance_units(id) as f32 / self.upem
    }

    /// Ink box of a glyph in em, y up (x0, y0, x1, y1); `None` for an empty glyph (space).
    pub fn glyph_box(&self, id: u16) -> Option<[f32; 4]> {
        let raw = {
            let mut cache = self.boxes.lock().unwrap_or_else(|e| e.into_inner());
            *cache.entry(id).or_insert_with(|| {
                self.ttf
                    .glyph_bounding_box(GlyphId(id))
                    .map(|r| [r.x_min, r.y_min, r.x_max, r.y_max])
            })
        };
        raw.map(|r| r.map(|v| f32::from(v) / self.upem))
    }

    /// Outline of a glyph in em with y DOWN (scene orientation), origin on the baseline at the
    /// glyph origin. Empty for an empty glyph.
    pub fn glyph_outline(&self, id: u16) -> Vec<PathCmd> {
        let mut b = Builder {
            cmds: Vec::new(),
            scale: 1.0 / self.upem,
            cur: (0.0, 0.0),
        };
        let _ = self.ttf.outline_glyph(GlyphId(id), &mut b);
        b.cmds
    }

    /// Lays out `text` (see the module documentation).
    pub fn run(&self, text: &str) -> Run {
        let mut ids = Vec::with_capacity(text.len());
        let mut chars = Vec::with_capacity(text.len());
        let mut missing = Vec::new();
        for ch in text.chars() {
            let ch = match ch {
                '\t' | '\n' | '\r' => ' ',
                c if c.is_control() => continue,
                c => c,
            };
            let id = self.glyph(ch).unwrap_or_else(|| {
                if !missing.contains(&ch) {
                    missing.push(ch);
                }
                0
            });
            ids.push(id);
            chars.push(ch);
        }
        // Kerning as font-unit adjustments: (advance, x placement) per glyph.
        let mut adj = vec![(0i32, 0i32); ids.len()];
        for &lookup in &self.kern {
            self.apply_pair_lookup(lookup, &ids, &mut adj);
        }
        // Positions add up in font units (integers), so a long string has no rounding drift.
        let mut glyphs = Vec::with_capacity(ids.len());
        let mut pen = 0i64;
        for (i, (&id, &ch)) in ids.iter().zip(&chars).enumerate() {
            let units = self.advance_units(id);
            let x = (pen + i64::from(adj[i].1)) as f32 / self.upem;
            glyphs.push(Glyph {
                id,
                ch,
                x,
                advance: units as f32 / self.upem,
            });
            pen += i64::from(units) + i64::from(adj[i].0);
        }
        Run {
            glyphs,
            width: pen as f32 / self.upem,
            missing,
        }
    }

    /// Advance of a glyph in font units; the fallback width for `.notdef`.
    fn advance_units(&self, id: u16) -> i32 {
        let fallback = (self.metrics.fallback_advance * self.upem).round() as i32;
        if id == 0 {
            return fallback;
        }
        self.ttf
            .glyph_hor_advance(GlyphId(id))
            .map_or(fallback, i32::from)
    }

    /// One GPOS lookup over the glyphs: every pair adjustment subtable, the first one that
    /// matches a pair wins. A pair whose second value record is not empty consumes both glyphs.
    fn apply_pair_lookup(&self, index: u16, ids: &[u16], adj: &mut [(i32, i32)]) {
        let Some(gpos) = self.ttf.tables().gpos else {
            return;
        };
        let Some(lookup) = gpos.lookups.get(index) else {
            return;
        };
        let mut i = 0;
        while i + 1 < ids.len() {
            let (a, b) = (GlyphId(ids[i]), GlyphId(ids[i + 1]));
            let mut step = 1;
            for sub in lookup.subtables.into_iter::<PositioningSubtable>() {
                let PositioningSubtable::Pair(pair) = sub else {
                    continue;
                };
                let found = match pair {
                    PairAdjustment::Format1 { coverage, sets } => coverage
                        .get(a)
                        .and_then(|k| sets.get(k))
                        .and_then(|set| set.get(b)),
                    PairAdjustment::Format2 {
                        coverage,
                        classes,
                        matrix,
                    } => {
                        if coverage.contains(a) {
                            matrix.get((classes.0.get(a), classes.1.get(b)))
                        } else {
                            None
                        }
                    }
                };
                if let Some((v1, v2)) = found {
                    adj[i].0 += i32::from(v1.x_advance);
                    adj[i].1 += i32::from(v1.x_placement);
                    adj[i + 1].0 += i32::from(v2.x_advance);
                    adj[i + 1].1 += i32::from(v2.x_placement);
                    if !is_empty(&v2) {
                        step = 2;
                    }
                    break;
                }
            }
            i += step;
        }
    }
}

fn is_empty(v: &ValueRecord) -> bool {
    v.x_advance == 0 && v.x_placement == 0 && v.y_advance == 0 && v.y_placement == 0
}

/// The lookups of the `kern` feature in the default language of script `latn` (else `DFLT`,
/// else the first script), sorted by index.
fn kern_lookups(ttf: &ttf_parser::Face) -> Vec<u16> {
    let Some(gpos) = ttf.tables().gpos else {
        return Vec::new();
    };
    let script = gpos
        .scripts
        .find(Tag::from_bytes(b"latn"))
        .or_else(|| gpos.scripts.find(Tag::from_bytes(b"DFLT")))
        .or_else(|| gpos.scripts.get(0));
    let Some(lang) = script.and_then(|s| s.default_language) else {
        return Vec::new();
    };
    let kern = Tag::from_bytes(b"kern");
    let mut out: Vec<u16> = lang
        .feature_indices
        .into_iter()
        .filter_map(|fi| gpos.features.get(fi))
        .filter(|f| f.tag == kern)
        .flat_map(|f| f.lookup_indices.into_iter())
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// Outline builder: font units to em with y flipped.
struct Builder {
    cmds: Vec<PathCmd>,
    scale: f32,
    cur: (f32, f32),
}

impl Builder {
    fn pt(&self, x: f32, y: f32) -> (f32, f32) {
        (x * self.scale, -y * self.scale)
    }
}

impl ttf_parser::OutlineBuilder for Builder {
    fn move_to(&mut self, x: f32, y: f32) {
        let p = self.pt(x, y);
        self.cmds.push(PathCmd::Move(p.0, p.1));
        self.cur = p;
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let p = self.pt(x, y);
        self.cmds.push(PathCmd::Line(p.0, p.1));
        self.cur = p;
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let q = self.pt(x1, y1);
        let p = self.pt(x, y);
        let c = self.cur;
        let c1 = (c.0 + 2.0 / 3.0 * (q.0 - c.0), c.1 + 2.0 / 3.0 * (q.1 - c.1));
        let c2 = (p.0 + 2.0 / 3.0 * (q.0 - p.0), p.1 + 2.0 / 3.0 * (q.1 - p.1));
        self.cmds
            .push(PathCmd::Cubic(c1.0, c1.1, c2.0, c2.1, p.0, p.1));
        self.cur = p;
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let a = self.pt(x1, y1);
        let b = self.pt(x2, y2);
        let p = self.pt(x, y);
        self.cmds.push(PathCmd::Cubic(a.0, a.1, b.0, b.1, p.0, p.1));
        self.cur = p;
    }

    fn close(&mut self) {
        self.cmds.push(PathCmd::Close);
    }
}

// ---- sp-level functions, as the layout and the writers use them

/// `text` laid out in the face of `style`, in em.
pub fn run(text: &str, style: TextStyle) -> Run {
    Face::of(style).font().run(text)
}

/// Width of `text` in sp at `size` (sp per em): advances plus kerning.
pub fn measure(text: &str, size: f32, style: TextStyle) -> f32 {
    run(text, style).width * size
}

/// The words of `text` between its spaces, as byte ranges.
pub fn words(text: &str) -> Vec<(usize, usize)> {
    let mut words: Vec<(usize, usize)> = Vec::new();
    let mut start = None;
    for (i, c) in text.char_indices() {
        match (c == ' ', start) {
            (true, Some(a)) => {
                words.push((a, i));
                start = None;
            }
            (false, None) => start = Some(i),
            _ => {}
        }
    }
    if let Some(a) = start {
        words.push((a, text.len()));
    }
    words
}

/// Breaks `n` words into as few lines as `room` allows, as even in width as that number allows
/// (the narrowest width at which as many lines still hold the words), so no line is left with
/// one short word: the first and last word of each line. `width(a, b)` is the width of a line
/// from word `a` to word `b`; a word wider than `room` takes a line of its own.
pub fn even_lines(n: usize, width: impl Fn(usize, usize) -> f32, room: f32) -> Vec<(usize, usize)> {
    let lines_at = |w: f32| -> Vec<(usize, usize)> {
        let mut lines = Vec::new();
        let mut k = 0;
        while k < n {
            let mut end = k;
            while end + 1 < n && width(k, end + 1) <= w {
                end += 1;
            }
            lines.push((k, end));
            k = end + 1;
        }
        lines
    };
    let count = lines_at(room).len();
    let widest = (0..n).map(|k| width(k, k)).fold(0.0, f32::max);
    let (mut lo, mut hi) = (widest.min(room), room);
    for _ in 0..24 {
        let mid = 0.5 * (lo + hi);
        if lines_at(mid).len() <= count {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    lines_at(hi)
}

/// The face metrics of `style`, in em.
pub fn metrics(style: TextStyle) -> &'static Metrics {
    Face::of(style).font().metrics()
}

/// Characters of `text` the face of `style` cannot show.
pub fn missing(text: &str, style: TextStyle) -> Vec<char> {
    run(text, style).missing
}

/// Where a text item's run starts, for its anchor point `x` and its width.
pub fn start_x(x: f32, width: f32, anchor: TextAnchor) -> f32 {
    match anchor {
        TextAnchor::Start => x,
        TextAnchor::Middle => x - width / 2.0,
        TextAnchor::End => x - width,
    }
}

/// Extents of a string at a size, sp.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Extent {
    /// Advance width with kerning.
    pub width: f32,
    /// Ink above and below the baseline (both >= 0; zero for a string without ink).
    pub ascent: f32,
    pub descent: f32,
    /// Ink box relative to the start of the run on the baseline, y down; `None` without ink.
    pub ink: Option<Rect>,
}

/// Extents of `text` at `size` in the face of `style`.
pub fn extent(text: &str, size: f32, style: TextStyle) -> Extent {
    let font = Face::of(style).font();
    let r = font.run(text);
    let mut ink: Option<Rect> = None;
    for g in &r.glyphs {
        if let Some([x0, y0, x1, y1]) = font.glyph_box(g.id) {
            let b = Rect::new((g.x + x0) * size, -y1 * size, (g.x + x1) * size, -y0 * size);
            ink = Some(ink.map_or(b, |i| i.union(&b)));
        }
    }
    Extent {
        width: r.width * size,
        ascent: ink.map_or(0.0, |b| (-b.y0).max(0.0)),
        descent: ink.map_or(0.0, |b| b.y1.max(0.0)),
        ink,
    }
}

/// The box of a [`crate::scene::Shape::Text`] in its own coordinates (y down): horizontally its
/// advance, from the anchored start to start + width (where the layout aligns text; ink sticks
/// out of it by a few thousandths of an em at most, e.g. an italic f), vertically the ink of
/// its glyphs relative to the baseline `y`. A string without ink (spaces) is a line on the
/// baseline.
pub fn bounds(text: &str, x: f32, y: f32, size: f32, style: TextStyle, anchor: TextAnchor) -> Rect {
    let e = extent(text, size, style);
    let x0 = start_x(x, e.width, anchor);
    match e.ink {
        Some(ink) => Rect::new(x0, y + ink.y0, x0 + e.width, y + ink.y1),
        None => Rect::new(x0, y, x0 + e.width, y),
    }
}

/// The glyphs of a text item as one filled path in its own coordinates (sp, y down), placed
/// exactly as the PDF and the SVG place them.
pub fn outline(
    text: &str,
    x: f32,
    y: f32,
    size: f32,
    style: TextStyle,
    anchor: TextAnchor,
) -> Vec<PathCmd> {
    let font = Face::of(style).font();
    let r = font.run(text);
    let x0 = start_x(x, r.width * size, anchor);
    let mut out = Vec::new();
    for g in &r.glyphs {
        let gx = x0 + g.x * size;
        out.extend(crate::font::transform_path(
            &font.glyph_outline(g.id),
            size,
            size,
            gx,
            y,
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_faces_parse_with_their_names_and_kerning() {
        let names: Vec<&str> = Face::ALL
            .iter()
            .map(|f| f.font().postscript_name())
            .collect();
        assert_eq!(
            names,
            [
                "TeXGyreSchola-Regular",
                "TeXGyreSchola-Italic",
                "TeXGyreSchola-Bold",
                "TeXGyreSchola-BoldItalic"
            ]
        );
        for f in Face::ALL {
            let font = f.font();
            assert_eq!(font.units_per_em(), 1000.0);
            assert!(!font.kern.is_empty(), "{f:?} has a kern feature");
            let m = font.metrics();
            assert!((m.cap_height - 0.722).abs() < 1e-6, "{m:?}");
            assert!((m.fallback_advance - 0.543).abs() < 0.05, "{m:?}");
        }
        assert!(Face::Italic.font().metrics().italic_angle < 0.0);
    }

    #[test]
    fn kerning_narrows_av() {
        let f = Face::Regular.font();
        let plain = f.advance(f.glyph('A').unwrap()) + f.advance(f.glyph('V').unwrap());
        let r = f.run("AV");
        assert!(r.width < plain - 0.05, "{} vs {plain}", r.width);
        assert_eq!(r.glyphs.len(), 2);
        assert_eq!(r.glyphs[0].x, 0.0);
    }

    #[test]
    fn missing_characters_are_reported_and_take_room() {
        let f = Face::Regular.font();
        let r = f.run("a\u{416}b\u{416}\t");
        assert_eq!(r.missing, vec!['\u{416}']);
        assert_eq!(r.glyphs[1].id, 0);
        assert_eq!(r.glyphs[4].ch, ' ');
        assert!((r.glyphs[1].advance - f.metrics().fallback_advance).abs() < 1e-6);
        assert!(f.run("\u{1}").glyphs.is_empty());
    }

    #[test]
    fn bounds_follow_anchor_and_ink() {
        let s = TextStyle::Bold;
        let w = measure("Hg", 2.0, s);
        let b = bounds("Hg", 10.0, 5.0, 2.0, s, TextAnchor::Middle);
        assert!(
            (b.x0 - (10.0 - w / 2.0)).abs() < 0.05 && (b.x1 - (10.0 + w / 2.0)).abs() < 0.05,
            "{b:?} {w}"
        );
        // H reaches the cap height above the baseline, g descends below it.
        assert!((b.y0 - (5.0 - 2.0 * 0.722)).abs() < 0.03, "{b:?}");
        assert!(b.y1 > 5.0 + 0.3, "{b:?}");
        let sp = bounds("  ", 0.0, 5.0, 2.0, s, TextAnchor::Start);
        assert_eq!((sp.y0, sp.y1), (5.0, 5.0));
        assert!(sp.x1 > 0.5);
    }

    #[test]
    fn outline_matches_bounds() {
        let p = outline(
            "Short Title",
            3.0,
            7.0,
            3.49,
            TextStyle::Bold,
            TextAnchor::Start,
        );
        let pb = crate::font::path_bounds(&p).unwrap();
        let b = bounds(
            "Short Title",
            3.0,
            7.0,
            3.49,
            TextStyle::Bold,
            TextAnchor::Start,
        );
        assert!(
            (pb.y0 - b.y0).abs() < 0.01 && (pb.y1 - b.y1).abs() < 0.01,
            "{pb:?} {b:?}"
        );
        assert!(pb.x1 <= b.x1 + 0.02 && pb.x0 >= b.x0 - 0.02, "{pb:?} {b:?}");
    }
}
