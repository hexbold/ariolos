//! The title block of page 1: every `\header` field the front end reads is drawn, once, where
//! LilyPond's default title block has it (`layout/pages.rs`): dedication, title, subtitle and
//! subsubtitle centred, poet and meter at the left margin, composer, arranger and opus at the
//! right one, piece at the left above the first system, the copyright centred on the bottom
//! margin. The first system and the page breaks keep clear of the block and of the copyright,
//! a left and a right text that would meet go on two lines, and a text wider than the line is
//! wrapped at its spaces inside the margins (a word wider than the line set smaller).
//! Fixtures: `tests/fixtures/m4/header-*.ly`.

use std::collections::BTreeMap;
use std::path::PathBuf;

use ariolos_engrave::app::{self, Request};
use ariolos_engrave::dump::item_bounds;
use ariolos_engrave::layout::pages::{
    FOOT_PADDING, LINE_SKIP, PIECE_PADDING, SIDE_GAP, SUBSUBTITLE_SIZE, SUBTITLE_SIZE, TEXT_SIZE, TITLE_PADDING, TITLE_SIZE, WRAP_SKIP,
};
use ariolos_engrave::layout::{Options, PageMetrics, PageSetup};
use ariolos_engrave::scene::{Engraving, HeaderField, Page, Rect, Role, Shape, TextAnchor, TextStyle};
use ariolos_engrave::{engrave, text};

fn fixture(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/m4").join(format!("{name}.ly"));
    std::fs::read_to_string(path).unwrap()
}

fn engrave_ok(src: &str) -> Engraving {
    engrave(src, &Options::default()).unwrap_or_else(|e| panic!("refused: {e}")).0
}

/// The default page in staff spaces.
fn metrics() -> PageMetrics {
    PageMetrics::from_setup(&PageSetup::default(), Options::default().staff_space_mm)
}

/// One staff of `bars` bars under the given header fields (`name = "text"` each).
fn piece(fields: &[(&str, &str)], bars: usize) -> String {
    let header: String = fields.iter().map(|(k, v)| format!("  {k} = \"{v}\"\n")).collect();
    let defs: String = (1..=bars).map(|n| format!("mel.{n} = {{ c''4 d''4 e''4 f''4 }}\n")).collect();
    let refs: String = (1..=bars).map(|n| format!("\\mel.{n} | ")).collect();
    format!(
        "\\version \"2.26.0\"\n\\language \"english\"\n\\header {{\n{header}  tagline = ##f\n}}\n{defs}\
         mel = {{ \\clef treble \\key c \\major \\time 4/4 {refs}\\bar \"|.\" }}\n\
         \\score {{ \\new Staff \\mel \\layout {{}} \\midi {{}} }}\n"
    )
}

/// A drawn header text.
#[derive(Debug, Clone)]
struct Line {
    text: String,
    x: f32,
    /// Baseline.
    y: f32,
    size: f32,
    style: TextStyle,
    anchor: TextAnchor,
    ink: Rect,
}

/// The header texts of a page by field name; panics when a field is drawn twice or an item
/// of the title role is not a header text.
fn lines(eng: &Engraving, page: &Page) -> BTreeMap<String, Line> {
    let mut out = BTreeMap::new();
    for it in page.items.iter().filter(|it| it.role == Role::Title) {
        let Shape::Text { text: t, x, y, size, style, anchor } = &it.shape else { panic!("a title item that is no text") };
        let address = eng.address(&it.addr);
        let name = address.strip_prefix("h:").unwrap_or_else(|| panic!("address {address}")).to_string();
        let ink = text::bounds(t, *x, *y, *size, *style, *anchor);
        let line = Line { text: t.clone(), x: *x, y: *y, size: *size, style: *style, anchor: *anchor, ink };
        assert!(out.insert(name.clone(), line).is_none(), "{name} drawn twice");
    }
    out
}

/// The lowest ink of the title block (the copyright is not part of it).
fn block_bottom(lines: &BTreeMap<String, Line>) -> f32 {
    lines.iter().filter(|(k, _)| *k != "copyright").map(|(_, l)| l.ink.y1).fold(f32::NEG_INFINITY, f32::max)
}

/// Top and bottom of the ink of a page's systems, in page coordinates.
fn systems_ink(page: &Page) -> (f32, f32) {
    let f = ariolos_engrave::DEFAULT_FONT.font();
    let mut ink = (f32::INFINITY, f32::NEG_INFINITY);
    for sys in &page.systems {
        for it in &sys.items {
            let b = item_bounds(&it.shape, f);
            ink = (ink.0.min(b.y0 + sys.origin.1), ink.1.max(b.y1 + sys.origin.1));
        }
    }
    ink
}

fn overlap(a: &Rect, b: &Rect) -> bool {
    a.x0 < b.x1 && b.x0 < a.x1 && a.y0 < b.y1 && b.y0 < a.y1
}

/// No two header texts print over each other.
fn assert_disjoint(lines: &BTreeMap<String, Line>) {
    let all: Vec<(&String, &Line)> = lines.iter().collect();
    for (i, (a, la)) in all.iter().enumerate() {
        for (b, lb) in &all[i + 1..] {
            assert!(!overlap(&la.ink, &lb.ink), "{a} and {b} overprint: {:?} {:?}", la.ink, lb.ink);
        }
    }
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.02
}

#[test]
fn every_header_field_is_drawn_once_with_its_address() {
    let src = fixture("header-all-fields");
    let eng = engrave_ok(&src);
    assert_eq!(eng.pages.len(), 1);
    let drawn = lines(&eng, &eng.pages[0]);
    let want = [
        ("dedication", "Dedication"),
        ("title", "Title"),
        ("subtitle", "Subtitle"),
        ("subsubtitle", "Subsubtitle"),
        ("poet", "Poet"),
        ("composer", "Composer"),
        ("meter", "Meter"),
        ("arranger", "Arranger"),
        ("piece", "Piece"),
        ("opus", "Op. 1"),
        ("copyright", "Copyright"),
    ];
    let got: Vec<(&str, &str)> = drawn.iter().map(|(k, l)| (k.as_str(), l.text.as_str())).collect();
    let mut sorted = want.to_vec();
    sorted.sort();
    assert_eq!(got, sorted);
    // Every field the scene knows is one of them.
    assert_eq!(HeaderField::ALL.len(), want.len());
    assert!(HeaderField::ALL.iter().all(|f| drawn.contains_key(f.name())));
}

#[test]
fn the_reply_and_the_pdf_carry_every_field() {
    let src = fixture("header-all-fields");
    let req = Request::default();
    let reply: serde_json::Value = serde_json::from_str(&app::reply(&src, &req).unwrap()).unwrap();
    assert_eq!(reply["warnings"].as_array().map(Vec::len), Some(0), "{}", reply["warnings"]);
    let svg = reply["pages"][0]["svg"].as_str().unwrap();
    let pdf = app::pdf(&src, &req).unwrap();
    for f in HeaderField::ALL {
        let name = f.name();
        assert_eq!(svg.matches(&format!("data-a=\"h:{name}\"")).count(), 1, "{name} in the reply");
        // The PDF is another one without the field's line in the source.
        let without: String = src.lines().filter(|l| !l.trim_start().starts_with(&format!("{name} ="))).map(|l| format!("{l}\n")).collect();
        assert_ne!(without, src);
        assert!(app::pdf(&without, &req).unwrap() != pdf, "{name} in the PDF");
    }
}

#[test]
fn the_fields_stand_where_lilyponds_title_block_has_them() {
    let pm = metrics();
    let eng = engrave_ok(&fixture("header-all-fields"));
    let page = &eng.pages[0];
    let l = lines(&eng, page);
    let (left, right) = (pm.left, pm.width - pm.right);
    let centre = (left + right) / 2.0;

    // The centred lines from the top: dedication, title, subtitle, subsubtitle.
    let centred = [
        ("dedication", TEXT_SIZE, TextStyle::Regular),
        ("title", TITLE_SIZE, TextStyle::Bold),
        ("subtitle", SUBTITLE_SIZE, TextStyle::Bold),
        ("subsubtitle", SUBSUBTITLE_SIZE, TextStyle::Bold),
    ];
    for (name, size, style) in centred {
        let t = &l[name];
        assert!(t.anchor == TextAnchor::Middle && close(t.x, centre), "{name}: {t:?}");
        assert!(t.size == size && t.style == style, "{name}: {t:?}");
    }
    for pair in centred.windows(2) {
        assert!(l[pair[0].0].y < l[pair[1].0].y, "{} above {}", pair[0].0, pair[1].0);
    }
    assert!(l["dedication"].ink.y0 >= pm.top, "inside the top margin");

    // Left and right texts at the margins, at the text size, a pair on one baseline.
    for (a, b) in [("poet", "composer"), ("meter", "arranger"), ("piece", "opus")] {
        let (ta, tb) = (&l[a], &l[b]);
        assert!(ta.anchor == TextAnchor::Start && close(ta.x, left), "{a}: {ta:?}");
        assert!(tb.anchor == TextAnchor::End && close(tb.x, right), "{b}: {tb:?}");
        assert!(close(ta.ink.x0, left) || ta.ink.x0 > left, "{a} starts at the left margin");
        assert!(tb.ink.x1 <= right + 0.02, "{b} ends at the right margin");
        assert_eq!(ta.y, tb.y, "{a} and {b} share a baseline");
        for t in [ta, tb] {
            assert!(t.size == TEXT_SIZE && t.style == TextStyle::Regular, "{t:?}");
        }
    }
    assert!(l["subsubtitle"].y < l["poet"].y);
    assert!(close(l["meter"].y - l["poet"].y, LINE_SKIP));
    // The piece and opus line: PIECE_PADDING of white under the ink above it.
    let above = l.iter().filter(|(k, _)| !["piece", "opus", "copyright"].contains(&k.as_str())).map(|(_, t)| t.ink.y1).fold(f32::NEG_INFINITY, f32::max);
    let top = l["piece"].ink.y0.min(l["opus"].ink.y0);
    assert!(close(top - above, PIECE_PADDING), "{}", top - above);

    // The first system's ink TITLE_PADDING under the whole block's.
    let (sys_top, sys_bottom) = systems_ink(page);
    assert!(close(sys_top - block_bottom(&l), TITLE_PADDING), "{}", sys_top - block_bottom(&l));

    // The copyright: centred, its ink on the bottom margin, under the music.
    let c = &l["copyright"];
    assert!(c.anchor == TextAnchor::Middle && close(c.x, centre) && c.size == TEXT_SIZE && c.style == TextStyle::Regular, "{c:?}");
    assert!(close(c.ink.y1, page.height - pm.bottom), "{:?} on a page of {}", c.ink, page.height);
    assert!(sys_bottom < c.ink.y0);
    assert_disjoint(&l);
}

#[test]
fn the_opus_stands_under_the_composer() {
    let pm = metrics();
    for name in ["header-opus", "header-opus-text"] {
        let eng = engrave_ok(&fixture(name));
        let page = &eng.pages[0];
        let l = lines(&eng, page);
        assert_eq!(l.keys().map(String::as_str).collect::<Vec<_>>(), ["composer", "opus", "title"], "{name}");
        let (composer, opus) = (&l["composer"], &l["opus"]);
        assert!(opus.anchor == TextAnchor::End && close(opus.x, pm.width - pm.right), "{name}: {opus:?}");
        assert!(opus.size == TEXT_SIZE && opus.style == TextStyle::Regular);
        assert!(close(opus.ink.y0 - composer.ink.y1, PIECE_PADDING), "{name}: {}", opus.ink.y0 - composer.ink.y1);
        let (sys_top, _) = systems_ink(page);
        assert!(close(sys_top - opus.ink.y1, TITLE_PADDING), "{name}: {}", sys_top - opus.ink.y1);
        assert_disjoint(&l);
    }
}

#[test]
fn a_suite_parts_movement_title_stands_at_the_left_margin_above_the_first_system() {
    let pm = metrics();
    let eng = engrave_ok(&fixture("header-suite-part"));
    let page = &eng.pages[0];
    let l = lines(&eng, page);
    assert_eq!(l.keys().map(String::as_str).collect::<Vec<_>>(), ["arranger", "composer", "opus", "piece", "poet", "subtitle", "title"]);
    let p = &l["piece"];
    assert_eq!(p.text, "2. The Second Part");
    // At the page margin, not at the first system's indent.
    assert!(p.anchor == TextAnchor::Start && close(p.x, pm.left), "{p:?}");
    assert!(page.systems[0].origin.0 > pm.left + 1.0);
    // Under the rest of the block, on the opus's baseline, above the first system.
    for name in ["title", "subtitle", "poet", "composer", "arranger"] {
        assert!(l[name].ink.y1 < p.ink.y0, "{name} above the piece");
    }
    assert_eq!(p.y, l["opus"].y);
    assert_eq!(l["poet"].y, l["composer"].y);
    assert!(close(l["arranger"].y - l["composer"].y, LINE_SKIP));
    let (sys_top, _) = systems_ink(page);
    assert!(sys_top - p.ink.y1 >= TITLE_PADDING - 0.02 && sys_top - p.ink.y1 < 2.0, "{}", sys_top - p.ink.y1);
    assert_disjoint(&l);
}

#[test]
fn a_left_and_a_right_text_that_would_meet_take_two_lines() {
    let pm = metrics();
    let (left, right) = (pm.left, pm.width - pm.right);
    let long_left = "Words after an old ballad of the northern coast, freely translated";
    let long_right = "Music by a composer whose name is long, arranged for small orchestra";
    assert!(text::measure(long_left, TEXT_SIZE, TextStyle::Regular) < right - left, "one text fits its line");
    assert!(text::measure(long_left, TEXT_SIZE, TextStyle::Regular) + text::measure(long_right, TEXT_SIZE, TextStyle::Regular) > right - left);
    for (a, b) in [("poet", "composer"), ("meter", "arranger"), ("piece", "opus")] {
        // Long texts on one pair, short ones on the others.
        let mut fields = vec![("title", "Title"), ("poet", "Poet"), ("composer", "Composer"), ("meter", "Meter"), ("arranger", "Arranger")];
        fields.extend([("piece", "Piece"), ("opus", "Op. 1"), ("copyright", "Copyright")]);
        for f in &mut fields {
            if f.0 == a {
                f.1 = long_left;
            } else if f.0 == b {
                f.1 = long_right;
            }
        }
        let eng = engrave_ok(&piece(&fields, 2));
        let page = &eng.pages[0];
        let l = lines(&eng, page);
        assert_eq!(l.len(), fields.len());
        assert_disjoint(&l);
        // The right text on a line of its own under the left one, both still at their margins.
        assert!(l[b].y > l[a].y, "{b} under {a}");
        assert!(l[a].ink.y1 < l[b].ink.y0);
        assert!(close(l[a].x, left) && close(l[b].x, right) && l[b].ink.x0 >= left - 0.02);
        // The other pairs keep one baseline, and the music stays under the taller block.
        for (c, d) in [("poet", "composer"), ("meter", "arranger"), ("piece", "opus")] {
            if c != a {
                assert_eq!(l[c].y, l[d].y, "{c} and {d}");
            }
        }
        let (sys_top, _) = systems_ink(page);
        assert!(close(sys_top - block_bottom(&l), TITLE_PADDING), "{a}: {}", sys_top - block_bottom(&l));
    }
    // Two texts with SIDE_GAP of white between them still share their line.
    let half = |n: usize| "n".repeat(n);
    let fits = (1..200).rev().map(half).find(|t| 2.0 * text::measure(t, TEXT_SIZE, TextStyle::Regular) + SIDE_GAP <= right - left).unwrap();
    let eng = engrave_ok(&piece(&[("poet", &fits), ("composer", &fits)], 2));
    let l = lines(&eng, &eng.pages[0]);
    assert_eq!(l["poet"].y, l["composer"].y);
    assert!(l["composer"].ink.x0 - l["poet"].ink.x1 >= SIDE_GAP - 0.5, "{:?} {:?}", l["poet"].ink, l["composer"].ink);
    let wider = format!("{fits}n");
    let eng = engrave_ok(&piece(&[("poet", &wider), ("composer", &wider)], 2));
    let l = lines(&eng, &eng.pages[0]);
    assert!(close(l["composer"].y - l["poet"].y, LINE_SKIP));
}

#[test]
fn empty_fields_are_not_drawn_and_take_no_room() {
    let plain = engrave_ok(&piece(&[("title", "Title"), ("composer", "Composer")], 2));
    let empty = [("title", "Title"), ("subtitle", ""), ("composer", "Composer"), ("meter", ""), ("opus", ""), ("piece", ""), ("copyright", "")];
    let eng = engrave_ok(&piece(&empty, 2));
    let l = lines(&eng, &eng.pages[0]);
    assert_eq!(l.keys().map(String::as_str).collect::<Vec<_>>(), ["composer", "title"]);
    // The page is the one without them: the same lines, the system where it was.
    let p = lines(&plain, &plain.pages[0]);
    for name in ["title", "composer"] {
        assert_eq!((l[name].x, l[name].y), (p[name].x, p[name].y), "{name}");
    }
    assert_eq!(eng.pages[0].items.len(), plain.pages[0].items.len());
    assert_eq!(eng.pages[0].systems[0].origin, plain.pages[0].systems[0].origin);
}

#[test]
fn page_one_keeps_its_systems_between_the_block_and_the_copyright() {
    let all = [
        ("dedication", "Dedication"),
        ("title", "Title"),
        ("subtitle", "Subtitle"),
        ("subsubtitle", "Subsubtitle"),
        ("poet", "Poet"),
        ("composer", "Composer"),
        ("meter", "Meter"),
        ("arranger", "Arranger"),
        ("piece", "Piece"),
        ("opus", "Op. 1"),
        ("copyright", "Copyright"),
    ];
    let mut full_pages = 0;
    let mut fewer = 0;
    // From one page that is not full to several pages, page 1 stretched or squeezed.
    for bars in (20..=200).step_by(12) {
        let eng = engrave_ok(&piece(&all, bars));
        let page = &eng.pages[0];
        let l = lines(&eng, page);
        assert_eq!(l.len(), all.len(), "{bars} bars");
        let (top, bottom) = systems_ink(page);
        assert!(top >= block_bottom(&l) + TITLE_PADDING - 0.05, "{bars} bars: first system {top}, block {}", block_bottom(&l));
        let c = &l["copyright"];
        assert!(bottom <= c.ink.y0 - FOOT_PADDING + 0.05, "{bars} bars: systems end at {bottom}, copyright from {}", c.ink.y0);
        // The header is page 1's alone.
        for later in &eng.pages[1..] {
            assert!(later.items.iter().all(|it| it.role != Role::Title), "{bars} bars");
        }
        // The block and the copyright cost page 1 room: never more systems than under a title.
        let plain = engrave_ok(&piece(&[("title", "Title")], bars));
        assert!(eng.pages.len() >= plain.pages.len(), "{bars} bars");
        assert!(page.systems.len() <= plain.pages[0].systems.len(), "{bars} bars");
        if eng.pages.len() > 1 {
            full_pages += 1;
            fewer += usize::from(page.systems.len() < plain.pages[0].systems.len());
        }
    }
    assert!(full_pages >= 5, "{full_pages} pieces of several pages");
    assert!(fewer >= 1, "the taller block never moved a system to page 2");
}

/// `staves` staves of two bars under a title and a copyright: one system, alone on page 1.
fn tall(staves: usize) -> String {
    let mut s = String::from("\\version \"2.26.0\"\n\\language \"english\"\n\\header { title = \"Tall\" copyright = \"Copyright\" tagline = ##f }\n");
    let names: Vec<String> = (0..staves).map(|k| format!("s{}{}", (b'a' + (k / 26) as u8) as char, (b'a' + (k % 26) as u8) as char)).collect();
    for n in &names {
        s.push_str(&format!("{n}.1 = {{ c''1 }}\n{n}.2 = {{ g'1 }}\n"));
        s.push_str(&format!("{n}Part = {{ \\clef treble \\key d \\major \\time 4/4 \\{n}.1 | \\{n}.2 | \\bar \"|.\" }}\n"));
    }
    let body: String = names.iter().map(|n| format!("    \\new Staff \\{n}Part\n")).collect();
    s.push_str(&format!("\\score {{\n  <<\n{body}  >>\n  \\layout {{}}\n}}\n"));
    s
}

#[test]
fn a_system_alone_on_page_one_ends_above_the_copyright() {
    let pm = metrics();
    let mut squeezed = 0;
    let mut longer = 0;
    // From a system with room to spare to one that is squeezed and one that makes its page longer.
    for staves in (8..=48).step_by(2) {
        let eng = engrave_ok(&tall(staves));
        let page = &eng.pages[0];
        assert_eq!(page.systems.len(), 1, "{staves} staves");
        let l = lines(&eng, page);
        let c = &l["copyright"];
        let (_, bottom) = systems_ink(page);
        assert!(bottom <= c.ink.y0 - FOOT_PADDING + 0.05, "{staves} staves: the system ends at {bottom}, copyright from {}", c.ink.y0);
        assert!(close(c.ink.y1, page.height - pm.bottom), "{staves} staves: {:?} on a page of {}", c.ink, page.height);
        let tops = &page.systems[0].staff_tops;
        squeezed += usize::from(tops.windows(2).any(|w| w[1] - w[0] < 12.9) && page.height == pm.height);
        longer += usize::from(page.height > pm.height);
    }
    assert!(squeezed >= 1 && longer >= 1, "{squeezed} squeezed, {longer} on a longer page");
}

#[test]
fn a_text_wider_than_the_line_is_wrapped_inside_the_margins() {
    let src = fixture("header-long-texts");
    let (eng, warnings) = engrave(&src, &Options::default()).unwrap_or_else(|e| panic!("refused: {e}"));
    assert!(warnings.is_empty() && eng.warnings.is_empty(), "{warnings:?} {:?}", eng.warnings);
    let pm = metrics();
    let (left, right) = (pm.left, pm.width - pm.right);
    let page = &eng.pages[0];
    // Every header text by field, in drawing order.
    let mut fields: BTreeMap<String, Vec<Line>> = BTreeMap::new();
    for it in page.items.iter().filter(|it| it.role == Role::Title) {
        let Shape::Text { text: t, x, y, size, style, anchor } = &it.shape else { panic!("a title item that is no text") };
        let name = eng.address(&it.addr).strip_prefix("h:").unwrap().to_string();
        let ink = text::bounds(t, *x, *y, *size, *style, *anchor);
        fields.entry(name).or_default().push(Line { text: t.clone(), x: *x, y: *y, size: *size, style: *style, anchor: *anchor, ink });
    }
    let header = ariolos_engrave::front::build(&src).unwrap().0.header;
    let all: Vec<&Line> = fields.values().flatten().collect();
    for (name, lines) in &fields {
        // The words of the field, in order, line after line, each line inside the margins.
        let field = HeaderField::ALL.into_iter().find(|f| f.name() == name).unwrap();
        let joined: Vec<&str> = lines.iter().map(|l| l.text.as_str()).collect();
        assert_eq!(joined.join(" "), header.text(field).unwrap().split_whitespace().collect::<Vec<_>>().join(" "), "{name}");
        for l in lines {
            assert!(l.ink.x0 >= left - 0.02 && l.ink.x1 <= right + 0.02, "{name}: {:?} between {left} and {right}", l.ink);
            assert!(text::measure(&l.text, l.size, l.style) <= right - left + 0.02, "{name}: {}", l.text);
        }
        // As even as their number allows: no line is left with a short word or two.
        let widths: Vec<f32> = lines.iter().map(|l| text::measure(&l.text, l.size, l.style)).collect();
        let widest = widths.iter().copied().fold(0.0, f32::max);
        assert!(widths.iter().all(|w| *w >= 0.5 * widest), "{name}: lines {widths:?} wide");
        // Wrapped lines follow each other by the wrapped baseline skip at their size.
        for w in lines.windows(2) {
            assert_eq!(w[0].anchor, w[1].anchor, "{name}");
            assert!((w[1].y - w[0].y - WRAP_SKIP * w[0].size.max(w[1].size) / TEXT_SIZE).abs() < 0.02, "{name}: {} to {}", w[0].y, w[1].y);
        }
    }
    for name in ["dedication", "title", "piece", "copyright"] {
        assert!(fields[name].len() >= 2, "{name} on one line");
    }
    assert_eq!(fields["composer"].len(), 1);
    assert_eq!(fields["title"][0].size, TITLE_SIZE);
    // The address alone is wider than the line: set smaller, it fills the line.
    let address = fields["copyright"].iter().find(|l| l.text.starts_with("https://")).unwrap();
    assert!(address.size < TEXT_SIZE && (text::measure(&address.text, address.size, address.style) - (right - left)).abs() < 0.05);
    // Nothing overprints, the music keeps clear of the block, the copyright's last line ends on
    // the bottom margin and the music above its first.
    for (i, a) in all.iter().enumerate() {
        for b in &all[i + 1..] {
            assert!(!overlap(&a.ink, &b.ink), "{} and {} overprint", a.text, b.text);
        }
    }
    let block = all.iter().filter(|l| l.y < page.height / 2.0).map(|l| l.ink.y1).fold(f32::NEG_INFINITY, f32::max);
    let foot = &fields["copyright"];
    let (top, bottom) = systems_ink(page);
    assert!(top >= block + TITLE_PADDING - 0.05, "first system {top}, block {block}");
    assert!(close(foot.last().unwrap().ink.y1, page.height - pm.bottom));
    assert!(bottom <= foot[0].ink.y0 - FOOT_PADDING + 0.05, "systems end at {bottom}, copyright from {}", foot[0].ink.y0);
}
