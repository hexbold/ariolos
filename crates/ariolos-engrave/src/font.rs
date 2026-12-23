//! Music font: SMuFL glyph outlines, boxes, anchors and engraving defaults.
//!
//! One [`Font`] is an OpenType file plus the SMuFL metadata JSON of the same release. Everything
//! it returns is in staff spaces (sp) with y DOWN, like [`crate::scene`]. SMuFL's own numbers
//! are y up; the conversion happens once, here. 1 sp = `units_per_em / 4` (SMuFL: one em is
//! four staff spaces) unless the metadata says otherwise (`ariolos.unitsPerStaffSpace`).
//!
//! Metadata keys are glyph names. Only names listed in [`smufl::GLYPHS`] (or given as `U+XXXX`
//! keys) are kept, under their code point. A glyph outside that list still has an outline and
//! an advance from the OpenType file, but no anchors.
//!
//! Two fonts ship ([`MusicFont`]):
//! - Bravura (SIL OFL 1.1), a SMuFL font: glyphs are found by code point.
//! - Emmentaler, LilyPond's font (SIL OFL 1.1), which has no SMuFL code points. Its metadata
//!   (`fonts/emmentaler/emmentaler-20.json`, made by `make_metadata.py` there) maps every SMuFL
//!   name to Emmentaler glyphs by glyph NAME (`ariolos.glyphs`), already moved to SMuFL's
//!   registration; a glyph can be several parts (dynamics such as "mf", "Ped.", octave clefs)
//!   or drawn polygons (tremolo strokes, multi-measure rest bars). The font's own code points
//!   are never used (its private use area is LilyPond's, not SMuFL's). The few SMuFL glyphs it
//!   lacks are drawn from Bravura ([`Font::fallback_glyphs`]). Its brace comes in 576 sizes in
//!   a second file; [`Font::brace_glyph`] picks the size for a group's height.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::OnceLock;

use serde::Deserialize;
use serde_json::Value;

use crate::scene::{PathCmd, Rect};
use crate::{smufl, Error};

const BRAVURA_OTF: &[u8] = include_bytes!("../fonts/bravura/Bravura.otf");
const BRAVURA_JSON: &str = include_str!("../fonts/bravura/Bravura.json");
const EMMENTALER_OTF: &[u8] = include_bytes!("../fonts/emmentaler/emmentaler-20.otf");
const EMMENTALER_BRACE_OTF: &[u8] = include_bytes!("../fonts/emmentaler/emmentaler-brace.otf");
const EMMENTALER_JSON: &str = include_str!("../fonts/emmentaler/emmentaler-20.json");

/// The shipped music font (Bravura, SIL OFL 1.1), parsed once.
pub fn bravura() -> &'static Font {
    static BRAVURA: OnceLock<Font> = OnceLock::new();
    BRAVURA.get_or_init(|| {
        Font::build(vec![Cow::Borrowed(BRAVURA_OTF)], BRAVURA_JSON, None)
            .expect("the embedded Bravura files are valid (checked by font::tests)")
    })
}

/// LilyPond's music font Emmentaler (design size 20, SIL OFL 1.1) with its brace font, parsed
/// once; glyphs it lacks come from [`bravura`].
pub fn emmentaler() -> &'static Font {
    static EMMENTALER: OnceLock<Font> = OnceLock::new();
    EMMENTALER.get_or_init(|| {
        let mut f = Font::build(
            vec![Cow::Borrowed(EMMENTALER_OTF), Cow::Borrowed(EMMENTALER_BRACE_OTF)],
            EMMENTALER_JSON,
            Some(bravura()),
        )
        .expect("the embedded Emmentaler files are valid (checked by font::tests)");
        f.svg_prefix = "emm";
        f
    })
}

/// The music fonts that ship with the engraver.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MusicFont {
    /// Bravura 1.482 (Steinberg), the SMuFL reference font.
    Bravura,
    /// Emmentaler 2.26.0, LilyPond's font, mapped to SMuFL; the default.
    #[default]
    Emmentaler,
}

impl MusicFont {
    pub const ALL: [MusicFont; 2] = [MusicFont::Bravura, MusicFont::Emmentaler];

    pub fn font(self) -> &'static Font {
        match self {
            MusicFont::Bravura => bravura(),
            MusicFont::Emmentaler => emmentaler(),
        }
    }

    /// Lower-case name, as the command line takes it.
    pub fn name(self) -> &'static str {
        match self {
            MusicFont::Bravura => "bravura",
            MusicFont::Emmentaler => "emmentaler",
        }
    }

    /// The font of a name ([`MusicFont::name`], any case).
    pub fn from_name(name: &str) -> Option<MusicFont> {
        MusicFont::ALL.into_iter().find(|f| f.name().eq_ignore_ascii_case(name))
    }
}

/// The parsed font of a choice; the same as [`MusicFont::font`].
pub fn music_font(choice: MusicFont) -> &'static Font {
    choice.font()
}

/// A SMuFL anchor name: a named point of a glyph, or for [`Anchor::NominalWidth`] a width.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Anchor {
    /// Bottom right corner of an up-stem rectangle on a notehead.
    StemUpSE,
    /// Top left corner of a down-stem rectangle on a notehead.
    StemDownNW,
    /// On flags: where the NW corner of an up-stem meets the flag.
    StemUpNW,
    /// On flags: where the SW corner of a down-stem meets the flag.
    StemDownSW,
    /// The four corner notches of the glyph box (inner corner of the cut rectangle), used to
    /// tuck accidentals under each other.
    CutOutNE,
    CutOutSE,
    CutOutSW,
    CutOutNW,
    /// Angled stems joining a notehead on the wrong side of a stem (seconds in chords).
    SplitStemUpSE,
    SplitStemUpSW,
    SplitStemDownNE,
    SplitStemDownNW,
    /// Point to centre on a note or stem (dynamics).
    OpticalCenter,
    /// Slash of an unbeamed grace note, relative to the flag.
    GraceNoteSlashSW,
    GraceNoteSlashNE,
    GraceNoteSlashNW,
    GraceNoteSlashSE,
    /// Offset at which a tiling glyph (trill, arpeggio wiggle) repeats.
    RepeatOffset,
    /// Left edge of a notehead with a non-zero left side bearing (breve).
    NoteheadOrigin,
    /// Where numerals sit on clefs with a ligated number.
    NumeralTop,
    NumeralBottom,
    /// Width to use for leger lines; a bare number in the metadata, returned as `(width, 0.0)`.
    NominalWidth,
}

impl Anchor {
    pub const ALL: [Anchor; 22] = [
        Anchor::StemUpSE,
        Anchor::StemDownNW,
        Anchor::StemUpNW,
        Anchor::StemDownSW,
        Anchor::CutOutNE,
        Anchor::CutOutSE,
        Anchor::CutOutSW,
        Anchor::CutOutNW,
        Anchor::SplitStemUpSE,
        Anchor::SplitStemUpSW,
        Anchor::SplitStemDownNE,
        Anchor::SplitStemDownNW,
        Anchor::OpticalCenter,
        Anchor::GraceNoteSlashSW,
        Anchor::GraceNoteSlashNE,
        Anchor::GraceNoteSlashNW,
        Anchor::GraceNoteSlashSE,
        Anchor::RepeatOffset,
        Anchor::NoteheadOrigin,
        Anchor::NumeralTop,
        Anchor::NumeralBottom,
        Anchor::NominalWidth,
    ];

    /// The name as it appears in the metadata JSON.
    pub fn name(self) -> &'static str {
        match self {
            Anchor::StemUpSE => "stemUpSE",
            Anchor::StemDownNW => "stemDownNW",
            Anchor::StemUpNW => "stemUpNW",
            Anchor::StemDownSW => "stemDownSW",
            Anchor::CutOutNE => "cutOutNE",
            Anchor::CutOutSE => "cutOutSE",
            Anchor::CutOutSW => "cutOutSW",
            Anchor::CutOutNW => "cutOutNW",
            Anchor::SplitStemUpSE => "splitStemUpSE",
            Anchor::SplitStemUpSW => "splitStemUpSW",
            Anchor::SplitStemDownNE => "splitStemDownNE",
            Anchor::SplitStemDownNW => "splitStemDownNW",
            Anchor::OpticalCenter => "opticalCenter",
            Anchor::GraceNoteSlashSW => "graceNoteSlashSW",
            Anchor::GraceNoteSlashNE => "graceNoteSlashNE",
            Anchor::GraceNoteSlashNW => "graceNoteSlashNW",
            Anchor::GraceNoteSlashSE => "graceNoteSlashSE",
            Anchor::RepeatOffset => "repeatOffset",
            Anchor::NoteheadOrigin => "noteheadOrigin",
            Anchor::NumeralTop => "numeralTop",
            Anchor::NumeralBottom => "numeralBottom",
            Anchor::NominalWidth => "nominalWidth",
        }
    }

    pub fn from_name(name: &str) -> Option<Anchor> {
        Anchor::ALL.iter().copied().find(|a| a.name() == name)
    }
}

/// Defines [`EngravingDefaults`]. The fallback is Bravura's value: SMuFL names the fields and
/// says each font recommends its own numbers, but it gives no numbers itself (checked in the
/// spec's "engravingDefaults" section), and Bravura is the reference font.
macro_rules! engraving_defaults {
    ($($(#[$doc:meta])* $field:ident: $key:literal = $default:literal,)*) => {
        /// SMuFL `engravingDefaults`: thicknesses and distances of everything that is drawn as a
        /// primitive instead of a glyph, in sp. A field the font leaves out has Bravura's value.
        #[derive(Debug, Clone, PartialEq)]
        pub struct EngravingDefaults {
            $($(#[$doc])* pub $field: f32,)*
            /// Text fonts that go with this music font, best first (CSS family names).
            pub text_font_family: Vec<String>,
        }

        impl Default for EngravingDefaults {
            fn default() -> Self {
                EngravingDefaults {
                    $($field: $default,)*
                    text_font_family: vec!["serif".to_string()],
                }
            }
        }

        impl EngravingDefaults {
            fn from_json(v: &Value) -> Self {
                let mut d = EngravingDefaults::default();
                $(if let Some(x) = v.get($key).and_then(Value::as_f64) {
                    d.$field = x as f32;
                })*
                if let Some(list) = v.get("textFontFamily").and_then(Value::as_array) {
                    let names: Vec<String> =
                        list.iter().filter_map(|s| s.as_str().map(str::to_string)).collect();
                    if !names.is_empty() {
                        d.text_font_family = names;
                    }
                }
                d
            }
        }
    };
}

engraving_defaults! {
    /// Thickness of each staff line.
    staff_line_thickness: "staffLineThickness" = 0.13,
    stem_thickness: "stemThickness" = 0.12,
    beam_thickness: "beamThickness" = 0.5,
    /// Distance between the inner edge of the primary beam and the outer edge of the next one.
    beam_spacing: "beamSpacing" = 0.25,
    leger_line_thickness: "legerLineThickness" = 0.16,
    /// How far a leger line extends past each side of a notehead (scales with the notehead).
    leger_line_extension: "legerLineExtension" = 0.4,
    slur_endpoint_thickness: "slurEndpointThickness" = 0.1,
    slur_midpoint_thickness: "slurMidpointThickness" = 0.22,
    tie_endpoint_thickness: "tieEndpointThickness" = 0.1,
    tie_midpoint_thickness: "tieMidpointThickness" = 0.22,
    thin_barline_thickness: "thinBarlineThickness" = 0.16,
    thick_barline_thickness: "thickBarlineThickness" = 0.5,
    dashed_barline_thickness: "dashedBarlineThickness" = 0.16,
    dashed_barline_dash_length: "dashedBarlineDashLength" = 0.5,
    dashed_barline_gap_length: "dashedBarlineGapLength" = 0.25,
    /// Gap between two thin bar lines, edge to edge.
    barline_separation: "barlineSeparation" = 0.4,
    /// Gap between a thin and a thick bar line, edge to edge.
    thin_thick_barline_separation: "thinThickBarlineSeparation" = 0.4,
    /// Gap between the repeat dots and the inner bar line.
    repeat_barline_dot_separation: "repeatBarlineDotSeparation" = 0.16,
    bracket_thickness: "bracketThickness" = 0.5,
    sub_bracket_thickness: "subBracketThickness" = 0.16,
    hairpin_thickness: "hairpinThickness" = 0.16,
    octave_line_thickness: "octaveLineThickness" = 0.16,
    pedal_line_thickness: "pedalLineThickness" = 0.16,
    repeat_ending_line_thickness: "repeatEndingLineThickness" = 0.16,
    arrow_shaft_thickness: "arrowShaftThickness" = 0.16,
    lyric_line_thickness: "lyricLineThickness" = 0.16,
    text_enclosure_thickness: "textEnclosureThickness" = 0.16,
    tuplet_bracket_thickness: "tupletBracketThickness" = 0.16,
    /// Thickness of the horizontal bar of a multi-measure rest.
    h_bar_thickness: "hBarThickness" = 1.0,
}

#[derive(Deserialize)]
struct Metadata {
    #[serde(rename = "fontName")]
    font_name: String,
    #[serde(rename = "fontVersion")]
    font_version: Value,
    #[serde(rename = "engravingDefaults", default)]
    engraving_defaults: Value,
    #[serde(rename = "glyphBBoxes", default)]
    glyph_bboxes: HashMap<String, BBoxJson>,
    #[serde(rename = "glyphAdvanceWidths", default)]
    glyph_advance_widths: HashMap<String, f32>,
    #[serde(rename = "glyphsWithAnchors", default)]
    glyphs_with_anchors: HashMap<String, HashMap<String, Value>>,
    /// The `ariolos` extension for fonts without SMuFL code points (see the module comment).
    #[serde(default)]
    ariolos: Option<Extension>,
}

#[derive(Deserialize)]
struct BBoxJson {
    #[serde(rename = "bBoxSW")]
    sw: [f32; 2],
    #[serde(rename = "bBoxNE")]
    ne: [f32; 2],
}

#[derive(Deserialize)]
struct Extension {
    #[serde(rename = "unitsPerStaffSpace")]
    units_per_staff_space: Option<f32>,
    /// File names of the faces, in the order the parts' `face` counts them.
    #[serde(default)]
    faces: Vec<String>,
    #[serde(default)]
    glyphs: HashMap<String, Vec<PartJson>>,
    /// SMuFL names drawn from the fallback font.
    #[serde(default)]
    fallback: Vec<String>,
    /// Brace sizes as (`U+XXXXX` key, height in sp).
    #[serde(default)]
    braces: Vec<(String, f32)>,
    /// The font's kerning of pairs of glyphs as (first, second, sp), by SMuFL name: the pairs of
    /// dynamic letters, which a dynamic drawn letter by letter needs.
    #[serde(default)]
    kerning: Vec<(String, String, f32)>,
}

/// One piece of a mapped glyph: exactly one of `glyph`, `fallback` or `polygon`; offsets in
/// sp, y up.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PartJson {
    glyph: Option<String>,
    #[serde(default)]
    face: usize,
    fallback: Option<String>,
    polygon: Option<Vec<[f32; 2]>>,
    #[serde(default)]
    dx: f32,
    #[serde(default)]
    dy: f32,
    scale: Option<f32>,
}

/// A resolved [`PartJson`], y down.
#[derive(Debug, Clone)]
enum Part {
    Glyph { face: usize, gid: ttf_parser::GlyphId, dx: f32, dy: f32, scale: f32 },
    Fallback { code: u32, dx: f32, dy: f32, scale: f32 },
    Path(Vec<PathCmd>),
}

/// Where a code point's drawing comes from.
enum Source<'a> {
    /// The font's own character map (SMuFL fonts).
    Cmap,
    /// Parts of the font's own glyphs ([`Extension::glyphs`]).
    Parts(&'a [Part]),
    Fallback(&'static Font),
    Missing,
}

/// A music font with its SMuFL metadata.
pub struct Font {
    /// The OpenType files; index 0 is the main one.
    faces: Vec<Cow<'static, [u8]>>,
    name: String,
    version: String,
    /// Font units per staff space.
    unit: f32,
    defaults: EngravingDefaults,
    bboxes: HashMap<u32, Rect>,
    advances: HashMap<u32, f32>,
    anchors: HashMap<(u32, Anchor), (f32, f32)>,
    /// For a font mapped by glyph name: code point -> parts. `None`: glyphs by code point.
    mapped: Option<HashMap<u32, Vec<Part>>>,
    /// Draws what this font lacks.
    fallback: Option<&'static Font>,
    /// Code points the metadata says come from the fallback font, sorted.
    fallback_codes: Vec<u32>,
    /// Brace sizes as (height in sp, code point), lowest first.
    braces: Vec<(f32, u32)>,
    /// The metadata's kerning of pairs ([`Extension::kerning`]); `None` when it has none.
    kerning: Option<HashMap<(u32, u32), f32>>,
    /// Prefix of the glyph ids in SVG `<defs>`, so that two fonts on one HTML page do not
    /// share ids.
    svg_prefix: &'static str,
    /// The outlines asked for so far ([`Font::shared_outline`]).
    outlines: std::sync::Mutex<HashMap<u32, std::sync::Arc<[PathCmd]>>>,
}

impl std::fmt::Debug for Font {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Font({} {})", self.name, self.version)
    }
}

/// `U+E0A4` (or `U+F0012`) as a code point.
fn parse_code(key: &str) -> Option<u32> {
    u32::from_str_radix(key.strip_prefix("U+")?, 16).ok()
}

impl Font {
    /// Load an OpenType (CFF or TrueType) font and the metadata JSON that belongs to it.
    pub fn from_bytes(otf: &[u8], metadata_json: &str) -> Result<Font, Error> {
        Font::build(vec![Cow::Owned(otf.to_vec())], metadata_json, None)
    }

    /// Load a font made of several OpenType files (metadata with `ariolos.faces`, in that
    /// order), drawing the glyphs it lacks from `fallback`.
    pub fn from_faces(faces: Vec<Vec<u8>>, metadata_json: &str, fallback: Option<&'static Font>) -> Result<Font, Error> {
        Font::build(faces.into_iter().map(Cow::Owned).collect(), metadata_json, fallback)
    }

    fn build(faces: Vec<Cow<'static, [u8]>>, metadata_json: &str, fallback: Option<&'static Font>) -> Result<Font, Error> {
        let Some(first) = faces.first() else {
            return Err(Error::new("font.otf", "no font file given"));
        };
        let face = ttf_parser::Face::parse(first, 0)
            .map_err(|e| Error::new("font.otf", format!("the font file cannot be read: {e}")))?;
        let upm = f32::from(face.units_per_em());
        if upm <= 0.0 {
            return Err(Error::new("font.otf", "the font has no units per em"));
        }
        let meta: Metadata = serde_json::from_str(metadata_json).map_err(|e| {
            Error::new(
                "font.metadata",
                format!("the metadata is not valid SMuFL JSON: {e}"),
            )
        })?;

        let version = match &meta.font_version {
            Value::Number(n) => n.to_string(),
            Value::String(s) => s.clone(),
            _ => {
                return Err(Error::new(
                    "font.metadata",
                    "fontVersion is neither a number nor a string",
                ))
            }
        };

        let by_name: HashMap<&str, u32> = smufl::GLYPHS.iter().copied().collect();
        let code_of = |key: &str| -> Option<u32> {
            if let Some(&c) = by_name.get(key) {
                return Some(c);
            }
            // SMuFL also allows a code point as the key.
            parse_code(key)
        };

        let mut bboxes = HashMap::new();
        for (key, b) in &meta.glyph_bboxes {
            if let Some(code) = code_of(key) {
                // SMuFL y is up: the top edge is the NE y.
                bboxes.insert(code, Rect::new(b.sw[0], -b.ne[1], b.ne[0], -b.sw[1]));
            }
        }
        let mut advances = HashMap::new();
        for (key, &w) in &meta.glyph_advance_widths {
            if let Some(code) = code_of(key) {
                advances.insert(code, w);
            }
        }
        let mut anchors = HashMap::new();
        for (key, map) in &meta.glyphs_with_anchors {
            let Some(code) = code_of(key) else { continue };
            for (aname, value) in map {
                let Some(anchor) = Anchor::from_name(aname) else {
                    continue;
                };
                let point = match value {
                    Value::Array(a) if a.len() == 2 => match (a[0].as_f64(), a[1].as_f64()) {
                        (Some(x), Some(y)) => (x as f32, -(y as f32)),
                        _ => continue,
                    },
                    Value::Number(n) => (n.as_f64().unwrap_or(0.0) as f32, 0.0),
                    _ => continue,
                };
                anchors.insert((code, anchor), point);
            }
        }

        let mut unit = upm / 4.0;
        let mut mapped = None;
        let mut fallback_codes = Vec::new();
        let mut braces = Vec::new();
        let mut kerning = None;
        if let Some(ext) = &meta.ariolos {
            if let Some(u) = ext.units_per_staff_space {
                if u.is_nan() || u <= 0.0 {
                    return Err(Error::new("font.metadata", "unitsPerStaffSpace must be positive"));
                }
                unit = u;
            }
            if ext.faces.len() > faces.len() {
                return Err(Error::new(
                    "font.faces",
                    format!("the metadata needs {} font files ({}), {} given", ext.faces.len(), ext.faces.join(", "), faces.len()),
                ));
            }
            let parsed: Vec<ttf_parser::Face> = faces
                .iter()
                .enumerate()
                .map(|(i, d)| {
                    ttf_parser::Face::parse(d, 0)
                        .map_err(|e| Error::new("font.otf", format!("font file {i} cannot be read: {e}")))
                })
                .collect::<Result<_, _>>()?;
            let mut map = HashMap::new();
            for (key, parts) in &ext.glyphs {
                let Some(code) = code_of(key) else { continue };
                let mut out = Vec::with_capacity(parts.len());
                for p in parts {
                    out.push(resolve_part(p, &parsed, fallback).map_err(|m| Error::new("font.glyph", m).at(key.clone()))?);
                }
                map.insert(code, out);
            }
            for name in &ext.fallback {
                let Some(code) = code_of(name) else { continue };
                if fallback.is_none() {
                    return Err(Error::new("font.glyph", "the metadata lists fallback glyphs but no fallback font is given").at(name.clone()));
                }
                fallback_codes.push(code);
            }
            fallback_codes.sort_unstable();
            for (key, h) in &ext.braces {
                let code = parse_code(key)
                    .filter(|c| map.contains_key(c))
                    .ok_or_else(|| Error::new("font.glyph", "a brace size without a glyph").at(key.clone()))?;
                braces.push((*h, code));
            }
            braces.sort_by(|a, b| a.0.total_cmp(&b.0));
            if !ext.glyphs.is_empty() {
                mapped = Some(map);
            }
            if !ext.kerning.is_empty() {
                let mut pairs = HashMap::new();
                for (a, b, k) in &ext.kerning {
                    let (Some(x), Some(y)) = (code_of(a), code_of(b)) else {
                        return Err(Error::new("font.metadata", "a kerning pair of glyphs the engraver does not know").at(format!("{a} {b}")));
                    };
                    pairs.insert((x, y), *k);
                }
                kerning = Some(pairs);
            }
        }

        Ok(Font {
            faces,
            name: meta.font_name,
            version,
            unit,
            defaults: EngravingDefaults::from_json(&meta.engraving_defaults),
            bboxes,
            advances,
            anchors,
            mapped,
            fallback,
            fallback_codes,
            braces,
            kerning,
            svg_prefix: "g",
            outlines: Default::default(),
        })
    }

    /// `fontName` of the metadata.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// `fontVersion` of the metadata, e.g. `"1.482"`.
    pub fn version(&self) -> &str {
        &self.version
    }

    /// Version string of the main OpenType file (name ID 5 without the word "Version"), e.g.
    /// `"1.482"`. A font file and metadata from different releases give different numbers.
    pub fn otf_version(&self) -> Option<String> {
        let face = ttf_parser::Face::parse(&self.faces[0], 0).ok()?;
        let raw = face
            .names()
            .into_iter()
            .filter(|n| n.name_id == ttf_parser::name_id::VERSION)
            .find_map(|n| n.to_string())?;
        let rest = raw
            .trim()
            .strip_prefix("Version")
            .unwrap_or(raw.trim())
            .trim();
        let end = rest
            .find(|c: char| c == ';' || c.is_whitespace())
            .unwrap_or(rest.len());
        Some(rest[..end].to_string())
    }

    /// Whether the metadata and the font file are the same release (compared as numbers when
    /// both parse as numbers, so `1.45` equals `1.450`).
    pub fn versions_match(&self) -> bool {
        let Some(otf) = self.otf_version() else {
            return false;
        };
        match (otf.parse::<f64>(), self.version.parse::<f64>()) {
            (Ok(a), Ok(b)) => a == b,
            _ => otf == self.version,
        }
    }

    pub fn defaults(&self) -> &EngravingDefaults {
        &self.defaults
    }

    /// Font units per em of the OpenType file.
    pub fn units_per_em(&self) -> f32 {
        ttf_parser::Face::parse(&self.faces[0], 0).map_or(self.unit * 4.0, |f| f32::from(f.units_per_em()))
    }

    /// Font units per staff space.
    pub fn units_per_staff_space(&self) -> f32 {
        self.unit
    }

    /// Prefix of glyph ids in SVG (`g` for Bravura: `gE0A4`).
    pub fn svg_prefix(&self) -> &str {
        self.svg_prefix
    }

    fn source(&self, code: u32) -> Source<'_> {
        match &self.mapped {
            Some(map) => match map.get(&code) {
                Some(parts) => Source::Parts(parts),
                None => match self.fallback {
                    Some(f) => Source::Fallback(f),
                    None => Source::Missing,
                },
            },
            None => Source::Cmap,
        }
    }

    /// Whether the font draws this glyph, itself or through its fallback font.
    pub fn has_glyph(&self, code: u32) -> bool {
        match self.source(code) {
            Source::Parts(_) => true,
            Source::Fallback(f) => f.has_glyph(code),
            Source::Missing => false,
            Source::Cmap => {
                let Ok(face) = ttf_parser::Face::parse(&self.faces[0], 0) else {
                    return false;
                };
                char::from_u32(code).and_then(|c| face.glyph_index(c)).is_some()
            }
        }
    }

    /// The font's kerning of glyph `a` followed by `b`, in sp: `Some` (0 for a pair it does not
    /// kern) when the metadata gives the font's kerning (Emmentaler's, from its own tables),
    /// `None` when it gives none (Bravura, whose pairs are set as its combined glyphs show).
    pub fn kerning(&self, a: u32, b: u32) -> Option<f32> {
        self.kerning.as_ref().map(|k| k.get(&(a, b)).copied().unwrap_or(0.0))
    }

    /// Whether this glyph is drawn by the fallback font (Bravura for Emmentaler).
    pub fn is_fallback(&self, code: u32) -> bool {
        matches!(self.source(code), Source::Fallback(_))
    }

    /// The code points the metadata says this font lacks, drawn by the fallback font.
    pub fn fallback_glyphs(&self) -> &[u32] {
        &self.fallback_codes
    }

    /// The font that draws what this one lacks.
    pub fn fallback(&self) -> Option<&'static Font> {
        self.fallback
    }

    /// The font's own glyph names a code point is drawn from, in drawing order (`noteheads.s2`
    /// for `noteheadBlack` in Emmentaler). Empty for fallback glyphs and drawn parts.
    pub fn glyph_names(&self, code: u32) -> Vec<String> {
        let mut out = Vec::new();
        match self.source(code) {
            Source::Parts(parts) => {
                for p in parts {
                    if let Part::Glyph { face, gid, .. } = p {
                        if let Ok(f) = ttf_parser::Face::parse(&self.faces[*face], 0) {
                            if let Some(n) = f.glyph_name(*gid) {
                                out.push(n.to_string());
                            }
                        }
                    }
                }
            }
            Source::Cmap => {
                if let Ok(f) = ttf_parser::Face::parse(&self.faces[0], 0) {
                    if let Some(n) = char::from_u32(code).and_then(|c| f.glyph_index(c)).and_then(|g| f.glyph_name(g)) {
                        out.push(n.to_string());
                    }
                }
            }
            Source::Fallback(_) | Source::Missing => {}
        }
        out
    }

    /// The brace glyph whose natural height is closest to `height` sp (a group's extent);
    /// draw it scaled by `height / its height`, which stays near 1. A font with one brace (Bravura)
    /// always gives [`smufl::BRACE`], which is stretched.
    pub fn brace_glyph(&self, height: f32) -> u32 {
        self.braces
            .iter()
            .min_by(|a, b| (a.0 - height).abs().total_cmp(&(b.0 - height).abs()))
            .map_or(smufl::BRACE, |&(_, code)| code)
    }

    /// All brace sizes as (height in sp, code point), lowest first; empty for a font with one
    /// brace glyph.
    pub fn brace_sizes(&self) -> &[(f32, u32)] {
        &self.braces
    }

    /// Box from the metadata only (`glyphBBoxes`; for a fallback glyph the fallback font's),
    /// relative to the glyph origin, y down.
    pub fn metadata_bbox(&self, code: u32) -> Option<Rect> {
        if let Some(r) = self.bboxes.get(&code) {
            return Some(*r);
        }
        match self.source(code) {
            Source::Fallback(f) => f.metadata_bbox(code),
            _ => None,
        }
    }

    /// Glyph box relative to its origin, y down: the metadata box, or when the metadata has
    /// none, the exact bounds of the outline. `None` when the font has no such glyph.
    pub fn bbox(&self, code: u32) -> Option<Rect> {
        if let Some(r) = self.bboxes.get(&code) {
            return Some(*r);
        }
        match self.source(code) {
            Source::Fallback(f) => f.bbox(code),
            _ => path_bounds(&self.outline(code)),
        }
    }

    /// Advance width in sp: the metadata value, or the font's own; 0 for a missing glyph.
    pub fn advance(&self, code: u32) -> f32 {
        if let Some(&w) = self.advances.get(&code) {
            return w;
        }
        match self.source(code) {
            Source::Fallback(f) => f.advance(code),
            Source::Missing => 0.0,
            // A mapped glyph without a metadata advance: the right edge of its ink.
            Source::Parts(_) => path_bounds(&self.outline(code)).map_or(0.0, |b| b.x1),
            Source::Cmap => {
                let Ok(face) = ttf_parser::Face::parse(&self.faces[0], 0) else {
                    return 0.0;
                };
                char::from_u32(code)
                    .and_then(|c| face.glyph_index(c))
                    .and_then(|g| face.glyph_hor_advance(g))
                    .map_or(0.0, |a| f32::from(a) / self.unit)
            }
        }
    }

    /// A named point of the glyph relative to its origin, y down.
    pub fn anchor(&self, code: u32, anchor: Anchor) -> Option<(f32, f32)> {
        if let Some(p) = self.anchors.get(&(code, anchor)) {
            return Some(*p);
        }
        match self.source(code) {
            Source::Fallback(f) => f.anchor(code, anchor),
            _ => None,
        }
    }

    /// [`Font::outline`], read from the font file once.
    pub fn shared_outline(&self, code: u32) -> std::sync::Arc<[PathCmd]> {
        let mut outlines = self.outlines.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        outlines.entry(code).or_insert_with(|| self.outline(code).into()).clone()
    }

    /// Outline of a glyph in sp, y down, relative to its origin. Quadratic curves of TrueType
    /// fonts become cubics. Empty when the font has no such glyph or an empty one.
    pub fn outline(&self, code: u32) -> Vec<PathCmd> {
        match self.source(code) {
            Source::Cmap => {
                let Ok(face) = ttf_parser::Face::parse(&self.faces[0], 0) else {
                    return Vec::new();
                };
                let Some(gid) = char::from_u32(code).and_then(|c| face.glyph_index(c)) else {
                    return Vec::new();
                };
                let mut b = Builder::new(self.unit, 1.0, 0.0, 0.0);
                face.outline_glyph(gid, &mut b);
                b.cmds
            }
            Source::Parts(parts) => {
                let mut cmds = Vec::new();
                for p in parts {
                    match p {
                        Part::Glyph { face, gid, dx, dy, scale } => {
                            let Some(data) = self.faces.get(*face) else { continue };
                            let Ok(f) = ttf_parser::Face::parse(data, 0) else { continue };
                            let mut b = Builder::new(self.unit, *scale, *dx, *dy);
                            f.outline_glyph(*gid, &mut b);
                            cmds.extend(b.cmds);
                        }
                        Part::Fallback { code, dx, dy, scale } => {
                            if let Some(f) = self.fallback {
                                cmds.extend(transform_path(&f.outline(*code), *scale, *scale, *dx, *dy));
                            }
                        }
                        Part::Path(path) => cmds.extend_from_slice(path),
                    }
                }
                cmds
            }
            Source::Fallback(f) => f.outline(code),
            Source::Missing => Vec::new(),
        }
    }
}

/// Resolves a part of a mapped glyph: glyph names to glyph ids, offsets to y down.
fn resolve_part(p: &PartJson, faces: &[ttf_parser::Face], fallback: Option<&'static Font>) -> Result<Part, String> {
    let scale = p.scale.unwrap_or(1.0);
    let (dx, dy) = (p.dx, -p.dy);
    match (&p.glyph, &p.fallback, &p.polygon) {
        (Some(name), None, None) => {
            let face = faces.get(p.face).ok_or_else(|| format!("no font file {} for {name}", p.face))?;
            let gid = face.glyph_index_by_name(name).ok_or_else(|| format!("the font has no glyph {name}"))?;
            Ok(Part::Glyph { face: p.face, gid, dx, dy, scale })
        }
        (None, Some(key), None) => {
            let code = parse_code(key).ok_or_else(|| format!("fallback {key} is not a U+XXXX code"))?;
            let f = fallback.ok_or_else(|| format!("fallback {key} without a fallback font"))?;
            if f.outline(code).is_empty() {
                return Err(format!("the fallback font has no {key}"));
            }
            Ok(Part::Fallback { code, dx, dy, scale })
        }
        (None, None, Some(points)) => {
            let mut cmds = Vec::with_capacity(points.len() + 1);
            for (i, [x, y]) in points.iter().enumerate() {
                let (x, y) = (x * scale + dx, -y * scale + dy);
                cmds.push(if i == 0 { PathCmd::Move(x, y) } else { PathCmd::Line(x, y) });
            }
            cmds.push(PathCmd::Close);
            Ok(Part::Path(cmds))
        }
        _ => Err("a part needs exactly one of glyph, fallback or polygon".into()),
    }
}

/// Converts ttf-parser's callbacks (font units, y up) to scene path commands (sp, y down),
/// scaled by `scale` and moved by (`dx`, `dy`) sp.
struct Builder {
    cmds: Vec<PathCmd>,
    unit: f32,
    scale: f32,
    dx: f32,
    dy: f32,
    cur: (f32, f32),
}

impl Builder {
    fn new(unit: f32, scale: f32, dx: f32, dy: f32) -> Builder {
        Builder { cmds: Vec::new(), unit, scale, dx, dy, cur: (0.0, 0.0) }
    }

    fn pt(&self, x: f32, y: f32) -> (f32, f32) {
        let k = self.scale / self.unit;
        (x * k + self.dx, -y * k + self.dy)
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
        // Exact degree elevation: the cubic's controls lie 2/3 of the way from each end to the
        // quad's control point.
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


/// A path scaled by (`sx`, `sy`) about the origin, then moved by (`dx`, `dy`). A [`Shape::Glyph`]
/// scales evenly only; a brace, which is one outline stretched to the height of its group,
/// becomes a [`Shape::Path`] built with this.
///
/// [`Shape::Glyph`]: crate::scene::Shape::Glyph
/// [`Shape::Path`]: crate::scene::Shape::Path
pub fn transform_path(cmds: &[PathCmd], sx: f32, sy: f32, dx: f32, dy: f32) -> Vec<PathCmd> {
    let p = |x: f32, y: f32| (x * sx + dx, y * sy + dy);
    cmds.iter()
        .map(|c| match *c {
            PathCmd::Move(x, y) => {
                let (x, y) = p(x, y);
                PathCmd::Move(x, y)
            }
            PathCmd::Line(x, y) => {
                let (x, y) = p(x, y);
                PathCmd::Line(x, y)
            }
            PathCmd::Cubic(x1, y1, x2, y2, x, y) => {
                let (x1, y1) = p(x1, y1);
                let (x2, y2) = p(x2, y2);
                let (x, y) = p(x, y);
                PathCmd::Cubic(x1, y1, x2, y2, x, y)
            }
            PathCmd::Close => PathCmd::Close,
        })
        .collect()
}

/// Exact bounding box of a path, including the extrema of cubic curves (not their control
/// points). `None` for a path without points.
pub fn path_bounds(cmds: &[PathCmd]) -> Option<Rect> {
    let mut bounds: Option<[f64; 4]> = None;
    let mut add = |x: f64, y: f64| match &mut bounds {
        Some(b) => {
            b[0] = b[0].min(x);
            b[1] = b[1].min(y);
            b[2] = b[2].max(x);
            b[3] = b[3].max(y);
        }
        None => bounds = Some([x, y, x, y]),
    };
    let mut cur = (0.0f64, 0.0f64);
    let mut start = cur;
    for c in cmds {
        match *c {
            PathCmd::Move(x, y) => {
                cur = (f64::from(x), f64::from(y));
                start = cur;
                add(cur.0, cur.1);
            }
            PathCmd::Line(x, y) => {
                add(cur.0, cur.1);
                cur = (f64::from(x), f64::from(y));
                add(cur.0, cur.1);
            }
            PathCmd::Cubic(x1, y1, x2, y2, x, y) => {
                add(cur.0, cur.1);
                let p = [
                    cur,
                    (f64::from(x1), f64::from(y1)),
                    (f64::from(x2), f64::from(y2)),
                    (f64::from(x), f64::from(y)),
                ];
                add(p[3].0, p[3].1);
                let tx = cubic_extrema(p[0].0, p[1].0, p[2].0, p[3].0);
                let ty = cubic_extrema(p[0].1, p[1].1, p[2].1, p[3].1);
                for t in tx.into_iter().chain(ty).flatten() {
                    let (px, py) = cubic_at(&p, t);
                    add(px, py);
                }
                cur = p[3];
            }
            PathCmd::Close => cur = start,
        }
    }
    bounds.map(|b| Rect {
        x0: b[0] as f32,
        y0: b[1] as f32,
        x1: b[2] as f32,
        y1: b[3] as f32,
    })
}

fn cubic_at(p: &[(f64, f64); 4], t: f64) -> (f64, f64) {
    let u = 1.0 - t;
    let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
    (
        a * p[0].0 + b * p[1].0 + c * p[2].0 + d * p[3].0,
        a * p[0].1 + b * p[1].1 + c * p[2].1 + d * p[3].1,
    )
}

/// Parameters t in (0, 1) where one coordinate of a cubic Bezier has a zero derivative.
fn cubic_extrema(p0: f64, p1: f64, p2: f64, p3: f64) -> [Option<f64>; 2] {
    // B'(t) / 3 = a t^2 + b t + c
    let a = -p0 + 3.0 * p1 - 3.0 * p2 + p3;
    let b = 2.0 * (p0 - 2.0 * p1 + p2);
    let c = p1 - p0;
    let inside = |t: f64| (t > 0.0 && t < 1.0).then_some(t);
    if a.abs() < 1e-12 {
        if b.abs() < 1e-12 {
            return [None, None];
        }
        return [inside(-c / b), None];
    }
    let disc = b * b - 4.0 * a * c;
    if disc < 0.0 {
        return [None, None];
    }
    let s = disc.sqrt();
    [inside((-b + s) / (2.0 * a)), inside((-b - s) / (2.0 * a))]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::smufl::*;

    fn close(a: f32, b: f32, tol: f32) -> bool {
        (a - b).abs() <= tol
    }

    #[test]
    fn font_and_metadata_are_the_same_release() {
        let f = bravura();
        assert_eq!(f.name(), "Bravura");
        assert_eq!(f.version(), "1.482");
        assert_eq!(f.otf_version().as_deref(), Some("1.482"));
        assert!(f.versions_match());
        assert_eq!(f.units_per_em(), 1000.0);
    }

    #[test]
    fn mismatched_release_is_detected() {
        let json = BRAVURA_JSON.replacen("\"fontVersion\": 1.482", "\"fontVersion\": 1.12", 1);
        assert!(json.contains("\"fontVersion\": 1.12"));
        let f = Font::from_bytes(BRAVURA_OTF, &json).unwrap();
        assert_eq!(f.version(), "1.12");
        assert!(!f.versions_match());
    }

    #[test]
    fn every_glyph_exists_and_its_outline_fills_the_metadata_box() {
        let f = bravura();
        for &(name, code) in smufl::GLYPHS {
            let meta = f
                .metadata_bbox(code)
                .unwrap_or_else(|| panic!("{name} U+{code:04X}: no glyphBBoxes entry"));
            let outline = f.outline(code);
            assert!(
                !outline.is_empty(),
                "{name} U+{code:04X}: the font has no outline"
            );
            let got = path_bounds(&outline).unwrap();
            for (what, a, b) in [
                ("left", got.x0, meta.x0),
                ("top", got.y0, meta.y0),
                ("right", got.x1, meta.x1),
                ("bottom", got.y1, meta.y1),
            ] {
                assert!(
                    close(a, b, 0.02),
                    "{name} U+{code:04X}: outline {what} {a} vs metadata {b}"
                );
            }
        }
    }

    #[test]
    fn notehead_numbers_are_y_down() {
        let f = bravura();
        // Bravura.json: noteheadBlack bBoxSW [0, -0.5], bBoxNE [1.18, 0.5]; stemUpSE [1.18, 0.168].
        let r = f.bbox(NOTEHEAD_BLACK).unwrap();
        assert_eq!((r.x0, r.y0, r.x1, r.y1), (0.0, -0.5, 1.18, 0.5));
        let (x, y) = f.anchor(NOTEHEAD_BLACK, Anchor::StemUpSE).unwrap();
        assert!(close(x, 1.18, 1e-6) && close(y, -0.168, 1e-6));
        let (x, y) = f.anchor(NOTEHEAD_BLACK, Anchor::StemDownNW).unwrap();
        assert!(close(x, 0.0, 1e-6) && close(y, 0.168, 1e-6));
        assert!(f.anchor(NOTEHEAD_BLACK, Anchor::OpticalCenter).is_none());
        assert_eq!(f.advance(NOTEHEAD_BLACK), 1.18);
        // flag8thDown in the metadata: bBoxSW y -0.056, bBoxNE y 3.232 (y up). The flag lies
        // along the stem above its lower end (y = 0), so in y down the top is -3.232.
        let fl = f.bbox(FLAG_8TH_DOWN).unwrap();
        assert!(close(fl.y0, -3.232, 1e-6) && close(fl.y1, 0.056, 1e-6));
    }

    #[test]
    fn clef_is_upright_and_sized_in_staff_spaces() {
        let f = bravura();
        let out = f.outline(G_CLEF);
        let b = path_bounds(&out).unwrap();
        // The treble clef rises about 4.4 sp above its origin (the G line) and falls about
        // 2.5 sp below it; in y down the top is negative.
        assert!(b.y0 < -4.0 && b.y0 > -5.0, "top {}", b.y0);
        assert!(b.y1 > 2.0 && b.y1 < 3.5, "bottom {}", b.y1);
        assert!(
            b.x0 >= -0.05 && b.x1 > 2.0 && b.x1 < 3.5,
            "x {} .. {}",
            b.x0,
            b.x1
        );
        assert!(matches!(out[0], PathCmd::Move(..)));
        assert!(matches!(out.last(), Some(PathCmd::Close)));
    }

    #[test]
    fn engraving_defaults_come_from_the_metadata() {
        let d = bravura().defaults();
        assert_eq!(d.staff_line_thickness, 0.13);
        assert_eq!(d.stem_thickness, 0.12);
        assert_eq!(d.beam_thickness, 0.5);
        assert_eq!(d.beam_spacing, 0.25);
        assert_eq!(d.leger_line_thickness, 0.16);
        assert_eq!(d.leger_line_extension, 0.4);
        assert_eq!(d.tie_midpoint_thickness, 0.22);
        assert_eq!(d.thick_barline_thickness, 0.5);
        assert_eq!(d.h_bar_thickness, 1.0);
        assert_eq!(
            d.text_font_family,
            vec!["Academico", "Century Schoolbook", "Edwin", "serif"]
        );
    }

    #[test]
    fn missing_metadata_falls_back() {
        let f =
            Font::from_bytes(BRAVURA_OTF, r#"{"fontName":"Bare","fontVersion":"1.482"}"#).unwrap();
        assert_eq!(f.defaults(), &EngravingDefaults::default());
        assert_eq!(f.defaults().staff_line_thickness, 0.13);
        // Box and advance come from the font file instead.
        assert!(f.metadata_bbox(NOTEHEAD_BLACK).is_none());
        let r = f.bbox(NOTEHEAD_BLACK).unwrap();
        assert!(close(r.x1, 1.18, 0.01) && close(r.y0, -0.5, 0.01) && close(r.y1, 0.5, 0.01));
        assert!(close(f.advance(NOTEHEAD_BLACK), 1.18, 0.01));
        assert!(f.anchor(NOTEHEAD_BLACK, Anchor::StemUpSE).is_none());
        assert!(f.versions_match());
        // A missing glyph gives nothing, not a panic.
        assert!(f.bbox(0xF8FE).is_none());
        assert!(f.outline(0x0041_0000).is_empty());
        assert_eq!(f.advance(0xF8FE), 0.0);
    }

    #[test]
    fn bad_input_is_an_error_with_a_code() {
        let e = Font::from_bytes(b"not a font", r#"{"fontName":"x","fontVersion":1}"#).unwrap_err();
        assert_eq!(e.code, "font.otf");
        let e = Font::from_bytes(BRAVURA_OTF, "{").unwrap_err();
        assert_eq!(e.code, "font.metadata");
        let e = Font::from_bytes(BRAVURA_OTF, r#"{"fontVersion":1}"#).unwrap_err();
        assert_eq!(e.code, "font.metadata");
    }

    #[test]
    fn anchor_names_round_trip() {
        for a in Anchor::ALL {
            assert_eq!(Anchor::from_name(a.name()), Some(a));
        }
        assert_eq!(Anchor::from_name("bogus"), None);
        // Bravura carries cut-outs on accidentals and optical centres on dynamics.
        let f = bravura();
        assert!(f.anchor(ACCIDENTAL_SHARP, Anchor::CutOutNE).is_some());
        assert!(f.anchor(DYNAMIC_FORTE, Anchor::OpticalCenter).is_some());
        assert!(f
            .anchor(NOTEHEAD_DOUBLE_WHOLE, Anchor::NoteheadOrigin)
            .is_some());
    }

    #[test]
    fn path_bounds_includes_curve_extrema_not_control_points() {
        // A cubic from (0,0) to (3,0) with both controls at y = 4 peaks at y = 3 (= 0.75 * 4).
        let p = [
            PathCmd::Move(0.0, 0.0),
            PathCmd::Cubic(0.0, 4.0, 3.0, 4.0, 3.0, 0.0),
            PathCmd::Close,
        ];
        let b = path_bounds(&p).unwrap();
        assert_eq!((b.x0, b.y0, b.x1), (0.0, 0.0, 3.0));
        assert!(close(b.y1, 3.0, 1e-6), "{}", b.y1);
        assert!(path_bounds(&[]).is_none());
        // A bulge in x: controls beyond the end points on the x axis.
        let q = [
            PathCmd::Move(0.0, 0.0),
            PathCmd::Cubic(-2.0, 0.0, -2.0, 1.0, 0.0, 1.0),
        ];
        let b = path_bounds(&q).unwrap();
        assert!(close(b.x0, -1.5, 1e-6), "{}", b.x0);
    }

    #[test]
    fn a_brace_can_be_stretched_to_a_group() {
        let f = bravura();
        let brace = f.outline(BRACE);
        let own = path_bounds(&brace).unwrap();
        // Stretch to 12 sp tall (three times) and put the bottom end at y = 20.
        let stretched = transform_path(&brace, 1.0, 3.0, 5.0, 20.0 - own.y1 * 3.0);
        let b = path_bounds(&stretched).unwrap();
        assert!(close(b.y1 - b.y0, 3.0 * (own.y1 - own.y0), 1e-4), "{b:?}");
        assert!(close(b.y1, 20.0, 1e-4) && close(b.x0, own.x0 + 5.0, 1e-4));
        assert_eq!(stretched.len(), brace.len());
    }

    #[test]
    fn quadratic_outlines_become_cubics_with_the_same_curve() {
        // The maths used for TrueType fonts: the quad (0,0)-(1,2)-(2,0) peaks at y = 1.
        let mut b = Builder::new(1.0, 1.0, 0.0, 0.0);
        ttf_parser::OutlineBuilder::move_to(&mut b, 0.0, 0.0);
        ttf_parser::OutlineBuilder::quad_to(&mut b, 1.0, 2.0, 2.0, 0.0);
        let r = path_bounds(&b.cmds).unwrap();
        // y is flipped, so the peak is at -1.
        assert!(close(r.y0, -1.0, 1e-6) && close(r.x1, 2.0, 1e-6), "{r:?}");
    }

    #[test]
    fn emmentaler_is_the_same_release_as_its_metadata() {
        let f = emmentaler();
        assert_eq!(f.name(), "Emmentaler-20");
        assert_eq!(f.version(), "2.26.0");
        assert_eq!(f.otf_version().as_deref(), Some("2.26.0"));
        assert!(f.versions_match());
        assert_eq!(f.units_per_em(), 1000.0);
        assert_eq!(f.units_per_staff_space(), 250.0);
        assert_eq!(f.svg_prefix(), "emm");
        assert_eq!(bravura().svg_prefix(), "g");
        assert_eq!(MusicFont::from_name("Emmentaler"), Some(MusicFont::Emmentaler));
        assert_eq!(MusicFont::from_name("bravura"), Some(MusicFont::Bravura));
        assert_eq!(MusicFont::from_name("feta"), None);
        assert_eq!(MusicFont::default(), MusicFont::Emmentaler);
        assert_eq!(MusicFont::default(), crate::DEFAULT_FONT);
        assert!(std::ptr::eq(music_font(MusicFont::Emmentaler), f));
    }

    #[test]
    fn a_mapped_font_never_uses_its_own_code_points() {
        // Emmentaler's own private use area is LilyPond's: U+E000 there is a whole rest, while
        // SMuFL's U+E000 is the brace. The mapping must win.
        let f = emmentaler();
        let face = ttf_parser::Face::parse(EMMENTALER_OTF, 0).unwrap();
        let own = face.glyph_index('\u{E000}').and_then(|g| face.glyph_name(g));
        assert_eq!(own, Some("rests.0"));
        assert_eq!(f.glyph_names(BRACE), vec!["brace177"]);
        assert!(f.bbox(BRACE).unwrap().y1 - f.bbox(BRACE).unwrap().y0 > 13.0);
        assert_eq!(f.glyph_names(NOTEHEAD_BLACK), vec!["noteheads.s2"]);
        // A code that is neither mapped nor in the fallback font gives nothing.
        assert!(!f.has_glyph(0xF8FE));
        assert!(f.outline(0xF8FE).is_empty());
    }

    #[test]
    fn mapped_metadata_errors_have_codes() {
        let base = |glyphs: &str, faces: &str| {
            format!(r#"{{"fontName":"x","fontVersion":"2.26.0","ariolos":{{"faces":[{faces}],"glyphs":{{{glyphs}}}}}}}"#)
        };
        let e = Font::from_faces(vec![EMMENTALER_OTF.to_vec()], &base(r#""noteheadBlack":[{"glyph":"noteheads.s99"}]"#, r#""a""#), None).unwrap_err();
        assert_eq!(e.code, "font.glyph");
        assert_eq!(e.at.as_deref(), Some("noteheadBlack"));
        let e = Font::from_faces(vec![EMMENTALER_OTF.to_vec()], &base(r#""noteheadBlack":[{"glyph":"noteheads.s2"}]"#, r#""a","b""#), None).unwrap_err();
        assert_eq!(e.code, "font.faces");
        let e = Font::from_faces(vec![EMMENTALER_OTF.to_vec()], &base(r#""gClef8vb":[{"fallback":"U+E07D"}]"#, r#""a""#), None).unwrap_err();
        assert_eq!(e.code, "font.glyph");
        let e = Font::from_faces(vec![EMMENTALER_OTF.to_vec()], &base(r#""gClef":[{"glyph":"clefs.G","polygon":[[0,0]]}]"#, r#""a""#), None).unwrap_err();
        assert_eq!(e.code, "font.glyph");
        // A good one: parts by name and a polygon, y up in the metadata.
        let f = Font::from_faces(
            vec![EMMENTALER_OTF.to_vec()],
            &base(r#""noteheadBlack":[{"glyph":"noteheads.s2","dx":1.0,"dy":2.0}],"tremolo1":[{"polygon":[[0,0],[1,0],[1,1]]}]"#, r#""a""#),
            None,
        )
        .unwrap();
        let b = path_bounds(&f.outline(NOTEHEAD_BLACK)).unwrap();
        assert!(close(b.x0, 1.0, 1e-3) && close(b.y0, -2.544, 1e-3) && close(b.x1, 2.304, 1e-3), "{b:?}");
        let t = path_bounds(&f.outline(TREMOLO_1)).unwrap();
        assert_eq!((t.x0, t.y0, t.x1, t.y1), (0.0, -1.0, 1.0, 0.0));
        assert!(f.outline(G_CLEF).is_empty() && !f.has_glyph(G_CLEF));
    }
}
