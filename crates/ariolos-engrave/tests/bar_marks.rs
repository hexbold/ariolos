//! Bar marks: `\textMark`, `\textEndMark`, `\jump`, `\fine`,
//! `\segnoMark` and `\codaMark` between bar references. The front reads them from the first
//! stream's assembly into `Measure::bar_marks` with their edge, alignment and side; the layout
//! draws each as one group at its bar line, above the top staff the system shows or below its
//! bottom one, in lanes ordered from the staff outward (bar texts, tempo, signs, rehearsal
//! marks). Fixtures `m8/fine*.ly`, `m8/text-mark*.ly`, `m8/text-end-mark*.ly`, `m8/jump*.ly`,
//! `m8/segno*.ly`, `m8/coda*.ly`, `m8/bar-marks*.ly`; generated sources.

use std::collections::BTreeMap;
use std::path::PathBuf;

use ariolos_engrave::dump::item_bounds;
use ariolos_engrave::font::{Font, MusicFont};
use ariolos_engrave::ir::{
    BarLine, BarMarkAlign, BarMarkContent, BarMarkEdge, BarMarkSide, Piece, RehearsalMark,
};
use ariolos_engrave::layout::visibility::HideEmpty;
use ariolos_engrave::layout::Options;
use ariolos_engrave::scene::{Engraving, Item, MeasurePart, Rect, Role, System, Target, TextStyle};
use ariolos_engrave::{engrave_with_font, front};

const EPS: f32 = 0.05;
const FONTS: [MusicFont; 2] = [MusicFont::Emmentaler, MusicFont::Bravura];

fn m8(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/m8")
        .join(format!("{name}.ly"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// The m8 fixtures with bar marks.
fn fixtures() -> Vec<(String, String)> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/m8");
    let mut out: Vec<(String, String)> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "ly"))
        .map(|p| {
            (
                p.file_stem().unwrap().to_string_lossy().to_string(),
                std::fs::read_to_string(&p).unwrap(),
            )
        })
        .filter(|(_, src)| {
            [
                "\\textMark",
                "\\textEndMark",
                "\\jump",
                "\\fine",
                "\\segnoMark",
                "\\codaMark",
            ]
            .iter()
            .any(|w| src.contains(w))
        })
        .collect();
    out.sort();
    assert!(out.len() >= 20, "{} fixtures", out.len());
    out
}

fn piece(src: &str) -> Piece {
    front::build(src).unwrap_or_else(|e| panic!("{e}")).0
}

fn engrave(src: &str, font: MusicFont, opts: &Options) -> Engraving {
    engrave_with_font(src, opts, font)
        .unwrap_or_else(|e| panic!("{e}"))
        .0
}

fn systems(eng: &Engraving) -> Vec<&System> {
    eng.pages.iter().flat_map(|p| p.systems.iter()).collect()
}

/// The items of each bar mark of a system, by (bar label, index in `Measure::bar_marks`).
fn groups(sys: &System) -> BTreeMap<(u32, u16), Vec<&Item>> {
    let mut out: BTreeMap<(u32, u16), Vec<&Item>> = BTreeMap::new();
    for it in &sys.items {
        if let Target::Measure {
            label,
            part: MeasurePart::BarMark(i),
        } = it.addr.target
        {
            out.entry((label, i)).or_default().push(it);
        }
    }
    out
}

fn bounds(items: &[&Item], f: &Font) -> Rect {
    items
        .iter()
        .map(|it| item_bounds(&it.shape, f))
        .reduce(|a, b| a.union(&b))
        .unwrap()
}

/// Left and right edge of the bar line after measure `k` of the system (on its top staff).
fn bar_line(sys: &System, k: usize, f: &Font) -> (f32, f32) {
    let left = sys.measure_x[k - sys.first_measure].1;
    let right = sys
        .items
        .iter()
        .filter(|it| it.role == Role::BarLine)
        .map(|it| item_bounds(&it.shape, f))
        .filter(|b| b.x0 >= left - 0.01 && b.x0 < left + 2.0)
        .map(|b| b.x1)
        .fold(left, f32::max);
    (left, right)
}

/// The middle of the thick line of the bar line after measure `k`: the widest bar line item that
/// spans the staff (the dots do not).
fn thick_middle(sys: &System, k: usize, f: &Font) -> f32 {
    let left = sys.measure_x[k - sys.first_measure].1;
    let thick = sys
        .items
        .iter()
        .filter(|it| it.role == Role::BarLine)
        .map(|it| item_bounds(&it.shape, f))
        .filter(|b| b.x0 >= left - 0.01 && b.x0 < left + 2.0 && b.y1 - b.y0 > 2.0)
        .max_by(|a, b| (a.x1 - a.x0).total_cmp(&(b.x1 - b.x0)))
        .expect("a thick line");
    (thick.x0 + thick.x1) / 2.0
}

fn line_end(sys: &System, f: &Font) -> f32 {
    sys.items
        .iter()
        .filter(|it| it.role == Role::StaffLine)
        .map(|it| item_bounds(&it.shape, f).x1)
        .fold(f32::MIN, f32::max)
}

/// Where each bar mark of `src` stands, checked against its edge, alignment and side; returns
/// how many stood at a line start and at a line end.
fn check_places(name: &str, src: &str, font: MusicFont, opts: &Options) -> (usize, usize) {
    let f = font.font();
    let p = piece(src);
    let eng = engrave(src, font, opts);
    let (mut at_start, mut at_end) = (0, 0);
    let mut seen = 0;
    for sys in systems(&eng) {
        let g = groups(sys);
        let top = sys.staves.first().map_or(0, |&s| usize::from(s));
        let bottom = sys
            .staves
            .last()
            .map_or(p.staves.len() - 1, |&s| usize::from(s));
        let top_line = sys.top_of(top).unwrap();
        let bottom_line = sys.top_of(bottom).unwrap() + 4.0;
        let end = line_end(sys, f);
        for k in sys.first_measure..=sys.last_measure {
            let m = &p.measures[k];
            for (i, bm) in m.bar_marks.iter().enumerate() {
                let at = format!("{name} {font:?} bar {} mark {i}", m.label);
                let items = g
                    .get(&(m.label, i as u16))
                    .unwrap_or_else(|| panic!("{at}: not drawn"));
                seen += 1;
                let sign = matches!(bm.content, BarMarkContent::Glyph { .. });
                let role = if sign {
                    Role::RehearsalMark
                } else {
                    Role::TextMark
                };
                let staff = if bm.side == BarMarkSide::Above {
                    top
                } else {
                    bottom
                };
                for it in items {
                    assert_eq!(it.role, role, "{at}");
                    assert_eq!(it.staff, Some(staff as u16), "{at}");
                    assert!(!it.addr.derived, "{at}");
                }
                let b = bounds(items, f);
                match bm.side {
                    BarMarkSide::Above => assert!(
                        b.y1 <= top_line - 0.5,
                        "{at}: reaches {:.2}, the staff at {top_line:.2}",
                        b.y1
                    ),
                    BarMarkSide::Below => assert!(
                        b.y0 >= bottom_line + 0.5,
                        "{at}: reaches {:.2}, the staff at {bottom_line:.2}",
                        b.y0
                    ),
                }
                assert!(
                    b.x0 >= -EPS && b.x1 <= end + EPS,
                    "{at}: {:.2}..{:.2}, the staff 0..{end:.2}",
                    b.x0,
                    b.x1
                );
                let first = k == sys.first_measure;
                let last = k == sys.last_measure;
                match (bm.edge, bm.align) {
                    (BarMarkEdge::Start, _) if first => {
                        at_start += 1;
                        assert!(
                            b.x0.abs() <= 0.2,
                            "{at}: starts at {:.2}, not at the staff",
                            b.x0
                        );
                    }
                    (BarMarkEdge::Start, BarMarkAlign::Left) => {
                        let (l, r) = bar_line(sys, k - 1, f);
                        assert!(
                            (b.x0 - (l + r) / 2.0).abs() <= 0.2,
                            "{at}: starts at {:.2}, the bar line {l:.2}..{r:.2}",
                            b.x0
                        );
                    }
                    (BarMarkEdge::Start, _) => {
                        let (l, r) = bar_line(sys, k - 1, f);
                        assert!(
                            ((b.x0 + b.x1) - (l + r)).abs() / 2.0 <= 0.2,
                            "{at}: not centred on the bar line"
                        );
                    }
                    (BarMarkEdge::End, BarMarkAlign::Center) if !last => {
                        let (l, r) = bar_line(sys, k, f);
                        assert!(
                            ((b.x0 + b.x1) - (l + r)).abs() / 2.0 <= 0.2,
                            "{at}: not centred on the bar line"
                        );
                    }
                    (BarMarkEdge::End, _) => {
                        // At a sign opening a repeat (`.|:`, `:|.|:`) on the middle of its
                        // thick line, before the dots of the next bar (`marks.rs end_edge`).
                        let (_, r) = bar_line(sys, k, f);
                        let r = if !last && m.bar_end.starts_repeat() {
                            thick_middle(sys, k, f)
                        } else {
                            r
                        };
                        if last {
                            at_end += 1;
                            assert!(
                                (b.x1 - end).abs() <= 0.2,
                                "{at}: ends at {:.2}, the staff at {end:.2}",
                                b.x1
                            );
                        }
                        // Right-aligned with the bar line's ink (or its thick line).
                        assert!(
                            (b.x1 - r).abs() <= 0.2,
                            "{at}: ends at {:.2}, the bar line at {r:.2}",
                            b.x1
                        );
                        // A text stays inside its bar, the bar line before it or the staff's
                        // start (`marks::bar_mark_rods`).
                        if !sign {
                            let before = if first {
                                0.0
                            } else {
                                bar_line(sys, k - 1, f).1
                            };
                            assert!(
                                b.x0 >= before - EPS,
                                "{at}: starts at {:.2}, its bar at {before:.2}",
                                b.x0
                            );
                        }
                    }
                }
            }
        }
        // Nothing else carries a bar mark's address.
        let drawn: usize = g.values().map(|v| v.len()).sum();
        assert!(
            drawn > 0
                || p.measures[sys.first_measure..=sys.last_measure]
                    .iter()
                    .all(|m| m.bar_marks.is_empty())
        );
    }
    assert_eq!(
        seen,
        p.measures.iter().map(|m| m.bar_marks.len()).sum::<usize>(),
        "{name}: every bar mark drawn once"
    );
    (at_start, at_end)
}

#[test]
fn each_bar_mark_is_one_group_with_its_role_edge_and_side() {
    for (name, src) in fixtures() {
        for font in FONTS {
            for opts in [
                Options::default(),
                Options::endless(),
                Options {
                    staff_space_mm: 2.5,
                    ..Options::default()
                },
            ] {
                check_places(&name, &src, font, &opts);
            }
        }
    }
}

#[test]
fn marks_at_line_starts_and_ends_stay_inside_the_staff() {
    // Each fixture writes its mark at every bar line, so that some stand where a line starts or
    // ends; the counts make sure they do.
    for (name, starts) in [
        ("text-mark-line-start", true),
        ("segno-line-start", true),
        ("text-end-mark-line-end", false),
        ("jump-line-end", false),
        ("coda-line-end", false),
        ("fine-line-end", false),
    ] {
        for font in FONTS {
            let (at_start, at_end) = check_places(name, &m8(name), font, &Options::default());
            let n = if starts { at_start } else { at_end };
            assert!(
                n >= 2,
                "{name} {font:?}: {at_start} at a line start, {at_end} at a line end"
            );
        }
    }
}

/// The items of a system above its top staff, each with the class of what it is: bar text 0,
/// tempo 1, segno or coda 2, rehearsal mark or section label 3 (the lane order from the staff).
fn classes(sys: &System) -> Vec<(u8, &Item)> {
    sys.items
        .iter()
        .filter_map(|it| {
            let class = match (it.role, it.addr.target) {
                (Role::TextMark, _) => 0,
                (Role::Tempo, _) => 1,
                (
                    Role::RehearsalMark,
                    Target::Measure {
                        part: MeasurePart::BarMark(_),
                        ..
                    },
                ) => 2,
                (Role::RehearsalMark, _) => 3,
                _ => return None,
            };
            Some((class, it))
        })
        .collect()
}

#[test]
fn the_lanes_above_stand_from_the_staff_out_text_tempo_sign_mark() {
    // Bar 2 is short, so its tempo reaches over the bar line 2|3, where a text mark, a segno and
    // a rehearsal mark stand.
    let src = "\\version \"2.26.0\"\n\\language \"english\"\n\\header { tagline = ##f }\n\
        m.1 = { c''1 }\nm.2 = { d''1 }\nm.3 = { e''1 }\nm.4 = { f''1 }\nm.5 = { g''1 }\n\
        m = { \\clef treble \\key c \\major \\time 4/4 \\m.1 | \\tempo \"Allegro molto vivace e con fuoco\" \\m.2 | \
        \\textMark \"Solo, sempre dolce\" \\segnoMark \\default \\m.3 | \\textMark \"tutti\" \\mark \\default \\segnoMark \\default \\m.4 | \\m.5 | \\bar \"|.\" }\n\
        \\score { \\new Staff \\m \\layout {} }\n";
    for font in FONTS {
        let f = font.font();
        let eng = engrave(src, font, &Options::default());
        let mut pairs = [[0usize; 4]; 4];
        for sys in systems(&eng) {
            let items = classes(sys);
            for &(a, x) in &items {
                for &(b, y) in &items {
                    if a >= b {
                        continue;
                    }
                    let (bx, by) = (item_bounds(&x.shape, f), item_bounds(&y.shape, f));
                    if bx.x1 <= by.x0 || by.x1 <= bx.x0 {
                        continue;
                    }
                    // The nearer class stands under the farther one.
                    assert!(
                        bx.y0 >= by.y1 - EPS,
                        "{font:?}: class {a} at {:.2}..{:.2} not under class {b} at {:.2}..{:.2}",
                        bx.y0,
                        bx.y1,
                        by.y0,
                        by.y1
                    );
                    pairs[a as usize][b as usize] += 1;
                }
            }
        }
        for (a, b) in [(0, 1), (0, 2), (1, 2), (2, 3)] {
            assert!(
                pairs[a][b] > 0,
                "{font:?}: no class {a} under class {b} to compare"
            );
        }
    }
}

#[test]
fn a_bar_text_keeps_a_text_gap_from_texts_beside_it() {
    // A tempo that reaches over the next bar line, where a text mark starts: the two never stand
    // side by side at one height, where they would read as one phrase.
    let src = four_bars(
        "\\m.1 | \\tempo \"Allegro con brio e molto vivace\" \\m.2 | \\textMark \"Solo\" \\m.3 | \\m.4 | \\bar \"|.\"",
    );
    for font in FONTS {
        let f = font.font();
        let eng = engrave(&src, font, &Options::default());
        let sys = systems(&eng)[0];
        let text = bounds(
            &sys.items
                .iter()
                .filter(|it| it.role == Role::TextMark)
                .collect::<Vec<_>>(),
            f,
        );
        let tempo = bounds(
            &sys.items
                .iter()
                .filter(|it| it.role == Role::Tempo)
                .collect::<Vec<_>>(),
            f,
        );
        let beside = tempo.y0 < text.y1 && text.y0 < tempo.y1;
        assert!(
            !beside || tempo.x1 + 1.0 - EPS <= text.x0 || text.x1 + 1.0 - EPS <= tempo.x0,
            "{font:?}: {tempo:?} beside {text:?}"
        );
    }
}

#[test]
fn a_mark_below_lies_under_all_ink_of_the_bottom_staff() {
    for name in [
        "jump-with-lyrics",
        "jump-with-pedal",
        "bar-marks-two-streams",
        "jump-dc",
    ] {
        for font in FONTS {
            let f = font.font();
            let eng = engrave(&m8(name), font, &Options::default());
            let mut found = 0;
            for sys in systems(&eng) {
                let g = groups(sys);
                for items in g.values().filter(|v| v[0].role == Role::TextMark) {
                    let b = bounds(items, f);
                    let staff = items[0].staff;
                    // Marks below their staff only.
                    if b.y0 < sys.top_of(usize::from(staff.unwrap())).unwrap() {
                        continue;
                    }
                    found += 1;
                    for other in sys.items.iter().filter(|o| {
                        o.staff == staff && !items.iter().any(|it| std::ptr::eq(*it, *o))
                    }) {
                        let ob = item_bounds(&other.shape, f);
                        if ob.x1 <= b.x0 - 1.0 || ob.x0 >= b.x1 + 1.0 || ob.y0 >= b.y0 {
                            continue;
                        }
                        assert!(
                            ob.y1 + 0.8 - EPS <= b.y0,
                            "{name} {font:?}: {:?} at {:.2}..{:.2} within 0.8 of the mark at {:.2}",
                            other.role,
                            ob.y0,
                            ob.y1,
                            b.y0
                        );
                    }
                }
            }
            assert!(found > 0, "{name}: no mark below");
        }
    }
}

#[test]
fn a_mark_below_goes_under_the_bottom_shown_staff() {
    // The cello rests from bar 5 on; with empty staves hidden the systems after the first show
    // the violin alone, and the jump of the last bar stands under it.
    let mut src =
        String::from("\\version \"2.26.0\"\n\\language \"english\"\n\\header { tagline = ##f }\n");
    for k in 1..=16 {
        src.push_str(&format!(
            "vn.{k} = {{ c''8 d''8 e''8 f''8 g''8 f''8 e''8 d''8 }}\n"
        ));
        src.push_str(&format!(
            "vc.{k} = {{ {} }}\n",
            if k <= 4 { "c4 d4 e4 f4" } else { "R1" }
        ));
    }
    let refs = |s: &str| {
        (1..=16)
            .map(|k| format!("\\{s}.{k} | "))
            .collect::<String>()
    };
    src.push_str(&format!(
        "violin = {{ \\clef treble \\key c \\major \\time 4/4 {}\\jump \"D.C.\" \\bar \"|.\" }}\n",
        refs("vn")
    ));
    src.push_str(&format!(
        "cello = {{ \\clef bass \\key c \\major \\time 4/4 {}\\bar \"|.\" }}\n",
        refs("vc")
    ));
    src.push_str(
        "\\score { << \\new Staff \\with { instrumentName = \"Violin\" shortInstrumentName = \"Vn.\" } \\violin \
         \\new Staff \\with { instrumentName = \"Cello\" shortInstrumentName = \"Vc.\" } \\cello >> \\layout {} }\n",
    );
    for font in FONTS {
        let opts = Options {
            hide_empty: HideEmpty::All,
            ..Options::default()
        };
        let eng = engrave(&src, font, &opts);
        let last = *systems(&eng).last().unwrap();
        assert_eq!(
            last.staves,
            vec![0],
            "{font:?}: the last system shows the violin alone"
        );
        let jump: Vec<&Item> = last
            .items
            .iter()
            .filter(|it| it.role == Role::TextMark)
            .collect();
        assert!(!jump.is_empty(), "{font:?}: no jump");
        assert!(jump.iter().all(|it| it.staff == Some(0)));
        assert!(bounds(&jump, font.font()).y0 >= last.top_of(0).unwrap() + 4.5);
        check_places("hidden cello", &src, font, &opts);
    }
}

#[test]
fn two_marks_at_one_bar_line_stand_first_written_nearest() {
    for (name, side) in [
        ("jump-and-fine", BarMarkSide::Below),
        ("text-marks-two", BarMarkSide::Above),
    ] {
        for font in FONTS {
            let f = font.font();
            let eng = engrave(&m8(name), font, &Options::default());
            let sys = systems(&eng)[0];
            let g = groups(sys);
            let marks: Vec<Rect> = g.values().map(|v| bounds(v, f)).collect();
            assert_eq!(marks.len(), 2, "{name}");
            // In source order: the first is nearer the staff.
            match side {
                BarMarkSide::Below => assert!(
                    marks[0].y1 <= marks[1].y0 + EPS,
                    "{name} {font:?}: {marks:?}"
                ),
                BarMarkSide::Above => assert!(
                    marks[0].y0 >= marks[1].y1 - EPS,
                    "{name} {font:?}: {marks:?}"
                ),
            }
        }
    }
}

#[test]
fn the_second_segno_and_coda_draw_two_signs() {
    for (name, first, second) in [("segno-two", 2, 4), ("coda-two", 1, 3)] {
        let p = piece(&m8(name));
        let count = |label: u32| match p
            .measures
            .iter()
            .find(|m| m.label == label)
            .unwrap()
            .bar_marks[0]
            .content
        {
            BarMarkContent::Glyph { count, .. } => count,
            _ => panic!("{name}: no sign"),
        };
        assert_eq!((count(first), count(second)), (1, 2), "{name}");
        for font in FONTS {
            let eng = engrave(&m8(name), font, &Options::default());
            let g = groups(systems(&eng)[0]);
            let glyphs = |label: u32| g[&(label, 0)].len();
            assert_eq!((glyphs(first), glyphs(second)), (1, 2), "{name} {font:?}");
        }
    }
}

#[test]
fn fine_prints_its_text_and_final_bar_line_and_none_at_the_end() {
    let text = |p: &Piece, k: usize| {
        p.measures[k].bar_marks.iter().any(|bm| matches!(&bm.content, BarMarkContent::Text(runs) if runs[0].text == "Fine" && runs[0].style == TextStyle::Italic))
    };
    // At the written end: the final bar line alone.
    let p = piece(&m8("fine"));
    let last = p.measures.len() - 1;
    assert_eq!(p.measures[last].bar_end, BarLine::Final);
    assert!(p.measures.iter().all(|m| m.bar_marks.is_empty()));
    // Before more music: "Fine" below, right-aligned, and the final bar line.
    let p = piece(&m8("fine-mid-piece"));
    assert!(text(&p, 1));
    assert_eq!(p.measures[1].bar_end, BarLine::Final);
    let bm = &p.measures[1].bar_marks[0];
    assert_eq!(
        (bm.edge, bm.align, bm.side),
        (BarMarkEdge::End, BarMarkAlign::Right, BarMarkSide::Below)
    );
    // At a repeat end the repeat sign stays.
    let p = piece(&m8("fine-repeat-end"));
    assert!(text(&p, 1));
    assert_eq!(p.measures[1].bar_end, BarLine::RepeatEnd);
}

#[test]
fn an_end_text_at_a_sign_opening_a_repeat_ends_on_its_thick_line() {
    // `.|:` after bar 1 and `:|.|:` after bar 2: the texts end with the music before the bar
    // line, clear of the dots that open the next repeat, as the count of a repeat does there.
    let src = four_bars(
        "\\m.1 | \\textEndMark \"to Coda\" \\jump \"D.S.\" \\repeat volta 2 { \\m.2 | } \\fine \
         \\repeat volta 2 { \\m.3 | } \\m.4 | \\bar \"|.\"",
    );
    let p = piece(&src);
    assert_eq!(p.measures[0].bar_end, BarLine::RepeatStart);
    assert_eq!(p.measures[1].bar_end, BarLine::RepeatBoth);
    for font in FONTS {
        check_places("opening repeat", &src, font, &Options::default());
    }
}

/// One staff of four whole-note bars; `asm` is the assembly's body after its head.
fn four_bars(asm: &str) -> String {
    format!(
        "\\version \"2.26.0\"\n\\language \"english\"\n\\header {{ tagline = ##f }}\n\
         m.1 = {{ c''1 }}\nm.2 = {{ d''1 }}\nm.3 = {{ e''1 }}\nm.4 = {{ f''1 }}\n\
         m = {{ \\clef treble \\key c \\major \\time 4/4 {asm} }}\n\\score {{ \\new Staff \\m \\layout {{}} }}\n"
    )
}

#[test]
fn the_front_reads_each_command_with_its_edge_alignment_side_and_size() {
    let p = piece(&four_bars(
        "\\m.1 | \\textMark \"a\" \\segnoMark \\default \\m.2 | \\textEndMark \\markup { \\bold \"b\" \\italic \"c\" } \\codaMark 2 \\jump \\markup \\bold \"D.C.\" \\m.3 | \\m.4 | \\bar \"|.\"",
    ));
    // Bar 2: the two before its reference stand at its start, the three after it at its end.
    let m = &p.measures[1].bar_marks;
    assert_eq!(m.len(), 5);
    assert!(p
        .measures
        .iter()
        .enumerate()
        .all(|(k, x)| k == 1 || x.bar_marks.is_empty()));
    assert_eq!(
        (m[0].edge, m[0].align, m[0].side),
        (BarMarkEdge::Start, BarMarkAlign::Left, BarMarkSide::Above)
    );
    assert!((m[0].size - 1.059_463).abs() < 1e-5);
    assert_eq!(
        (m[1].edge, m[1].align, m[1].side),
        (BarMarkEdge::Start, BarMarkAlign::Center, BarMarkSide::Above)
    );
    assert!(matches!(
        m[1].content,
        BarMarkContent::Glyph { count: 1, .. }
    ));
    assert_eq!(
        (m[2].edge, m[2].align, m[2].side),
        (BarMarkEdge::End, BarMarkAlign::Right, BarMarkSide::Above)
    );
    let BarMarkContent::Text(runs) = &m[2].content else {
        panic!()
    };
    assert_eq!(
        runs.iter()
            .map(|r| (r.text.as_str(), r.style))
            .collect::<Vec<_>>(),
        [("b", TextStyle::Bold), ("c", TextStyle::Italic)]
    );
    assert_eq!(
        (m[3].edge, m[3].align, m[3].side),
        (BarMarkEdge::End, BarMarkAlign::Center, BarMarkSide::Above)
    );
    assert!(matches!(
        m[3].content,
        BarMarkContent::Glyph { count: 2, .. }
    ));
    assert_eq!(
        (m[4].edge, m[4].align, m[4].side),
        (BarMarkEdge::End, BarMarkAlign::Right, BarMarkSide::Below)
    );
    let BarMarkContent::Text(runs) = &m[4].content else {
        panic!()
    };
    // A jump is italic: a bold run becomes bold italic.
    assert_eq!(runs[0].style, TextStyle::BoldItalic);
    assert!((m[4].size - 1.0).abs() < 1e-6);
}

#[test]
fn signs_count_on_from_the_last_written_number_and_leave_the_rehearsal_letters_alone() {
    let p = piece(&four_bars(
        "\\m.1 | \\segnoMark \\default \\mark \\default \\m.2 | \\segnoMark 1 \\m.3 | \\segnoMark \\default \\mark \\default \\m.4 | \\bar \"|.\"",
    ));
    let counts: Vec<u8> = p
        .measures
        .iter()
        .flat_map(|m| m.bar_marks.iter())
        .map(|bm| match bm.content {
            BarMarkContent::Glyph { count, .. } => count,
            _ => 0,
        })
        .collect();
    assert_eq!(counts, [1, 1, 2]);
    assert_eq!(p.measures[1].mark, Some(RehearsalMark::Number(1)));
    assert_eq!(p.measures[3].mark, Some(RehearsalMark::Number(2)));
}

#[test]
fn the_front_refuses_bar_marks_it_cannot_place() {
    let refused = |asm: &str| {
        front::build(&four_bars(asm))
            .err()
            .map(|e| e.code)
            .unwrap_or_else(|| panic!("accepted: {asm}"))
    };
    let end = "\\bar \"|.\"";
    for (asm, code) in [
        // At the end of no bar, at the start of no bar.
        (format!("\\codaMark \\default \\m.1 | \\m.2 | \\m.3 | \\m.4 | {end}"), "front.placement"),
        (format!("\\jump \"D.C.\" \\m.1 | \\m.2 | \\m.3 | \\m.4 | {end}"), "front.placement"),
        (format!("\\m.1 | \\m.2 | \\m.3 | \\m.4 | \\textMark \"x\" {end}"), "front.placement"),
        // Two of one kind at one bar line.
        (format!("\\m.1 | \\jump \"a\" \\jump \"b\" \\m.2 | \\m.3 | \\m.4 | {end}"), "front.mark"),
        (format!("\\m.1 | \\segnoMark \\default \\segnoMark \\default \\m.2 | \\m.3 | \\m.4 | {end}"), "front.mark"),
        // A third sign.
        (format!("\\m.1 | \\segnoMark 2 \\m.2 | \\segnoMark \\default \\m.3 | \\m.4 | {end}"), "front.mark"),
        (format!("\\m.1 | \\codaMark \\default \\m.2 | \\codaMark \\default \\m.3 | \\codaMark \\default \\m.4 | {end}"), "front.mark"),
        // Not a text, not a number.
        (format!("\\m.1 | \\segnoMark 3 \\m.2 | \\m.3 | \\m.4 | {end}"), "front.mark"),
    ] {
        assert_eq!(refused(&asm), code, "{asm}");
    }
    // In a bar.
    let in_bar = four_bars("\\m.1 | \\m.2 | \\m.3 | \\m.4 | \\bar \"|.\"")
        .replace("m.2 = { d''1 }", "m.2 = { d''2 \\fine d''2 }");
    assert_eq!(
        front::build(&in_bar).err().map(|e| e.code),
        Some("front.placement")
    );
    let in_bar = four_bars("\\m.1 | \\m.2 | \\m.3 | \\m.4 | \\bar \"|.\"")
        .replace("m.2 = { d''1 }", "m.2 = { \\segnoMark \\default d''1 }");
    assert_eq!(
        front::build(&in_bar).err().map(|e| e.code),
        Some("front.placement")
    );
}

#[test]
fn streams_write_the_same_marks_or_none() {
    let two = |second: &str| {
        format!(
            "\\version \"2.26.0\"\n\\language \"english\"\n\\header {{ tagline = ##f }}\n\
             a.1 = {{ c''1 }}\nb.1 = {{ c'1 }}\na.2 = {{ d''1 }}\nb.2 = {{ d'1 }}\n\
             up = {{ \\clef treble \\key c \\major \\time 4/4 \\a.1 | \\jump \"D.C.\" \\a.2 | \\bar \"|.\" }}\n\
             down = {{ \\clef treble \\key c \\major \\time 4/4 \\b.1 | {second}\\b.2 | \\bar \"|.\" }}\n\
             \\score {{ << \\new Staff \\up \\new Staff \\down >> \\layout {{}} }}\n"
        )
    };
    // None, or the same: read once, from the first stream.
    for second in ["", "\\jump \"D.C.\" "] {
        let p = piece(&two(second));
        assert_eq!(p.measures[0].bar_marks.len(), 1, "{second:?}");
    }
    // Another: refused.
    for second in ["\\jump \"D.S.\" ", "\\jump \"D.C.\" \\fine "] {
        assert_eq!(
            front::build(&two(second)).err().map(|e| e.code),
            Some("front.mark"),
            "{second:?}"
        );
    }
}
