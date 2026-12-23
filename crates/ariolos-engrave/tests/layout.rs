//! Layout on the fixtures in `fixtures/m1`: every fixture engraves without a panic, passes
//! [`checks::check`], shows every note event exactly once with its element id, and gets a
//! sane number of pages; plus focused tests of stems, beams, ties and breaking on small
//! pieces, and of pages made longer for a system that does not fit them.

use std::collections::HashMap;
use std::path::PathBuf;

use ariolos_engrave::checks::check;
use ariolos_engrave::dump::item_bounds;
use ariolos_engrave::font::Font;
use ariolos_engrave::ir::EventKind;
use ariolos_engrave::layout::{self, Options};
use ariolos_engrave::scene::{Engraving, Item, Role, Shape};
use ariolos_engrave::{engrave, front, notation};

/// The font [`engrave`] lays out with ([`ariolos_engrave::DEFAULT_FONT`], Emmentaler).
fn font() -> &'static Font {
    ariolos_engrave::DEFAULT_FONT.font()
}

fn fixtures() -> Vec<PathBuf> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/m1");
    let mut out: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "ly"))
        .collect();
    out.sort();
    out
}

/// Fixtures the front end refuses.
const REFUSED: &[&str] = &[];

fn items(eng: &Engraving) -> impl Iterator<Item = &Item> {
    eng.pages.iter().flat_map(|p| p.systems.iter().flat_map(|s| s.items.iter()))
}

fn engrave_ok(src: &str, opts: &Options) -> Engraving {
    engrave(src, opts).unwrap_or_else(|e| panic!("refused: {e}")).0
}

#[test]
fn every_fixture_engraves_and_passes_the_checks() {
    let f = font();
    let mut failures = Vec::new();
    for path in fixtures() {
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        let src = std::fs::read_to_string(&path).unwrap();
        let (piece, _) = match front::build(&src) {
            Ok(p) => p,
            Err(e) => {
                assert!(REFUSED.contains(&name.as_str()), "{name}: refused: {e}");
                continue;
            }
        };
        assert!(!REFUSED.contains(&name.as_str()), "{name} builds now: take it off REFUSED");
        let notated = notation::notate(&piece);
        for opts in [Options::default(), Options::endless()] {
            let eng = layout::layout(&piece, &notated, f, &opts);
            let findings = check(&eng, f);
            if !findings.is_empty() {
                failures.push(format!("{name} ({:?}): {}", opts.view == layout::View::Endless, findings[0]));
            }

            // Every chord event: exactly its heads, all in one system; every rest once.
            let mut heads: HashMap<String, (usize, std::collections::BTreeSet<usize>)> = HashMap::new();
            let mut rests: HashMap<String, usize> = HashMap::new();
            let mut sys_no = 0;
            for p in &eng.pages {
                for s in &p.systems {
                    for it in &s.items {
                        let Some(e) = it.element else { continue };
                        let id = eng.elements[e as usize].id.clone();
                        match it.role {
                            Role::NoteHead => {
                                let h = heads.entry(id).or_default();
                                h.0 += 1;
                                h.1.insert(sys_no);
                            }
                            Role::Rest => *rests.entry(id).or_default() += 1,
                            _ => {}
                        }
                    }
                    sys_no += 1;
                }
            }
            for m in &piece.measures {
                for vm in &m.voices {
                    for e in &vm.events {
                        let id = e.src.id();
                        match &e.kind {
                            EventKind::Chord(h) => {
                                let got = heads.get(&id).cloned().unwrap_or_default();
                                assert_eq!(got.0, h.len(), "{name}: {id} has {} heads drawn, {} in the source", got.0, h.len());
                                assert_eq!(got.1.len(), 1, "{name}: {id} spread over systems {:?}", got.1);
                            }
                            EventKind::Rest | EventKind::MeasureRest => {
                                assert_eq!(rests.get(&id), Some(&1), "{name}: rest {id}");
                            }
                            EventKind::Spacer => assert!(!heads.contains_key(&id), "{name}: spacer {id} drawn"),
                        }
                    }
                }
            }

            // Pages: the endless view is one strip; a paged view has at least one page and
            // no empty page; the 96-bar melody takes one page squeezed (LilyPond: 13 of its 15
            // systems on page 1, squeezed by 0.2 sp a gap) to three.
            match opts.view {
                layout::View::Endless => {
                    assert_eq!(eng.pages.len(), 1, "{name}");
                    assert!(eng.pages[0].systems.len() <= 1, "{name}");
                }
                layout::View::Pages(_) => {
                    assert!(!eng.pages.is_empty(), "{name}");
                    assert!(eng.pages.iter().all(|p| !p.systems.is_empty()), "{name}: empty page");
                    if name == "long-melody" {
                        assert!((1..=3).contains(&eng.pages.len()), "long-melody: {} pages", eng.pages.len());
                    } else {
                        assert_eq!(eng.pages.len(), 1, "{name}: {} pages", eng.pages.len());
                    }
                }
            }
        }
    }
    assert!(failures.is_empty(), "{} fixtures fail the checks:\n{}", failures.len(), failures.join("\n"));
}

const HEAD: &str = "\\version \"2.26.0\"\n\\language \"english\"\n\\header { title = \"T\" tagline = ##f }\n";

/// A one-staff piece from bar bodies (bars `m.1`, `m.2`, ...).
fn piece(bars: &[&str], time: &str) -> String {
    let mut s = String::from(HEAD);
    for (i, b) in bars.iter().enumerate() {
        s.push_str(&format!("m.{} = {{ {b} }}\n", i + 1));
    }
    let refs: Vec<String> = (1..=bars.len()).map(|i| format!("\\m.{i}")).collect();
    s.push_str(&format!(
        "m = {{ \\clef treble \\key c \\major \\time {time} {} | \\bar \"|.\" }}\n\\score {{ \\new Staff \\m \\layout {{}} \\midi {{}} }}\n",
        refs.join(" | ")
    ));
    s
}

fn by_role(eng: &Engraving, role: Role) -> Vec<&Item> {
    items(eng).filter(|i| i.role == role).collect()
}

fn line_of(it: &Item) -> (f32, f32, f32, f32) {
    match it.shape {
        Shape::Line { x0, y0, x1, y1, .. } => (x0, y0, x1, y1),
        _ => panic!("not a line"),
    }
}

#[test]
fn stems_have_standard_length_and_reach_the_middle_line() {
    // e'' stem down, c' stem up: 3.5 sp; a, (below the staff) reaches the middle line.
    let eng = engrave_ok(&piece(&["e''4 c'4 a4 r4"], "4/4"), &Options::default());
    let stems = by_role(&eng, Role::Stem);
    assert_eq!(stems.len(), 3);
    let len = |it: &Item| {
        let (_, y0, _, y1) = line_of(it);
        (y1 - y0).abs()
    };
    // From the attachment (the font's anchor: 0.183 off the head centre in Emmentaler, 0.168
    // in Bravura) to 3.5 sp from the centre.
    let attach = font().anchor(ariolos_engrave::smufl::NOTEHEAD_BLACK, ariolos_engrave::font::Anchor::StemUpSE).unwrap().1.abs();
    assert!((len(stems[0]) - (3.5 - attach)).abs() < 1e-3, "{}", len(stems[0]));
    assert!((len(stems[1]) - (3.5 - attach)).abs() < 1e-3, "{}", len(stems[1]));
    let sys = &eng.pages[0].systems[0];
    let (_, _, _, tip) = line_of(stems[2]);
    assert!((tip - (sys.staff_tops[0] + 2.0)).abs() < 1e-3, "a, reaches the middle line: {tip}");
}

#[test]
fn beams_follow_the_interval_and_touch_every_stem() {
    let eng = engrave_ok(&piece(&["e'8 f'8 g'8 a'8 a'8 g'8 f'8 e'8"], "4/4"), &Options::default());
    let beams = by_role(&eng, Role::Beam);
    assert_eq!(beams.len(), 2, "two groups of four");
    let stems = by_role(&eng, Role::Stem);
    assert_eq!(stems.len(), 8);
    for (k, b) in beams.iter().enumerate() {
        let Shape::Polygon { points } = &b.shape else { panic!() };
        // Over a fourth the beam rises in the first group and falls in the second, about the
        // 0.75 sp ideal, moved by the quants of its ends.
        let tip = |s: &Item| line_of(s).3;
        let rise = tip(stems[k * 4]) - tip(stems[k * 4 + 3]);
        let want = if k == 0 { 1.0 } else { -1.0 };
        assert!(rise * want >= 0.5 && rise * want <= 1.25, "group {k}: rise {rise}");
        // Every stem of the group ends on the beam's outer edge.
        for s in &stems[k * 4..k * 4 + 4] {
            let (x, _, _, tip) = line_of(s);
            let t = (x - points[0].0) / (points[1].0 - points[0].0);
            let edge = points[0].1 + t * (points[1].1 - points[0].1);
            assert!((tip - edge).abs() < 1e-3, "stem at {x}: {tip} vs {edge}");
        }
    }
    // No flags on beamed notes.
    assert!(by_role(&eng, Role::Flag).is_empty());
}

#[test]
fn secondary_beams_and_beamlets() {
    // Dotted eighth and sixteenth: a primary beam and a beamlet pointing left.
    let eng = engrave_ok(&piece(&["c''8. d''16 c''16 d''8. c''2"], "4/4"), &Options::default());
    let beams = by_role(&eng, Role::Beam);
    assert_eq!(beams.len(), 4, "two primaries, two beamlets");
    let width = |b: &Item| match &b.shape {
        Shape::Polygon { points } => points[1].0 - points[0].0,
        _ => 0.0,
    };
    let short: Vec<f32> = beams.iter().map(|b| width(b)).filter(|&w| w < 1.5).collect();
    assert_eq!(short.len(), 2, "beamlets about a head wide");
}

#[test]
fn ties_curve_away_from_the_stem_and_break_across_lines() {
    let eng = engrave_ok(&piece(&["c''2~ c''2", "e'2~ e'2"], "4/4"), &Options::default());
    let ties = by_role(&eng, Role::Tie);
    assert_eq!(ties.len(), 2);
    let heads = by_role(&eng, Role::NoteHead);
    let f = font();
    let hy = |i: usize| ariolos_engrave::dump::item_bounds(&heads[i].shape, f);
    let tb = |i: usize| ariolos_engrave::dump::item_bounds(&ties[i].shape, f);
    // c'' has its stem down: the tie is above the heads; e' (stem up) below.
    assert!(tb(0).y1 < hy(0).y0 + 0.2, "tie over c'': {:?} head {:?}", tb(0), hy(0));
    assert!(tb(1).y0 > hy(2).y1 - 0.2, "tie under e': {:?} head {:?}", tb(1), hy(2));
    // Ends between the heads.
    assert!(tb(0).x0 > hy(0).x0 && tb(0).x1 < hy(1).x1);

    // A tie over a line break becomes two halves: 40 measures of tied whole notes.
    let bars: Vec<&str> = (0..40).map(|_| "c''1~").chain(std::iter::once("c''1")).collect();
    let eng = engrave_ok(&piece(&bars, "4/4"), &Options::default());
    let systems: usize = eng.pages.iter().map(|p| p.systems.len()).sum();
    assert!(systems > 1);
    assert_eq!(by_role(&eng, Role::Tie).len(), 40 + (systems - 1));
}

#[test]
fn line_breaking_fills_lines_and_justifies_them() {
    let bars: Vec<String> = (0..48).map(|_| "c''4 d''4 e''4 f''4".to_string()).collect();
    let refs: Vec<&str> = bars.iter().map(String::as_str).collect();
    let eng = engrave_ok(&piece(&refs, "4/4"), &Options::default());
    let systems: Vec<_> = eng.pages.iter().flat_map(|p| p.systems.iter()).collect();
    assert!(systems.len() >= 4, "{} systems", systems.len());
    let end = |s: &ariolos_engrave::scene::System| {
        s.items
            .iter()
            .filter(|i| i.role == Role::StaffLine)
            .map(|i| line_of(i).2 + s.origin.0)
            .fold(0.0f32, f32::max)
    };
    // Every justified system ends at the right margin.
    let right = end(systems[1]);
    for s in &systems[..systems.len() - 1] {
        assert!((end(s) - right).abs() < 0.05, "{} vs {right}", end(s));
    }
    // Equal measures get equal numbers per line, give or take one.
    let counts: Vec<usize> = systems.iter().map(|s| s.last_measure - s.first_measure + 1).collect();
    let (lo, hi) = (counts[1..counts.len() - 1].iter().min().unwrap(), counts.iter().max().unwrap());
    assert!(hi - lo <= 1, "{counts:?}");
}

#[test]
fn endless_view_is_one_system_at_natural_width() {
    let bars: Vec<&str> = (0..20).map(|_| "c''4 d''4 e''4 f''4").collect();
    let eng = engrave_ok(&piece(&bars, "4/4"), &Options::endless());
    assert_eq!(eng.pages.len(), 1);
    assert_eq!(eng.pages[0].systems.len(), 1);
    assert!(check(&eng, font()).is_empty());
}

#[test]
fn chords_with_seconds_put_heads_on_both_sides() {
    let eng = engrave_ok(&piece(&["<c'' d''>4 <f' g'>4 <c' d' e'>2"], "4/4"), &Options::default());
    let heads = by_role(&eng, Role::NoteHead);
    let f = font();
    let b: Vec<_> = heads.iter().map(|h| ariolos_engrave::dump::item_bounds(&h.shape, f)).collect();
    let xs = |id: &str| -> Vec<f32> {
        heads
            .iter()
            .zip(&b)
            .filter(|(h, _)| eng.elements[h.element.unwrap() as usize].id == id)
            .map(|(_, r)| r.x0)
            .collect()
    };
    for id in ["m.1:0", "m.1:1", "m.1:2"] {
        let x = xs(id);
        let spread = x.iter().cloned().fold(f32::NEG_INFINITY, f32::max) - x.iter().cloned().fold(f32::INFINITY, f32::min);
        assert!(spread > 1.0, "{id}: heads {x:?}");
    }
    assert!(check(&eng, f).is_empty());
}

/// Warm timings per stage, release mode:
/// `cargo test --release --test layout timing -- --ignored --nocapture`.
#[test]
#[ignore = "development aid: prints stage timings"]
fn timing() {
    use std::time::Instant;
    let f = font();
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/m1");
    let files = [fixtures.join("long-melody.ly"), fixtures.join("piano-two-staves.ly")];
    for path in files {
        let src = std::fs::read_to_string(&path).unwrap();
        let build = |src: &str| front::build(src);
        let (piece, _) = build(&src).unwrap();
        let runs = 20;
        let t = Instant::now();
        for _ in 0..runs {
            let _ = build(&src).unwrap();
        }
        let front_t = t.elapsed() / runs;
        let t = Instant::now();
        let mut notated = notation::notate(&piece);
        for _ in 1..runs {
            notated = notation::notate(&piece);
        }
        let notate_t = t.elapsed() / runs;
        let opts = Options::default();
        let t = Instant::now();
        let mut eng = layout::layout(&piece, &notated, f, &opts);
        for _ in 1..runs {
            eng = layout::layout(&piece, &notated, f, &opts);
        }
        let layout_t = t.elapsed() / runs;
        let total = front_t + notate_t + layout_t;
        let t = Instant::now();
        for p in 0..eng.pages.len() {
            let _ = ariolos_engrave::svg::page_svg(&eng, p, f, &ariolos_engrave::svg::SvgOptions::default());
        }
        let svg_t = t.elapsed();
        let systems: usize = eng.pages.iter().map(|p| p.systems.len()).sum();
        println!(
            "{}: {} staves, {} measures, {} systems, {} pages | engrave {:?} (front {:?}, notation {:?}, layout {:?}) | SVG all pages {:?} | findings {}",
            path.file_name().unwrap().to_string_lossy(),
            piece.staves.len(),
            piece.measures.len(),
            systems,
            eng.pages.len(),
            total,
            front_t,
            notate_t,
            layout_t,
            svg_t,
            check(&eng, f).len()
        );
    }
}

// ---- overfull pages --------------------------------------------------------------------------

/// `staves` named staves of two bars of whole notes (c'' and g', D major): the shape of a
/// 45-staff score too tall for an A4 page.
fn tall(staves: usize) -> String {
    let mut s = String::from("\\version \"2.26.0\"\n\\language \"english\"\n\\header { title = \"Tall\" tagline = ##f }\n");
    let names: Vec<String> = (0..staves).map(|k| format!("s{}{}", (b'a' + (k / 26) as u8) as char, (b'a' + (k % 26) as u8) as char)).collect();
    for n in &names {
        s.push_str(&format!("{n}.1 = {{ c''1 }}\n{n}.2 = {{ g'1 }}\n"));
        s.push_str(&format!("{n}Part = {{ \\clef treble \\key d \\major \\time 4/4 \\{n}.1 | \\{n}.2 | \\bar \"|.\" }}\n"));
    }
    let body: String =
        names.iter().enumerate().map(|(k, n)| format!("    \\new Staff \\with {{ instrumentName = \"Staff {}\" }} \\{n}Part\n", k + 1)).collect();
    s.push_str(&format!("\\score {{\n  <<\n{body}  >>\n  \\layout {{}}\n}}\n"));
    s
}

/// How much longer a `layout.overfull` message says its page was made (sp).
fn made_longer(message: &str) -> Option<f32> {
    message.split("; the page is made ").nth(1)?.split(" sp longer").next()?.parse().ok()
}

fn overfull(eng: &Engraving) -> Vec<&ariolos_engrave::Error> {
    eng.warnings.iter().filter(|w| w.code == "layout.overfull").collect()
}

#[test]
fn an_overfull_page_grows_instead_of_clipping_staves() {
    let f = font();
    let a4 = layout::PageMetrics::from_setup(&layout::PageSetup::default(), 1.75);
    // 45 staves do not fit A4 even with their ink nearly touching: the page is made longer by
    // what is left, and no staff leaves it.
    let eng = engrave_ok(&tall(45), &Options::default());
    let bounds: Vec<String> = check(&eng, f).iter().filter(|x| x.rule == "page.bounds").map(|x| x.to_string()).collect();
    assert!(bounds.is_empty(), "{}", bounds.join("\n"));
    let w = overfull(&eng);
    assert_eq!(w.len(), 1, "{:?}", eng.warnings);
    assert_eq!(w[0].at.as_deref(), Some("page 1"));
    let longer = made_longer(&w[0].message).unwrap_or_else(|| panic!("{}", w[0].message));
    assert!(longer > 50.0, "{}", w[0].message);
    assert_eq!(eng.pages.len(), 1);
    let page = &eng.pages[0];
    assert_eq!(page.width, a4.width);
    assert!((page.height - (a4.height + longer)).abs() < 0.05 + 1e-3, "{} vs {} + {longer}", page.height, a4.height);
    // The lowest staff ends at the bottom margin of the longer page.
    let sys = &page.systems[0];
    let foot = sys.items.iter().filter(|i| i.role == Role::StaffLine).map(|i| sys.origin.1 + line_of(i).3).fold(f32::NEG_INFINITY, f32::max);
    assert!(foot <= page.height - a4.bottom + 1e-3 && foot > page.height - a4.bottom - 2.0, "{foot} on {}", page.height);

    // A score that fits, and one whose staves only gave up the white between their ink, keep
    // their A4 pages exactly.
    for (staves, squeezed) in [(10, false), (20, true)] {
        let eng = engrave_ok(&tall(staves), &Options::default());
        let w = overfull(&eng);
        assert_eq!(w.len(), usize::from(squeezed), "{staves}: {:?}", eng.warnings);
        if squeezed {
            assert!(made_longer(&w[0].message).is_none(), "{}", w[0].message);
        }
        for p in &eng.pages {
            assert_eq!((p.width, p.height), (a4.width, a4.height), "{staves}");
        }
    }
}

#[test]
fn staves_on_an_overfull_page_never_lie_on_each_other() {
    // Dynamics, accents and fermatas of neighbouring staves, on pages too short for the staves:
    // at every staff size no ink of one staff meets the next one's.
    for name in ["overfull-dynamics", "overfull-accents", "overfull-fermatas"] {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/m4/{name}.ly"));
        let src = std::fs::read_to_string(path).unwrap();
        for mm in [1.75, 2.2, 3.0] {
            let eng = engrave_ok(&src, &Options { staff_space_mm: mm, ..Options::default() });
            assert_eq!(overfull(&eng).len(), eng.pages.len(), "{name} {mm}: {:?}", eng.warnings);
            for s in eng.pages.iter().flat_map(|p| &p.systems) {
                let ink = |staff: u16| s.items.iter().filter(move |i| i.staff == Some(staff) && !matches!(i.role, Role::StaffLine | Role::BarLine));
                for staff in 1..s.staff_tops.len() as u16 {
                    for a in ink(staff - 1) {
                        for b in ink(staff) {
                            let (ra, rb) = (item_bounds(&a.shape, font()), item_bounds(&b.shape, font()));
                            let on = ra.x0 < rb.x1 && rb.x0 < ra.x1 && ra.y0 < rb.y1 && rb.y0 < ra.y1;
                            assert!(!on, "{name} {mm}: staff {staff}: {:?} {ra:?} lies on {:?} {rb:?}", a.role, b.role);
                        }
                    }
                }
            }
        }
    }
}

/// PDF pages and their media boxes (`[x0 y0 x1 y1]` in points).
fn pdf_pages(pdf: &[u8]) -> Vec<[f64; 4]> {
    let text = String::from_utf8_lossy(pdf);
    text.match_indices("/MediaBox [")
        .map(|(i, _)| {
            let rest = &text[i + "/MediaBox [".len()..];
            let v: Vec<f64> = rest[..rest.find(']').unwrap()].split_whitespace().map(|x| x.parse().unwrap()).collect();
            [v[0], v[1], v[2], v[3]]
        })
        .collect()
}

#[test]
fn a_longer_page_is_longer_in_the_reply_the_fit_and_the_pdf() {
    use ariolos_engrave::app::{self, Display, Request};
    use ariolos_engrave::layout::paper::Paper;
    // 50 staves do not fit A4 even at the fit's floor.
    let src = tall(50);
    let fitted = Request { display: Some(Display { paper: Paper::A4, fit: true, ..Display::default() }), ..Request::default() };
    for req in [Request::default(), fitted] {
        let r: serde_json::Value = serde_json::from_str(&app::reply(&src, &req).unwrap()).unwrap();
        let mm = r["display"]["staff_space_mm"].as_f64().unwrap_or(1.75);
        if req.display.is_some() {
            assert_eq!(r["display"]["fit"]["fits"], serde_json::json!(false), "{}", r["display"]);
        }
        let pages = r["pages"].as_array().unwrap();
        let warnings = r["warnings"].as_array().unwrap();
        let w = warnings.iter().find(|w| w["code"] == "layout.overfull").unwrap_or_else(|| panic!("{warnings:?}"));
        assert_eq!(w["at"], "page 1");
        let longer = f64::from(made_longer(w["message"].as_str().unwrap()).unwrap());
        let h = pages[0]["height_mm"].as_f64().unwrap();
        assert!((h - (297.0 + longer * mm)).abs() < 0.1, "{h} mm at {mm} mm, {longer} sp longer");
        assert!((pages[0]["width_mm"].as_f64().unwrap() - 210.0).abs() < 0.02);
        // The PDF's pages have the reply's sizes.
        let boxes = pdf_pages(&app::pdf(&src, &req).unwrap());
        assert_eq!(boxes.len(), pages.len());
        for (b, p) in boxes.iter().zip(pages) {
            let pt = |v: &serde_json::Value| v.as_f64().unwrap() * 72.0 / 25.4;
            assert!(((b[3] - b[1]) - pt(&p["height_mm"])).abs() < 0.5 && ((b[2] - b[0]) - pt(&p["width_mm"])).abs() < 0.5, "{b:?} {p}");
        }
    }
}
