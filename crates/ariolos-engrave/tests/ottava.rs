//! Octave state, bracket geometry, persistence and original setting anchors.

use ariolos_engrave::app::{self, Request};
use ariolos_engrave::dump::item_bounds;
use ariolos_engrave::font::MusicFont;
use ariolos_engrave::front;
use ariolos_engrave::layout::{self, ottavas, Options, PageSetup, View};
use ariolos_engrave::notation;
use ariolos_engrave::scene::{Engraving, Item, MeasurePart, Role, Shape, Target};
use ariolos_engrave::source::Lines;

const UP1: &str = include_str!("fixtures/m8/ott-up1.ly");
const UP2: &str = include_str!("fixtures/m8/ott-up2.ly");
const DOWN1: &str = include_str!("fixtures/m8/ott-down1.ly");
const DOWN2: &str = include_str!("fixtures/m8/ott-down2.ly");
const BREAK: &str = include_str!("fixtures/m8/ott-break.ly");
const SWITCH: &str = include_str!("fixtures/m8/ott-switch.ly");

fn build(src: &str) -> ariolos_engrave::ir::Piece {
    let (p, w) = front::build(src).unwrap();
    assert!(w.is_empty(), "{w:?}");
    p
}

fn items(eng: &Engraving) -> impl Iterator<Item = &Item> {
    eng.pages
        .iter()
        .flat_map(|p| &p.systems)
        .flat_map(|s| &s.items)
}

fn render(src: &str, font: MusicFont, options: &Options) -> Engraving {
    let (eng, w) = ariolos_engrave::engrave_with_font(src, options, font).unwrap();
    assert!(w.is_empty(), "{font:?}: {w:?}");
    eng
}

#[test]
fn four_levels_move_written_heads_but_leave_sounding_pitches_unchanged() {
    for (src, level) in [(UP1, 1i8), (UP2, 2), (DOWN1, -1), (DOWN2, -2)] {
        let p = build(src);
        let plain = build(
            &src.replace(&format!(r"\ottava #{level}"), "")
                .replace(r"\ottava #0", ""),
        );
        let n = notation::notate(&p);
        let nn = notation::notate(&plain);
        for (a, b) in p.measures[0].voices[0]
            .events
            .iter()
            .zip(&plain.measures[0].voices[0].events)
        {
            assert_eq!(a.kind, b.kind);
        }
        for (a, b) in n.measures[0].voices[0]
            .events
            .iter()
            .zip(&nn.measures[0].voices[0].events)
        {
            let (notation::Item::Chord(a), notation::Item::Chord(b)) = (&a.item, &b.item) else {
                panic!()
            };
            assert_eq!(a[0].pos, b[0].pos - 7 * level as i32);
        }
        let spans = ottavas::collect(&p);
        assert_eq!(spans.len(), 1);
        assert_eq!(spans[0].level, level);
        assert_eq!(
            spans[0].end.onset, p.measures[0].length,
            "a stop at the bar end is retained"
        );
    }
}

#[test]
fn state_persists_and_each_explicit_restatement_restarts_its_own_span() {
    let p = build(include_str!("fixtures/m8/ott-open.ly"));
    let spans = ottavas::collect(&p);
    assert_eq!(spans.len(), 1);
    assert_eq!(spans[0].end.measure, 3);
    assert!(p.measures.iter().all(|m| m.staves[0].ottava == 1));
    let visibility = layout::visibility::Visibility::new(&p, layout::visibility::HideEmpty::All);
    assert!(
        !visibility.busy(1, 0),
        "an ottava alone must not keep a resting staff"
    );

    let p = build(include_str!("fixtures/m8/ott-restate.ly"));
    let spans = ottavas::collect(&p);
    assert_eq!(spans.len(), 3);
    assert!(spans.iter().all(|s| s.level == 1));
    assert_eq!(
        spans.iter().map(|s| s.target).collect::<Vec<_>>(),
        [
            Target::Measure {
                label: 1,
                part: MeasurePart::Ottava(0)
            },
            Target::Measure {
                label: 1,
                part: MeasurePart::OttavaChange {
                    staff: 0,
                    change: 0
                }
            },
            Target::Measure {
                label: 2,
                part: MeasurePart::Ottava(0)
            },
        ]
    );
}

#[test]
fn both_fonts_draw_the_number_and_hook_on_the_correct_side_clear_of_notes() {
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        for (src, level) in [(UP1, 1i8), (UP2, 2), (DOWN1, -1), (DOWN2, -2)] {
            let eng = render(src, font, &Options::default());
            let bracket: Vec<_> = items(&eng).filter(|i| i.role == Role::Ottava).collect();
            let texts: Vec<_> = bracket
                .iter()
                .filter_map(|i| match &i.shape {
                    Shape::Text { text, .. } => Some(text.as_str()),
                    _ => None,
                })
                .collect();
            assert_eq!(texts, [if level.abs() == 2 { "15" } else { "8" }]);
            let hooks: Vec<_> = bracket
                .iter()
                .filter_map(|i| match i.shape {
                    Shape::Line { x0, y0, x1, y1, .. } if (x1 - x0).abs() < 1e-5 => {
                        Some((x0, y0, y1))
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(hooks.len(), 1);
            let hook = hooks[0];
            assert!(((hook.2 - hook.1).abs() - ottavas::hook(level)).abs() < 1e-4);
            assert_eq!(hook.2 > hook.1, level > 0, "hook points towards the staff");
            let heads: Vec<_> = items(&eng)
                .filter(|i| i.role == Role::NoteHead)
                .map(|i| item_bounds(&i.shape, font.font()))
                .collect();
            let right = heads.iter().map(|b| b.x1).fold(f32::NEG_INFINITY, f32::max);
            assert!(hook.0 >= right + ottavas::END_PAD - 0.05);
            let first = heads.iter().map(|b| b.x0).fold(f32::INFINITY, f32::min);
            let number = bracket
                .iter()
                .find(|i| matches!(i.shape, Shape::Text { .. }))
                .unwrap();
            let number = item_bounds(&number.shape, font.font());
            assert!((number.x0 - first).abs() < 0.12);
            for item in bracket {
                let b = item_bounds(&item.shape, font.font());
                for ink in items(&eng).filter(|i| {
                    matches!(
                        i.role,
                        Role::NoteHead | Role::Stem | Role::Beam | Role::Slur | Role::Articulation
                    )
                }) {
                    let r = item_bounds(&ink.shape, font.font());
                    if b.x0 < r.x1 && b.x1 > r.x0 {
                        assert!(
                            if level > 0 {
                                b.y1 + 0.45 <= r.y0
                            } else {
                                r.y1 + 0.45 <= b.y0
                            },
                            "{font:?} level {level}: octave overlaps {:?}",
                            ink.role
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn changing_levels_and_grand_staffs_keep_separate_setting_targets() {
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        for (src, expected) in [
            (SWITCH, 2),
            (include_str!("fixtures/m8/ott-piano.ly"), 2),
            (include_str!("fixtures/m8/ott-voices.ly"), 1),
            (include_str!("fixtures/m8/ott-restate.ly"), 3),
        ] {
            let eng = render(src, font, &Options::default());
            let numbers: Vec<_> = items(&eng)
                .filter(|i| i.role == Role::Ottava && matches!(i.shape, Shape::Text { .. }))
                .collect();
            assert_eq!(numbers.len(), expected);
            let mut targets: Vec<_> = numbers.iter().map(|i| i.addr.target).collect();
            targets.dedup();
            assert_eq!(targets.len(), expected);
        }
    }
}

#[test]
fn broken_brackets_repeat_the_number_but_only_the_last_piece_closes() {
    let options = Options {
        view: View::Pages(PageSetup {
            width_mm: 90.0,
            ..PageSetup::default()
        }),
        ..Options::default()
    };
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        let eng = render(BREAK, font, &options);
        let systems: Vec<_> = eng.pages.iter().flat_map(|p| &p.systems).collect();
        assert!(systems.len() >= 3);
        for (k, sys) in systems.iter().enumerate() {
            let ott: Vec<_> = sys
                .items
                .iter()
                .filter(|i| i.role == Role::Ottava)
                .collect();
            assert_eq!(
                ott.iter()
                    .filter(|i| matches!(i.shape, Shape::Text { .. }))
                    .count(),
                1
            );
            assert!(ott.iter().all(|i| eng.address(&i.addr) == "m:1/ottava@0"));
            let hooks = ott
                .iter()
                .filter(|i| matches!(i.shape, Shape::Line { x0, x1, .. } if (x0-x1).abs()<1e-5))
                .count();
            assert_eq!(hooks, usize::from(k + 1 == systems.len()));
        }
    }
}

#[test]
fn source_anchors_select_the_actual_setting_and_survive_system_continuation() {
    for (src, expected) in [(SWITCH, 2), (BREAK, 1)] {
        for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
            let app = app::engrave(
                src,
                &Request {
                    font,
                    staff_space_mm: Some(2.6),
                    ..Request::default()
                },
            )
            .unwrap();
            let lines = Lines::new(src);
            let anchors: Vec<_> = (0..app.engraving.pages.len())
                .flat_map(|p| app.anchors(p, &lines))
                .filter(|a| a.role == Role::Ottava)
                .collect();
            assert!(anchors.len() >= expected);
            let mut offsets = Vec::new();
            for anchor in anchors {
                let line = src.lines().nth(anchor.line as usize - 1).unwrap();
                let token: String = line.chars().skip(anchor.col as usize).take(7).collect();
                assert_eq!(token, r"\ottava");
                offsets.push((anchor.line, anchor.col));
            }
            offsets.sort();
            offsets.dedup();
            assert_eq!(offsets.len(), expected);
        }
    }
}

#[test]
fn texts_and_dynamics_clear_the_bracket_that_already_clears_articulations() {
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        let eng = render(
            include_str!("fixtures/m8/ott-text.ly"),
            font,
            &Options::default(),
        );
        let ott: Vec<_> = items(&eng)
            .filter(|i| i.role == Role::Ottava)
            .map(|i| item_bounds(&i.shape, font.font()))
            .collect();
        for item in items(&eng)
            .filter(|i| matches!(i.role, Role::Text | Role::Dynamic | Role::Articulation))
        {
            let r = item_bounds(&item.shape, font.font());
            for b in &ott {
                if r.x0 < b.x1 && r.x1 > b.x0 {
                    let white = if item.role == Role::Articulation {
                        r.y0 - b.y1
                    } else {
                        b.y0 - r.y1
                    };
                    assert!(
                        white >= 0.18,
                        "{font:?}: {:?} collides with ottava, white {white}",
                        item.role
                    );
                }
            }
        }
    }
}

#[test]
fn changing_ottava_keeps_accidental_memory_and_an_active_clef_change() {
    let p = build(include_str!("fixtures/m8/ott-acc.ly"));
    let n = notation::notate(&p);
    let accidentals: Vec<_> = n.measures[0].voices[0]
        .events
        .iter()
        .map(|e| {
            let notation::Item::Chord(h) = &e.item else {
                panic!()
            };
            h[0].accidental.is_some()
        })
        .collect();
    assert_eq!(accidentals, [true, false, false, false]);
    let src = include_str!("fixtures/m8/ott-clef.ly");
    let p = build(src);
    let plain = build(&src.replace(r"\ottava #1", "").replace(r"\ottava #0", ""));
    let n = notation::notate(&p);
    let base = notation::notate(&plain);
    for (a, b) in n.measures[0].voices[0]
        .events
        .iter()
        .zip(&base.measures[0].voices[0].events)
    {
        let (notation::Item::Chord(a), notation::Item::Chord(b)) = (&a.item, &b.item) else {
            panic!()
        };
        assert_eq!(
            a[0].pos,
            b[0].pos - 7,
            "changing clef does not clear the octave level"
        );
    }
}

#[test]
fn brackets_start_at_the_correct_grace_phase_of_their_written_setting() {
    let src = include_str!("fixtures/m8/ott-grace.ly");
    let p = build(src);
    let spans = ottavas::prepare(&p);
    assert_eq!(spans.len(), 3);
    assert_eq!(
        spans.iter().map(|s| s.first.grace).collect::<Vec<_>>(),
        [
            ariolos_score::frac::Frac::new(-1, 16),
            Some(ariolos_score::frac::Frac::ZERO),
            ariolos_score::frac::Frac::new(-1, 16)
        ]
    );
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        let eng = render(src, font, &Options::endless());
        for (bar, first, part) in [(1, 0, ""), (2, 1, ".0"), (3, 1, ".0")] {
            let addr = format!("m:{bar}/ottava@0{part}");
            let number = items(&eng)
                .find(|i| {
                    i.role == Role::Ottava
                        && eng.address(&i.addr) == addr
                        && matches!(i.shape, Shape::Text { .. })
                })
                .unwrap();
            let head = items(&eng)
                .find(|i| {
                    i.role == Role::NoteHead
                        && eng.address(&i.addr) == format!("n:mel.{bar}:{first}/h0")
                })
                .unwrap();
            let number = item_bounds(&number.shape, font.font());
            let head = item_bounds(&head.shape, font.font());
            assert!(
                (number.x0 - head.x0).abs() < 0.12,
                "{font:?} bar {bar}: bracket must begin at the first included grace/main note"
            );
        }
    }
}
