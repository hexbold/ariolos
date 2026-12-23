//! Room between things that stand close. An augmentation dot keeps white before the next
//! column's ink on its staff, and compressed, the gap after a dot gives up white only, so a
//! gap that a dot and a sign nearly fill is not the first to close; only a bar too wide for
//! its line with that white gives it up, down to the ink's least distance, and stays inside
//! its line. Neither rule costs a page but the white before a sign, which a dot keeps on a
//! full page too: where lines saving a page are too tight with the rules, the lines squeezed
//! hard give them up but that white, and the others keep them. The marks under one staff and
//! the marks over the next keep the staff padding between their boxes. The tremolo strokes of
//! a stemless note stand on the side its stem would take.
//! Fixtures: `tests/fixtures/m4/spacing-dot-before-sign.ly`, `tests/fixtures/m4/spacing-dot-bar-too-wide.ly`,
//! `tests/fixtures/m4/spacing-dots-page-full.ly`, `tests/fixtures/m4/spacing-dots-heads-page-full.ly`,
//! `tests/fixtures/m4/staff-distance-marks-between.ly`, `tests/fixtures/m4/tremolo-stemless-side.ly`.

use std::path::PathBuf;

use ariolos_engrave::dump::item_bounds;
use ariolos_engrave::font::Font;
use ariolos_engrave::front;
use ariolos_engrave::layout::columns::TREMOLO_STEMLESS_GAP;
use ariolos_engrave::layout::spacing::{COLUMN_PAD, DOT_NEXT_MIN, GIVE_FORCE};
use ariolos_engrave::layout::system::{MARK_REACH, STAFF_PADDING};
use ariolos_engrave::layout::{self, Options, PageMetrics, PageSetup, View};
use ariolos_engrave::notation;
use ariolos_engrave::scene::{Engraving, Item, Rect, Role, System};

const EPS: f32 = 0.01;

fn font() -> &'static Font {
    ariolos_engrave::DEFAULT_FONT.font()
}

fn fixture(name: &str) -> String {
    std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/m4").join(format!("{name}.ly"))).unwrap()
}

fn page(width_mm: f32) -> Options {
    Options { view: View::Pages(PageSetup { width_mm, ..PageSetup::default() }), ..Options::default() }
}

/// The engraving and the force of every line, by measure index.
fn engrave(src: &str, opts: &Options) -> (Engraving, Vec<f32>) {
    let (piece, _) = front::build(src).unwrap_or_else(|e| panic!("refused: {e}"));
    let notated = notation::notate(&piece);
    let eng = layout::layout(&piece, &notated, font(), opts);
    let mut forces = vec![0.0; piece.measures.len()];
    for l in layout::line_breaks(&piece, &notated, font(), opts) {
        for f in &mut forces[l.first..=l.last] {
            *f = l.force;
        }
    }
    (eng, forces)
}

/// How many lines the cheapest breaks take, with every rule after a dot.
fn cheapest_lines(src: &str, opts: &Options) -> usize {
    let (piece, _) = front::build(src).unwrap_or_else(|e| panic!("refused: {e}"));
    let notated = notation::notate(&piece);
    layout::line_breaks(&piece, &notated, font(), opts).len()
}

fn systems(eng: &Engraving) -> Vec<&System> {
    eng.pages.iter().flat_map(|p| p.systems.iter()).collect()
}

fn bounds(it: &Item) -> Rect {
    item_bounds(&it.shape, font())
}

fn id_of<'a>(eng: &'a Engraving, it: &Item) -> Option<&'a str> {
    it.element.map(|e| eng.elements[e as usize].id.as_str())
}

/// The box of all items of one role of one element.
fn element_box(eng: &Engraving, id: &str, role: Role) -> Rect {
    systems(eng)
        .iter()
        .flat_map(|s| s.items.iter())
        .filter(|it| it.role == role && id_of(eng, it) == Some(id))
        .map(bounds)
        .reduce(|a, b| Rect::new(a.x0.min(b.x0), a.y0.min(b.y0), a.x1.max(b.x1), a.y1.max(b.y1)))
        .unwrap_or_else(|| panic!("no {role:?} of {id}"))
}

/// White right of every augmentation dot before the next ink of another note or rest on its
/// staff: (element id of the dot, white, the first measure of its system).
fn dot_whites(eng: &Engraving) -> Vec<(String, f32, usize)> {
    let mut out = Vec::new();
    for s in systems(eng) {
        for d in s.items.iter().filter(|it| it.role == Role::Dot) {
            let db = bounds(d);
            let next = s
                .items
                .iter()
                .filter(|it| it.staff == d.staff && it.element != d.element)
                .filter(|it| matches!(it.role, Role::NoteHead | Role::Accidental | Role::Rest | Role::Stem | Role::Flag))
                .map(|it| bounds(it).x0)
                .filter(|x| *x > db.x0)
                .reduce(f32::min);
            if let Some(x) = next {
                out.push((id_of(eng, d).unwrap_or("?").to_string(), x - db.x1, s.first_measure));
            }
        }
    }
    out
}

#[test]
fn a_dot_keeps_white_before_the_next_sign() {
    let src = fixture("spacing-dot-before-sign");
    let (mut compressed, mut roomy) = (0, 0);
    for w in (100..=210).step_by(5) {
        let (eng, forces) = engrave(&src, &page(w as f32));
        compressed += usize::from(forces.iter().any(|f| (GIVE_FORCE..-0.05).contains(f)));
        roomy += usize::from(forces.iter().all(|f| *f >= GIVE_FORCE));
        let whites = dot_whites(&eng);
        assert!(whites.len() >= 7, "{w} mm: {} dots", whites.len());
        for (id, white, first) in whites {
            // A bar too wide for its line with that white gives it up (the next test).
            if forces[first] < GIVE_FORCE {
                assert!(white >= COLUMN_PAD - EPS, "{w} mm: {white} sp after the dot of {id}");
                continue;
            }
            assert!(white >= DOT_NEXT_MIN - EPS, "{w} mm: {white} sp after the dot of {id}");
        }
    }
    assert!(compressed >= 3, "only {compressed} widths compress a line");
    assert!(roomy >= 15, "only {roomy} widths hold every bar with its dots' white");
}

#[test]
fn a_bar_too_wide_for_its_dots_white_stays_inside_its_line() {
    // At this staff size the first bar alone is wider than the first line with the white its
    // dots keep, and fits with the ink's least distance: it gives that white up and stays inside
    // its line, with no warning, where a line fits otherwise every dot keeps it.
    let src = fixture("spacing-dot-bar-too-wide");
    let opts = Options { staff_space_mm: 2.4, warn_overfull_width: true, ..Options::default() };
    let (eng, forces) = engrave(&src, &opts);
    assert!(eng.warnings.is_empty(), "{:?}", eng.warnings);
    assert!(forces.iter().any(|f| *f < GIVE_FORCE), "no bar needs the dots' white: {forces:?}");
    let pm = PageMetrics::from_setup(&PageSetup::default(), 2.4);
    for s in systems(&eng) {
        let right = s.items.iter().filter(|it| it.role == Role::StaffLine).map(|it| s.origin.0 + bounds(it).x1).fold(f32::MIN, f32::max);
        assert!(right <= pm.width - pm.right + EPS, "a system ends at {right}, the line at {}", pm.width - pm.right);
    }
    let (mut gave, mut kept) = (0, 0);
    for (id, white, first) in dot_whites(&eng) {
        if forces[first] < GIVE_FORCE {
            gave += usize::from(white < DOT_NEXT_MIN - EPS);
            assert!(white >= COLUMN_PAD - EPS, "{white} sp after the dot of {id}");
        } else {
            kept += 1;
            assert!(white >= DOT_NEXT_MIN - EPS, "{white} sp after the dot of {id}");
        }
    }
    assert!(gave > 0 && kept > 0, "{gave} dots gave their white up, {kept} kept it");
}

/// The gap of the fixture's bar 2 between the horn's first dot and the sharp of its next note.
fn dot_to_sharp(eng: &Engraving) -> f32 {
    element_box(eng, "hn.2:1", Role::Accidental).x0 - element_box(eng, "hn.2:0", Role::Dot).x1
}

#[test]
fn a_compressed_gap_after_a_dot_gives_up_white_only() {
    let src = fixture("spacing-dot-before-sign");
    // At its natural width the dot has more than its least white.
    let natural = dot_to_sharp(&engrave(&src, &Options::endless()).0);
    assert!(natural >= DOT_NEXT_MIN + 0.3, "natural white {natural}");
    // Compressed by the force f (a share of its white), the gap loses at most that share: the
    // dot and the sharp that nearly fill it are no white, so it does not fall to its least
    // distance while the sixteenths beside it have barely moved.
    let mut seen = 0;
    for w in (100..=210).step_by(2) {
        let (eng, forces) = engrave(&src, &page(w as f32));
        let f = forces[1];
        if !(-0.5..=-0.05).contains(&f) {
            continue;
        }
        seen += 1;
        let white = dot_to_sharp(&eng);
        assert!(white >= natural * (1.0 + f) - EPS, "{w} mm, force {f}: {white} of {natural} sp left");
    }
    assert!(seen >= 3, "only {seen} widths compress the line of bar 2");
}

/// On a page with room the cheapest lines (twelve of three bars) stand, every dot with its
/// white: those lines and the white after each dot.
fn roomy_lines(src: &str, mm: f32) -> (Vec<(usize, usize)>, std::collections::HashMap<String, f32>) {
    let roomy = Options { staff_space_mm: mm, view: View::Pages(PageSetup { height_mm: 420.0, ..PageSetup::default() }), ..Options::default() };
    let (eng, _) = engrave(src, &roomy);
    assert_eq!((eng.pages.len(), systems(&eng).len()), (1, 12), "{mm} mm, a taller page");
    let lines = systems(&eng).iter().map(|s| (s.first_measure, s.last_measure)).collect();
    let mut whites = std::collections::HashMap::new();
    for (id, white, _) in dot_whites(&eng) {
        assert!(white >= DOT_NEXT_MIN - EPS, "{mm} mm, a taller page: {white} sp after the dot of {id}");
        whites.insert(id, white);
    }
    (lines, whites)
}

#[test]
fn the_white_before_a_head_costs_no_page() {
    // Dots before heads: the cheapest lines take two pages on A4; nine lines, three fewer, fit
    // one page when the lines squeezed hard give the rules up, the others keep them.
    let src = fixture("spacing-dots-heads-page-full");
    for mm in [2.66, 2.68, 2.7] {
        roomy_lines(&src, mm);
        let opts = Options { staff_space_mm: mm, warn_overfull_width: true, ..Options::default() };
        assert_eq!(cheapest_lines(&src, &opts), 12, "{mm} mm");
        let (eng, _) = engrave(&src, &opts);
        assert_eq!((eng.pages.len(), systems(&eng).len()), (1, 9), "{mm} mm");
        assert!(eng.warnings.is_empty(), "{mm} mm: {:?}", eng.warnings);
        let (mut gave, mut kept) = (0, 0);
        for (id, white, _) in dot_whites(&eng) {
            assert!(white >= COLUMN_PAD - EPS, "{mm} mm: {white} sp after the dot of {id}");
            if white < DOT_NEXT_MIN - EPS {
                gave += 1;
            } else {
                kept += 1;
            }
        }
        assert!(gave > 0 && kept > 0, "{mm} mm: {gave} dots gave their white up, {kept} kept it");
    }
}

#[test]
fn the_white_before_a_sign_stays_on_a_full_page() {
    // Dots before sharps: the cheapest lines take two pages on A4. At 2.3 mm ten lines fit one
    // page when the lines squeezed hard give up the white-only squeeze; at 2.35 and 2.4 mm only
    // the white before the sharps would save that page, and it stays: a dot nearer a sign
    // reads with it. Every dot keeps its white before the sharp after it.
    let src = fixture("spacing-dots-page-full");
    for mm in [2.3, 2.35, 2.4] {
        let (lines, roomy_white) = roomy_lines(&src, mm);
        let opts = Options { staff_space_mm: mm, warn_overfull_width: true, ..Options::default() };
        assert_eq!(cheapest_lines(&src, &opts), 12, "{mm} mm");
        let (eng, _) = engrave(&src, &opts);
        assert!(eng.warnings.is_empty(), "{mm} mm: {:?}", eng.warnings);
        if mm == 2.3 {
            assert_eq!((eng.pages.len(), systems(&eng).len()), (1, 10), "{mm} mm");
        }
        let last_of = |first: usize| systems(&eng).iter().find(|s| s.first_measure == first).map_or(first, |s| s.last_measure);
        let mut kept = 0;
        for (id, white, first) in dot_whites(&eng) {
            assert!(white >= DOT_NEXT_MIN - EPS, "{mm} mm: {white} sp after the dot of {id}, before a sharp");
            // A line the taller page has too is drawn as there.
            if lines.contains(&(first, last_of(first))) {
                kept += 1;
                let there = roomy_white[&id];
                assert!((white - there).abs() < EPS, "{mm} mm: {white} sp after the dot of {id}, {there} on the taller page");
            }
        }
        assert!(kept > 0, "{mm} mm: no line as on the taller page");
    }
    // At 3 mm seventeen lines of two and three bars keep every rule on two pages. Thirteen
    // lines of three bars would give up the white-only squeeze for no page saved: they are not
    // taken, though they cost less weighed without it.
    let opts = Options { staff_space_mm: 3.0, ..Options::default() };
    let (eng, _) = engrave(&src, &opts);
    assert_eq!((eng.pages.len(), systems(&eng).len()), (2, 17));
}

fn is_mark(it: &Item) -> bool {
    matches!(it.role, Role::Articulation | Role::Dynamic | Role::Hairpin | Role::Text)
}

#[test]
fn marks_of_neighbouring_staves_keep_the_staff_padding() {
    let src = fixture("staff-distance-marks-between");
    for opts in [Options::default(), page(180.0), page(150.0), page(120.0), Options::endless()] {
        let (eng, _) = engrave(&src, &opts);
        let mut pairs = 0;
        for s in systems(&eng) {
            let marks: Vec<(u16, Rect)> = s.items.iter().filter(|it| is_mark(it)).filter_map(|it| Some((it.staff?, bounds(it)))).collect();
            for (sa, a) in &marks {
                for (sb, b) in marks.iter().filter(|(sb, _)| *sb == sa + 1) {
                    // Nearer than twice the reach in x: they stand at the same x.
                    if a.x0 - MARK_REACH >= b.x1 + MARK_REACH || b.x0 - MARK_REACH >= a.x1 + MARK_REACH {
                        continue;
                    }
                    pairs += 1;
                    let white = b.y0 - a.y1;
                    assert!(
                        white >= STAFF_PADDING - EPS,
                        "{:?}: staves {sa} and {sb}: marks at x {:.2} and {:.2} are {white} sp apart",
                        opts.view,
                        a.x0,
                        b.x0
                    );
                }
            }
        }
        // Three accent pairs between the drum staves, and the violins' dots, dynamics and
        // hairpin over accents.
        assert!(pairs >= 8, "{:?}: {pairs} pairs of marks", opts.view);
    }
}

#[test]
fn stemless_tremolo_strokes_stand_where_the_stem_would() {
    let (eng, _) = engrave(&fixture("tremolo-stemless-side"), &Options::default());
    let mid = |r: Rect| (r.y0 + r.y1) / 2.0;
    for bar in 1..=6 {
        let (whole, half) = (format!("timp.{bar}:0"), format!("timp.{}:0", bar + 6));
        let head = element_box(&eng, &whole, Role::NoteHead);
        let strokes = element_box(&eng, &whole, Role::Other);
        let below = mid(strokes) > mid(head);
        // The same pitches as a half note: its stem.
        let stem_down = mid(element_box(&eng, &half, Role::Stem)) > mid(element_box(&eng, &half, Role::NoteHead));
        assert_eq!(below, stem_down, "bar {bar}: strokes below {below}, stem down {stem_down}");
        let white = if below { strokes.y0 - head.y1 } else { head.y0 - strokes.y1 };
        assert!((white - TREMOLO_STEMLESS_GAP).abs() < 0.05, "bar {bar}: {white} sp from the head");
    }
    // A note on the middle line (bar 1) has its stem down, and so its strokes below.
    let head = element_box(&eng, "timp.1:0", Role::NoteHead);
    assert!(mid(element_box(&eng, "timp.1:0", Role::Other)) > mid(head));
}
