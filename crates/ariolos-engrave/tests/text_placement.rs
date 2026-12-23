//! Text and marks set as LilyPond 2.26 sets them (measured on its PDFs, numbers in the
//! constants' comments): tempo marks "Andante (♩ = 72)" at the text size with their ink 0.8
//! from the staff, the title block's ink 0.5 above the first system, italic tuplet numbers at
//! the beam, dynamics 0.6 from the staff and from the notes by the ink of their letters,
//! instrument names centred on their staves by their ink.

use ariolos_engrave::dump::item_bounds;
use ariolos_engrave::layout::tuplets::{BEAM_GAP, NUMBER_SIZE};
use ariolos_engrave::layout::Options;
use ariolos_engrave::scene::{Engraving, Item, Rect, Role, Shape, System, TextStyle};
use ariolos_engrave::{engrave, text};

fn engrave_ok(src: &str) -> Engraving {
    engrave(src, &Options::default()).unwrap_or_else(|e| panic!("refused: {e}")).0
}

fn fixture(dir: &str, name: &str) -> Engraving {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/{dir}/{name}.ly"));
    engrave_ok(&std::fs::read_to_string(path).unwrap())
}

fn first_system(eng: &Engraving) -> &System {
    &eng.pages[0].systems[0]
}

/// One staff of four bars of `bar`, with `head` before the first bar (tempo marks).
fn one_staff(head: &str, bar: &str) -> String {
    format!(
        "\\version \"2.26.0\"\n\\language \"english\"\n\\header {{ title = \"Title\" tagline = ##f }}\n\
         mel.1 = {{ {bar} }}\nmel.2 = {{ {bar} }}\n\
         mel = {{ \\clef treble \\key c \\major \\time 4/4 {head} \\mel.1 | \\mel.2 | \\bar \"|.\" }}\n\
         \\score {{ \\new Staff \\mel \\layout {{}} \\midi {{}} }}\n"
    )
}

fn texts(sys: &System, role: Role) -> Vec<(&Item, String, TextStyle, f32)> {
    sys.items
        .iter()
        .filter(|it| it.role == role)
        .filter_map(|it| match &it.shape {
            Shape::Text { text, style, size, .. } => Some((it, text.clone(), *style, *size)),
            _ => None,
        })
        .collect()
}

#[test]
fn tempo_marks_read_like_lilyponds() {
    let f = ariolos_engrave::DEFAULT_FONT.font();
    let eng = engrave_ok(&one_staff("\\tempo \"Andante\" 4 = 72", "c''4 c''4 c''4 c''4"));
    let sys = first_system(&eng);
    let t = texts(sys, Role::Tempo);
    let words: Vec<(&str, TextStyle)> = t.iter().map(|(_, s, st, _)| (s.as_str(), *st)).collect();
    assert_eq!(words, [("Andante", TextStyle::Bold), ("(", TextStyle::Regular), ("= 72)", TextStyle::Regular)]);
    assert!(t.iter().all(|x| (x.3 - 2.2).abs() < 1e-4), "LilyPond's text size");
    // The note: a full-size note at font size -1, its head on the baseline, "(" ending where it
    // starts.
    let note = sys.items.iter().find(|it| it.role == Role::Tempo && matches!(it.shape, Shape::Glyph { .. })).unwrap();
    let Shape::Glyph { scale, .. } = note.shape else { unreachable!() };
    assert!((scale - 0.8909).abs() < 1e-3, "{scale}");
    let nb = item_bounds(&note.shape, f);
    let paren = item_bounds(&t[1].0.shape, f);
    assert!((nb.x0 - paren.x1).abs() < 0.01, "{nb:?} {paren:?}");
    // About 3.16 sp from the head's foot to the stem's end, as LilyPond's (15.8 pt).
    assert!((nb.y1 - nb.y0 - 3.16).abs() < 0.05, "{nb:?}");
    // Over notes inside the staff the mark's lowest ink (the bracket) is 0.8 above the top
    // line's edge.
    let lowest = sys.items.iter().filter(|it| it.role == Role::Tempo).map(|it| item_bounds(&it.shape, f).y1).fold(f32::NEG_INFINITY, f32::max);
    let edge = sys.staff_tops[0] - f.defaults().staff_line_thickness / 2.0;
    assert!((edge - lowest - 0.8).abs() < 0.02, "{}", edge - lowest);

    // Without a word: no brackets.
    let eng = engrave_ok(&one_staff("\\tempo 4. = 60", "c''4 c''4 c''4 c''4"));
    let t = texts(first_system(&eng), Role::Tempo);
    let words: Vec<&str> = t.iter().map(|x| x.1.as_str()).collect();
    assert_eq!(words, ["= 60"]);
}

#[test]
fn title_block_ink_keeps_lilyponds_padding() {
    let f = ariolos_engrave::DEFAULT_FONT.font();
    // A title with a descender and one without: the first system's ink 0.5 under the title's.
    for title in ["Rests", "Dynamics"] {
        let src = one_staff("", "c''4 c''4 c''4 c''4").replace("title = \"Title\"", &format!("title = \"{title}\""));
        let eng = engrave_ok(&src);
        let page = &eng.pages[0];
        let it = page.items.iter().find(|it| it.role == Role::Title).unwrap();
        let Shape::Text { text: t, x, y, size, style, anchor } = &it.shape else { panic!() };
        let ink = text::bounds(t, *x, *y, *size, *style, *anchor);
        let sys = &page.systems[0];
        let top = sys.items.iter().map(|it| item_bounds(&it.shape, f).y0).fold(f32::INFINITY, f32::min) + sys.origin.1;
        assert!((top - ink.y1 - 0.5).abs() < 0.02, "{title}: {}", top - ink.y1);
    }
}

#[test]
fn tuplet_numbers_are_italic_text_at_the_beam() {
    let f = ariolos_engrave::DEFAULT_FONT.font();
    let eng = fixture("m2", "curves-tuplets");
    let sys = first_system(&eng);
    let nums = texts(sys, Role::Tuplet);
    assert!(!nums.is_empty());
    for (it, s, style, size) in &nums {
        assert_eq!(*style, TextStyle::Italic);
        assert_eq!(*size, NUMBER_SIZE);
        assert!(s.chars().all(|c| c.is_ascii_digit()), "{s}");
        // A "3" is about LilyPond's 1.255 sp high.
        let b = item_bounds(&it.shape, f);
        if s == "3" {
            assert!((b.y1 - b.y0 - 1.255).abs() < 0.03, "{b:?}");
        }
    }
    // The first tuplet (c'' d'' e'' beamed, stems down): the number BEAM_GAP under the beam at
    // its centre.
    let first = nums.iter().map(|x| item_bounds(&x.0.shape, f)).min_by(|a, b| a.x0.total_cmp(&b.x0)).unwrap();
    let cx = (first.x0 + first.x1) / 2.0;
    let beam_bottom = sys
        .items
        .iter()
        .filter(|it| it.role == Role::Beam)
        .filter_map(|it| match &it.shape {
            Shape::Polygon { points } => {
                let b = item_bounds(&it.shape, f);
                (b.x0 <= cx && cx <= b.x1).then(|| bottom_at(points, cx))
            }
            _ => None,
        })
        .flatten()
        .fold(f32::NEG_INFINITY, f32::max);
    assert!((first.y0 - beam_bottom - BEAM_GAP).abs() < 0.05, "{}", first.y0 - beam_bottom);
}

/// Lowest y of a convex polygon's edges at x.
fn bottom_at(points: &[(f32, f32)], x: f32) -> Option<f32> {
    let n = points.len();
    (0..n)
        .filter_map(|i| {
            let (p, q) = (points[i], points[(i + 1) % n]);
            let (lo, hi) = if p.0 <= q.0 { (p, q) } else { (q, p) };
            (hi.0 - lo.0 > 1e-6 && lo.0 <= x && x <= hi.0).then(|| lo.1 + (hi.1 - lo.1) * (x - lo.0) / (hi.0 - lo.0))
        })
        .reduce(f32::max)
}

#[test]
fn dynamics_keep_lilyponds_distances_by_their_letters() {
    let f = ariolos_engrave::DEFAULT_FONT.font();
    let lt = f.defaults().staff_line_thickness;
    // Nothing below the staff: the f's ascender 0.6 under the bottom line's edge.
    let eng = engrave_ok(&one_staff("", "g'4\\f g'4 g'4 g'4"));
    let sys = first_system(&eng);
    let d = sys.items.iter().find(|it| it.role == Role::Dynamic).unwrap();
    let b = item_bounds(&d.shape, f);
    let edge = sys.staff_tops[0] + 4.0 + lt / 2.0;
    assert!((b.y0 - edge - 0.6).abs() < 0.02, "{}", b.y0 - edge);
    // "mf" under a stem down to 5.5: the m 0.6 under the stem's end, the f's ascender beside
    // the stem may reach higher (LilyPond: m 0.60 under it, f 0.3 right of it).
    let eng = engrave_ok(&one_staff("", "b'4\\mf b'4 b'4 b'4"));
    let sys = first_system(&eng);
    let d = sys.items.iter().find(|it| it.role == Role::Dynamic).unwrap();
    let Shape::Glyph { y: base, .. } = d.shape else { panic!() };
    let stem = sys.items.iter().filter(|it| it.role == Role::Stem && it.element == d.element).map(|it| item_bounds(&it.shape, f)).next().unwrap();
    let m_top = base - f.bbox(ariolos_engrave::smufl::DYNAMIC_MEZZO).map_or(0.0, |r: Rect| -r.y0);
    assert!((m_top - stem.y1 - 0.6).abs() < 0.02, "{}", m_top - stem.y1);
    assert!(item_bounds(&d.shape, f).y0 < stem.y1, "the f's ascender beside the stem");
}

#[test]
fn instrument_names_centre_their_ink_on_their_staves() {
    let eng = fixture("m3", "labels-orchestra");
    let sys = first_system(&eng);
    let mut n = 0;
    for it in sys.items.iter().filter(|it| it.role == Role::InstrumentName) {
        let Shape::Text { text: t, x, y, size, style, anchor } = &it.shape else { continue };
        let staff = it.staff.unwrap() as usize;
        let ink = text::bounds(t, *x, *y, *size, *style, *anchor);
        // Staff names (one staff each) only: the group names stand on their groups.
        let centre = sys.staff_tops[staff] + 2.0;
        if ((ink.y0 + ink.y1) / 2.0 - centre).abs() < 0.01 {
            n += 1;
        }
    }
    assert!(n >= 10, "{n} names centred on their staff");
}
