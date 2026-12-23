//! Paper and fit (`layout::paper`, `layout::fit`): the fit takes the largest staff size at which
//! a score fits its paper, never above the set size and never below the floor; a score that fits
//! at the set size engraves as the fixed size does; `layout()` is `layout_report().0`. On
//! generated pieces only.

use std::path::PathBuf;

use ariolos_engrave::app::{self, Display, Request};
use ariolos_engrave::dump::dump;
use ariolos_engrave::font::Font;
use ariolos_engrave::ir::Piece;
use ariolos_engrave::layout::fit::{self as fitting, Advice, Fit, FitOutcome, Verdict, FIT_MIN_MM, MAX_ENGRAVINGS, TRY_SHARE};
use ariolos_engrave::layout::paper::Paper;
use ariolos_engrave::layout::visibility::HideEmpty;
use ariolos_engrave::layout::{self, Options, Shared, View};
use ariolos_engrave::scene::Engraving;
use ariolos_engrave::{front, notation};

fn font() -> &'static Font {
    ariolos_engrave::DEFAULT_FONT.font()
}

fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// `staves` one-bar staves of whole notes in the bass clef, ungrouped or in one `StaffGroup`.
fn tall(staves: usize, grouped: bool) -> Piece {
    let src = tall_source(staves, grouped);
    front::build(&src).unwrap_or_else(|e| panic!("{e}\n{src}")).0
}

fn tall_source(staves: usize, grouped: bool) -> String {
    let mut src = String::from("\\version \"2.26.0\"\n\\language \"english\"\n\\header { tagline = ##f }\n");
    let names: Vec<String> = (0..staves).map(|k| format!("part{}{}", (b'a' + (k / 26) as u8) as char, (b'a' + (k % 26) as u8) as char)).collect();
    for n in &names {
        src.push_str(&format!("{n}.1 = {{ c1 }}\n"));
    }
    for n in &names {
        src.push_str(&format!("{n} = {{ \\clef bass \\key c \\major \\time 4/4 \\{n}.1 | \\bar \"|.\" }}\n"));
    }
    let body: String = names.iter().map(|n| format!("\\new Staff \\{n}\n")).collect();
    let body = if grouped { format!("\\new StaffGroup << {body} >>") } else { format!("<< {body} >>") };
    src.push_str(&format!("\\score {{ {body} \\layout {{}} \\midi {{}} }}\n"));
    src
}

/// One staff of `bars` bars, each holding `notes` (a multiple of 4) sixteenth-note chords with
/// accidentals: with many notes a bar wider than a line.
fn wide(bars: usize, notes: usize) -> Piece {
    let mut src = String::from("\\version \"2.26.0\"\n\\language \"english\"\n\\header { tagline = ##f }\n");
    let bar: String = (0..notes).map(|k| if k % 2 == 0 { "<cs' es' gs'>16 " } else { "<df' f' af'>16 " }).collect();
    for b in 1..=bars {
        src.push_str(&format!("upper.{b} = {{ {bar}}}\n"));
    }
    let refs: String = (1..=bars).map(|b| format!("\\upper.{b} | ")).collect();
    src.push_str(&format!("upper = {{ \\clef treble \\key c \\major \\time {}/4 {refs}\\bar \"|.\" }}\n", notes / 4));
    src.push_str("\\score { \\new Staff \\upper \\layout {} \\midi {} }\n");
    front::build(&src).unwrap_or_else(|e| panic!("{e}\n{src}")).0
}

/// A short piano-sized piece: eight bars of quarters on one staff.
fn short() -> Piece {
    let mut src = String::from("\\version \"2.26.0\"\n\\language \"english\"\n\\header { title = \"Short\" tagline = ##f }\n");
    for b in 1..=8 {
        src.push_str(&format!("upper.{b} = {{ c'4 d'4 e'4 f'4 }}\n"));
    }
    let refs: String = (1..=8).map(|b| format!("\\upper.{b} | ")).collect();
    src.push_str(&format!("upper = {{ \\clef treble \\key c \\major \\time 4/4 {refs}\\bar \"|.\" }}\n"));
    src.push_str("\\score { \\new Staff \\upper \\layout {} \\midi {} }\n");
    front::build(&src).unwrap_or_else(|e| panic!("{e}\n{src}")).0
}

/// Two staves that play throughout and two groups of `g` staves, the first playing only in bar
/// `j + 1`, the second only in bar `j + 2`, over `bars` bars of 4/4 in one `StaffGroup`. With
/// hiding, a system that holds both bars shows every staff, and a line break between them
/// halves the systems: the line breaks, and so the paper, decide how tall the score is.
fn hidden_source(g: usize, j: usize, bars: usize) -> String {
    let scale = ["c'", "d'", "e'", "f'", "g'", "a'", "b'", "c''"];
    let bass = ["c", "d", "e", "f", "g", "a", "b", "c'"];
    let pitch = |k: usize, i: usize| if k % 3 == 2 { bass[(i + k) % 8] } else { scale[(i + k) % 8] };
    let name = |k: usize| format!("st{}{}", (b'a' + (k / 26) as u8) as char, (b'a' + (k % 26) as u8) as char);
    let mut src = String::from("\\version \"2.26.0\"\n\\language \"english\"\n\\header { title = \"Hidden\" tagline = ##f }\n");
    let staves = 2 + 2 * g;
    for k in 0..staves {
        let n = name(k);
        for b in 0..bars {
            let body = if k < 2 {
                (0..4).map(|i| format!("{}4", pitch(k, b + i))).collect::<Vec<_>>().join(" ")
            } else if b == j + usize::from(k >= 2 + g) {
                format!("{}1", pitch(k, 0))
            } else {
                "R1".to_string()
            };
            src.push_str(&format!("{n}.{} = {{ {body} }}\n", b + 1));
        }
        let clef = if k % 3 == 2 { "bass" } else { "treble" };
        let refs: String = (1..=bars).map(|b| format!("\\{n}.{b} | ")).collect();
        src.push_str(&format!("{n} = {{ \\clef {clef} \\key c \\major \\time 4/4 {refs}\\bar \"|.\" }}\n"));
    }
    let body: String = (0..staves).map(|k| format!("\\new Staff \\{}\n", name(k))).collect();
    src.push_str(&format!("\\score {{ \\new StaffGroup << {body} >> \\layout {{}} }}\n"));
    src
}

fn fitted(paper: Paper, mm: f32) -> Options {
    Options { view: View::Pages(paper.setup()), staff_space_mm: mm, fit: Some(Fit::default()), warn_overfull_width: true, ..Options::default() }
}

fn fixed(paper: Paper, mm: f32) -> Options {
    Options { view: View::Pages(paper.setup()), staff_space_mm: mm, warn_overfull_width: true, ..Options::default() }
}

fn report(piece: &Piece, opts: &Options) -> (Engraving, Option<FitOutcome>) {
    layout::layout_report(piece, &notation::notate(piece), font(), opts)
}

fn codes(eng: &Engraving) -> Vec<&'static str> {
    eng.warnings.iter().map(|w| w.code).collect()
}

/// The outcome's invariants: within the floor and the set size, on the 0.01 mm grid, within the
/// engraving budget, the engraving at the size reported, and warned exactly when it does not fit.
fn sane(eng: &Engraving, outcome: &FitOutcome, max: f32) {
    let s = outcome.staff_space_mm;
    assert!(s <= max + 1e-6 && s >= FIT_MIN_MM.min(max) - 1e-6, "{outcome:?}");
    assert!(((s * 100.0).round() - s * 100.0).abs() < 1e-3, "{outcome:?}");
    assert_eq!(eng.staff_space_mm, s);
    assert!(outcome.engravings >= 1 && outcome.engravings <= MAX_ENGRAVINGS + 1, "{outcome:?}");
    let fit_warnings = codes(eng).iter().filter(|&&c| c == "layout.fit").count();
    assert_eq!(fit_warnings, usize::from(!outcome.fits), "{:?}", eng.warnings);
    if outcome.fits {
        assert!(!codes(eng).iter().any(|c| *c == "layout.overfull" || *c == "layout.overfull_width"), "{:?}", eng.warnings);
    } else {
        assert!((s - FIT_MIN_MM.min(max)).abs() < 1e-6, "{outcome:?}");
    }
}

#[test]
fn layout_is_layout_report_on_every_fixture() {
    let f = font();
    let mut count = 0;
    for d in ["m1", "m2", "m3", "m4"] {
        let mut files: Vec<PathBuf> = std::fs::read_dir(crate_dir().join("tests/fixtures").join(d))
            .unwrap()
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "ly"))
            .collect();
        files.sort();
        for path in files {
            let src = std::fs::read_to_string(&path).unwrap();
            let Ok((piece, _)) = front::build(&src) else { continue };
            let notated = notation::notate(&piece);
            for opts in [Options::default(), Options::endless(), Options { fit: Some(Fit::default()), ..Options::endless() }] {
                let plain = layout::layout(&piece, &notated, f, &opts);
                let (eng, outcome) = layout::layout_report(&piece, &notated, f, &opts);
                assert_eq!(dump(&plain, f), dump(&eng, f), "{}", path.display());
                assert_eq!(plain.warnings, eng.warnings, "{}", path.display());
                // Asking for advice changes no engraving.
                for paper in [None, Some(Paper::A4)] {
                    let o = layout::layout_outcome(&piece, &notated, f, &opts, paper);
                    assert_eq!(dump(&plain, f), dump(&o.engraving, f), "{}", path.display());
                    assert_eq!(plain.warnings, o.engraving.warnings, "{}", path.display());
                    assert_eq!(outcome, o.fit, "{}", path.display());
                }
                // The endless strip ignores the fit.
                assert!(outcome.is_none());
            }
            count += 1;
        }
    }
    assert!(count > 120, "{count} fixtures");
}

#[test]
fn a_short_piece_keeps_the_set_size() {
    let f = font();
    let piece = short();
    let (eng, outcome) = report(&piece, &fitted(Paper::A4, 1.75));
    let outcome = outcome.unwrap();
    assert_eq!(outcome, FitOutcome { fits: true, staff_space_mm: 1.75, engravings: 1 });
    sane(&eng, &outcome, 1.75);
    // The same engraving as the fixed size, and as the default options.
    let (plain, _) = report(&piece, &fixed(Paper::A4, 1.75));
    assert_eq!(dump(&eng, f), dump(&plain, f));
    assert_eq!(dump(&eng, f), dump(&layout::layout(&piece, &notation::notate(&piece), f, &Options::default()), f));
    // Fit only shrinks: a larger paper keeps the set size too.
    let (_, outcome) = report(&piece, &fitted(Paper::A2, 1.75));
    assert_eq!(outcome.unwrap().staff_space_mm, 1.75);
}

#[test]
fn a_tall_score_shrinks_until_it_fits() {
    let f = font();
    let piece = tall(30, true);
    // Too tall for A4 at 1.75 mm, even squeezed.
    let (eng, _) = report(&piece, &fixed(Paper::A4, 1.75));
    assert!(codes(&eng).contains(&"layout.overfull"), "{:?}", eng.warnings);
    let (eng, outcome) = report(&piece, &fitted(Paper::A4, 1.75));
    let outcome = outcome.unwrap();
    sane(&eng, &outcome, 1.75);
    assert!(outcome.fits && outcome.staff_space_mm < 1.75 && outcome.staff_space_mm > FIT_MIN_MM, "{outcome:?}");
    assert!(eng.warnings.is_empty(), "{:?}", eng.warnings);
    // The fixed size it found engraves the same, without warnings.
    let (at, _) = report(&piece, &fixed(Paper::A4, outcome.staff_space_mm));
    assert!(at.warnings.is_empty(), "{:?}", at.warnings);
    assert_eq!(dump(&at, f), dump(&eng, f));
    // Two runs give the same result.
    let (again, again_outcome) = report(&piece, &fitted(Paper::A4, 1.75));
    assert_eq!(again_outcome, Some(outcome));
    assert_eq!(dump(&again, f), dump(&eng, f));
    // A larger paper needs less shrinking; A2 holds it at the set size.
    let (_, a3) = report(&piece, &fitted(Paper::A3, 1.75));
    let a3 = a3.unwrap();
    assert!(a3.fits && a3.staff_space_mm > outcome.staff_space_mm, "{a3:?} {outcome:?}");
    let (_, a2) = report(&piece, &fitted(Paper::A2, 1.75));
    assert_eq!(a2, Some(FitOutcome { fits: true, staff_space_mm: 1.75, engravings: 1 }));
    println!("30 staves: A4 {outcome:?}, A3 {a3:?}");
}

#[test]
fn a_score_too_tall_for_the_floor_is_engraved_at_the_floor_and_warned() {
    let f = font();
    let piece = tall(60, true);
    let (eng, outcome) = report(&piece, &fitted(Paper::A4, 1.75));
    let outcome = outcome.unwrap();
    sane(&eng, &outcome, 1.75);
    assert!(!outcome.fits && outcome.staff_space_mm == FIT_MIN_MM, "{outcome:?}");
    let c = codes(&eng);
    assert!(c.contains(&"layout.fit") && c.contains(&"layout.overfull"), "{:?}", eng.warnings);
    let w = eng.warnings.iter().find(|w| w.code == "layout.fit").unwrap();
    assert_eq!(w.at.as_deref(), Some("page 1"));
    assert!(w.message.contains("1.23 mm"), "{}", w.message);
    // Otherwise the floor's engraving is the fixed size's.
    let (at, _) = report(&piece, &fixed(Paper::A4, FIT_MIN_MM));
    assert_eq!(dump(&at, f), dump(&eng, f));
    let rest: Vec<_> = eng.warnings.iter().filter(|w| w.code != "layout.fit").cloned().collect();
    assert_eq!(rest, at.warnings);
    // A set size below the floor is its own floor.
    let (eng, outcome) = report(&piece, &fitted(Paper::A4, 1.1));
    let outcome = outcome.unwrap();
    sane(&eng, &outcome, 1.1);
    assert_eq!((outcome.staff_space_mm, outcome.engravings), (1.1, 1));
}

#[test]
fn a_bar_wider_than_its_line_shrinks_the_size() {
    let f = font();
    let piece = wide(2, 48);
    // At 3 mm a bar does not fit the line: drawn beyond it, warned on request only.
    let (eng, _) = report(&piece, &fixed(Paper::A4, 3.0));
    assert!(codes(&eng).contains(&"layout.overfull_width"), "{:?}", eng.warnings);
    let quiet = layout::layout(&piece, &notation::notate(&piece), f, &Options { staff_space_mm: 3.0, ..Options::default() });
    assert!(quiet.warnings.is_empty(), "{:?}", quiet.warnings);
    let (eng, outcome) = report(&piece, &fitted(Paper::A4, 3.0));
    let outcome = outcome.unwrap();
    sane(&eng, &outcome, 3.0);
    assert!(outcome.fits && outcome.staff_space_mm < 3.0, "{outcome:?}");
    assert!(eng.warnings.is_empty(), "{:?}", eng.warnings);
    println!("a wide bar at 3.0 mm: {outcome:?}");
}

#[test]
fn the_endless_strip_ignores_the_fit() {
    let f = font();
    let piece = tall(60, true);
    let opts = Options { fit: Some(Fit::default()), warn_overfull_width: true, ..Options::endless() };
    let (eng, outcome) = report(&piece, &opts);
    assert!(outcome.is_none());
    let plain = layout::layout(&piece, &notation::notate(&piece), f, &Options::endless());
    assert_eq!(dump(&eng, f), dump(&plain, f));
    assert!(eng.warnings.is_empty(), "{:?}", eng.warnings);
}

#[test]
fn page_shortfalls_are_the_numbers_the_warnings_print() {
    let piece = tall(40, false);
    let notated = notation::notate(&piece);
    let opts = fixed(Paper::A4, 1.75);
    let shared = Shared::new(&piece, &notated, font(), &opts);
    for mm in [1.75, 1.5, 1.23] {
        let laid = shared.layout_at(&opts, mm);
        let overfull: Vec<_> = laid.warnings.iter().filter(|w| w.code == "layout.overfull").collect();
        assert_eq!(overfull.len(), laid.short.len(), "{mm}");
        assert!(!laid.short.is_empty(), "{mm}");
        for (w, s) in overfull.iter().zip(&laid.short) {
            assert_eq!(w.at, Some(format!("page {}", s.page + 1)));
            let printed = format!("is {:.1} sp taller", s.short_sp);
            assert!(w.message.contains(&printed), "{printed}: {}", w.message);
            assert!((s.room_sp - (297.0 - 20.0) / mm).abs() < 1e-2, "{s:?}");
        }
        assert!(laid.wide.is_empty());
    }
}

// ---------------------------------------------------------------------------------------------
// The larger-paper advice (`layout_outcome`, `app::reply`)

/// The advice warnings of a reply as (code, at); at most one.
fn advice(reply: &str) -> Vec<(String, Option<String>)> {
    let r: serde_json::Value = serde_json::from_str(reply).unwrap();
    r["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|w| w["code"] == "layout.larger_paper" || w["code"] == "layout.fit_holds")
        .map(|w| (w["code"].as_str().unwrap().to_string(), w["at"].as_str().map(str::to_string)))
        .collect()
}

fn shown(display: Display) -> Request {
    Request { display: Some(display), ..Request::default() }
}

fn fixed_display(paper: Paper, fit: bool) -> Display {
    Display { paper, fit, ..Display::default() }
}

fn larger(at: Option<&str>) -> Vec<(String, Option<String>)> {
    vec![("layout.larger_paper".into(), at.map(str::to_string))]
}

fn fit_holds() -> Vec<(String, Option<String>)> {
    vec![("layout.fit_holds".into(), None)]
}

/// Whether `paper` holds `piece` at `mm`: no short page and no wide line.
fn holds(piece: &Piece, paper: Paper, mm: f32) -> bool {
    let notated = notation::notate(piece);
    let opts = Options { view: View::Pages(paper.setup()), ..Options::default() };
    let shared = Shared::new(piece, &notated, font(), &opts);
    let laid = shared.layout_at(&opts, mm);
    laid.short.is_empty() && laid.wide.is_empty()
}

/// The smallest paper from `from` up that holds `piece` at `mm`, engraved outright.
fn smallest_holding(piece: &Piece, from: Paper, mm: f32) -> Option<Paper> {
    std::iter::once(from).chain(from.larger().iter().copied()).find(|&p| holds(piece, p, mm))
}

fn outcome_advice(piece: &Piece, opts: &Options, paper: Paper) -> Option<Advice> {
    layout::layout_outcome(piece, &notation::notate(piece), font(), opts, Some(paper)).advice
}

#[test]
fn no_setting_on_60_staves_offers_a2_and_keeps_the_keys() {
    let src = tall_source(60, true);
    let reply = app::reply(&src, &Request::default()).unwrap();
    assert_eq!(advice(&reply), larger(Some("a2")));
    let r: serde_json::Value = serde_json::from_str(&reply).unwrap();
    let mut keys: Vec<&str> = r.as_object().unwrap().keys().map(String::as_str).collect();
    keys.sort_unstable();
    // The keys of a reply without `--display`: no echo.
    assert_eq!(keys, ["engraver", "font", "format", "pages", "warnings"]);
    assert_eq!(r["engraver"], format!("0.1.0+layout.{}", ariolos_engrave::LAYOUT_REVISION));
    // The advice is the last layout warning, after `layout.overfull`.
    let codes: Vec<&str> = r["warnings"].as_array().unwrap().iter().map(|w| w["code"].as_str().unwrap()).collect();
    assert_eq!(codes.last(), Some(&"layout.larger_paper"), "{codes:?}");
    assert!(codes.contains(&"layout.overfull"), "{codes:?}");
    // The same advice as the all-default setting (`--display '{}'`), and as A4 with fit off.
    let echoed = app::reply(&src, &shown(Display::default())).unwrap();
    assert_eq!(advice(&echoed), larger(Some("a2")));
    // `app::engrave` (and so `app::pdf`) carries no advice.
    let e = app::engrave(&src, &Request::default()).unwrap();
    assert!(!e.warnings.iter().any(|w| w.code == "layout.larger_paper" || w.code == "layout.fit_holds"), "{:?}", e.warnings);
    assert!(e.warnings.iter().any(|w| w.code == "layout.overfull"));
}

#[test]
fn no_setting_that_fits_at_the_floor_only_is_fit_holds() {
    let src = tall_source(30, true);
    let reply = app::reply(&src, &Request::default()).unwrap();
    assert_eq!(advice(&reply), fit_holds());
    let r: serde_json::Value = serde_json::from_str(&reply).unwrap();
    assert!(r.get("display").is_none());
    // The same under the explicit all-default setting (A4, 1.75 mm, fit off): the fixed size
    // overfull, the floor holds, so no larger paper.
    let echoed = app::reply(&src, &shown(Display::default())).unwrap();
    assert_eq!(advice(&echoed), fit_holds());
    assert!(echoed.contains("layout.overfull"));
    // With fit on it fits: nothing.
    assert_eq!(advice(&app::reply(&src, &shown(fixed_display(Paper::A4, true))).unwrap()), vec![]);
}

#[test]
fn a_score_the_floor_cannot_hold_on_a4_offers_the_paper_that_holds() {
    let src = tall_source(60, true);
    // With fit on the floor has failed already.
    let reply = app::reply(&src, &shown(fixed_display(Paper::A4, true))).unwrap();
    assert_eq!(advice(&reply), larger(Some("a2")));
    assert!(reply.contains("\"layout.fit\""));
    // Engraving the offered paper with fit gives a fit, and no advice.
    let on_a2 = app::reply(&src, &shown(fixed_display(Paper::A2, true))).unwrap();
    let r: serde_json::Value = serde_json::from_str(&on_a2).unwrap();
    assert_eq!(r["display"]["fit"]["fits"], true);
    assert_eq!(advice(&on_a2), vec![]);
    // Fit off: the floor fails on A4 all the same.
    assert_eq!(advice(&app::reply(&src, &shown(fixed_display(Paper::A4, false))).unwrap()), larger(Some("a2")));
    // The same from A3.
    assert_eq!(advice(&app::reply(&src, &shown(fixed_display(Paper::A3, true))).unwrap()), larger(Some("a2")));
    assert_eq!(advice(&app::reply(&src, &shown(fixed_display(Paper::A3, false))).unwrap()), larger(Some("a2")));
}

#[test]
fn a_piece_that_needs_a2_skips_or_refuses_a3() {
    let piece = tall(60, true);
    assert!(!holds(&piece, Paper::A3, FIT_MIN_MM) && holds(&piece, Paper::A2, FIT_MIN_MM));
    let fixed = fixed(Paper::A4, 1.75);
    assert_eq!(outcome_advice(&piece, &fixed, Paper::A4), Some(Advice::Larger(Some(Paper::A2))));
    // A piece A3 holds is offered A3.
    let piece = tall(40, true);
    assert!(holds(&piece, Paper::A3, FIT_MIN_MM));
    assert_eq!(outcome_advice(&piece, &fixed, Paper::A4), Some(Advice::Larger(Some(Paper::A3))));
}

#[test]
fn the_offer_is_the_smallest_paper_that_holds_over_a_sweep() {
    // Every size of the sweep: the advice is what engraving each paper outright finds, so the
    // estimate that skips a paper never skips one that holds.
    let mut seen = std::collections::BTreeSet::new();
    for n in (22..=96).step_by(2) {
        let piece = tall(n, true);
        for paper in [Paper::A4, Paper::A3] {
            for (opts, fit_on) in [(fixed(paper, 1.75), false), (fitted(paper, 1.75), true)] {
                let got = outcome_advice(&piece, &opts, paper);
                let at_set = holds(&piece, paper, 1.75);
                let at_floor = holds(&piece, paper, FIT_MIN_MM);
                let want = if at_set || (fit_on && at_floor) {
                    None
                } else if !fit_on && at_floor {
                    Some(Advice::FitHolds)
                } else {
                    let up = paper.larger().iter().copied().find(|p| holds(&piece, *p, FIT_MIN_MM));
                    Some(Advice::Larger(up))
                };
                assert_eq!(got, want, "{n} staves on {} fit {fit_on}", paper.name());
                seen.insert(format!("{got:?}"));
            }
        }
    }
    assert!(seen.len() >= 4, "{seen:?}");
}

#[test]
fn a_score_that_fits_gets_no_advice_and_the_strip_never() {
    let src = tall_source(20, true);
    for req in [Request::default(), shown(Display::default()), shown(fixed_display(Paper::A4, true))] {
        assert_eq!(advice(&app::reply(&src, &req).unwrap()), vec![]);
    }
    // The strip, under any setting, however tall.
    let src = tall_source(60, true);
    let strip = Request { endless: true, ..Request::default() };
    assert_eq!(advice(&app::reply(&src, &strip).unwrap()), vec![]);
    for (paper, fit) in [(Paper::A4, false), (Paper::A4, true), (Paper::A2, true)] {
        let d = Display { endless: true, ..fixed_display(paper, fit) };
        assert_eq!(advice(&app::reply(&src, &shown(d)).unwrap()), vec![], "{} {fit}", paper.name());
    }
    let piece = tall(60, true);
    assert_eq!(outcome_advice(&piece, &Options::endless(), Paper::A4), None);
}

#[test]
fn a_set_size_below_the_floor_is_its_own_floor() {
    // A paper that holds a score at 1.1 mm and not at 1.23: the floor of a 1.1 mm setting is
    // 1.1, so that paper is offered.
    let n = (30..=96)
        .find(|&n| {
            let p = tall(n, true);
            !holds(&p, Paper::A4, 1.1) && holds(&p, Paper::A3, 1.1) && !holds(&p, Paper::A3, FIT_MIN_MM)
        })
        .expect("a piece between A3 at 1.1 mm and A3 at 1.23 mm");
    let piece = tall(n, true);
    for fit_on in [false, true] {
        let opts = Options { fit: fit_on.then(Fit::default), ..fixed(Paper::A4, 1.1) };
        assert_eq!(outcome_advice(&piece, &opts, Paper::A4), Some(Advice::Larger(Some(Paper::A3))), "{n} fit {fit_on}");
    }
    // A set size at the floor is judged on its own engraving: the next paper that holds.
    let opts = fixed(Paper::A4, FIT_MIN_MM);
    assert_eq!(outcome_advice(&piece, &opts, Paper::A4), Some(Advice::Larger(Some(Paper::A2))));
}

#[test]
fn when_no_paper_holds_it_says_none() {
    let src = tall_source(100, true);
    for req in [Request::default(), shown(fixed_display(Paper::A4, true)), shown(fixed_display(Paper::A3, false))] {
        assert_eq!(advice(&app::reply(&src, &req).unwrap()), larger(None));
    }
    // On A2 itself there is no larger paper: `null`, with fit on or off.
    for fit in [false, true] {
        assert_eq!(advice(&app::reply(&src, &shown(fixed_display(Paper::A2, fit))).unwrap()), larger(None));
    }
    let r: serde_json::Value = serde_json::from_str(&app::reply(&src, &Request::default()).unwrap()).unwrap();
    let w = r["warnings"].as_array().unwrap().iter().find(|w| w["code"] == "layout.larger_paper").unwrap();
    assert!(w["at"].is_null());
    assert!(!holds(&tall(100, true), Paper::A2, FIT_MIN_MM));
}

#[test]
fn a_wide_bar_is_advised_like_a_tall_score() {
    // A bar that does not fit the line at 1.75 mm but at the floor.
    let piece = wide(2, 48);
    let opts = fixed(Paper::A4, 3.0);
    let got = outcome_advice(&piece, &opts, Paper::A4);
    let want = if holds(&piece, Paper::A4, FIT_MIN_MM) { Some(Advice::FitHolds) } else { Some(Advice::Larger(smallest_holding(&piece, Paper::A3, FIT_MIN_MM))) };
    assert_eq!(got, want);
}

fn outcome(piece: &Piece, opts: &Options, paper: Paper) -> layout::Outcome {
    layout::layout_outcome(piece, &notation::notate(piece), font(), opts, Some(paper))
}

/// The verdict on `piece` on `paper` at `mm`, engraved outright.
fn verdict(piece: &Piece, paper: Paper, mm: f32, hide_empty: HideEmpty) -> Verdict {
    let notated = notation::notate(piece);
    let opts = Options { view: View::Pages(paper.setup()), hide_empty, ..Options::default() };
    let laid = Shared::new(piece, &notated, font(), &opts).layout_at(&opts, mm);
    Verdict::of(&laid.short, &laid.wide)
}

/// Whether the estimate from the floor on A4 skips `p` without engraving it.
fn skipped_from_a4(piece: &Piece, p: Paper) -> bool {
    let needs = FIT_MIN_MM * verdict(piece, Paper::A4, FIT_MIN_MM, HideEmpty::Off).factor;
    needs * p.size_mm().0 / Paper::A4.size_mm().0 < FIT_MIN_MM * TRY_SHARE
}

#[test]
fn the_estimate_skips_only_far_short_papers() {
    // Far over A4: A3 is skipped without engraving; it does not hold.
    let far = tall(100, true);
    assert!(skipped_from_a4(&far, Paper::A3) && !holds(&far, Paper::A3, FIT_MIN_MM));
    let o = outcome(&far, &fixed(Paper::A4, 1.75), Paper::A4);
    assert_eq!(o.advice, Some(Advice::Larger(None)));
    let tried: Vec<Paper> = o.probed.iter().map(|(p, _)| *p).collect();
    let want: Vec<Paper> = std::iter::once(Paper::A4).chain([Paper::A3, Paper::A2].into_iter().filter(|p| !skipped_from_a4(&far, *p))).collect();
    assert_eq!(tried, want, "{:?}", o.probed);
    assert!(!tried.contains(&Paper::A3));
    // With every staff shown, each paper is one engraving at the floor.
    assert!(o.probed.iter().all(|(_, e)| *e == 1), "{:?}", o.probed);
    // With fit on, the fit's floor is the view's own judgement: not engraved again.
    let o = outcome(&far, &fitted(Paper::A4, 1.75), Paper::A4);
    assert!(o.probed.iter().all(|(p, _)| *p != Paper::A4), "{:?}", o.probed);
    // Just over A4 at the floor: A3 is tried, and offered when it holds.
    let n = (24..=60).find(|&n| !holds(&tall(n, true), Paper::A4, FIT_MIN_MM)).unwrap();
    let near = tall(n, true);
    assert!(!skipped_from_a4(&near, Paper::A3), "{n} staves");
    let o = outcome(&near, &fixed(Paper::A4, 1.75), Paper::A4);
    assert_eq!(o.probed.first(), Some(&(Paper::A4, 1)), "{n} staves");
    assert_eq!(o.probed.get(1), Some(&(Paper::A3, 1)), "{n} staves");
    assert_eq!(o.advice, Some(Advice::Larger(smallest_holding(&near, Paper::A3, FIT_MIN_MM))));
    // A score that fits is not advised and nothing is engraved for it.
    let o = outcome(&tall(10, true), &fixed(Paper::A4, 1.75), Paper::A4);
    assert_eq!((o.advice, o.probed.len()), (None, 0));
}

#[test]
fn an_off_grid_set_size_is_judged_at_its_floor() {
    // A score A4 holds at the floor (1.23 mm) but not at a set size just above it that rounds
    // down to the floor on the 0.01 mm grid: fitting is enough, whatever the size engraved.
    let (n, mm) = (24..=44)
        .flat_map(|n| [1.239f32, 1.237, 1.235, 1.233].map(|mm| (n, mm)))
        .find(|&(n, mm)| {
            let p = tall(n, true);
            holds(&p, Paper::A4, FIT_MIN_MM) && !holds(&p, Paper::A4, mm)
        })
        .expect("a score between A4 at 1.23 mm and A4 just above it");
    let piece = tall(n, true);
    let o = outcome(&piece, &fixed(Paper::A4, mm), Paper::A4);
    assert_eq!(o.advice, Some(Advice::FitHolds), "{n} staves at {mm} mm: {:?}", o.probed);
    assert_eq!(o.probed, vec![(Paper::A4, 1)]);
    // The fit agrees: it fits that paper.
    let (_, fit) = report(&piece, &fitted(Paper::A4, mm));
    assert!(fit.unwrap().fits);
    // A set size exactly at the floor is its own engraving: not engraved again.
    let piece = tall(60, true);
    let o = outcome(&piece, &fixed(Paper::A4, FIT_MIN_MM), Paper::A4);
    assert!(o.probed.iter().all(|(p, _)| *p != Paper::A4), "{:?}", o.probed);
    assert_eq!(fitting::grid(mm), fitting::grid(FIT_MIN_MM));
}

/// With hiding, the line breaks decide which staves a system shows: a paper may fail at the
/// floor and fit at a larger size, and the estimate from one paper does not carry to another.
/// The advice is what the click gives: fit on that paper (`fits` in the reply's echo).
#[test]
fn with_hiding_the_advice_is_what_the_click_gives() {
    let hidden = |paper: Paper, fit: bool, mm: f32| Display { paper, fit, staff_space_mm: mm, hide_empty: HideEmpty::All, ..Display::default() };
    let reply_of = |src: &str, d: Display| -> serde_json::Value { serde_json::from_str(&app::reply(src, &shown(d)).unwrap()).unwrap() };
    let short = |r: &serde_json::Value| r["warnings"].as_array().unwrap().iter().any(|w| w["code"] == "layout.overfull" || w["code"] == "layout.overfull_width");
    let (mut floor_fails_fit_fits, mut skipped_but_holds) = (false, false);
    for (g, j) in [(22, 13), (30, 8)] {
        let src = hidden_source(g, j, 30);
        let piece = front::build(&src).unwrap().0;
        // What the click gives on each paper, and what one engraving at the floor says.
        let fits: Vec<(Paper, bool)> = Paper::ALL.into_iter().map(|p| (p, reply_of(&src, hidden(p, true, 1.75))["display"]["fit"]["fits"] == true)).collect();
        let fits_on = |p: Paper| fits.iter().any(|&(q, f)| q == p && f);
        for p in Paper::ALL {
            let floor = !short(&reply_of(&src, hidden(p, false, FIT_MIN_MM)));
            floor_fails_fit_fits |= fits_on(p) && !floor;
        }
        let a4_floor = verdict(&piece, Paper::A4, FIT_MIN_MM, HideEmpty::All);
        let estimated_skip = FIT_MIN_MM * a4_floor.factor * Paper::A3.size_mm().0 / Paper::A4.size_mm().0 < FIT_MIN_MM * TRY_SHARE;
        for paper in [Paper::A4, Paper::A3] {
            for fit in [false, true] {
                let r = reply_of(&src, hidden(paper, fit, 1.75));
                let got = advice(&r.to_string());
                let want = if !short(&r) {
                    vec![]
                } else if !fit && fits_on(paper) {
                    fit_holds()
                } else {
                    let up = Paper::ALL.into_iter().find(|p| p.size_mm().0 > paper.size_mm().0 && fits_on(*p));
                    larger(up.map(|p| p.name()))
                };
                assert_eq!(got, want, "g {g}, j {j}, {} fit {fit}: {fits:?}", paper.name());
                if paper == Paper::A4 && want == larger(Some("a3")) && estimated_skip && !a4_floor.fits {
                    skipped_but_holds = true;
                }
            }
        }
    }
    // The pieces show both: a paper the floor refuses and the click fits, and A3 holding a
    // score the estimate from A4 would have skipped.
    assert!(floor_fails_fit_fits && skipped_but_holds, "{floor_fails_fit_fits} {skipped_but_holds}");
}
