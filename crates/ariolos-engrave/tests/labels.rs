//! The start of a system and orchestral layout, on the label fixtures
//! (`tests/fixtures/m3/labels-*.ly`) and the other fixtures:
//!
//! - long names on the first system, short names after; each line shrinks by its names, the
//!   first system's indent follows the long names;
//! - names right-aligned NAME_GAP left of the leftmost delimiter, centred on what they name;
//!   group names in a column of their own: the scene invariant "labels never overlap each
//!   other, delimiters, staves or anything else, and stay on the page" on every fixture;
//! - brackets, braces and the system start bar where LilyPond puts them; bar lines through the
//!   gaps of a staff group and a piano staff, not of a choir;
//! - staves inside a group 9 sp apart, after a group 10.5;
//! - fewer lines when that saves pages ([`layout::PAGE_COST`]).

use std::path::{Path, PathBuf};

use ariolos_engrave::checks::check;
use ariolos_engrave::dump::item_bounds;
use ariolos_engrave::font::Font;
use ariolos_engrave::ir::Piece;
use ariolos_engrave::layout::labels::{self, Labels};
use ariolos_engrave::layout::system::{GROUP_STAFF_DISTANCE, MIN_STAFF_DISTANCE};
use ariolos_engrave::layout::{self, Options, PageMetrics, PageSetup};
use ariolos_engrave::scene::{Engraving, Item, Rect, Role, Shape, System};
use ariolos_engrave::{front, notation};

fn font() -> &'static Font {
    ariolos_engrave::DEFAULT_FONT.font()
}

fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn ly_files(dir: &Path, prefix: &str) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "ly"))
        .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(prefix)))
        .collect();
    out.sort();
    out
}

fn fixture(name: &str) -> String {
    std::fs::read_to_string(crate_dir().join("tests/fixtures/m3").join(format!("{name}.ly"))).unwrap()
}

fn build(src: &str) -> Piece {
    front::build(src).unwrap_or_else(|e| panic!("refused: {e}")).0
}

fn engrave(piece: &Piece, opts: &Options) -> Engraving {
    layout::layout(piece, &notation::notate(piece), font(), opts)
}

fn pm() -> PageMetrics {
    PageMetrics::from_setup(&PageSetup::default(), 1.75)
}

fn systems(eng: &Engraving) -> impl Iterator<Item = &System> {
    eng.pages.iter().flat_map(|p| p.systems.iter())
}

fn names(sys: &System) -> Vec<&Item> {
    sys.items.iter().filter(|i| i.role == Role::InstrumentName).collect()
}

fn text(it: &Item) -> &str {
    match &it.shape {
        Shape::Text { text, .. } => text,
        _ => "",
    }
}

/// The ink of a name as the layout centres it (Times metrics, [`labels::text_ink`]).
fn ink(it: &Item) -> Rect {
    let Shape::Text { text, y, .. } = &it.shape else { panic!("not a text") };
    let (up, down) = labels::text_ink(text);
    let b = item_bounds(&it.shape, font());
    Rect::new(b.x0, y - up, b.x1, y + down)
}

/// The scene invariant of labels on one engraving: every name's box is disjoint from every
/// other name, from every delimiter, staff line and other item of its system, and on the page.
fn label_findings(eng: &Engraving) -> Vec<String> {
    let f = font();
    let mut out = Vec::new();
    for (pi, page) in eng.pages.iter().enumerate() {
        for sys in &page.systems {
            let labels: Vec<(&Item, Rect)> = names(sys).into_iter().map(|i| (i, item_bounds(&i.shape, f))).collect();
            for (k, (a, ba)) in labels.iter().enumerate() {
                let on_page = ba.translate(sys.origin.0, sys.origin.1);
                if on_page.x0 < -0.05 || on_page.x1 > page.width + 0.05 || on_page.y0 < -0.05 || on_page.y1 > page.height + 0.05 {
                    out.push(format!("page {pi}: {:?} leaves the page", text(a)));
                }
                for (b, bb) in &labels[k + 1..] {
                    if ba.overlap(bb) > 0.0 {
                        out.push(format!("page {pi}: {:?} overlaps {:?}", text(a), text(b)));
                    }
                }
                for it in sys.items.iter().filter(|i| i.role != Role::InstrumentName) {
                    let r = item_bounds(&it.shape, f);
                    if ba.overlap(&r) > 0.0 {
                        out.push(format!("page {pi}: {:?} overlaps a {:?} at {r:?}", text(a), it.role));
                    }
                }
            }
        }
    }
    out
}

/// The m1, m2 and m3 fixtures the front end reads.
fn every_piece() -> Vec<(String, Piece)> {
    let mut out = Vec::new();
    for dir in ["m1", "m2", "m3"] {
        for p in ly_files(&crate_dir().join("tests/fixtures").join(dir), "") {
            let src = std::fs::read_to_string(&p).unwrap();
            if let Ok((piece, _)) = front::build(&src) {
                out.push((p.file_stem().unwrap().to_string_lossy().into_owned(), piece));
            }
        }
    }
    out
}

// ------------------------------------------------------------------------------------------
// The fixtures and the invariant
// ------------------------------------------------------------------------------------------

#[test]
fn label_fixtures_engrave_and_pass_the_checks() {
    let files = ly_files(&crate_dir().join("tests/fixtures/m3"), "labels-");
    assert!(files.len() >= 6, "{files:?}");
    for path in files {
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        let piece = build(&std::fs::read_to_string(&path).unwrap());
        for opts in [Options::default(), Options::endless()] {
            let eng = engrave(&piece, &opts);
            let findings = check(&eng, font());
            assert!(findings.is_empty(), "{name}: {}", findings[0]);
            let labels = label_findings(&eng);
            assert!(labels.is_empty(), "{name}: {labels:#?}");
            assert!(systems(&eng).all(|s| !names(s).is_empty()), "{name}: a system without names");
        }
    }
}

/// Labels never overlap anything, on every fixture, paged and endless.
#[test]
fn labels_never_overlap() {
    let mut failures = Vec::new();
    for (name, piece) in every_piece() {
        for opts in [Options::default(), Options::endless()] {
            for f in label_findings(&engrave(&piece, &opts)) {
                failures.push(format!("{name}: {f}"));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

// ------------------------------------------------------------------------------------------
// Names
// ------------------------------------------------------------------------------------------

#[test]
fn long_names_first_short_names_after_and_lines_shrink_by_them() {
    let piece = build(&fixture("labels-short"));
    let eng = engrave(&piece, &Options::default());
    let pm = pm();
    let all: Vec<&System> = systems(&eng).collect();
    assert!(all.len() >= 2);
    let texts = |s: &System| names(s).iter().map(|i| text(i).to_string()).collect::<Vec<_>>();
    assert_eq!(texts(all[0]), ["Contrabassoon", "Flute", "Violoncello"]);
    for s in &all[1..] {
        assert_eq!(texts(s), ["Cbsn.", "Fl.", "Vc."]);
    }
    let long = Labels::new(&piece, font(), false);
    let short = Labels::new(&piece, font(), true);
    assert!(long.width > short.width && short.width > 0.0);
    let ind = ariolos_engrave::layout::indents(&pm, &[long, short]);
    for (k, s) in all.iter().enumerate() {
        // The staves start after the names; names may hang into the margin as LilyPond's do,
        // but keep NAME_PAPER_EDGE from the paper edge.
        let left = names(s).iter().map(|i| item_bounds(&i.shape, font()).x0).fold(f32::INFINITY, f32::min);
        assert!(s.origin.0 + left >= ariolos_engrave::layout::NAME_PAPER_EDGE - 1e-3, "system {k}: names start at {}", s.origin.0 + left);
        let w = if k == 0 { ind[0] } else { ind[1] };
        assert!((s.origin.0 - pm.left - w).abs() < 1e-3, "system {k} origin {}", s.origin.0);
        // Justified lines end at the right margin.
        let end = s.items.iter().filter(|i| i.role == Role::StaffLine).map(|i| item_bounds(&i.shape, font()).x1).fold(0.0, f32::max);
        if k + 1 < all.len() {
            assert!((s.origin.0 + end - (pm.width - pm.right)).abs() < 0.05, "system {k} ends at {}", s.origin.0 + end);
        }
        // Right-aligned: one right edge for the column.
        let rights: Vec<f32> = names(s).iter().map(|i| item_bounds(&i.shape, font()).x1).collect();
        assert!(rights.iter().all(|r| (r - rights[0]).abs() < 1e-3), "{rights:?}");
    }
    // Without names the first system keeps the page's indent and the others start at the margin.
    let plain = build(&std::fs::read_to_string(crate_dir().join("tests/fixtures/m1/long-melody.ly")).unwrap());
    let e = engrave(&plain, &Options::default());
    let s: Vec<&System> = systems(&e).collect();
    assert!((s[0].origin.0 - pm.left - pm.indent).abs() < 1e-3 && (s[1].origin.0 - pm.left).abs() < 1e-3);
}

#[test]
fn names_are_centred_on_what_they_name() {
    let piece = build(&fixture("labels-orchestra"));
    let eng = engrave(&piece, &Options::default());
    let sys = systems(&eng).next().unwrap();
    let mid = |a: usize, b: usize| (sys.staff_tops[a] + sys.staff_tops[b] + 4.0) / 2.0;
    let find = |t: &str| *names(sys).iter().find(|i| text(i) == t).unwrap_or_else(|| panic!("{t}"));
    let centre = |t: &str| {
        let r = ink(find(t));
        (r.y0 + r.y1) / 2.0
    };
    // Staff names on their staff's middle line, the harp's name between its staves, group
    // names on their groups.
    assert!((centre("Flute") - mid(0, 0)).abs() < 1e-3);
    assert!((centre("Timpani") - mid(6, 6)).abs() < 1e-3);
    assert!((centre("Harp") - mid(7, 8)).abs() < 1e-3);
    assert!((centre("Woodwinds") - mid(0, 3)).abs() < 1e-3);
    assert!((centre("Strings") - mid(9, 13)).abs() < 1e-3);
    // A group name stands left of its staves' names, not on them: "Strings" is centred on its
    // five staves, at the height of "Violas", and a column further left.
    let (s, v) = (item_bounds(&find("Strings").shape, font()), item_bounds(&find("Violas").shape, font()));
    assert!(s.y0 < v.y1 && v.y0 < s.y1, "same height");
    assert!(s.x1 + labels::COLUMN_GAP <= v.x0 + 1e-3, "{s:?} {v:?}");
}

#[test]
fn delimiters_and_names_stand_where_lilypond_puts_them() {
    // Measured on LilyPond 2.26's output: from the staff start the
    // system bar is centred within 0.03 sp, the bracket's right edge 0.91 left, its tips reach
    // 1.64 beyond the outer staff lines, names end 1.66 left; with a brace 1.52, with the bar
    // alone 0.41.
    let f = font();
    let near = |a: f32, b: f32, tol: f32| (a - b).abs() <= tol;
    let piece = build(&fixture("labels-overlap"));
    let eng = engrave(&piece, &Options::default());
    let sys = systems(&eng).next().unwrap();
    let bar = sys.items.iter().find(|i| i.role == Role::SystemBar).map(|i| item_bounds(&i.shape, f)).unwrap();
    assert!(near((bar.x0 + bar.x1) / 2.0, 0.0, 0.05), "{bar:?}");
    let line = sys
        .items
        .iter()
        .find(|i| i.role == Role::Bracket && matches!(i.shape, Shape::Line { .. }))
        .map(|i| item_bounds(&i.shape, f))
        .unwrap();
    assert!(near(line.x1, -0.91, 0.05), "{line:?}");
    let ink = sys.items.iter().filter(|i| i.role == Role::Bracket).map(|i| item_bounds(&i.shape, f)).fold(line, |a, b| a.union(&b));
    let (top, bottom) = (sys.staff_tops[0], sys.staff_tops[2] + 4.0);
    assert!(near(top - ink.y0, 1.64, 0.06) && near(ink.y1 - bottom, 1.64, 0.06), "{ink:?}");
    let right = names(sys)
        .iter()
        .filter(|i| text(i) != "Percussion")
        .map(|i| item_bounds(&i.shape, f).x1)
        .fold(f32::NEG_INFINITY, f32::max);
    assert!(near(right, -1.66, 0.05), "{right}");

    let piano = build(&fixture("labels-piano"));
    let eng = engrave(&piano, &Options::default());
    let sys = systems(&eng).next().unwrap();
    let right = names(sys).iter().map(|i| item_bounds(&i.shape, f).x1).fold(f32::NEG_INFINITY, f32::max);
    assert!(near(right, -1.52, 0.1), "{right}");
    let brace = sys.items.iter().find(|i| i.role == Role::Brace).map(|i| item_bounds(&i.shape, f)).unwrap();
    assert!(near(brace.x1, -0.41, 0.05) && right < brace.x0 - labels::NAME_GAP + 1e-3, "{brace:?}");

    let short = build(&fixture("labels-short"));
    let eng = engrave(&short, &Options::default());
    let sys = systems(&eng).next().unwrap();
    let right = names(sys).iter().map(|i| item_bounds(&i.shape, f).x1).fold(f32::NEG_INFINITY, f32::max);
    assert!(near(right, -0.41, 0.05), "{right}");
}

// ------------------------------------------------------------------------------------------
// Groups: bar lines and vertical spacing
// ------------------------------------------------------------------------------------------

/// Connecting bar lines (no staff) between staff `s` and the next.
fn connected(sys: &System, s: usize) -> bool {
    let (y0, y1) = (sys.staff_tops[s] + 4.0, sys.staff_tops[s + 1]);
    sys.items.iter().any(|i| {
        i.role == Role::BarLine
            && i.staff.is_none()
            && matches!(i.shape, Shape::Line { y0: a, y1: b, .. } if (a - y0).abs() < 0.01 && (b - y1).abs() < 0.01)
    })
}

#[test]
fn bar_lines_join_staff_groups_and_pianos_but_not_choirs() {
    let piece = build(&fixture("labels-odd-group"));
    let eng = engrave(&piece, &Options::default());
    let sys = systems(&eng).next().unwrap();
    // Winds 0..=2 (staff group), choir 3..=5.
    assert!(connected(sys, 0) && connected(sys, 1));
    assert!(!connected(sys, 2), "between the groups");
    assert!(!connected(sys, 3) && !connected(sys, 4), "inside the choir");
    let piece = build(&fixture("labels-orchestra"));
    let eng = engrave(&piece, &Options::default());
    let sys = systems(&eng).next().unwrap();
    // Timpani (6) stands alone; the harp (7, 8) is joined.
    assert!(!connected(sys, 5) && !connected(sys, 6) && connected(sys, 7) && !connected(sys, 8));
}

#[test]
fn families_stand_apart() {
    // Whole notes on the middle line: the skylines leave the least distances.
    let mut src = String::from("\\version \"2.26.0\"\n\\language \"english\"\n\\header { tagline = ##f }\n");
    let streams = ["va", "vb", "vc", "vd", "ve", "vf"];
    for s in streams {
        src.push_str(&format!("{s}.1 = {{ b'1 }}\n"));
    }
    for s in streams {
        src.push_str(&format!("{s} = {{ \\clef treble \\key c \\major \\time 4/4 \\{s}.1 | \\bar \"|.\" }}\n"));
    }
    let staff =
        |s: &str| format!("\\new Staff \\with {{ instrumentName = \"{s}\" shortInstrumentName = \"{s}\" midiInstrument = \"violin\" }} \\{s}");
    src.push_str(&format!(
        "\\score {{ << \\new StaffGroup << {} {} >> {} {} \\new ChoirStaff << {} {} >> >> \\layout {{}} \\midi {{}} }}\n",
        staff("va"),
        staff("vb"),
        staff("vc"),
        staff("vd"),
        staff("ve"),
        staff("vf")
    ));
    let piece = build(&src);
    let eng = engrave(&piece, &Options::default());
    let sys = systems(&eng).next().unwrap();
    let gaps: Vec<f32> = sys.staff_tops.windows(2).map(|w| w[1] - w[0]).collect();
    // In the group 9, after it 10.5, ungrouped 9, in the choir 9.
    let want = [MIN_STAFF_DISTANCE, GROUP_STAFF_DISTANCE, MIN_STAFF_DISTANCE, MIN_STAFF_DISTANCE, MIN_STAFF_DISTANCE];
    for (g, w) in gaps.iter().zip(want) {
        assert!((g - w).abs() < 1e-3, "{gaps:?}");
    }
}

#[test]
fn a_stretched_page_spreads_families_more_than_their_staves() {
    // One orchestral system on a page of its own spreads its staves (LilyPond: 9 + 5 f inside a
    // group, 10.5 + 9 f after it).
    let piece = build(&fixture("labels-orchestra"));
    let eng = engrave(&piece, &Options::default());
    assert!(eng.pages.len() >= 2 && eng.pages.iter().all(|p| p.systems.len() == 1));
    let sys = &eng.pages[0].systems[0];
    let gaps: Vec<f32> = sys.staff_tops.windows(2).map(|w| w[1] - w[0]).collect();
    // Flute (0) to oboe: inside the woodwinds; bassoon (3) to horn: after them.
    let (inside, after) = (gaps[0] - MIN_STAFF_DISTANCE, gaps[3] - GROUP_STAFF_DISTANCE);
    assert!(inside > 0.1, "{gaps:?}");
    assert!((after / inside - 9.0 / 5.0).abs() < 0.05, "{gaps:?}");
}

// ------------------------------------------------------------------------------------------
// Line breaking with pages in view
// ------------------------------------------------------------------------------------------

/// Ten staves of `bars` bars in quarters and eighths: a system fills most of a page.
fn orchestra(bars: usize) -> String {
    let mut src = String::from("\\version \"2.26.0\"\n\\language \"english\"\n\\header { tagline = ##f }\n");
    let streams: Vec<String> = (0..10).map(|k| format!("part{}", (b'a' + k) as char)).collect();
    let bodies = ["c''4 d''8 e''8 f''4 g''4", "e''8 d''8 c''8 d''8 e''4 e''4", "g''4 f''4 e''8 d''8 c''4"];
    for b in 1..=bars {
        for s in &streams {
            src.push_str(&format!("{s}.{b} = {{ {} }}\n", bodies[b % 3]));
        }
    }
    for s in &streams {
        let refs: Vec<String> = (1..=bars).map(|b| format!("\\{s}.{b}")).collect();
        src.push_str(&format!("{s} = {{ \\clef treble \\key c \\major \\time 4/4 {} | \\bar \"|.\" }}\n", refs.join(" | ")));
    }
    let staves: Vec<String> = streams
        .iter()
        .map(|s| format!("\\new Staff \\with {{ instrumentName = \"Violins {s}\" shortInstrumentName = \"Vn. {s}\" midiInstrument = \"violin\" }} \\{s}"))
        .collect();
    src.push_str(&format!("\\score {{ \\new StaffGroup << {} >> \\layout {{}} \\midi {{}} }}\n", staves.join(" ")));
    src
}

#[test]
fn fewer_systems_when_that_saves_pages() {
    // A system per page: where the cheapest breaks leave a short last line that a little more
    // squeezing takes in, the layout takes it in and saves the page.
    let mut saved = 0;
    for bars in 14..=26 {
        let piece = build(&orchestra(bars));
        let notated = notation::notate(&piece);
        let free = layout::line_breaks(&piece, &notated, font(), &Options::default());
        let eng = layout::layout(&piece, &notated, font(), &Options::default());
        let got: usize = systems(&eng).count();
        assert!(eng.pages.iter().all(|p| p.systems.len() == 1), "{bars} bars: a system per page");
        assert!(got <= free.len() && got + layout::FEWER_LINES >= free.len(), "{bars} bars: {got} systems, {} lines", free.len());
        assert!(check(&eng, font()).is_empty(), "{bars} bars");
        if got < free.len() {
            saved += 1;
        }
    }
    assert!(saved > 0, "no page saved");
}

// ------------------------------------------------------------------------------------------
// Reports
// ------------------------------------------------------------------------------------------
