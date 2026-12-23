//! The three output writers on a hand-made engraving: SVG, PDF and the scene dump.
//!
//! The sample is written to a directory (`ARIOLOS_ENGRAVE_OUT`, default Cargo's per-target
//! scratch directory) as `sample.svg`, `sample.pdf` and `sample.png` (the SVG rendered with
//! resvg); `pdftoppm` renders the PDF when it is installed. The same renderers check by pixels
//! that glyphs are upright, correctly sized and in the right place.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use ariolos_engrave::dump::{dump, role_name};
use ariolos_engrave::font::{bravura, emmentaler, path_bounds, Anchor, Font};
use ariolos_engrave::pdf::to_pdf;
use ariolos_engrave::scene::*;
use ariolos_engrave::smufl::*;
use ariolos_engrave::svg::{page_svg, SvgOptions, TextMode};

const STAFF_SPACE_MM: f32 = 1.75;
/// Where the sample's system sits on its page.
const ORIGIN: (f32, f32) = (4.0, 6.0);

fn out_dir() -> PathBuf {
    let dir = std::env::var_os("ARIOLOS_ENGRAVE_OUT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_TARGET_TMPDIR")));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn item(shape: Shape, role: Role, element: Option<u32>, staff: Option<u16>) -> Item {
    Item {
        shape,
        role,
        element,
        staff,
        addr: Default::default(),
    }
}

/// One staff: five lines, treble clef, 4/4, four quarter notes (two with a beam polygon, two
/// with a tie), a bar line and a tempo text. Positions follow the SMuFL conventions and read
/// the stem attachment from the font's anchors.
fn sample() -> Engraving {
    let f = bravura();
    let d = f.defaults();
    let mut items = Vec::new();

    // Staff: top line at y = 0, then 1, 2, 3, 4.
    for i in 0..5 {
        items.push(item(
            Shape::Line {
                x0: 0.0,
                y0: i as f32,
                x1: 34.0,
                y1: i as f32,
                width: d.staff_line_thickness,
            },
            Role::StaffLine,
            None,
            Some(0),
        ));
    }
    // Treble clef: its origin is the G line (second from the bottom); 4/4: digits are two
    // spaces tall and centred on their origin, numerator in the upper half.
    items.push(item(
        Shape::Glyph {
            code: G_CLEF,
            x: 0.6,
            y: 3.0,
            scale: 1.0,
        },
        Role::Clef,
        None,
        Some(0),
    ));
    items.push(item(
        Shape::Glyph {
            code: time_sig_digit(4).unwrap(),
            x: 4.4,
            y: 1.0,
            scale: 1.0,
        },
        Role::TimeSignature,
        None,
        Some(0),
    ));
    items.push(item(
        Shape::Glyph {
            code: time_sig_digit(4).unwrap(),
            x: 4.4,
            y: 3.0,
            scale: 1.0,
        },
        Role::TimeSignature,
        None,
        Some(0),
    ));

    // Four quarter notes: E4 (bottom line), G4, B4, B4. Heads sit on their line with the
    // origin in the middle of the head.
    let notes = [
        (9.0, 4.0, true),
        (14.0, 3.0, true),
        (20.0, 2.0, false),
        (26.0, 2.0, false),
    ];
    let stem_len = 3.5;
    let mut tops = Vec::new();
    for (i, &(x, y, up)) in notes.iter().enumerate() {
        let e = Some(i as u32);
        items.push(item(
            Shape::Glyph {
                code: NOTEHEAD_BLACK,
                x,
                y,
                scale: 1.0,
            },
            Role::NoteHead,
            e,
            Some(0),
        ));
        let (sx, sy) = if up {
            let (ax, ay) = f.anchor(NOTEHEAD_BLACK, Anchor::StemUpSE).unwrap();
            // The anchor is the stem's lower right corner: its axis is half a stem to the left.
            (x + ax - d.stem_thickness / 2.0, y + ay)
        } else {
            let (ax, ay) = f.anchor(NOTEHEAD_BLACK, Anchor::StemDownNW).unwrap();
            (x + ax + d.stem_thickness / 2.0, y + ay)
        };
        let end = if up { sy - stem_len } else { sy + stem_len };
        tops.push((sx, end));
        items.push(item(
            Shape::Line {
                x0: sx,
                y0: sy,
                x1: sx,
                y1: end,
                width: d.stem_thickness,
            },
            Role::Stem,
            e,
            Some(0),
        ));
    }
    // Beam over the first two stems: a parallelogram hanging from the stem ends.
    let (b0, b1) = (tops[0], tops[1]);
    let half = d.stem_thickness / 2.0;
    items.push(item(
        Shape::Polygon {
            points: vec![
                (b0.0 - half, b0.1),
                (b1.0 + half, b1.1),
                (b1.0 + half, b1.1 + d.beam_thickness),
                (b0.0 - half, b0.1 + d.beam_thickness),
            ],
        },
        Role::Beam,
        None,
        Some(0),
    ));
    // Tie over the last two heads (stems point down, so the tie goes above): a crescent whose
    // upper curve is 0.22 sp (tieMidpointThickness) farther out than the lower one.
    let (x0, x1, base) = (20.0 + 0.59, 26.0 + 0.59, 2.0 - 0.7);
    let h_out = 1.0; // control point height of the outer curve
    let h_in = h_out - d.tie_midpoint_thickness / 0.75; // a cubic peaks at 3/4 of its control height
    items.push(item(
        Shape::Path {
            cmds: vec![
                PathCmd::Move(x0, base),
                PathCmd::Cubic(x0 + 1.2, base - h_out, x1 - 1.2, base - h_out, x1, base),
                PathCmd::Cubic(x1 - 1.2, base - h_in, x0 + 1.2, base - h_in, x0, base),
                PathCmd::Close,
            ],
        },
        Role::Tie,
        None,
        Some(0),
    ));
    // Final bar line.
    items.push(item(
        Shape::Line {
            x0: 33.9,
            y0: 0.0,
            x1: 33.9,
            y1: 4.0,
            width: d.thin_barline_thickness,
        },
        Role::BarLine,
        None,
        Some(0),
    ));
    // Tempo text above the staff.
    items.push(item(
        Shape::Text {
            text: "Allegro".into(),
            x: 8.0,
            y: -2.0,
            size: 1.8,
            style: TextStyle::Italic,
            anchor: TextAnchor::Start,
        },
        Role::Tempo,
        None,
        None,
    ));

    let element = |i: u32| Element {
        id: format!("upper.1:{i}"),
        stream: "upper".into(),
        label: 1,
        index: i,
        onset: None,
    };
    Engraving {
        pages: vec![Page {
            width: 44.0,
            height: 16.0,
            items: vec![item(
                Shape::Text {
                    text: "Sample".into(),
                    x: 22.0,
                    y: 3.0,
                    size: 2.4,
                    style: TextStyle::Bold,
                    anchor: TextAnchor::Middle,
                },
                Role::Title,
                None,
                None,
            )],
            systems: vec![System {
                origin: ORIGIN,
                first_measure: 0,
                last_measure: 0,
                staves: vec![],
                staff_tops: vec![0.0],
                measure_x: vec![],
                items,
            }],
        }],
        elements: (0..4).map(element).collect(),
        staff_space_mm: STAFF_SPACE_MM,
        warnings: Vec::new(),
    }
}

// ---------------------------------------------------------------------------------------------
// XML checks

/// Checks tags nest, attribute lists are well formed without duplicates, `&` starts an entity,
/// and returns (ids defined, hrefs used).
fn check_xml(xml: &str) -> (BTreeSet<String>, Vec<String>) {
    let b = xml.as_bytes();
    let mut i = 0;
    let mut stack: Vec<String> = Vec::new();
    let mut ids = BTreeSet::new();
    let mut hrefs = Vec::new();
    let mut roots = 0;
    while i < b.len() {
        if b[i] != b'<' {
            if b[i] == b'&' {
                let rest = &xml[i..];
                let end = rest.find(';').expect("unterminated entity");
                let ent = &rest[1..end];
                assert!(
                    matches!(ent, "amp" | "lt" | "gt" | "quot" | "apos") || ent.starts_with('#'),
                    "unknown entity &{ent};"
                );
            }
            i += 1;
            continue;
        }
        let rest = &xml[i..];
        if rest.starts_with("<?") {
            i += rest.find("?>").expect("unterminated declaration") + 2;
        } else if rest.starts_with("<!--") {
            i += rest.find("-->").expect("unterminated comment") + 3;
        } else if rest.starts_with("</") {
            let end = rest.find('>').expect("unterminated end tag");
            let name = rest[2..end].trim();
            assert_eq!(
                stack.pop().as_deref(),
                Some(name),
                "mismatched end tag </{name}>"
            );
            i += end + 1;
        } else {
            // Start tag: name, attributes (values in double quotes), then `>` or `/>`.
            let mut j = 1;
            let tb = rest.as_bytes();
            while j < tb.len() && !tb[j].is_ascii_whitespace() && tb[j] != b'>' && tb[j] != b'/' {
                j += 1;
            }
            let name = rest[1..j].to_string();
            assert!(!name.is_empty());
            let mut seen = BTreeSet::new();
            let self_closing;
            loop {
                while j < tb.len() && tb[j].is_ascii_whitespace() {
                    j += 1;
                }
                assert!(j < tb.len(), "unterminated tag <{name}");
                if tb[j] == b'>' {
                    self_closing = false;
                    j += 1;
                    break;
                }
                if tb[j] == b'/' {
                    assert_eq!(tb[j + 1], b'>', "stray / in <{name}");
                    self_closing = true;
                    j += 2;
                    break;
                }
                let start = j;
                while tb[j] != b'=' {
                    assert!(
                        !tb[j].is_ascii_whitespace() && tb[j] != b'>',
                        "attribute without value in <{name}"
                    );
                    j += 1;
                }
                let attr = rest[start..j].to_string();
                assert_eq!(
                    tb[j + 1],
                    b'"',
                    "attribute {attr} of <{name}> not double quoted"
                );
                let vstart = j + 2;
                let vend = vstart
                    + rest[vstart..]
                        .find('"')
                        .expect("unterminated attribute value");
                let value = &rest[vstart..vend];
                assert!(!value.contains('<'), "raw < in attribute {attr}");
                assert!(
                    seen.insert(attr.clone()),
                    "duplicate attribute {attr} in <{name}>"
                );
                if attr == "id" {
                    assert!(ids.insert(value.to_string()), "duplicate id {value}");
                }
                if attr == "href" {
                    hrefs.push(value.to_string());
                }
                j = vend + 1;
            }
            if stack.is_empty() {
                roots += 1;
            }
            if !self_closing {
                stack.push(name);
            }
            i += j;
        }
    }
    assert!(stack.is_empty(), "unclosed tags: {stack:?}");
    assert_eq!(roots, 1, "exactly one root element");
    (ids, hrefs)
}

// ---------------------------------------------------------------------------------------------
// Pixels

struct Gray {
    w: usize,
    h: usize,
    data: Vec<u8>,
    /// Pixels darker than this count as ink. Poppler draws a bar thinner than a pixel as a
    /// pale grey, so the PDF rendering gets a paler threshold than resvg's.
    ink: u8,
}

impl Gray {
    fn at(&self, x: usize, y: usize) -> u8 {
        self.data[y * self.w + x]
    }

    /// Bounding box in pixels (x0, y0, x1, y1 exclusive) of the ink pixels inside a region.
    fn dark_bounds(
        &self,
        region: (usize, usize, usize, usize),
    ) -> Option<(usize, usize, usize, usize)> {
        let (rx0, ry0, rx1, ry1) = region;
        let mut b: Option<(usize, usize, usize, usize)> = None;
        for y in ry0..ry1.min(self.h) {
            for x in rx0..rx1.min(self.w) {
                if self.at(x, y) < self.ink {
                    b = Some(match b {
                        None => (x, y, x + 1, y + 1),
                        Some((a, bb, c, d)) => (a.min(x), bb.min(y), c.max(x + 1), d.max(y + 1)),
                    });
                }
            }
        }
        b
    }
}

/// Renders SVG text with resvg at `px_per_sp` pixels per staff space, saves a PNG and returns
/// the grey values. The SVG must not carry mm sizes, so one user unit is one staff space.
fn render_svg(svg: &str, px_per_sp: f32, png: &Path) -> Gray {
    let tree = resvg::usvg::Tree::from_str(svg, &resvg::usvg::Options::default())
        .expect("resvg parses our SVG");
    let size = tree.size();
    let (w, h) = (
        (size.width() * px_per_sp).ceil() as u32,
        (size.height() * px_per_sp).ceil() as u32,
    );
    let mut pix = resvg::tiny_skia::Pixmap::new(w, h).unwrap();
    pix.fill(resvg::tiny_skia::Color::WHITE);
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(px_per_sp, px_per_sp),
        &mut pix.as_mut(),
    );
    pix.save_png(png).unwrap();
    let data = pix
        .data()
        .chunks(4)
        .map(|p| ((u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2])) / 3) as u8)
        .collect();
    Gray {
        w: w as usize,
        h: h as usize,
        data,
        ink: 200,
    }
}

/// Renders the PDF with poppler's `pdftoppm` at 150 dpi (a PNG for looking, a PGM for checking).
/// `None` when poppler is not installed.
fn render_pdf(pdf: &Path, stem: &Path) -> Option<Gray> {
    let png = Command::new("pdftoppm")
        .args(["-png", "-r", "150", "-singlefile"])
        .arg(pdf)
        .arg(stem)
        .status()
        .ok()?;
    assert!(png.success(), "pdftoppm failed on {}", pdf.display());
    let pgm_stem = stem.with_file_name(format!(
        "{}-gray",
        stem.file_name().unwrap().to_string_lossy()
    ));
    let st = Command::new("pdftoppm")
        .args(["-gray", "-r", "150", "-singlefile"])
        .arg(pdf)
        .arg(&pgm_stem)
        .status()
        .ok()?;
    assert!(st.success());
    let bytes = std::fs::read(pgm_stem.with_extension("pgm")).unwrap();
    Some(parse_pgm(&bytes))
}

fn parse_pgm(bytes: &[u8]) -> Gray {
    assert_eq!(&bytes[..2], b"P5");
    let mut pos = 2;
    let mut nums = Vec::new();
    while nums.len() < 3 {
        while bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        let start = pos;
        while !bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        nums.push(
            std::str::from_utf8(&bytes[start..pos])
                .unwrap()
                .parse::<usize>()
                .unwrap(),
        );
    }
    pos += 1; // one whitespace byte after maxval
    Gray {
        w: nums[0],
        h: nums[1],
        data: bytes[pos..].to_vec(),
        ink: 235,
    }
}

/// Box of a glyph on the page in sp: the font box, placed.
fn glyph_box(font: &Font, code: u32, x: f32, y: f32, scale: f32) -> Rect {
    let b = font.bbox(code).unwrap();
    Rect::new(
        x + b.x0 * scale,
        y + b.y0 * scale,
        x + b.x1 * scale,
        y + b.y1 * scale,
    )
}

/// Asserts that the dark pixels inside `region` (sp, page coordinates) form the box `expect`
/// within `tol` sp, given `px` pixels per sp.
fn assert_ink(img: &Gray, px: f32, region: Rect, expect: Rect, tol: f32, what: &str) {
    let r = (
        (region.x0 * px).floor().max(0.0) as usize,
        (region.y0 * px).floor().max(0.0) as usize,
        (region.x1 * px).ceil() as usize,
        (region.y1 * px).ceil() as usize,
    );
    let (a, b, c, d) = img
        .dark_bounds(r)
        .unwrap_or_else(|| panic!("{what}: nothing drawn in {region:?}"));
    let got = Rect::new(a as f32 / px, b as f32 / px, c as f32 / px, d as f32 / px);
    for (n, g, e) in [
        ("left", got.x0, expect.x0),
        ("top", got.y0, expect.y0),
        ("right", got.x1, expect.x1),
        ("bottom", got.y1, expect.y1),
    ] {
        assert!(
            (g - e).abs() <= tol,
            "{what}: ink {n} {g:.2} sp, expected {e:.2} sp (tolerance {tol})"
        );
    }
}

fn pad(r: Rect, m: f32) -> Rect {
    Rect::new(r.x0 - m, r.y0 - m, r.x1 + m, r.y1 + m)
}

/// The sample without its staff lines, so that glyph ink can be measured on its own.
fn without_staff_lines(eng: &Engraving) -> Engraving {
    let mut e = eng.clone();
    for sys in &mut e.pages[0].systems {
        sys.items.retain(|i| i.role != Role::StaffLine);
    }
    e
}

/// Writes `<stem>.svg`, `.png` (SVG through resvg at `px` pixels per sp), `.pdf` and
/// `<stem>-pdf.png` (poppler at 150 dpi) and returns the grey pixels of both renderings; the
/// PDF one is `None` when `pdftoppm` is missing.
fn render_pair(eng: &Engraving, f: &Font, dir: &Path, stem: &str, px: f32) -> (Gray, Option<Gray>) {
    let svg = page_svg(
        eng,
        0,
        f,
        &SvgOptions {
            standalone: true,
            ids: true,
            text: TextMode::Font,
        },
    );
    std::fs::write(dir.join(format!("{stem}.svg")), &svg).unwrap();
    resvg::usvg::Tree::from_str(&svg, &resvg::usvg::Options::default())
        .expect("standalone SVG parses");
    // resvg gets the form without mm sizes, so that one user unit is one staff space.
    let plain = page_svg(
        eng,
        0,
        f,
        &SvgOptions {
            standalone: false,
            ids: true,
            text: TextMode::Outlines,
        },
    );
    let svg_img = render_svg(&plain, px, &dir.join(format!("{stem}.png")));
    let pdf = to_pdf(eng, f);
    let pdf_path = dir.join(format!("{stem}.pdf"));
    std::fs::write(&pdf_path, &pdf).unwrap();
    let pdf_img = render_pdf(&pdf_path, &dir.join(format!("{stem}-pdf")));
    if pdf_img.is_none() {
        eprintln!("pdftoppm not found: the PDF rendering of {stem} is not checked");
    }
    (svg_img, pdf_img)
}

/// Glyph ink of the sample (rendered without staff lines) fills the glyphs' font boxes.
fn check_glyph_ink(img: &Gray, px: f32, tol: f32, label: &str) {
    let f = bravura();
    let (ox, oy) = ORIGIN;
    // The clef: its ink fills its font box, upright (a flipped clef would swap top and bottom).
    let clef = glyph_box(f, G_CLEF, ox + 0.6, oy + 3.0, 1.0);
    assert_ink(
        img,
        px,
        pad(clef, 0.3),
        clef,
        tol,
        &format!("{label} treble clef"),
    );
    // The two time signature digits together.
    let top = glyph_box(f, TIME_SIG_4, ox + 4.4, oy + 1.0, 1.0);
    let bottom = glyph_box(f, TIME_SIG_4, ox + 4.4, oy + 3.0, 1.0);
    let both = top.union(&bottom);
    assert_ink(img, px, pad(both, 0.3), both, tol, &format!("{label} 4/4"));
    // The first note head: a column through its centre, between the two lines next to it.
    let head = glyph_box(f, NOTEHEAD_BLACK, ox + 9.0, oy + 4.0, 1.0);
    let cx = (head.x0 + head.x1) / 2.0;
    let col = Rect::new(cx - 0.05, head.y0 - 0.3, cx + 0.05, head.y1 + 0.3);
    let (_, b, _, d) = img
        .dark_bounds((
            (col.x0 * px) as usize,
            (col.y0 * px) as usize,
            (col.x1 * px).ceil() as usize,
            (col.y1 * px) as usize,
        ))
        .unwrap_or_else(|| panic!("{label}: no note head"));
    assert!(
        (b as f32 / px - head.y0).abs() <= tol && (d as f32 / px - head.y1).abs() <= tol,
        "{label}: head ink {:.2}..{:.2} sp, expected {:.2}..{:.2}",
        b as f32 / px,
        d as f32 / px,
        head.y0,
        head.y1
    );
}

/// Staff lines (rendered with them): dark on the line, empty half a space away, between notes.
fn check_staff_lines(img: &Gray, px: f32, label: &str) {
    let (ox, oy) = ORIGIN;
    let x = ((ox + 17.0) * px) as usize; // between the 2nd and 3rd note: only staff lines here
    for line in 0..5 {
        let yc = ((oy + line as f32) * px).round() as usize;
        let dark = (yc - 1..=yc + 1).map(|y| img.at(x, y)).min().unwrap();
        assert!(
            dark < 140,
            "{label}: staff line {line} not drawn (darkest {dark})"
        );
        let gap = img.at(x, yc + (px / 2.0) as usize);
        assert!(
            gap > 230,
            "{label}: the space under line {line} is not empty ({gap})"
        );
    }
}

// ---------------------------------------------------------------------------------------------
// Tests

#[test]
fn svg_is_deterministic_and_well_formed() {
    let eng = sample();
    let f = bravura();
    for opts in [
        SvgOptions {
            standalone: true,
            ids: true,
            text: TextMode::Font,
        },
        SvgOptions {
            standalone: false,
            ids: false,
            text: TextMode::Font,
        },
        SvgOptions {
            standalone: true,
            ids: false,
            text: TextMode::Outlines,
        },
    ] {
        let svg = page_svg(&eng, 0, f, &opts);
        assert_eq!(svg, page_svg(&eng, 0, f, &opts), "same input, same bytes");
        let (ids, hrefs) = check_xml(&svg);
        assert!(!hrefs.is_empty());
        for h in &hrefs {
            let id = h.strip_prefix('#').expect("local reference");
            assert!(ids.contains(id), "<use href=\"{h}\"> has no definition");
        }
        // Three distinct music glyphs (clef, digit 4, notehead), each defined once.
        let music: BTreeSet<&String> = ids.iter().filter(|i| i.starts_with('g')).collect();
        assert_eq!(music.len(), 3, "{ids:?}");
        assert_eq!(svg.matches("<use href=\"#g").count(), 1 + 2 + 4);
        match opts.text {
            // "Allegro" in italic and "Sample" in bold: real text, or 6 + 6 glyphs defined once
            // (the two 'l' of "Allegro" are one definition).
            TextMode::Font => {
                assert_eq!(svg.matches("<text ").count(), 2);
                assert_eq!(ids.len(), 3);
            }
            TextMode::Outlines => {
                assert!(!svg.contains("<text"));
                assert_eq!(ids.iter().filter(|i| i.starts_with("ti")).count(), 6, "{ids:?}");
                assert_eq!(ids.iter().filter(|i| i.starts_with("tb")).count(), 6, "{ids:?}");
                assert_eq!(svg.matches("<use href=\"#t").count(), 7 + 6);
                assert!(svg.contains("aria-label=\"Allegro\""));
            }
        }
        assert!(svg.contains("viewBox=\"0 0 44 16\""));
        assert_eq!(svg.starts_with("<?xml"), opts.standalone);
        assert_eq!(
            svg.contains(" width=\"77mm\" height=\"28mm\""),
            opts.standalone
        );
        assert_eq!(
            svg.matches("data-e=\"upper.1:").count(),
            if opts.ids { 8 } else { 0 }
        );
        assert!(svg.contains("<g class=\"system\" data-system=\"0\" transform=\"translate(4 6)\">"));
        // The tie and the beam are filled shapes, the stems are stroked lines.
        assert_eq!(svg.matches("<polygon ").count(), 1);
        assert_eq!(svg.matches("stroke-width=\"0.12\"").count(), 4);
        assert_eq!(svg.matches("stroke-width=\"0.13\"").count(), 5);
        // No number has more than three decimals.
        for token in svg.split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-')) {
            if let Some((_, frac)) = token.split_once('.') {
                assert!(frac.len() <= 3, "too many decimals in {token:?}");
            }
        }
    }
}

#[test]
fn pdf_envelope_and_pages() {
    let eng = sample();
    let pdf = to_pdf(&eng, bravura());
    assert!(pdf.starts_with(b"%PDF-"));
    let text = String::from_utf8_lossy(&pdf);
    assert!(text.trim_end().ends_with("%%EOF"));
    assert_eq!(pdf, to_pdf(&eng, bravura()), "deterministic");
    assert!(text.contains("/Count 1"));
    // 44 x 16 sp at 1.75 mm = 77 x 28 mm = 218.268 x 79.370 pt.
    assert!(text.contains("[0 0 218.268 79.37]"), "media box");
    // One form per distinct glyph, however many instances.
    assert_eq!(text.matches("/Subtype /Form").count(), 3);
    // Text in the embedded text font: one Type0 font per face used, over a CID font with the
    // subset's CFF and a ToUnicode CMap.
    assert_eq!(text.matches("/Subtype /Type0").count(), 2);
    assert_eq!(text.matches("/Subtype /CIDFontType0C").count(), 2);
    assert_eq!(text.matches("/ToUnicode").count(), 2);
    assert!(text.contains("+TeXGyreSchola-Italic") && text.contains("+TeXGyreSchola-Bold"));
    assert!(!text.contains("Times") && !text.contains("(Allegro)"));
    assert!(text.contains("] TJ"));
}

#[test]
fn dump_lines_parse_and_boxes_are_sane() {
    let eng = sample();
    let f = bravura();
    let d = dump(&eng, f);
    assert_eq!(d, dump(&eng, f), "deterministic");
    let lines: Vec<&str> = d.lines().collect();
    assert_eq!(lines[0], "#ariolos-engrave-dump 2");
    assert_eq!(lines[1], "PAGE 0 44.000 16.000");
    assert_eq!(
        lines[2].split(' ').nth(2),
        Some("-"),
        "page items come before the first system"
    );
    let sys = lines.iter().position(|l| l.starts_with("SYSTEM")).unwrap();
    assert_eq!(lines[sys], "SYSTEM 0 0 4.000 6.000 0 0 0.000");

    let is_num3 = |s: &str| {
        let s = s.strip_prefix('-').unwrap_or(s);
        match s.split_once('.') {
            Some((i, fr)) => {
                !i.is_empty()
                    && i.bytes().all(|b| b.is_ascii_digit())
                    && fr.len() == 3
                    && fr.bytes().all(|b| b.is_ascii_digit())
            }
            None => false,
        }
    };
    let roles: BTreeSet<&str> = [
        Role::StaffLine,
        Role::Clef,
        Role::TimeSignature,
        Role::NoteHead,
        Role::Stem,
        Role::Beam,
        Role::Tie,
        Role::BarLine,
        Role::Tempo,
        Role::Title,
    ]
    .iter()
    .map(|r| role_name(*r))
    .collect();
    let mut by_role: BTreeMap<String, usize> = BTreeMap::new();
    let mut items = 0;
    for l in &lines[2..] {
        if l.starts_with("SYSTEM") {
            continue;
        }
        let p: Vec<&str> = l.splitn(12, ' ').collect();
        assert_eq!(p.len(), 12, "ITEM has 12 fields: {l}");
        assert_eq!(p[0], "ITEM");
        assert_eq!(p[1], "0");
        assert!(p[2] == "-" || p[2] == "0", "{l}");
        assert!(roles.contains(p[3]), "unknown role in {l}");
        assert!(p[4] == "-" || p[4].starts_with("upper.1:"), "{l}");
        assert!(p[5] == "-" || p[5] == "0", "{l}");
        // The hand-built sample has no addresses.
        assert_eq!(p[6], "-", "{l}");
        let b: Vec<f32> = p[7..11]
            .iter()
            .map(|s| {
                assert!(is_num3(s), "{s:?} is not a 3 decimal number in {l}");
                s.parse().unwrap()
            })
            .collect();
        assert!(b[0] <= b[2] && b[1] <= b[3], "inverted box in {l}");
        assert!(
            b[0] >= -1.0 && b[1] >= -1.0 && b[2] <= 45.0 && b[3] <= 17.0,
            "box leaves the page: {l}"
        );
        assert!(!p[11].is_empty());
        *by_role.entry(p[3].to_string()).or_default() += 1;
        items += 1;
    }
    assert_eq!(items, 1 + eng.pages[0].systems[0].items.len());
    assert_eq!(by_role["staff_line"], 5);
    assert_eq!(by_role["note_head"], 4);
    assert_eq!(by_role["stem"], 4);
    assert_eq!(by_role["time_signature"], 2);

    // The first note head: origin (9, 4) on the system at (4, 6), font box 0..1.18 by -0.5..0.5.
    let head = lines.iter().find(|l| l.contains(" note_head ")).unwrap();
    assert_eq!(
        *head,
        "ITEM 0 0 note_head upper.1:0 0 - 13.000 9.500 14.180 10.500 U+E0A4"
    );
    // A staff line: 34 sp long, 0.13 thick, centred on y = 6.
    let line0 = lines.iter().find(|l| l.contains(" staff_line ")).unwrap();
    assert_eq!(
        *line0,
        "ITEM 0 0 staff_line - 0 - 4.000 5.935 38.000 6.065 w=0.13"
    );
    // Text keeps its string; its box is the text font's.
    assert!(lines.iter().any(|l| l.ends_with(" \"Allegro\"")));
    // The tie's box is its curve's, not its control polygon's.
    let tie = lines.iter().find(|l| l.contains(" tie ")).unwrap();
    let p: Vec<&str> = tie.split(' ').collect();
    let top: f32 = p[8].parse().unwrap();
    assert!(top > 6.0 + 0.0 && top < 6.0 + 1.5, "tie top {top}");
}

#[test]
fn sample_renders_upright_and_on_the_staff() {
    let eng = sample();
    let dir = out_dir();

    let (svg_img, pdf_img) = render_pair(&eng, bravura(), &dir, "sample", 10.0);
    assert_eq!((svg_img.w, svg_img.h), (440, 160));
    check_staff_lines(&svg_img, 10.0, "svg");
    let pdf_px = 150.0 / 25.4 * STAFF_SPACE_MM;
    if let Some(img) = &pdf_img {
        // 77 x 28 mm at 150 dpi.
        assert!(
            (img.w as i32 - 455).abs() <= 1 && (img.h as i32 - 165).abs() <= 1,
            "{}x{}",
            img.w,
            img.h
        );
        check_staff_lines(img, pdf_px, "pdf");
    }

    let (svg_img, pdf_img) = render_pair(&without_staff_lines(&eng), bravura(), &dir, "sample-glyphs", 10.0);
    check_glyph_ink(&svg_img, 10.0, 0.2, "svg");
    if let Some(img) = &pdf_img {
        check_glyph_ink(img, pdf_px, 0.3, "pdf");
    }
}

/// Every glyph in `GLYPHS` on a grid, rendered through SVG and PDF, with both music fonts; the
/// ink of each cell must fill the glyph's font box. This checks the outline scale, the y flip and
/// the placement of every glyph the engraver knows, not only those of the sample, and for
/// Emmentaler also the glyphs made of several parts and those drawn from Bravura.
#[test]
fn every_known_glyph_renders_in_its_box() {
    for (f, stem) in [(bravura(), "gallery"), (emmentaler(), "gallery-emmentaler")] {
        glyph_gallery(f, stem);
    }
    // The curve-extrema bounds of the outlines are the boxes used above: sanity check one.
    let b = path_bounds(&bravura().outline(BRACE)).unwrap();
    assert!(
        (b.y1 - b.y0 - 4.0).abs() < 0.05,
        "the brace glyph is four spaces tall"
    );
    // Emmentaler's brace is the size LilyPond uses for a piano staff, 13.13 sp.
    let b = path_bounds(&emmentaler().outline(BRACE)).unwrap();
    assert!((b.y1 - b.y0 - 13.13).abs() < 0.05, "{b:?}");
}

fn glyph_gallery(f: &Font, stem: &str) {
    let dir = out_dir();
    // Cells as large as the font's largest glyph (Bravura: 12 x 13 sp; Emmentaler's brace is
    // over 13 sp tall), the origin as far in as its glyphs reach left and up.
    let boxes: Vec<Rect> = GLYPHS.iter().map(|g| f.bbox(g.1).unwrap()).collect();
    let left = boxes.iter().map(|b| -b.x0).fold(2.0f32, f32::max).ceil();
    let up = boxes.iter().map(|b| -b.y0).fold(6.0f32, f32::max).ceil() + 1.5;
    let cell_w = (left + boxes.iter().map(|b| b.x1).fold(0.0f32, f32::max) + 1.0).ceil().max(12.0);
    let cell_h = (up + boxes.iter().map(|b| b.y1).fold(0.0f32, f32::max) + 1.0).ceil().max(13.0);
    let cols = 9usize;
    let rows = GLYPHS.len().div_ceil(cols);
    let mut items = Vec::new();
    let mut placed = Vec::new();
    for (i, &(_, code)) in GLYPHS.iter().enumerate() {
        let (c, r) = (i % cols, i / cols);
        let (x, y) = (c as f32 * cell_w + left, r as f32 * cell_h + up);
        items.push(item(
            Shape::Glyph {
                code,
                x,
                y,
                scale: 1.0,
            },
            Role::Other,
            None,
            None,
        ));
        placed.push((code, x, y, c as f32 * cell_w, r as f32 * cell_h));
    }
    let eng = Engraving {
        pages: vec![Page {
            width: cols as f32 * cell_w,
            height: rows as f32 * cell_h,
            items,
            systems: vec![],
        }],
        elements: vec![],
        staff_space_mm: 1.0,
        warnings: Vec::new(),
    };
    let svg = page_svg(&eng, 0, f, &SvgOptions::default());
    let (ids, hrefs) = check_xml(&svg);
    assert_eq!(ids.len(), GLYPHS.len());
    assert_eq!(hrefs.len(), GLYPHS.len());
    // 8 px per sp for resvg; the PDF page is 1 mm per sp, so 150 dpi is 5.906 px per sp.
    let px = 8.0;
    let (svg_img, pdf_img) = render_pair(&eng, f, &dir, stem, px);

    for &(code, x, y, cx, cy) in &placed {
        let name = format!("{stem} {}", name_of(code).unwrap());
        let expect = glyph_box(f, code, x, y, 1.0);
        let cell = Rect::new(cx, cy, cx + cell_w, cy + cell_h);
        assert!(
            expect.x0 >= cell.x0 + 0.5
                && expect.x1 <= cell.x1 - 0.5
                && expect.y0 >= cell.y0 + 0.5
                && expect.y1 <= cell.y1 - 0.5,
            "{name} does not fit its cell: {expect:?}"
        );
        assert_ink(&svg_img, px, cell, expect, 0.25, &format!("svg {name}"));
        if let Some(img) = &pdf_img {
            assert_ink(img, 150.0 / 25.4, cell, expect, 0.4, &format!("pdf {name}"));
        }
    }
}
