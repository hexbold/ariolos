//! Lines and pages. Systems stand on the fewest pages: where the gaps between the systems of a
//! page at their least are not enough, the staves inside them move together too, no closer
//! than LilyPond's minimum distances, their ink and their marks allow, and nothing leaves the
//! page. Of the breakings with the fewest pages, the last page keeps one short system rather
//! than a page before it is left spread out or to one system that could share it. The last
//! line is not one short bar when the lines above can share their bars, or take it in
//! squeezed by about half their white space at most. Lines fewer that save a page are found
//! where the systems nest, and lines are weighed by the pages they take with their staves
//! moved together. Among breakings that take as many pages so, one weighing decides: the
//! lines' cost, each page's staves moved together (next to nothing for a slight move, about a
//! page at their least distances), and how much tighter one page stands than another, the
//! title page too.
//! Fixtures: `tests/fixtures/m4/pages-staves-squeezed.ly`, `tests/fixtures/m4/pages-fewer-lines-nested.ly`,
//! `tests/fixtures/m4/pages-squeezed-marks.ly`, `tests/fixtures/m4/pages-lone-last-system.ly`,
//! `tests/fixtures/m4/pages-title-page-shared.ly`, `tests/fixtures/m4/breaks-lone-last-bar.ly`,
//! `tests/fixtures/m4/breaks-lone-last-wide-bar.ly`, `tests/fixtures/m4/pages-staves-moved-little.ly`,
//! `tests/fixtures/m4/pages-crowded-among-loose.ly`, `tests/fixtures/m4/pages-moved-beside-plain.ly`.

use std::path::PathBuf;

use ariolos_engrave::dump::item_bounds;
use ariolos_engrave::font::Font;
use ariolos_engrave::front;
use ariolos_engrave::layout::breaking::{force_cost, Line, LONE_MOST, TIGHT_FORCE};
use ariolos_engrave::layout::pages::{SYSTEM_MIN_GAP, SYSTEM_PADDING};
use ariolos_engrave::layout::system::{Skyline, MARK_REACH, SQUEEZED_STAFF_DISTANCE, STAFF_PADDING};
use ariolos_engrave::layout::{self, Options, PageMetrics, PageSetup, View, UNEVEN_MOST};
use ariolos_engrave::notation;
use ariolos_engrave::scene::{Engraving, Rect, Role, System};

const EPS: f32 = 0.01;

fn font() -> &'static Font {
    ariolos_engrave::DEFAULT_FONT.font()
}

fn fixture(name: &str) -> String {
    std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/m4").join(format!("{name}.ly"))).unwrap()
}

fn paged(height_mm: f32) -> Options {
    Options { view: View::Pages(PageSetup { height_mm, ..PageSetup::default() }), ..Options::default() }
}

/// The engraving and the cheapest line breaks.
fn engrave(src: &str, opts: &Options) -> (Engraving, Vec<Line>) {
    let (piece, _) = front::build(src).unwrap_or_else(|e| panic!("refused: {e}"));
    let notated = notation::notate(&piece);
    (layout::layout(&piece, &notated, font(), opts), layout::line_breaks(&piece, &notated, font(), opts))
}

fn systems_a_page(eng: &Engraving) -> Vec<usize> {
    eng.pages.iter().map(|p| p.systems.len()).collect()
}

/// The distances between the top lines of a system's staves.
fn staff_distances(s: &System) -> Vec<f32> {
    s.staff_tops.windows(2).map(|w| w[1] - w[0]).collect()
}

/// The first and last bar of every system.
fn bars(eng: &Engraving) -> Vec<(usize, usize)> {
    eng.pages.iter().flat_map(|p| &p.systems).map(|s| (s.first_measure, s.last_measure)).collect()
}

/// The first and last bar of every line.
fn line_bars(lines: &[Line]) -> Vec<(usize, usize)> {
    lines.iter().map(|l| (l.first, l.last)).collect()
}

/// How far below `plain` (a loose page's staff distances) the staves of each page stand at
/// most (0 where none moves).
fn moved_a_page(eng: &Engraving, plain: &[f32]) -> Vec<f32> {
    let moved = |p: &ariolos_engrave::scene::Page| p.systems.iter().flat_map(staff_distances).zip(plain.iter().cycle()).map(|(got, natural)| natural - got).fold(0.0f32, f32::max);
    eng.pages.iter().map(moved).collect()
}

/// The staff distances of the second system on a page tall enough for all.
fn loose_distances(src: &str) -> Vec<f32> {
    let (loose, _) = engrave(src, &paged(2000.0));
    staff_distances(&loose.pages[0].systems[1])
}

/// The highest and the lowest ink of a system on its page.
fn ink(s: &System) -> (f32, f32) {
    let boxes = s.items.iter().map(|it| item_bounds(&it.shape, font()));
    boxes.fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), b| (lo.min(s.origin.1 + b.y0), hi.max(s.origin.1 + b.y1)))
}

/// Every system stands between the page's margins, its ink too, and under the system before
/// it: its staff lines by the least distance, its ink by the padding under the ink above it
/// at the same x (by their outlines: a low note of one may stand beside a high one of the
/// next).
fn assert_inside_pages(eng: &Engraving, setup: &PageSetup) {
    let pm = PageMetrics::from_setup(setup, eng.staff_space_mm);
    for (k, page) in eng.pages.iter().enumerate() {
        assert!((page.height - pm.height).abs() < EPS, "page {} was made longer: {}", k + 1, page.height);
        let mut floor = pm.top;
        let mut above: Option<&System> = None;
        for s in &page.systems {
            let top = s.origin.1 + s.staff_tops[0];
            let bottom = s.origin.1 + s.staff_tops.last().unwrap() + 4.0;
            let (ink_top, ink_bottom) = ink(s);
            assert!(top >= floor - EPS, "page {}: a system starts at {top}, above {floor}", k + 1);
            assert!(ink_top >= pm.top - EPS, "page {}: ink up to {ink_top}", k + 1);
            assert!(ink_bottom <= pm.height - pm.bottom + EPS, "page {}: ink down to {ink_bottom} on {}", k + 1, pm.height);
            if let Some(a) = above {
                let (upper, lower) = (Skyline::of(&a.items, font(), 0.0), Skyline::of(&s.items, font(), 0.0));
                let white = s.origin.1 - a.origin.1 - upper.clearance_shifted(&lower, s.origin.0 - a.origin.0);
                assert!(white >= SYSTEM_PADDING - EPS, "page {}: {white} sp between the ink of two systems", k + 1);
            }
            floor = bottom + SYSTEM_MIN_GAP;
            above = Some(s);
        }
    }
}

/// The least white between a mark under one staff and a mark over the next that stand at the
/// same x ([`MARK_REACH`]), over all systems, and how many such pairs there are.
fn marks_between_staves(eng: &Engraving) -> (f32, usize) {
    let (mut least, mut pairs) = (f32::INFINITY, 0);
    for s in eng.pages.iter().flat_map(|p| &p.systems) {
        let marks: Vec<(u16, Rect)> = s
            .items
            .iter()
            .filter(|it| matches!(it.role, Role::Articulation | Role::Dynamic | Role::Hairpin | Role::Text))
            .filter_map(|it| Some((it.staff?, item_bounds(&it.shape, font()))))
            .collect();
        for (sa, a) in &marks {
            for (_, b) in marks.iter().filter(|(sb, _)| *sb == sa + 1) {
                if a.x0 - MARK_REACH < b.x1 + MARK_REACH && b.x0 - MARK_REACH < a.x1 + MARK_REACH {
                    pairs += 1;
                    least = least.min(b.y0 - a.y1);
                }
            }
        }
    }
    (least, pairs)
}

#[test]
fn staves_move_together_to_save_a_page() {
    let src = fixture("pages-staves-squeezed");
    let (eng, _) = engrave(&src, &Options { view: View::Pages(PageSetup::default()), ..Options::default() });
    // Six systems on two pages of three, as LilyPond sets them; nothing leaves a page.
    assert_eq!(systems_a_page(&eng), vec![3, 3]);
    assert!(eng.warnings.is_empty(), "{:?}", eng.warnings);
    assert_inside_pages(&eng, &PageSetup::default());

    // On a page with room to spare the same systems keep their plain staff distances.
    let (loose, _) = engrave(&src, &paged(420.0));
    let plain = staff_distances(&loose.pages[0].systems[1]);
    // Squeezed staves save the page for the same lines: they choose no other breaks.
    assert_eq!(bars(&eng), bars(&loose));
    // Page 1 took room from the staves: no gap wider than plain, some narrower, none below
    // LilyPond's minimum distance.
    let squeezed: Vec<Vec<f32>> = eng.pages[0].systems.iter().map(staff_distances).collect();
    let mut closer = 0;
    for d in &squeezed {
        assert_eq!(d.len(), plain.len());
        for (got, &natural) in d.iter().zip(&plain) {
            assert!(*got >= SQUEEZED_STAFF_DISTANCE - EPS, "staves {got} apart: {squeezed:?}");
            closer += usize::from(*got < natural - EPS);
        }
    }
    assert!(closer > 0, "page 1 holds three systems at their plain staff distances: {squeezed:?} vs {plain:?}");
}

#[test]
fn squeezed_staves_keep_their_marks_apart_and_their_page() {
    // Eight systems whose violins hold their marks in one gap, on pages of every height from
    // one that holds two systems to one that holds all: wherever a page takes room from its
    // staves, the marks of neighbouring staves keep the staff padding, no staff comes nearer
    // than LilyPond's minimum distance, no system leaves its page or meets the next, and
    // nothing is reported. A page never needs more pages when it is taller.
    let src = fixture("pages-squeezed-marks");
    let (loose, _) = engrave(&src, &paged(2000.0));
    assert_eq!(loose.pages.len(), 1);
    let plain = staff_distances(&loose.pages[0].systems[1]);
    let (mut squeezed, mut before) = (0, usize::MAX);
    for height in (150..=650).step_by(4) {
        let opts = paged(height as f32);
        let View::Pages(setup) = &opts.view else { unreachable!() };
        let (eng, _) = engrave(&src, &opts);
        assert!(eng.warnings.is_empty(), "{height} mm: {:?}", eng.warnings);
        assert_inside_pages(&eng, setup);
        assert!(eng.pages.len() <= before, "{height} mm: {} pages, {before} on a shorter page", eng.pages.len());
        before = eng.pages.len();
        let (white, pairs) = marks_between_staves(&eng);
        assert!(pairs >= 16, "{height} mm: {pairs} pairs of marks");
        assert!(white >= STAFF_PADDING - EPS, "{height} mm: marks of neighbouring staves {white} sp apart");
        for page in &eng.pages {
            let distances: Vec<Vec<f32>> = page.systems.iter().map(staff_distances).collect();
            let closer = distances.iter().flatten().zip(plain.iter().cycle()).any(|(got, natural)| *got < natural - EPS);
            // Only a page of several systems takes room from its staves.
            assert!(!closer || page.systems.len() > 1, "{height} mm: {distances:?}");
            squeezed += usize::from(closer);
            for d in distances.iter().flatten() {
                assert!(*d >= SQUEEZED_STAFF_DISTANCE - EPS, "{height} mm: staves {d} apart");
            }
        }
    }
    assert!(squeezed >= 10, "only {squeezed} pages squeeze their staves");
}

#[test]
fn a_lone_last_system_stays_rather_than_spread_a_page_before_it() {
    // Under the tall title block page 1 holds two systems, a later page three: six systems
    // need three pages. The last page keeps one (2 + 3 + 1, as LilyPond sets them); 2 + 2 + 2
    // would leave page 2 a third empty or spread its staves.
    let src = fixture("pages-lone-last-system");
    let (eng, _) = engrave(&src, &Options { view: View::Pages(PageSetup::default()), ..Options::default() });
    assert_eq!(systems_a_page(&eng), vec![2, 3, 1]);
    assert!(eng.warnings.is_empty(), "{:?}", eng.warnings);
    assert_inside_pages(&eng, &PageSetup::default());
}

#[test]
fn the_title_page_keeps_two_systems_that_share_it() {
    // Three systems that each fill a little more than half of the title page and a little
    // less than half of a later page: page 1 holds two and the last page one (2 | 1, as
    // LilyPond sets them), not page 1 a lone system with its staves spread.
    let src = fixture("pages-title-page-shared");
    let (eng, _) = engrave(&src, &Options { view: View::Pages(PageSetup::default()), ..Options::default() });
    assert_eq!(systems_a_page(&eng), vec![2, 1]);
    assert!(eng.warnings.is_empty(), "{:?}", eng.warnings);
    assert_inside_pages(&eng, &PageSetup::default());
    // Page 1 is not spread: its staves stand at most a little wider than on a loose page.
    let (loose, _) = engrave(&src, &paged(2000.0));
    let plain = staff_distances(&loose.pages[0].systems[1]);
    for s in &eng.pages[0].systems {
        for (got, natural) in staff_distances(s).iter().zip(&plain) {
            assert!(*got <= natural + 1.0, "page 1: staves {got} apart, {natural} on a loose page");
        }
    }
}

#[test]
fn evenness_buys_neither_a_page_nor_lines_squeezed_past_a_few_pages() {
    // The same three systems at 1.8 to 2.1 mm: the title page holds one with much of its height
    // white, page 2 the other two. Two lines would stand even, at 1.8 mm on one page, but with a
    // line squeezed by three fifths of its white space or more. The pages are counted first, so
    // evenness never buys a page; and it costs at most `UNEVEN_MOST`, so it buys no line
    // squeezed further than that: the cheapest lines stay.
    let src = fixture("pages-title-page-shared");
    for mm in [1.8, 2.0, 2.1] {
        let opts = Options { staff_space_mm: mm, ..Options::default() };
        let (eng, lines) = engrave(&src, &opts);
        assert_eq!(bars(&eng), line_bars(&lines), "{mm} mm");
        assert_eq!(systems_a_page(&eng), vec![1, 2], "{mm} mm");
        assert!(lines.iter().all(|l| force_cost(l.force) < UNEVEN_MOST), "{mm} mm: {lines:?}");
        assert!(eng.warnings.is_empty(), "{mm} mm: {:?}", eng.warnings);
        assert_inside_pages(&eng, &PageSetup::default());
    }
}

#[test]
fn the_last_line_is_not_one_short_bar() {
    let src = fixture("breaks-lone-last-bar");
    let (eng, lines) = engrave(&src, &Options { view: View::Pages(PageSetup::default()), ..Options::default() });
    let systems: Vec<&System> = eng.pages.iter().flat_map(|p| p.systems.iter()).collect();
    let bars: Vec<usize> = systems.iter().map(|s| s.last_measure - s.first_measure + 1).collect();
    // Five bars do not fit a line, so three lines it is; the last holds more than one bar.
    assert_eq!(bars.len(), 3, "{bars:?}");
    assert_eq!(bars.iter().sum::<usize>(), 9);
    assert!(*bars.last().unwrap() >= 2, "{bars:?}");
    // No line pays for it with more than the allowed compression.
    assert_eq!(lines.len(), 3);
    assert!(lines.iter().all(|l| l.force > TIGHT_FORCE), "{lines:?}");
}

#[test]
fn the_last_line_is_not_one_bar_of_half_a_line() {
    // Bars of about two fifths of a line: two on the first line and three on the others leave
    // the ninth alone (2 + 3 + 3 + 1). The lines above take it in, none squeezed by more than
    // a lone bar may cost (about half its white space).
    let src = fixture("breaks-lone-last-wide-bar");
    let (eng, lines) = engrave(&src, &Options { view: View::Pages(PageSetup::default()), ..Options::default() });
    let bars: Vec<usize> = eng.pages.iter().flat_map(|p| &p.systems).map(|s| s.last_measure - s.first_measure + 1).collect();
    assert_eq!(bars.iter().sum::<usize>(), 9);
    assert!(*bars.last().unwrap() >= 2, "{bars:?}");
    assert!(lines.iter().all(|l| l.ragged || force_cost(l.force) <= LONE_MOST), "{lines:?}");
    assert!(eng.warnings.is_empty(), "{:?}", eng.warnings);
}

#[test]
fn lines_are_weighed_by_their_pages_with_staves_moved_together() {
    // Six systems of five staves at larger sizes. Lines are weighed by the pages they come out
    // on, staves moved together where that saves a page, not by the pages with the staves
    // where they are: there two breakings can tie although one of them needs a page less
    // once its staves move together.
    let src = fixture("pages-staves-squeezed");
    let plain = loose_distances(&src);
    let squeezed_pages = |eng: &Engraving| moved_a_page(eng, &plain).iter().filter(|&&m| m > EPS).count();
    // At 2.6 mm ten lines, one fewer than the cheapest, stand on five pages with staves moved
    // together; with the staves where they are they tie with the cheapest lines on six.
    let opts = Options { staff_space_mm: 2.6, ..Options::default() };
    let (eng, lines) = engrave(&src, &opts);
    assert_eq!(lines.len(), 11, "the cheapest lines {lines:?}");
    assert_eq!((eng.pages.len(), systems_a_page(&eng).iter().sum::<usize>()), (5, 10), "{:?}", systems_a_page(&eng));
    assert!(squeezed_pages(&eng) > 0, "no page moves its staves together");
    assert!(eng.warnings.is_empty(), "{:?}", eng.warnings);
    assert_inside_pages(&eng, &PageSetup::default());
    // At 2.62 and 2.64 mm the cheapest lines, twelve, take six pages of two systems with the
    // staves of the title page moved together, most of the way to their least distances.
    // Eleven lines would take six with the staves where they are, but with a line squeezed past
    // `TIGHT_FORCE` and the title page left to one system with half the page white: that page
    // stands looser beside the others than the moved title page stands tighter, so the
    // cheapest lines stay.
    for mm in [2.62, 2.64] {
        let opts = Options { staff_space_mm: mm, ..Options::default() };
        let (eng, lines) = engrave(&src, &opts);
        assert_eq!(lines.len(), 12, "{mm} mm: the cheapest lines {lines:?}");
        assert_eq!(bars(&eng), line_bars(&lines), "{mm} mm");
        assert_eq!(systems_a_page(&eng), vec![2; 6], "{mm} mm");
        assert!(moved_a_page(&eng, &plain)[0] > EPS, "{mm} mm: the title page keeps its staves where they are");
        assert!(lines.iter().all(|l| l.force > TIGHT_FORCE), "{mm} mm: {lines:?}");
        assert!(eng.warnings.is_empty(), "{mm} mm: {:?}", eng.warnings);
        assert_inside_pages(&eng, &PageSetup::default());
    }
    // At 1.94 and 1.96 mm the cheapest lines, eight, stand 2 + 3 + 3 with the staves of pages 2
    // and 3 moved a little. The title page, whose title block takes room, holds two systems
    // spread a little: pages that differ that little cost next to nothing, so no line is
    // squeezed past `TIGHT_FORCE` for them (six lines would stand 2 + 2 + 2, every page spread).
    for mm in [1.94, 1.96] {
        let opts = Options { staff_space_mm: mm, ..Options::default() };
        let (eng, lines) = engrave(&src, &opts);
        assert_eq!(bars(&eng), line_bars(&lines), "{mm} mm");
        assert_eq!(systems_a_page(&eng), vec![2, 3, 3], "{mm} mm");
        assert!(squeezed_pages(&eng) > 0, "{mm} mm: no page moves its staves together");
        assert!(eng.warnings.is_empty(), "{mm} mm: {:?}", eng.warnings);
        assert_inside_pages(&eng, &PageSetup::default());
    }
}

#[test]
fn fewer_lines_that_nest_save_a_page() {
    // Systems that nest (high notes beside the low notes of the system above): the cheapest
    // lines, five of four bars, take two pages with their staves where they are, the fifth
    // alone on page 2; four lines of five bars fit one page for less than a page costs. Systems
    // of the mean height as boxes would need two pages for four lines as well.
    let src = fixture("pages-fewer-lines-nested");
    let plain = loose_distances(&src);
    for mm in [2.7, 2.75, 2.8] {
        let opts = Options { staff_space_mm: mm, ..Options::default() };
        let (eng, lines) = engrave(&src, &opts);
        assert_eq!(lines.len(), 5, "{mm} mm: the cheapest lines {lines:?}");
        assert_eq!(systems_a_page(&eng), vec![4], "{mm} mm");
        assert_eq!(moved_a_page(&eng, &plain), vec![0.0], "{mm} mm");
        assert!(eng.warnings.is_empty(), "{mm} mm: {:?}", eng.warnings);
        assert_inside_pages(&eng, &PageSetup::default());
    }
    // At 2.6 mm the five lines fit one page only with their staves moved together to their
    // least distances, which costs about a page; the four fit with their staves where they
    // are, the first squeezed a little past `TIGHT_FORCE`, for less. Four lines stand. (The
    // only page of a piece is no exception: its staves crowd as plainly as on any page.)
    let opts = Options { staff_space_mm: 2.6, ..Options::default() };
    let (eng, lines) = engrave(&src, &opts);
    assert_eq!(lines.len(), 5, "the cheapest lines {lines:?}");
    assert_eq!(systems_a_page(&eng), vec![4]);
    assert_eq!(moved_a_page(&eng, &plain), vec![0.0]);
    assert!(eng.warnings.is_empty(), "{:?}", eng.warnings);
    assert_inside_pages(&eng, &PageSetup::default());
}

#[test]
fn a_slight_staff_move_keeps_the_lines() {
    // A string quartet whose lines take as many pages as one line fewer only with the staves of
    // page 1 moved a little closer. At 1.8 mm the cheapest lines, eight, stand 4 + 4; at 2.38 mm
    // nine, one fewer than the cheapest (which need a page more), stand 3 + 3 + 3. Such a move
    // costs next to nothing, so these lines stay, rather than fewer and tighter ones that leave
    // the title page to fewer systems spread apart (3 + 4, 2 + 3 + 3).
    let src = fixture("pages-staves-moved-little");
    let plain = loose_distances(&src);
    for (mm, cheapest, pages) in [(1.8, 8, vec![4, 4]), (2.38, 10, vec![3, 3, 3])] {
        let opts = Options { staff_space_mm: mm, ..Options::default() };
        let (eng, lines) = engrave(&src, &opts);
        assert_eq!(lines.len(), cheapest, "{mm} mm: the cheapest lines {lines:?}");
        assert_eq!(systems_a_page(&eng), pages, "{mm} mm");
        let moved = moved_a_page(&eng, &plain);
        assert!(moved[0] > EPS && moved[0] < 0.2, "{mm} mm: page 1's staves moved {moved:?}");
        assert!(moved[1..].iter().all(|&m| m < EPS), "{mm} mm: {moved:?}");
        assert!(eng.warnings.is_empty(), "{mm} mm: {:?}", eng.warnings);
        assert_inside_pages(&eng, &PageSetup::default());
    }
}

#[test]
fn a_page_crowded_among_loose_ones_costs_a_page() {
    let src = fixture("pages-crowded-among-loose");
    let plain = loose_distances(&src);
    // At 2.96 to 3.0 mm the cheapest lines, thirteen, take three pages only with page 2
    // holding five systems at their least gaps beside pages of four: a squeeze of a page
    // counts six times a spread of the same size, so that page stands much tighter than the
    // title page and costs more than the lines save. Twelve lines stand 4 + 4 + 4 with their
    // staves where they are.
    for mm in [2.96, 2.98, 3.0] {
        let opts = Options { staff_space_mm: mm, ..Options::default() };
        let (eng, lines) = engrave(&src, &opts);
        assert_eq!(lines.len(), 13, "{mm} mm: the cheapest lines {lines:?}");
        assert_eq!(systems_a_page(&eng), vec![4, 4, 4], "{mm} mm");
        assert_eq!(moved_a_page(&eng, &plain), vec![0.0; 3], "{mm} mm");
        assert!(eng.warnings.is_empty(), "{mm} mm: {:?}", eng.warnings);
        assert_inside_pages(&eng, &PageSetup::default());
    }
    // At 2.4 mm the cheapest lines take two pages of six with the staves of the title page
    // moved a third of the way, and page 2 squeezed about as much: a slight move on pages
    // that stand alike costs less than squeezing a line past `TIGHT_FORCE` and leaving the
    // title page five systems spread apart.
    let opts = Options { staff_space_mm: 2.4, ..Options::default() };
    let (eng, lines) = engrave(&src, &opts);
    assert_eq!(bars(&eng), line_bars(&lines), "not the cheapest lines");
    assert_eq!(systems_a_page(&eng), vec![6, 6]);
    assert!(moved_a_page(&eng, &plain)[0] > EPS, "the title page keeps its staves where they are");
    assert!(eng.warnings.is_empty(), "{:?}", eng.warnings);
    assert_inside_pages(&eng, &PageSetup::default());
}

#[test]
fn a_page_moved_beside_plain_ones_costs_more_than_its_lines_save() {
    // A string quartet of two pages. At 2.05 to 2.13 mm the cheapest lines, seven, fit only with
    // page 2 holding four systems, its staves moved most of the way to their least distances,
    // beside a title page of three spread a little. Six lines stand 3 + 3 with every staff where
    // it is: the moved page and its unevenness against the title page cost more than the lines
    // save, although no page is saved and a line is squeezed past `TIGHT_FORCE`.
    let src = fixture("pages-moved-beside-plain");
    let plain = loose_distances(&src);
    for mm in [2.05, 2.09, 2.13] {
        let opts = Options { staff_space_mm: mm, ..Options::default() };
        let (eng, lines) = engrave(&src, &opts);
        assert_eq!(lines.len(), 7, "{mm} mm: the cheapest lines {lines:?}");
        assert_eq!(systems_a_page(&eng), vec![3, 3], "{mm} mm");
        assert_eq!(moved_a_page(&eng, &plain), vec![0.0; 2], "{mm} mm");
        assert!(eng.warnings.is_empty(), "{mm} mm: {:?}", eng.warnings);
        assert_inside_pages(&eng, &PageSetup::default());
    }
}
