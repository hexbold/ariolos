//! The text font (TeX Gyre Schola) through measurement, PDF, SVG and the dump.
//!
//! Widths are checked against HarfBuzz, an independent shaper: pinned numbers measured with
//! `hb-shape` 15.0.0 (`--features=-liga`: kerning on, no ligatures, as `text.rs` sets text), and,
//! when `hb-shape` is installed, glyph by glyph on a longer sample. The PDF is checked with
//! poppler (`pdffonts`, `pdftotext`) and Ghostscript (`-sDEVICE=bbox`, the ink of the embedded
//! subset fonts) when they are installed; files go to `ARIOLOS_ENGRAVE_OUT` (default Cargo's
//! per-target scratch directory) as `text-*.pdf`, `text-*.svg`, `text-*.png`.

use std::path::PathBuf;
use std::process::Command;

use ariolos_engrave::dump::dump;
use ariolos_engrave::font::{bravura, path_bounds};
use ariolos_engrave::pdf::to_pdf;
use ariolos_engrave::scene::*;
use ariolos_engrave::svg::{page_svg, SvgOptions, TextMode};
use ariolos_engrave::text::{self, Face};

fn out_dir() -> PathBuf {
    let dir = std::env::var_os("ARIOLOS_ENGRAVE_OUT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_TARGET_TMPDIR")));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Runs a tool; `None` when it is not installed.
fn tool(cmd: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(cmd).args(args).output().ok()?;
    assert!(
        out.status.success(),
        "{cmd} {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    Some(String::from_utf8(out.stdout).unwrap())
}

fn font_path(face: Face) -> String {
    let name = match face {
        Face::Regular => "regular",
        Face::Italic => "italic",
        Face::Bold => "bold",
        Face::BoldItalic => "bolditalic",
    };
    format!(
        "{}/fonts/texgyre-schola/texgyreschola-{name}.otf",
        env!("CARGO_MANIFEST_DIR")
    )
}

/// Advance widths in font units (1000 per em) by `hb-shape --features=-liga` (HarfBuzz
/// 15.0.0). Without kerning the first string is 13222 in the regular face: kerning matters.
const HARFBUZZ: [(Face, &str, u32); 28] = [
    (Face::Regular, "AVATAR Wave Tolle Ky-ri-e", 12707),
    (Face::Regular, "Te Deum laudamus, Yvonne", 12985),
    (Face::Regular, "Grüße — Ärger über Öl", 10880),
    (Face::Regular, "Medium swing", 6815),
    (Face::Regular, "Allegro con brio", 7284),
    (Face::Regular, "office fly", 3953),
    (Face::Regular, "P. F. Yoyo, “To” – ‘Lo’", 9565),
    (Face::Italic, "AVATAR Wave Tolle Ky-ri-e", 12477),
    (Face::Italic, "Te Deum laudamus, Yvonne", 12850),
    (Face::Italic, "Grüße — Ärger über Öl", 10639),
    (Face::Italic, "Medium swing", 6813),
    (Face::Italic, "Allegro con brio", 7229),
    (Face::Italic, "office fly", 3836),
    (Face::Italic, "P. F. Yoyo, “To” – ‘Lo’", 9476),
    (Face::Bold, "AVATAR Wave Tolle Ky-ri-e", 13877),
    (Face::Bold, "Te Deum laudamus, Yvonne", 14332),
    (Face::Bold, "Grüße — Ärger über Öl", 11963),
    (Face::Bold, "Medium swing", 7582),
    (Face::Bold, "Allegro con brio", 8397),
    (Face::Bold, "office fly", 4598),
    (Face::Bold, "P. F. Yoyo, “To” – ‘Lo’", 10610),
    (Face::BoldItalic, "AVATAR Wave Tolle Ky-ri-e", 13562),
    (Face::BoldItalic, "Te Deum laudamus, Yvonne", 14143),
    (Face::BoldItalic, "Grüße — Ärger über Öl", 11685),
    (Face::BoldItalic, "Medium swing", 7434),
    (Face::BoldItalic, "Allegro con brio", 8195),
    (Face::BoldItalic, "office fly", 4411),
    (Face::BoldItalic, "P. F. Yoyo, “To” – ‘Lo’", 10356),
];

#[test]
fn widths_match_harfbuzz() {
    for (face, s, units) in HARFBUZZ {
        let w = face.font().run(s).width * 1000.0;
        assert!(
            (w - units as f32).abs() < 0.05,
            "{face:?} {s:?}: {w} vs HarfBuzz {units}"
        );
    }
    // The sp-level function: the same width at a size.
    let w = text::measure("Medium swing", 2.5, TextStyle::Bold);
    assert!((w - 7.582 * 2.5).abs() < 1e-4, "{w}");
}

/// Glyph ids and positions, glyph by glyph, against `hb-shape` run now (skipped without it):
/// every Latin-1 letter next to every kerning-prone capital, punctuation and dashes.
#[test]
fn glyph_positions_match_harfbuzz_live() {
    let mut sample =
        String::from("AV AW AY AT Ta Te To Tr Ty Va Ve Vo Wa We Wo Ya Ye Yo LT LV LY ");
    sample.push_str("P. F. r, y. f) „Grüße“ — «Œuvre» ‹ŠŽ› ¿¡ ");
    sample.extend((0x41u8..=0x5A).chain(0x61..=0x7A).map(char::from));
    sample.extend(
        (0xC0u32..=0xFF)
            .filter_map(char::from_u32)
            .filter(|c| c.is_alphabetic()),
    );
    let mut checked = 0;
    for face in Face::ALL {
        let Some(json) = tool(
            "hb-shape",
            &[
                "--features=-liga",
                "--output-format=json",
                "--no-glyph-names",
                &font_path(face),
                &sample,
            ],
        ) else {
            eprintln!("hb-shape not installed: glyph positions not checked live");
            return;
        };
        let hb: Vec<(u16, i32, i32)> = json
            .trim()
            .trim_start_matches('[')
            .trim_end_matches(']')
            .split("},{")
            .map(|g| {
                let field = |k: &str| -> i32 {
                    let i = g.find(&format!("\"{k}\":")).unwrap() + k.len() + 3;
                    g[i..].split([',', '}']).next().unwrap().parse().unwrap()
                };
                (field("g") as u16, field("ax"), field("dx"))
            })
            .collect();
        let run = face.font().run(&sample);
        assert_eq!(
            run.glyphs.len(),
            hb.len(),
            "{face:?}: one glyph per character"
        );
        assert!(run.missing.is_empty());
        let mut pen = 0;
        for (g, (id, ax, dx)) in run.glyphs.iter().zip(&hb) {
            assert_eq!(g.id, *id, "{face:?} {:?}", g.ch);
            let want = (pen + dx) as f32 / 1000.0;
            assert!(
                (g.x - want).abs() < 1e-4,
                "{face:?} {:?}: x {} vs HarfBuzz {want}",
                g.ch,
                g.x
            );
            pen += ax;
        }
        assert!((run.width - pen as f32 / 1000.0).abs() < 1e-3, "{face:?}");
        checked += 1;
    }
    assert_eq!(checked, 4);
}

#[test]
fn metrics_and_missing_characters() {
    let m = text::metrics(TextStyle::Bold);
    assert!(
        (m.cap_height - 0.722).abs() < 1e-6 && m.weight == 700,
        "{m:?}"
    );
    // Cyrillic and CJK are not in the font: reported, each with the average width.
    let r = text::run("Жa中Ж", TextStyle::Regular);
    assert_eq!(r.missing, vec!['Ж', '中']);
    let avg = text::metrics(TextStyle::Regular).fallback_advance;
    let a = Face::Regular
        .font()
        .advance(Face::Regular.font().glyph('a').unwrap());
    assert!((r.width - (3.0 * avg + a)).abs() < 1e-5);
    assert!(text::missing("Grüße — Ärger über Öl ½ € …", TextStyle::Italic).is_empty());
}

// ---- a page of texts through the writers

const TEXTS: [(&str, TextStyle, TextAnchor, f32); 5] = [
    (
        "Grüße — Ärger über Öl",
        TextStyle::Bold,
        TextAnchor::Middle,
        3.49,
    ),
    (
        "dolce – espressivo",
        TextStyle::Italic,
        TextAnchor::Start,
        2.2,
    ),
    ("AVATAR Wave", TextStyle::Regular, TextAnchor::End, 2.2),
    ("Lied: Жизнь", TextStyle::Regular, TextAnchor::Start, 2.2),
    ("Tempo", TextStyle::Bold, TextAnchor::Start, 2.5),
];

fn page() -> Engraving {
    let items = TEXTS
        .iter()
        .enumerate()
        .map(|(i, &(s, style, anchor, size))| Item {
            shape: Shape::Text {
                text: s.into(),
                x: if anchor == TextAnchor::End {
                    55.0
                } else {
                    30.0
                },
                y: 6.0 + 5.0 * i as f32,
                size,
                style,
                anchor,
            },
            role: if i == 0 { Role::Title } else { Role::Text },
            element: None,
            staff: None,
            addr: Default::default(),
        })
        .collect();
    Engraving {
        pages: vec![Page {
            width: 60.0,
            height: 32.0,
            items,
            systems: vec![],
        }],
        elements: vec![],
        staff_space_mm: 1.75,
        warnings: Vec::new(),
    }
}

/// Points per staff space at 1.75 mm.
const K: f32 = 1.75 * 72.0 / 25.4;

#[test]
fn pdf_embeds_subset_fonts_and_text_extracts() {
    let eng = page();
    let pdf = to_pdf(&eng, bravura());
    assert_eq!(pdf, to_pdf(&eng, bravura()), "deterministic");
    let raw = String::from_utf8_lossy(&pdf);
    // Three faces (regular, italic, bold), each a Type0 font over a CFF CID font with ToUnicode.
    assert_eq!(raw.matches("/Subtype /Type0").count(), 3);
    assert_eq!(raw.matches("/Subtype /CIDFontType0C").count(), 3);
    assert_eq!(raw.matches("/Encoding /Identity-H").count(), 3);
    assert_eq!(raw.matches("/ToUnicode").count(), 3);
    // The text with Cyrillic carries its string for extraction.
    assert_eq!(raw.matches("/ActualText").count(), 1);
    assert!(
        pdf.len() < 60_000,
        "subsets, not whole fonts: {} bytes",
        pdf.len()
    );
    let path = out_dir().join("text-page.pdf");
    std::fs::write(&path, &pdf).unwrap();
    let p = path.to_str().unwrap();

    if let Some(fonts) = tool("pdffonts", &[p]) {
        let rows: Vec<&str> = fonts.lines().skip(2).collect();
        assert_eq!(rows.len(), 3, "{fonts}");
        for face in [
            "TeXGyreSchola-Regular",
            "TeXGyreSchola-Italic",
            "TeXGyreSchola-Bold",
        ] {
            let row = rows
                .iter()
                .find(|r| r.contains(&format!("+{face} ")))
                .unwrap_or_else(|| panic!("{face}: {fonts}"));
            let f: Vec<&str> = row.split_whitespace().collect();
            // name, type (3 words), encoding, emb, sub, uni, object id.
            assert_eq!(
                &f[1..8],
                ["CID", "Type", "0C", "Identity-H", "yes", "yes", "yes"],
                "{row}"
            );
            assert_eq!(f[0].find('+'), Some(6), "six-letter subset tag: {row}");
        }
    } else {
        eprintln!("pdffonts not installed: font embedding not checked");
    }

    if let Some(txt) = tool("pdftotext", &["-raw", "-enc", "UTF-8", p, "-"]) {
        let lines: Vec<&str> = txt
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect();
        for (s, ..) in TEXTS {
            assert!(lines.contains(&s), "{s:?} not extracted: {lines:?}");
        }
    } else {
        eprintln!("pdftotext not installed: text extraction not checked");
    }

    // Word boxes from the PDF's own glyph widths and TJ offsets: the measured advance. Only
    // poppler's pdftotext prints them, the one that comes with Git for Windows does not.
    let poppler = Command::new("pdftotext")
        .arg("-v")
        .output()
        .is_ok_and(|o| String::from_utf8_lossy(&o.stderr).contains("poppler"));
    if let Some(bbox) = poppler
        .then(|| tool("pdftotext", &["-bbox", p, "-"]))
        .flatten()
    {
        let word = |w: &str| -> (f32, f32) {
            let line = bbox
                .lines()
                .find(|l| l.trim_end().ends_with(&format!(">{w}</word>")))
                .unwrap_or_else(|| panic!("{w}: {bbox}"));
            let attr = |k: &str| -> f32 {
                let i = line.find(&format!("{k}=\"")).unwrap() + k.len() + 2;
                line[i..].split('"').next().unwrap().parse().unwrap()
            };
            (attr("xMin"), attr("xMax"))
        };
        // "Tempo", bold 2.5 sp, starts at x 30.
        let (x0, x1) = word("Tempo");
        let w = text::measure("Tempo", 2.5, TextStyle::Bold);
        assert!(
            (x0 - 30.0 * K).abs() < 0.01 && (x1 - (30.0 + w) * K).abs() < 0.01,
            "{x0} {x1} vs {}",
            (30.0 + w) * K
        );
        // "Wave", the end of a right-aligned, kerned item, ends at x 55.
        let (_, x1) = word("Wave");
        assert!((x1 - 55.0 * K).abs() < 0.01, "{x1} vs {}", 55.0 * K);
    }
}

/// Ghostscript draws the embedded subsets: the ink of a page with one text item is that item's
/// box (horizontally the ink of its first and last glyph, vertically [`text::bounds`]).
#[test]
fn pdf_ink_is_where_the_dump_says() {
    for (i, &(s, style, anchor, size)) in TEXTS.iter().enumerate() {
        let mut eng = page();
        let item = eng.pages[0].items.remove(i);
        eng.pages[0].items = vec![item.clone()];
        let path = out_dir().join(format!("text-ink-{i}.pdf"));
        std::fs::write(&path, to_pdf(&eng, bravura())).unwrap();
        let Some(out) = Command::new("gs")
            .args(["-q", "-dNOPAUSE", "-dBATCH", "-sDEVICE=bbox"])
            .arg(&path)
            .output()
            .ok()
        else {
            eprintln!("Ghostscript not installed: PDF ink not checked");
            return;
        };
        let err = String::from_utf8_lossy(&out.stderr);
        let hires = err
            .lines()
            .find_map(|l| l.strip_prefix("%%HiResBoundingBox: "))
            .unwrap_or_else(|| panic!("{err}"));
        let v: Vec<f32> = hires
            .split_whitespace()
            .map(|n| n.parse().unwrap())
            .collect();
        // Back to scene coordinates: sp, y down from the top of the 32 sp page.
        let (x0, x1) = (v[0] / K, v[2] / K);
        let (y0, y1) = (32.0 - v[3] / K, 32.0 - v[1] / K);
        let Shape::Text { x, y, .. } = item.shape else {
            unreachable!()
        };
        let b = text::bounds(s, x, y, size, style, anchor);
        let ink = path_bounds(&text::outline(s, x, y, size, style, anchor)).unwrap();
        let tol = 0.03; // sp; the bbox device works on a 720 dpi raster
        assert!(
            (y0 - b.y0).abs() < tol && (y1 - b.y1).abs() < tol,
            "{s:?}: gs y {y0}..{y1}, bounds {b:?}"
        );
        assert!(
            (x0 - ink.x0).abs() < tol,
            "{s:?}: gs x {x0}..{x1}, outline {ink:?}"
        );
        // The bbox device counts the empty .notdef of a missing character as ink up to its
        // width (rendered by gs or poppler it draws nothing), so a text ending in missing
        // characters ends later there.
        if text::missing(s, style).is_empty() {
            assert!(
                (x1 - ink.x1).abs() < tol,
                "{s:?}: gs x {x0}..{x1}, outline {ink:?}"
            );
        } else {
            assert!(x1 <= b.x1 + tol, "{s:?}: gs x1 {x1}, advance end {}", b.x1);
        }
    }
}

#[test]
fn svg_text_modes() {
    let eng = page();
    let f = bravura();
    let font = page_svg(
        &eng,
        0,
        f,
        &SvgOptions {
            standalone: true,
            ids: true,
            text: TextMode::Font,
        },
    );
    assert_eq!(font.matches("<text ").count(), TEXTS.len());
    assert!(font.contains(" style=\"font-kerning:normal;font-variant-ligatures:none\""));
    assert_eq!(
        font.matches("font-family=\"TeX Gyre Schola, serif\"")
            .count(),
        TEXTS.len()
    );
    assert!(font.contains(">Grüße — Ärger über Öl</text>"));
    // Only the text with Cyrillic, which a browser takes from another font, keeps its measured
    // width by textLength.
    assert_eq!(font.matches("textLength=").count(), 1);
    let w = text::measure("Lied: Жизнь", 2.2, TextStyle::Regular);
    assert!(
        font.contains(&format!(
            "textLength=\"{}\" lengthAdjust=\"spacing\"",
            (w * 1000.0).round() / 1000.0
        )),
        "{w}"
    );

    let outl = page_svg(
        &eng,
        0,
        f,
        &SvgOptions {
            standalone: true,
            ids: true,
            text: TextMode::Outlines,
        },
    );
    assert!(!outl.contains("<text") && !outl.contains("font-family"));
    assert!(outl.contains("aria-label=\"Grüße — Ärger über Öl\""));
    // The umlauts and the em dash are glyphs of the bold face.
    let bold = Face::Bold.font();
    for c in ['ü', 'ß', 'Ä', 'Ö', '—'] {
        let id = bold.glyph(c).unwrap();
        assert!(outl.contains(&format!("<path id=\"tb{id}\"")), "{c}");
        assert!(outl.contains(&format!("<use href=\"#tb{id}\"")), "{c}");
    }
    let dir = out_dir();
    std::fs::write(dir.join("text-page.svg"), &outl).unwrap();
    std::fs::write(dir.join("text-page-font.svg"), &font).unwrap();

    // resvg (no fonts) draws the outline mode; its ink is where the dump's boxes are.
    let plain = page_svg(
        &eng,
        0,
        f,
        &SvgOptions {
            standalone: false,
            ids: false,
            text: TextMode::Outlines,
        },
    );
    let tree = resvg::usvg::Tree::from_str(&plain, &resvg::usvg::Options::default()).unwrap();
    let px = 20.0;
    let mut pix = resvg::tiny_skia::Pixmap::new((60.0 * px) as u32, (32.0 * px) as u32).unwrap();
    pix.fill(resvg::tiny_skia::Color::WHITE);
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(px, px),
        &mut pix.as_mut(),
    );
    pix.save_png(dir.join("text-page.png")).unwrap();
    let (w, h) = (pix.width() as usize, pix.height() as usize);
    let dark = |x: usize, y: usize| pix.data()[(y * w + x) * 4] < 128;
    for (i, &(s, style, anchor, size)) in TEXTS.iter().enumerate() {
        let Shape::Text { x, y, .. } = eng.pages[0].items[i].shape else {
            unreachable!()
        };
        let b = text::bounds(s, x, y, size, style, anchor);
        // Rows of this item only (items are 5 sp apart).
        let (r0, r1) = (
            ((y - 3.8) * px) as usize,
            (((y + 1.2) * px) as usize).min(h),
        );
        let ys: Vec<usize> = (r0..r1)
            .filter(|&yy| (0..w).any(|xx| dark(xx, yy)))
            .collect();
        let (top, bottom) = (
            *ys.first().unwrap() as f32 / px,
            (*ys.last().unwrap() + 1) as f32 / px,
        );
        assert!(
            (top - b.y0).abs() < 0.1 && (bottom - b.y1).abs() < 0.1,
            "{s:?}: ink rows {top}..{bottom}, bounds {b:?}"
        );
    }
}

#[test]
fn dump_boxes_and_missing_characters() {
    let d = dump(&page(), bravura());
    let items: Vec<&str> = d.lines().filter(|l| l.starts_with("ITEM ")).collect();
    assert_eq!(items.len(), TEXTS.len());
    assert!(
        items[0].ends_with(" \"Grüße — Ärger über Öl\""),
        "{}",
        items[0]
    );
    assert!(
        items[3].ends_with(" \"Lied: Жизнь\" missing=U+0416,U+0438,U+0437,U+043D,U+044C"),
        "{}",
        items[3]
    );
    // The right-aligned item ends at its anchor, x 55.
    let f: Vec<&str> = items[2].split(' ').collect();
    assert_eq!(f[9], "55.000", "{}", items[2]);
}
