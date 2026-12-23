//! Repeats with endings (`\repeat volta n { … } \alternative { … }`, volta brackets), repeat
//! signs at line breaks, and the accidental of a tied note printed again where it starts a
//! line. Fixtures: `tests/fixtures/m4/3.5-repeat-*.ly`, `3.2-tie-accidental-lines.ly`, and
//! `tests/fixtures/m8/repeat-*.ly`: nested endings, four passes over two
//! endings, a lone ending, counted repeats, marks over endings.

use std::path::PathBuf;

use ariolos_engrave::checks::check;
use ariolos_engrave::dump::item_bounds;
use ariolos_engrave::font::Font;
use ariolos_engrave::front;
use ariolos_engrave::ir::{BarLine, Ending, Repeat};
use ariolos_engrave::layout::voltas::{HOOK, PADDING};
use ariolos_engrave::layout::{self, Options, PageSetup, View};
use ariolos_engrave::notation;
use ariolos_engrave::scene::{Engraving, Item, Rect, Role, Shape, System};
use ariolos_engrave::smufl::{REPEAT_DOT, TIME_SIG_0};

fn font() -> &'static Font {
    ariolos_engrave::DEFAULT_FONT.font()
}

fn fixture(name: &str) -> String {
    std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/m4").join(format!("{name}.ly")))
        .unwrap()
}

fn fixture_m8(name: &str) -> String {
    std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/m8").join(format!("{name}.ly")))
        .unwrap()
}

const HEAD: &str = "\\version \"2.26.0\"\n\\language \"english\"\n\\header { title = \"T\" tagline = ##f }\n";

/// One staff: bars `a.1` .. `a.n` of eighths and the assembly `body` (without clef and time).
fn one_staff(n: usize, body: &str) -> String {
    let bars: String = (1..=n).map(|i| format!("a.{i} = {{ c''8 d''8 e''8 f''8 g''8 f''8 e''8 d''8 }}\n")).collect();
    format!("{HEAD}{bars}tune = {{ \\clef treble \\key c \\major \\time 4/4 {body} }}\n\\score {{ \\new Staff \\tune \\layout {{}} }}\n")
}

fn page(width_mm: f32) -> Options {
    Options { view: View::Pages(PageSetup { width_mm, ..PageSetup::default() }), ..Options::default() }
}

fn engrave(src: &str, opts: &Options) -> Engraving {
    let (piece, _) = front::build(src).unwrap_or_else(|e| panic!("refused: {e}"));
    let notated = notation::notate(&piece);
    let eng = layout::layout(&piece, &notated, font(), opts);
    let findings = check(&eng, font());
    assert!(findings.is_empty(), "{:?}: {}", opts.view, findings[0]);
    eng
}

fn systems(eng: &Engraving) -> Vec<&System> {
    eng.pages.iter().flat_map(|p| p.systems.iter()).collect()
}

fn id<'a>(eng: &'a Engraving, it: &Item) -> Option<&'a str> {
    it.element.map(|e| eng.elements[e as usize].id.as_str())
}

fn bounds(it: &Item) -> Rect {
    item_bounds(&it.shape, font())
}

/// Volta bracket pieces of a system: horizontal lines, hooks (vertical lines) and number glyphs.
struct Voltas {
    lines: Vec<(f32, f32, f32)>,
    hooks: Vec<(f32, f32, f32)>,
    digits: Vec<(f32, u32)>,
}

fn voltas(sys: &System) -> Voltas {
    let mut v = Voltas { lines: Vec::new(), hooks: Vec::new(), digits: Vec::new() };
    for it in sys.items.iter().filter(|i| i.role == Role::Volta) {
        assert_eq!(it.staff, Some(0), "volta items belong to the top staff: {it:?}");
        match it.shape {
            Shape::Line { x0, y0, x1, y1, .. } if (y0 - y1).abs() < 1e-4 => v.lines.push((x0.min(x1), x0.max(x1), y0)),
            Shape::Line { x0, y0, y1, .. } => v.hooks.push((x0, y0.min(y1), y0.max(y1))),
            Shape::Glyph { code, x, .. } if (TIME_SIG_0..TIME_SIG_0 + 10).contains(&code) => v.digits.push((x, code - TIME_SIG_0)),
            _ => {}
        }
    }
    v.lines.sort_by(|a, b| a.0.total_cmp(&b.0));
    v.digits.sort_by(|a, b| a.0.total_cmp(&b.0));
    v
}

fn head_x(eng: &Engraving, sys: &System, element: &str) -> f32 {
    let it = sys
        .items
        .iter()
        .find(|i| i.role == Role::NoteHead && id(eng, i) == Some(element))
        .unwrap_or_else(|| panic!("no head {element}"));
    let b = bounds(it);
    (b.x0 + b.x1) / 2.0
}

#[test]
fn alternatives_become_repeats_with_numbered_endings() {
    let (piece, warnings) = front::build(&fixture("3.5-repeat-alternative")).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    let e = |first, last, passes: &[u32]| Ending { first, last, passes: passes.to_vec() };
    assert_eq!(
        piece.repeats,
        vec![
            Repeat { first: 1, body_last: 1, times: 2, endings: vec![e(2, 2, &[1]), e(3, 3, &[2])] },
            Repeat { first: 4, body_last: 5, times: 3, endings: vec![e(6, 6, &[1, 2]), e(7, 7, &[3])] },
        ]
    );
    let labels: Vec<String> = piece.repeats.iter().flat_map(|r| r.endings.iter().map(Ending::label)).collect();
    assert_eq!(labels, ["1.", "2.", "1.2.", "3."]);
    use BarLine::*;
    let bars: Vec<BarLine> = piece.measures.iter().map(|m| m.bar_end).collect();
    // The measures stay in source order; the first ending of each repeat ends with :|., a
    // repeat starting after the second ending with .|:.
    assert_eq!(bars, [RepeatStart, Single, RepeatEnd, RepeatStart, Single, Single, RepeatEnd, Single, Single, Final]);
}

#[test]
fn endings_are_numbered_as_lilypond_numbers_them() {
    let label = |p: &[u32]| Ending { first: 0, last: 0, passes: p.to_vec() }.label();
    assert_eq!(label(&[1, 2, 3]), "1.\u{2013}3.");
    assert_eq!(label(&[1, 2]), "1.2.");
    assert_eq!(label(&[4]), "4.");

    // Four passes, two endings: the first is played three times.
    let src = one_staff(5, r#"\a.1 | \repeat volta 4 { \a.2 | } \alternative { { \a.3 | } { \a.4 | } } \a.5 | \bar "|.""#);
    let (piece, _) = front::build(&src).unwrap();
    let passes: Vec<Vec<u32>> = piece.repeats[0].endings.iter().map(|e| e.passes.clone()).collect();
    assert_eq!(passes, [vec![1, 2, 3], vec![4]]);

    // Three passes, three endings: a repeat sign after each ending but the last.
    let src = one_staff(6, r#"\a.1 | \repeat volta 3 { \a.2 | } \alternative { { \a.3 | } { \a.4 | } { \a.5 | } } \a.6 | \bar "|.""#);
    let (piece, _) = front::build(&src).unwrap();
    let labels: Vec<String> = piece.repeats[0].endings.iter().map(Ending::label).collect();
    assert_eq!(labels, ["1.", "2.", "3."]);
    let bars: Vec<BarLine> = piece.measures.iter().map(|m| m.bar_end).collect();
    use BarLine::*;
    assert_eq!(bars, [RepeatStart, Single, RepeatEnd, RepeatEnd, Single, Final]);
}

#[test]
fn a_repeat_with_endings_inside_another_and_four_passes_over_two_endings() {
    let e = |first, last, passes: &[u32]| Ending { first, last, passes: passes.to_vec() };
    use BarLine::*;

    // The inner repeat and its endings stand in the outer repeat's body.
    let src = fixture_m8("repeat-nested-endings");
    let (piece, warnings) = front::build(&src).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    let mut repeats = piece.repeats.clone();
    repeats.sort_by_key(|r| r.first);
    assert_eq!(
        repeats,
        vec![
            Repeat { first: 1, body_last: 4, times: 2, endings: vec![e(5, 5, &[1]), e(6, 6, &[2])] },
            Repeat { first: 2, body_last: 2, times: 2, endings: vec![e(3, 3, &[1]), e(4, 4, &[2])] },
        ]
    );
    let bars: Vec<BarLine> = piece.measures.iter().map(|m| m.bar_end).collect();
    assert_eq!(bars, [RepeatStart, RepeatStart, Single, RepeatEnd, Single, RepeatEnd, Final]);
    let eng = engrave(&src, &Options::endless());
    let sys = systems(&eng);
    assert_eq!(voltas(sys[0]).digits.iter().map(|d| d.1).collect::<Vec<_>>(), [1, 2, 1, 2]);

    // Four passes over two endings: the first ending is taken three times, "1.–3.".
    let src = fixture_m8("repeat-volta4-two-endings");
    let (piece, warnings) = front::build(&src).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(
        piece.repeats,
        vec![Repeat { first: 0, body_last: 1, times: 4, endings: vec![e(2, 2, &[1, 2, 3]), e(3, 3, &[4])] }]
    );
    let labels: Vec<String> = piece.repeats[0].endings.iter().map(Ending::label).collect();
    assert_eq!(labels, ["1.\u{2013}3.", "4."]);
    let bars: Vec<BarLine> = piece.measures.iter().map(|m| m.bar_end).collect();
    assert_eq!(bars, [Single, Single, RepeatEnd, Final]);
    let eng = engrave(&src, &Options::endless());
    assert_eq!(voltas(systems(&eng)[0]).digits.iter().map(|d| d.1).collect::<Vec<_>>(), [1, 3, 4]);
}

#[test]
fn alternatives_that_cannot_be_engraved_are_refused() {
    let cases = [
        // More endings than passes: LilyPond drops the extra ones.
        (one_staff(4, r"\repeat volta 2 { \a.1 | } \alternative { { \a.2 | } { \a.3 | } { \a.4 | } }"), "front.alternative"),
        // An empty ending.
        (one_staff(3, r"\repeat volta 2 { \a.1 | } \alternative { { \a.2 | } { } } \a.3 |"), "front.alternative"),
        // An \alternative after an empty \repeat.
        (one_staff(3, r"\a.1 | \repeat volta 2 { } \alternative { { \a.2 | } { \a.3 | } }"), "front.alternative"),
        // A count outside 2 to 999 (the gate's range): one pass is no repeat.
        (
            one_staff(2, r"\repeat volta 1 { \a.1 | } \a.2 |"),
            "front.repeat",
        ),
        (
            one_staff(2, r"\repeat volta 1000 { \a.1 | } \a.2 |"),
            "front.repeat",
        ),
    ];
    for (src, code) in cases {
        match front::build(&src) {
            Ok(_) => panic!("built, expected {code}:\n{src}"),
            Err(e) => {
                assert_eq!(e.code, code, "{e}");
                assert!(e.message.len() > 20, "{e}");
            }
        }
    }
}

#[test]
fn volta_brackets_stand_over_the_top_staff_with_hooks_where_the_repeat_closes() {
    let eng = engrave(&fixture("3.5-repeat-alternative"), &Options::endless());
    let sys = systems(&eng);
    assert_eq!(sys.len(), 1);
    let s = sys[0];
    let v = voltas(s);
    let top = s.staff_tops[0];
    // "1." and "1.2." close with a hook on their :|., "2." (before .|:) and "3." stay open.
    assert_eq!(v.lines.len(), 4, "{:?}", v.lines);
    assert_eq!(v.hooks.len(), 6, "{:?}", v.hooks);
    assert_eq!(v.digits.iter().map(|d| d.1).collect::<Vec<_>>(), [1, 2, 1, 2, 3]);
    for &(_, _, y1) in &v.hooks {
        assert!(y1 <= top - 1.0, "hook reaches {y1}, top line {top}");
    }
    // The endings of one repeat at one height.
    assert!((v.lines[0].2 - v.lines[1].2).abs() < 1e-4 && (v.lines[2].2 - v.lines[3].2).abs() < 1e-4);
    // Each bracket over its ending's measure and nothing else.
    for (k, element) in ["upper.3:0", "upper.4:0", "upper.7:0", "upper.8:0"].iter().enumerate() {
        let x = head_x(&eng, s, element);
        assert!(v.lines[k].0 < x && x < v.lines[k].1, "{element} at {x} not under {:?}", v.lines[k]);
        if k + 1 < 4 {
            assert!(v.lines[k].1 < head_x(&eng, s, ["upper.4:0", "upper.5:0", "upper.8:0"][k]));
        }
    }
    // Start hooks on the left ends, end hooks only on "1." and "1.2.".
    let hook_at = |x: f32| v.hooks.iter().any(|h| (h.0 - x).abs() < 0.2);
    for (k, &(x0, x1, _)) in v.lines.iter().enumerate() {
        assert!(hook_at(x0), "no start hook on bracket {k}");
        assert_eq!(hook_at(x1), k == 0 || k == 2, "end hook on bracket {k}");
    }
    // Not on the lower staff of the piano.
    assert!(s.items.iter().filter(|i| i.role == Role::Volta).all(|i| i.staff == Some(0)));
}

#[test]
fn an_ending_broken_across_lines_continues_without_hook_and_number() {
    let body = r#"\a.1 | \repeat volta 2 { \a.2 | } \alternative { { \a.3 | \a.4 | \a.5 | \a.6 | \a.7 | \a.8 | \a.9 | \a.10 | } { \a.11 | } } \a.12 | \bar "|.""#;
    let src = one_staff(12, body);
    let mut seen = 0;
    for width in [210.0, 180.0, 150.0, 120.0] {
        let eng = engrave(&src, &page(width));
        for s in systems(&eng) {
            let v = voltas(s);
            let end = s.items.iter().filter(|i| i.role == Role::StaffLine).map(|i| bounds(i).x1).fold(0.0f32, f32::max);
            let hook_at = |x: f32| v.hooks.iter().any(|h| (h.0 - x).abs() < 0.2);
            let (a, b) = (s.first_measure, s.last_measure);
            // The first ending covers measures 2..=9.
            if a > 2 && a <= 9 {
                seen += 1;
                let &(x0, _, _) = v.lines.first().expect("continued bracket");
                assert!(!hook_at(x0), "continued bracket with a start hook at {width} mm");
                let first_head = head_x(&eng, s, &format!("a.{}:0", a + 1));
                assert!(x0 < first_head, "continued bracket starts after the first note");
                assert!(v.digits.iter().all(|d| d.0 > first_head), "number on a continued bracket at {width} mm");
            }
            if (2..9).contains(&b) && a <= 9 {
                let &(_, x1, _) = v.lines.last().expect("bracket to the line end");
                assert!((x1 - end).abs() < 0.05, "bracket ends at {x1}, line at {end}");
                assert!(!hook_at(x1), "open bracket end with a hook at {width} mm");
            }
        }
    }
    assert!(seen > 0, "no width broke the ending");
}

/// Repeat dots and bar lines (on staff 0) of a system, with the x range of its notes.
fn bar_marks(sys: &System) -> (Vec<f32>, Vec<(f32, f32)>) {
    let dots = sys
        .items
        .iter()
        .filter(|i| i.role == Role::BarLine && i.staff == Some(0) && matches!(i.shape, Shape::Glyph { code, .. } if code == REPEAT_DOT))
        .map(|i| bounds(i).x0)
        .collect();
    let lines = sys
        .items
        .iter()
        .filter(|i| i.role == Role::BarLine && i.staff == Some(0))
        .filter_map(|i| match i.shape {
            Shape::Line { x0, width, .. } => Some((x0, width)),
            _ => None,
        })
        .collect();
    (dots, lines)
}

#[test]
fn a_repeat_at_a_line_break_prints_its_start_after_the_next_header() {
    let src = fixture("3.5-repeat-lines");
    let (piece, _) = front::build(&src).unwrap();
    let thin = font().defaults().thin_barline_thickness;
    let (mut starts, mut boths) = (0, 0);
    for opts in [Options::default(), page(170.0), page(140.0)] {
        let eng = engrave(&src, &opts);
        let sys = systems(&eng);
        for w in sys.windows(2) {
            let (prev, s) = (w[0], w[1]);
            let k = s.first_measure;
            let kind = piece.measures[k - 1].bar_end;
            let heads = |sys: &System| -> Vec<f32> {
                sys.items.iter().filter(|i| i.role == Role::NoteHead && i.staff == Some(0)).map(|i| bounds(i).x1).collect()
            };
            let last_head = heads(prev).into_iter().fold(f32::MIN, f32::max);
            let first_head = heads(s).into_iter().fold(f32::MAX, f32::min);
            let (dots_end, lines_end) = bar_marks(prev);
            let dots_end: Vec<f32> = dots_end.into_iter().filter(|&x| x > last_head).collect();
            let lines_end: Vec<(f32, f32)> = lines_end.into_iter().filter(|l| l.0 > last_head).collect();
            let (dots_start, lines_start) = bar_marks(s);
            let dots_start: Vec<f32> = dots_start.into_iter().filter(|&x| x < first_head).collect();
            let lines_start: Vec<(f32, f32)> = lines_start.into_iter().filter(|l| l.0 < first_head).collect();
            // Ink of the header: clef, key and time signature on the top staff.
            let header = s
                .items
                .iter()
                .filter(|i| i.staff == Some(0) && matches!(i.role, Role::Clef | Role::KeySignature | Role::TimeSignature))
                .map(|i| bounds(i).x1)
                .fold(0.0f32, f32::max);
            match kind {
                BarLine::RepeatStart => {
                    starts += 1;
                    // A plain bar line ends the line ...
                    assert!(dots_end.is_empty(), "repeat dots at the end of the line before measure {k}");
                    assert_eq!(lines_end.len(), 1, "{lines_end:?}");
                    assert!((lines_end[0].1 - thin).abs() < 1e-4);
                }
                BarLine::RepeatBoth => {
                    boths += 1;
                    // ... or the :|. part of :|.|:.
                    assert_eq!(dots_end.len(), 2, "{dots_end:?}");
                    assert_eq!(lines_end.len(), 2, "{lines_end:?}");
                }
                _ => {
                    assert!(dots_start.is_empty(), "repeat dots at the start of measure {k} without a repeat");
                    continue;
                }
            }
            // ... and .|: follows the header of the next line: thick, thin, dots.
            assert_eq!(dots_start.len(), 2, "{dots_start:?}");
            assert_eq!(lines_start.len(), 2, "{lines_start:?}");
            let mut ls = lines_start.clone();
            ls.sort_by(|a, b| a.0.total_cmp(&b.0));
            assert!(ls[0].1 > ls[1].1, "thick line first: {ls:?}");
            assert!(ls[0].0 > header, "the repeat sign stands after the header");
            assert!(dots_start.iter().all(|&x| x > ls[1].0));
        }
        // Every line's bar line ends where its staff lines end.
        for s in &sys {
            let end = s.items.iter().filter(|i| i.role == Role::StaffLine).map(|i| bounds(i).x1).fold(0.0f32, f32::max);
            let last_bar = s.items.iter().filter(|i| i.role == Role::BarLine && i.staff == Some(0)).map(|i| bounds(i).x1).fold(0.0f32, f32::max);
            assert!((end - last_bar).abs() < 0.02, "bar line ends at {last_bar}, staff lines at {end}");
        }
    }
    assert!(starts > 0 && boths > 0, "line starts with .|: {starts}, with :|.|: {boths}");
}

#[test]
fn a_tied_note_starting_a_line_prints_its_accidental_again() {
    // Bars 2 to 13 start with a note tied from the bar before; all but bar 6 lie outside
    // F minor, so their sign is printed again where such a bar starts a line.
    let src = fixture("3.2-tie-accidental-lines");
    let mut line_starts = 0;
    for opts in [Options::default(), page(180.0), page(150.0), page(120.0), page(100.0), Options::endless()] {
        let eng = engrave(&src, &opts);
        for s in systems(&eng) {
            let key_end = s.items.iter().filter(|i| i.role == Role::KeySignature).map(|i| bounds(i).x1).fold(0.0f32, f32::max);
            for k in s.first_measure.max(1)..=s.last_measure.min(12) {
                let element = format!("mel.{}:0", k + 1);
                let accs: Vec<Rect> = s
                    .items
                    .iter()
                    .filter(|i| i.role == Role::Accidental && id(&eng, i) == Some(&element))
                    .map(bounds)
                    .collect();
                let expected = usize::from(k == s.first_measure && k != 5);
                assert_eq!(accs.len(), expected, "{element} in a system from measure {}", s.first_measure);
                if expected == 0 {
                    continue;
                }
                line_starts += 1;
                let acc = accs[0];
                assert!(acc.x0 > key_end + 0.5, "{element}: accidental {acc:?} on the key signature at {key_end}");
                // The tie's second half ends before the accidental.
                let tie = s
                    .items
                    .iter()
                    .filter(|i| i.role == Role::Tie && id(&eng, i) == Some(&element))
                    .map(bounds)
                    .min_by(|a, b| a.x0.total_cmp(&b.x0))
                    .expect("tie piece at the line start");
                assert!(tie.x1 <= acc.x0 + 0.01, "{element}: tie {tie:?} runs into its accidental {acc:?}");
                assert!(tie.x1 - tie.x0 > 0.5, "{element}: tie piece {tie:?} too short");
                assert!(tie.x0 >= key_end - 0.01, "{element}: tie {tie:?} starts in the key signature");
            }
        }
    }
    assert!(line_starts >= 5, "only {line_starts} line starts on a tied note with a sign");
}

/// The address of an item as the scene writes it.
fn addr(eng: &Engraving, it: &Item) -> String {
    eng.address(&it.addr)
}

/// The count texts of a system: (text, box, address).
fn counts(eng: &Engraving, sys: &System) -> Vec<(String, Rect, String)> {
    sys.items
        .iter()
        .filter(|i| i.role == Role::Volta)
        .filter_map(|i| match &i.shape {
            Shape::Text { text, .. } => Some((text.clone(), bounds(i), addr(eng, i))),
            _ => None,
        })
        .collect()
}

fn overlap(a: &Rect, b: &Rect) -> bool {
    a.x0 < b.x1 - 0.01 && b.x0 < a.x1 - 0.01 && a.y0 < b.y1 - 0.01 && b.y0 < a.y1 - 0.01
}

#[test]
fn a_lone_ending_closes_with_the_repeat_sign_and_names_every_pass() {
    let e = |first, last, passes: &[u32]| Ending {
        first,
        last,
        passes: passes.to_vec(),
    };
    use BarLine::*;
    let src = fixture_m8("repeat-one-ending");
    let (piece, warnings) = front::build(&src).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(
        piece.repeats,
        vec![
            Repeat {
                first: 0,
                body_last: 0,
                times: 2,
                endings: vec![e(1, 1, &[1, 2])]
            },
            Repeat {
                first: 3,
                body_last: 3,
                times: 3,
                endings: vec![e(4, 4, &[1, 2, 3])]
            },
        ]
    );
    let labels: Vec<String> = piece
        .repeats
        .iter()
        .flat_map(|r| r.endings.iter().map(Ending::label))
        .collect();
    assert_eq!(labels, ["1.2.", "1.\u{2013}3."]);
    // Every pass plays the ending and goes back: the ending closes with :|..
    let bars: Vec<BarLine> = piece.measures.iter().map(|m| m.bar_end).collect();
    assert_eq!(
        bars,
        [Single, RepeatEnd, RepeatStart, Single, RepeatEnd, Final]
    );
    let eng = engrave(&src, &Options::endless());
    let s = systems(&eng)[0];
    let v = voltas(s);
    // Two brackets (the en dash of "1.–3." is a short line too).
    assert_eq!(
        v.lines.iter().filter(|l| l.1 - l.0 > 2.0).count(),
        2,
        "{:?}",
        v.lines
    );
    // A hook at both ends of each bracket.
    assert_eq!(v.hooks.len(), 4, "{:?}", v.hooks);
    assert_eq!(
        v.digits.iter().map(|d| d.1).collect::<Vec<_>>(),
        [1, 2, 1, 3]
    );
    // The closing signs belong to the endings.
    let signs: Vec<String> = s
        .items
        .iter()
        .filter(|i| i.role == Role::BarLine)
        .map(|i| addr(&eng, i))
        .collect();
    for a in ["r:0/e0/end", "r:1/e0/end"] {
        assert!(signs.iter().any(|x| x == a), "{a} in {signs:?}");
    }
    assert!(
        counts(&eng, s).is_empty(),
        "a repeat with endings prints no count"
    );
}

#[test]
fn a_repeat_played_three_times_or_more_prints_its_count_over_the_closing_sign() {
    let src = fixture_m8("repeat-count-text");
    let (piece, _) = front::build(&src).unwrap();
    use BarLine::*;
    let bars: Vec<BarLine> = piece.measures.iter().map(|m| m.bar_end).collect();
    assert_eq!(
        bars,
        [Single, RepeatBoth, RepeatBoth, Single, RepeatEnd, Final]
    );
    let eng = engrave(&src, &Options::endless());
    let s = systems(&eng)[0];
    let top = s.staff_tops[0];
    let mut found = counts(&eng, s);
    found.sort_by(|a, b| a.1.x0.total_cmp(&b.1.x0));
    let texts: Vec<(&str, &str)> = found
        .iter()
        .map(|(t, _, a)| (t.as_str(), a.as_str()))
        .collect();
    // Three and four times; the repeat played twice prints none.
    assert_eq!(texts, [("3\u{00D7}", "r:0/end"), ("4\u{00D7}", "r:1/end")]);
    let thick = font().defaults().thick_barline_thickness;
    let others: Vec<Rect> = s
        .items
        .iter()
        .filter(|i| i.role != Role::Volta && i.staff == Some(0))
        .map(bounds)
        .collect();
    for (k, (_, b, _)) in found.iter().enumerate() {
        // Over the :|.|: after measures 1 and 2, its right edge on the middle of the thick line.
        let m = [1, 2][k];
        let x = s.measure_x[m - s.first_measure].1;
        let thick_mid = s
            .items
            .iter()
            .filter(|i| i.role == Role::BarLine && i.staff == Some(0))
            .filter_map(|i| match i.shape {
                Shape::Line { x0, width, .. }
                    if (width - thick).abs() < 1e-3 && x0 > x - 0.01 && x0 < x + 2.0 =>
                {
                    Some(x0)
                }
                _ => None,
            })
            .next()
            .expect("the thick line of :|.|:");
        assert!(
            (b.x1 - thick_mid).abs() < 0.02,
            "count ends at {}, thick line at {thick_mid}",
            b.x1
        );
        // Above the staff, nearest it of the texts at the bar line (0.8 sp clear).
        assert!(b.y1 <= top - 0.5, "count at {b:?}, top line {top}");
        for o in &others {
            assert!(!overlap(b, o), "count {b:?} over {o:?}");
        }
    }
    // At a line end the count stays on the line: its right edge at the end of the staff.
    let body: String = (1..=9)
        .map(|i| format!(r"\repeat volta 3 {{ \a.{i} | }} "))
        .collect();
    let src = one_staff(10, &format!(r#"{body}\a.10 | \bar "|.""#));
    let mut ends = 0;
    for width in [210.0, 160.0, 120.0, 90.0] {
        let eng = engrave(&src, &page(width));
        for s in systems(&eng) {
            let end = s
                .items
                .iter()
                .filter(|i| i.role == Role::StaffLine)
                .map(|i| bounds(i).x1)
                .fold(0.0f32, f32::max);
            for (_, b, _) in &counts(&eng, s) {
                assert!(
                    b.x1 <= end + 0.02,
                    "count past the line at {width} mm: {b:?}, line end {end}"
                );
                if (b.x1 - end).abs() < 0.02 {
                    ends += 1;
                }
            }
        }
    }
    assert!(ends > 0, "no count at a line end");
}

#[test]
fn nested_repeats_stand_in_rows_and_no_bracket_runs_into_another() {
    // The inner endings meet the outer ones at one bar line: the inner row is lower, the outer
    // hooks end above it.
    let eng = engrave(&fixture_m8("repeat-nested-endings"), &Options::endless());
    let s = systems(&eng)[0];
    let line_of = |prefix: &str| -> f32 {
        s.items
            .iter()
            .filter(|i| i.role == Role::Volta && addr(&eng, i).starts_with(prefix))
            .find_map(|i| match i.shape {
                Shape::Line { y0, y1, .. } if (y0 - y1).abs() < 1e-4 => Some(y0),
                _ => None,
            })
            .unwrap_or_else(|| panic!("no bracket {prefix}"))
    };
    // Repeat 0 encloses repeat 1.
    let (outer, inner) = (line_of("r:0/e"), line_of("r:1/e"));
    assert!(
        outer + HOOK + PADDING <= inner + 1e-3,
        "outer bracket at {outer}, inner at {inner}"
    );

    // Three levels: three rows, the deepest lowest.
    let eng = engrave(
        &fixture_m8("repeat-nested-endings-deep"),
        &Options::endless(),
    );
    let s = systems(&eng)[0];
    let line = |r: usize| -> f32 {
        s.items
            .iter()
            .filter(|i| i.role == Role::Volta && addr(&eng, i).starts_with(&format!("r:{r}/e")))
            .find_map(|i| match i.shape {
                Shape::Line { y0, y1, .. } if (y0 - y1).abs() < 1e-4 => Some(y0),
                _ => None,
            })
            .unwrap()
    };
    assert!(
        line(0) < line(1) && line(1) < line(2),
        "{} {} {}",
        line(0),
        line(1),
        line(2)
    );

    // At any width, also where a bracket breaks across lines, no piece of one repeat's bracket
    // or count touches another's.
    let bodies = [
        (
            12,
            r#"\a.1 | \repeat volta 2 { \a.2 | \repeat volta 2 { \a.3 | \a.4 | } \alternative { { \a.5 | \a.6 | } { \a.7 | \a.8 | } } } \alternative { { \a.9 | \a.10 | } { \a.11 | } } \a.12 | \bar "|.""#,
        ),
        (
            14,
            r#"\repeat volta 2 { \a.1 | } \alternative { { \repeat volta 3 { \a.2 | \a.3 | } \a.4 | \a.5 | } { \a.6 | \a.7 | } } \repeat volta 2 { \a.8 | \repeat volta 2 { \a.9 | } \alternative { { \a.10 | } { \a.11 | } } } \alternative { { \a.12 | } { \a.13 | } } \a.14 | \bar "|.""#,
        ),
    ];
    let mut broken = 0;
    for (n, body) in bodies {
        let src = one_staff(n, body);
        for opts in [
            Options::endless(),
            page(210.0),
            page(150.0),
            page(120.0),
            page(100.0),
        ] {
            let eng = engrave(&src, &opts);
            for s in systems(&eng) {
                let items: Vec<(String, Rect)> = s
                    .items
                    .iter()
                    .filter(|i| i.role == Role::Volta)
                    .map(|i| {
                        (
                            addr(&eng, i).split('/').next().unwrap().to_string(),
                            bounds(i),
                        )
                    })
                    .collect();
                for (i, (ra, a)) in items.iter().enumerate() {
                    for (rb, b) in &items[i + 1..] {
                        assert!(
                            ra == rb || !overlap(a, b),
                            "{ra} {a:?} touches {rb} {b:?} ({:?})",
                            opts.view
                        );
                    }
                }
                let v = voltas(s);
                if v.lines
                    .iter()
                    .any(|l| !v.hooks.iter().any(|h| (h.0 - l.0).abs() < 0.2))
                {
                    broken += 1;
                }
            }
        }
    }
    assert!(broken > 0, "no bracket continued over a line break");
}

#[test]
fn a_count_inside_an_ending_stands_under_its_bracket() {
    let eng = engrave(&fixture_m8("repeat-count-in-ending"), &Options::endless());
    let s = systems(&eng)[0];
    let found = counts(&eng, s);
    assert_eq!(found.len(), 1, "{found:?}");
    let (text, b, a) = &found[0];
    assert_eq!((text.as_str(), a.as_str()), ("3\u{00D7}", "r:1/end"));
    let v = voltas(s);
    // The first ending's bracket spans the count and clears it.
    let (x0, x1, y) = v.lines[0];
    assert!(
        x0 < b.x0 && b.x1 <= x1 + 0.02,
        "{b:?} under {:?}",
        v.lines[0]
    );
    assert!(
        b.y0 >= y + 0.08 + PADDING - 1e-3,
        "count top {} under the bracket at {y}",
        b.y0
    );
}

#[test]
fn a_tempo_and_marks_over_endings_overlap_no_bracket() {
    let eng = engrave(&fixture_m8("repeat-ending-tempo-mark"), &Options::endless());
    let s = systems(&eng)[0];
    let marks: Vec<(Role, Rect)> = s
        .items
        .iter()
        .filter(|i| matches!(i.role, Role::Tempo | Role::RehearsalMark | Role::TextMark))
        .map(|i| (i.role, bounds(i)))
        .collect();
    for role in [Role::Tempo, Role::RehearsalMark, Role::TextMark] {
        assert!(marks.iter().any(|m| m.0 == role), "no {role:?}");
    }
    let brackets: Vec<Rect> = s
        .items
        .iter()
        .filter(|i| i.role == Role::Volta)
        .map(bounds)
        .collect();
    assert!(!brackets.is_empty());
    for (role, m) in &marks {
        for b in &brackets {
            assert!(
                !overlap(m, b),
                "{role:?} {m:?} over the bracket piece {b:?}"
            );
        }
    }
}

#[test]
fn a_count_stands_nearest_the_staff_under_a_mark_and_a_tempo_at_its_bar_line() {
    let eng = engrave(&fixture_m8("repeat-count-with-marks"), &Options::endless());
    let s = systems(&eng)[0];
    let found = counts(&eng, s);
    assert_eq!(found.len(), 1, "{found:?}");
    let (_, count, _) = &found[0];
    let of = |role: Role| -> Rect {
        s.items
            .iter()
            .filter(|i| i.role == role && i.staff == Some(0))
            .map(bounds)
            .reduce(|a, b| a.union(&b))
            .unwrap_or_else(|| panic!("no {role:?}"))
    };
    let (mark, tempo) = (of(Role::RehearsalMark), of(Role::Tempo));
    // The count is lowest; nothing overlaps.
    assert!(
        count.y0 >= mark.y1 - 1e-3 && count.y0 >= tempo.y1 - 1e-3,
        "count {count:?}, mark {mark:?}, tempo {tempo:?}"
    );
    assert!(!overlap(count, &mark) && !overlap(count, &tempo));
    // It ends with the closing sign, before the next bar's notes.
    let x = s.measure_x[1 - s.first_measure].1;
    assert!(
        count.x1 > x && count.x1 < x + 2.0,
        "count ends at {}, bar line at {x}",
        count.x1
    );
}
