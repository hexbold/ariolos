//! Rows of dynamics and texts across bar lines, and beside the words of spelled-out crescendos:
//! neighbours of one lane stand in one row, each at its note, with the lane's gap between them,
//! in both fonts, at every staff size and on the endless strip. The bar gives the room
//! (`marks::joint_rods`, `marks::lane_rods`).

use ariolos_engrave::dump::item_bounds;
use ariolos_engrave::engrave_with_font;
use ariolos_engrave::font::MusicFont;
use ariolos_engrave::layout::Options;
use ariolos_engrave::scene::{Engraving, Item, Role, Shape};

fn fixture(name: &str) -> String {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/m4/{name}.ly"));
    std::fs::read_to_string(path).unwrap()
}

/// `check` on the engraving of `src` in both fonts, on pages of several staff sizes and as a strip.
fn each(src: &str, check: impl Fn(&Engraving, &str, MusicFont)) {
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        for mm in [1.4, 1.75, 2.2, 2.6, 3.0] {
            let (eng, _) = engrave_with_font(src, &Options { staff_space_mm: mm, ..Options::default() }, font).unwrap();
            check(&eng, &format!("{font:?} {mm} mm"), font);
        }
        check(&engrave_with_font(src, &Options::endless(), font).unwrap().0, &format!("{font:?} strip"), font);
    }
}

fn baseline(it: &Item) -> Option<f32> {
    match it.shape {
        Shape::Glyph { y, .. } | Shape::Text { y, .. } => Some(y),
        _ => None,
    }
}

/// Every system's dynamics and texts stand on one baseline, `gap` apart, and as many as `count`
/// over the piece.
fn one_row(name: &str, count: usize, gap: f32) {
    each(&fixture(name), |eng, at, font| {
        let f = font.font();
        let mut seen = 0;
        for s in eng.pages.iter().flat_map(|p| &p.systems) {
            let mut row: Vec<(f32, f32, f32)> = s
                .items
                .iter()
                .filter(|it| matches!(it.role, Role::Dynamic | Role::Text) && it.element.is_some())
                .filter_map(|it| {
                    let b = item_bounds(&it.shape, f);
                    Some((b.x0, b.x1, baseline(it)?))
                })
                .collect();
            row.sort_by(|a, b| a.0.total_cmp(&b.0));
            seen += row.len();
            for w in row.windows(2) {
                assert!((w[0].2 - w[1].2).abs() < 1e-3, "{name}, {at}: two rows, {w:?}");
                assert!(w[1].0 - w[0].1 > gap - 0.05, "{name}, {at}: {:.2} apart", w[1].0 - w[0].1);
            }
        }
        assert_eq!(seen, count, "{name}, {at}");
    });
}

#[test]
fn texts_on_two_sides_of_a_bar_line_share_a_row() {
    one_row("texts-across-bar-line", 6, 1.0);
}

#[test]
fn a_wide_dynamic_and_the_next_bars_first_share_a_row() {
    one_row("dynamic-past-bar-line", 8, 0.6);
}

#[test]
fn the_dynamic_after_a_crescendo_word_stands_beside_it() {
    // Ten marks and words, and the text "dolce".
    one_row("cresc-word-wider", 13, 0.5);
}

/// A hairpin from a bar's first moment after a dynamic on a spacer at the end of the bar before
/// starts clear of it, on its row, and so does the dynamic that ends it.
#[test]
fn a_hairpin_after_a_bar_end_dynamic_keeps_its_row() {
    each(&fixture("hairpin-after-bar-end-dynamic"), |eng, at, font| {
        let f = font.font();
        let mut hairpins = 0;
        for s in eng.pages.iter().flat_map(|p| &p.systems) {
            let dynamics: Vec<&Item> = s.items.iter().filter(|it| it.role == Role::Dynamic).collect();
            let ys: Vec<f32> = dynamics.iter().filter_map(|it| baseline(it)).collect();
            assert!(ys.iter().all(|y| (y - ys[0]).abs() < 1e-3), "{at}: {ys:?}");
            for h in s.items.iter().filter(|it| it.role == Role::Hairpin) {
                hairpins += 1;
                let b = item_bounds(&h.shape, f);
                for d in &dynamics {
                    let r = item_bounds(&d.shape, f);
                    assert!(r.x1 < b.x0 - 0.3 || r.x0 > b.x1 + 0.3, "{at}: {r:?} {b:?}");
                }
                let mid = ys[0] - (b.y0 + b.y1) / 2.0;
                assert!((0.0..1.5).contains(&mid), "{at}: the hairpin stands {mid} above the row");
            }
        }
        assert_eq!(hairpins, 6, "{at}");
    });
}

/// The room is only what the row needs: marks that already fit leave their bars as they are.
#[test]
fn short_marks_do_not_widen_their_bars() {
    let src = |a: &str, b: &str| {
        format!(
            "\\version \"2.26.0\"\n\\language \"english\"\n\\header {{ title = \"T\" tagline = ##f }}\n\
             mel.1 = {{ c''4 c''4 c''4 c''4{a} }}\nmel.2 = {{ c''4{b} c''4 c''4 c''4 }}\n\
             mel = {{ \\clef treble \\key c \\major \\time 4/4 \\mel.1 | \\mel.2 | \\bar \"|.\" }}\n\
             \\score {{ \\new Staff \\mel \\layout {{}} \\midi {{}} }}\n"
        )
    };
    let width = |s: &str| {
        let (eng, _) = engrave_with_font(s, &Options::endless(), MusicFont::Emmentaler).unwrap();
        let ends = eng.pages[0].systems[0].items.iter().filter(|it| it.role == Role::BarLine).map(|it| item_bounds(&it.shape, MusicFont::Emmentaler.font()).x1);
        ends.fold(0.0, f32::max)
    };
    let plain = width(&src("", ""));
    for (a, b) in [("\\mf", "\\p"), ("\\p", "\\f"), ("^\"a2\"", "^\"arco\"")] {
        assert!((width(&src(a, b)) - plain).abs() < 1e-3, "{a} {b}");
    }
    assert!(width(&src("^\"sul ponticello\"", "^\"arco\"")) > plain + 5.0);
}
