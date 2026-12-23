//! Room at the line end (`breaking::line_tail`, `marks::line_end_reach`): tempo marks, rehearsal
//! marks, section labels, expression texts and dynamics at the end of a line end by its staff
//! lines in every view, because the line gives them room (LilyPond's way), never because they
//! move left of their anchors. Generated sources only.

use ariolos_engrave::checks::check;
use ariolos_engrave::dump::item_bounds;
use ariolos_engrave::layout::{self, Options, PageSetup, View};
use ariolos_engrave::scene::{Engraving, MeasurePart, Role, Target};
use ariolos_engrave::{front, notation, DEFAULT_FONT};

/// One staff of bars `m.1`, `m.2`, ...; `before[k]` goes before bar `k + 1` in the assembly.
fn source(bars: &[String], before: &[(usize, &str)]) -> String {
    let mut src = String::from("\\version \"2.26.0\"\n\\language \"english\"\n\\header { tagline = ##f }\n");
    for (k, b) in bars.iter().enumerate() {
        src.push_str(&format!("m.{} = {{ {b} }}\n", k + 1));
    }
    let refs: String = (0..bars.len())
        .map(|k| {
            let pre: String = before.iter().filter(|b| b.0 == k).map(|b| format!("{} ", b.1)).collect();
            format!("{pre}\\m.{} | ", k + 1)
        })
        .collect();
    src.push_str(&format!("m = {{ \\clef treble \\key c \\major \\time 4/4 {refs}\\bar \"|.\" }}\n\\score {{ \\new Staff \\m \\layout {{}} }}\n"));
    src
}

fn eighths(n: usize) -> Vec<String> {
    (0..n).map(|_| "c''8 d''8 e''8 f''8 g''8 a''8 b''8 c'''8".to_string()).collect()
}

fn views() -> Vec<(&'static str, Options)> {
    let a3 = PageSetup { width_mm: 297.0, height_mm: 420.0, ..PageSetup::default() };
    vec![
        ("A4 1.75 mm", Options::default()),
        ("A4 2.5 mm", Options { staff_space_mm: 2.5, ..Options::default() }),
        ("A3", Options { view: View::Pages(a3), ..Options::default() }),
        ("endless", Options::endless()),
    ]
}

/// The texts of every system end by its staff lines; nothing leaves the page; every tempo mark
/// (but one on a printed time signature) starts at its bar's first note.
fn line_end_failures(name: &str, src: &str) -> Vec<String> {
    let f = DEFAULT_FONT.font();
    let (piece, _) = front::build(src).unwrap_or_else(|e| panic!("{name}: {e}"));
    let notated = notation::notate(&piece);
    let mut out = Vec::new();
    for (view, opts) in views() {
        let eng: Engraving = layout::layout(&piece, &notated, f, &opts);
        for x in check(&eng, f).into_iter().filter(|x| matches!(x.rule, "page.bounds" | "marks.line_end")) {
            out.push(format!("{name} ({view}): {x}"));
        }
        for (si, sys) in eng.pages.iter().flat_map(|p| p.systems.iter()).enumerate() {
            let line_end = sys.items.iter().filter(|it| it.role == Role::StaffLine).map(|it| item_bounds(&it.shape, f).x1).fold(f32::MIN, f32::max);
            for it in sys.items.iter().filter(|it| matches!(it.role, Role::Tempo | Role::RehearsalMark | Role::Text | Role::Dynamic)) {
                let x1 = item_bounds(&it.shape, f).x1;
                if x1 > line_end + 0.05 {
                    out.push(format!("{name} ({view}) system {si}: {:?} ends at {x1:.2}, the staff at {line_end:.2}", it.role));
                }
            }
            // Tempo marks of bars without a time signature or a mark before them start at the
            // bar's first note.
            for it in sys.items.iter().filter(|it| it.role == Role::Tempo) {
                let Target::Measure { label, part: MeasurePart::Tempo } = it.addr.target else { continue };
                let beside = sys.items.iter().any(|o| matches!(o.addr.target, Target::Measure { label: l, part: MeasurePart::Mark | MeasurePart::Time } if l == label));
                if label == 1 || beside || it.shape != tempo_first_shape(sys, label) {
                    continue;
                }
                let head = sys
                    .items
                    .iter()
                    .filter(|h| h.role == Role::NoteHead && h.element.is_some_and(|e| eng.elements[e as usize].label == label && eng.elements[e as usize].onset == Some(ariolos_score::frac::Frac::ZERO)))
                    .map(|h| item_bounds(&h.shape, f).x0)
                    .fold(f32::MAX, f32::min);
                let x0 = item_bounds(&it.shape, f).x0;
                if head < f32::MAX && (x0 - head).abs() > 0.01 {
                    out.push(format!("{name} ({view}) system {si}: the tempo of bar {label} starts at {x0:.2}, its first note at {head:.2}"));
                }
            }
        }
    }
    out
}

/// The first shape of the tempo mark of bar `label` in a system.
fn tempo_first_shape(sys: &ariolos_engrave::scene::System, label: u32) -> ariolos_engrave::scene::Shape {
    sys.items
        .iter()
        .find(|it| it.role == Role::Tempo && it.addr.target == Target::Measure { label, part: MeasurePart::Tempo })
        .map(|it| it.shape.clone())
        .unwrap()
}

#[test]
fn texts_at_the_line_end_get_room() {
    let mut cases: Vec<(&str, String)> = Vec::new();
    let mut last_bar = eighths(13);
    last_bar.push("c''1".into());
    let tempo = "\\tempo \"Andante con moto\" 4 = 96";
    cases.push(("tempo on the last bar", source(&last_bar, &[(13, tempo)])));
    cases.push(("section label and tempo", source(&last_bar, &[(13, "\\sectionLabel \"Hollowmere\""), (13, tempo)])));
    cases.push(("rehearsal mark", source(&last_bar, &[(13, "\\mark \\default")])));
    let mut mid = eighths(13);
    mid.push("c''4 d''4 \\tempo \"Piu mosso, con fuoco\" 4 = 132 e''4 f''4".into());
    cases.push(("tempo change in the last bar", source(&mid, &[])));
    let mut short = eighths(12);
    short.push("c''4".into());
    short.push("c''1".into());
    cases.push(("tempo in a short penultimate bar", source(&short, &[(12, "\\time 1/4 \\tempo \"Allegro ma non troppo\" 4 = 144"), (13, "\\time 4/4")])));
    let melody: Vec<String> = (0..16).map(|k| ["c''4 e''4 g''4 e''4", "d''2 f''2", "e''8 f''8 g''8 a''8 g''2", "c''1"][k % 4].to_string()).collect();
    let tempos: Vec<String> = (0..16).map(|k| format!("\\tempo \"Andante\" 4 = {}", 60 + k)).collect();
    let every: Vec<(usize, &str)> = tempos.iter().enumerate().map(|(k, t)| (k, t.as_str())).collect();
    cases.push(("a tempo on every bar", source(&melody, &every)));
    let mut text = eighths(13);
    text.push("c''1^\\markup { \\italic \"molto espressivo e cantabile\" }".into());
    cases.push(("text above the last note", source(&text, &[])));
    let mut dyn_text = eighths(13);
    dyn_text.push("c''2 d''2\\mp_\\markup { \\italic \"come prima\" }".into());
    cases.push(("dynamic and text on the last note", source(&dyn_text, &[])));
    let mut below = eighths(13);
    below.push("c''2 d''2_\\markup { \"sul tasto, poco a poco\" }".into());
    cases.push(("text below the last note", source(&below, &[])));
    // Texts on whole-bar rests stand over the centred rest: every third bar, and in the last.
    let quarters = "c''4 d''4 e''4 f''4";
    let rests: Vec<String> =
        (0..40).map(|k| if k % 3 == 2 { "R1^\\markup { \\italic \"poco a poco morendo\" }".to_string() } else { quarters.to_string() }).collect();
    cases.push(("texts on whole-bar rests", source(&rests, &[])));
    let end = vec![quarters.to_string(), "g''1".into(), "R1^\\markup { \\italic \"morendo al fine\" }".into()];
    cases.push(("text on the last whole-bar rest", source(&end, &[])));
    // A text and a crescendo word after it on a whole-bar rest.
    let sixteenths = "c''16 d''16 e''16 f''16 g''16 a''16 g''16 f''16 e''16 d''16 c''16 d''16 e''16 f''16 g''16 a''16";
    let mut rest_cresc = vec![sixteenths.to_string(); 8];
    rest_cresc[4] = "R1_\\markup { \\italic \"dolce e molto espressivo\" }\\cresc".into();
    rest_cresc[5] = "c''1\\f".into();
    cases.push(("text and cresc. on a whole-bar rest", source(&rest_cresc, &[])));
    // A text that the bar before pushes right in its row.
    let mut nudged = vec![quarters.to_string(); 12];
    nudged[3] = "c''4 d''4 e''4 f''4_\\markup { \\italic \"dim.\" }".into();
    nudged[4] = "c''1_\\markup { \\italic \"molto cantabile e legato\" }".into();
    cases.push(("text moved right in its row", source(&nudged, &[])));
    // The words of spelled-out crescendos, after a dynamic and after a text.
    let mut word = vec![sixteenths.to_string(); 8];
    word[1] = format!("{sixteenths}\\p\\cresc");
    word[3] = "c''1\\f".into();
    cases.push(("cresc. word at the line end", source(&word, &[])));
    let strip = vec!["a'16 a'8._\\markup { \\italic \"leggiero\" }\\decresc f''2.".to_string()];
    cases.push(("decresc. word in the last bar", source(&strip, &[])));
    let failures: Vec<String> = cases.iter().flat_map(|(name, src)| line_end_failures(name, src)).collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A bar whose rows of texts make it nearly as wide as the line, alone on its line: the room
/// for the text at its end never makes the line wider than it is (its staff lines, bar line
/// and courtesy signs stay inside the page); the text then reaches past the line end. (At
/// 2.5 mm the bar's rods alone are wider than the line.)
#[test]
fn a_bar_alone_on_its_line_keeps_the_line_width() {
    let f = DEFAULT_FONT.font();
    let text = "_\\markup { \\italic \"dolce e molto espressivo\" }";
    let bars = vec![format!("c''4{text} d''4{text} e''4{text} f''4{text}"), "c''1".into(), "c''1".into()];
    let (piece, _) = front::build(&source(&bars, &[])).unwrap();
    for (view, opts) in views().into_iter().filter(|v| matches!(v.0, "A4 1.75 mm" | "A3")) {
        let eng = layout::layout(&piece, &notation::notate(&piece), f, &opts);
        let wide: Vec<String> = check(&eng, f).into_iter().filter(|x| x.rule == "system.width").map(|x| x.to_string()).collect();
        assert!(wide.is_empty(), "{view}: {wide:?}");
    }
}

/// The room goes into the line's last bar after the mark's anchor: the bar before keeps its
/// width, and the mark stays at its bar's first note.
#[test]
fn the_room_widens_the_last_bar_only() {
    let f = DEFAULT_FONT.font();
    let mut bars = eighths(3);
    bars.push("c''1".into());
    let width = |src: &str| {
        let (piece, _) = front::build(src).unwrap();
        let eng = layout::layout(&piece, &notation::notate(&piece), f, &Options::endless());
        let sys = &eng.pages[0].systems[0];
        sys.measure_x.iter().map(|m| m.1 - m.0).collect::<Vec<f32>>()
    };
    let plain = width(&source(&bars, &[]));
    let tempo = width(&source(&bars, &[(3, "\\tempo \"Andante con moto, quasi allegretto\" 4 = 96")]));
    for k in 0..3 {
        assert!((plain[k] - tempo[k]).abs() < 1e-3, "bar {}: {plain:?} {tempo:?}", k + 1);
    }
    assert!(tempo[3] > plain[3] + 5.0, "{plain:?} {tempo:?}");
}
