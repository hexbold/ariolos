use ariolos_engrave::app::{self, Request};
use ariolos_engrave::dump::item_bounds;
use ariolos_engrave::font::MusicFont;
use ariolos_engrave::layout::{Options, PageSetup, View};
use ariolos_engrave::scene::{Role, Shape};
use ariolos_engrave::source::Lines;

const EXAMPLE: &str = include_str!("fixtures/m8/glissando-geometry.ly");

#[test]
fn each_line_has_room_beside_dots_and_signs_and_selects_the_written_mark() {
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        let reply = app::engrave(
            EXAMPLE,
            &Request {
                font,
                ..Default::default()
            },
        )
        .unwrap();
        assert!(reply.warnings.is_empty(), "{:?}", reply.warnings);
        let e = &reply.engraving;
        let mut count = 0;
        for sys in e.pages.iter().flat_map(|p| &p.systems) {
            for item in sys.items.iter().filter(|i| i.role == Role::Glissando) {
                let Shape::Line { x0, x1, y0, y1, .. } = item.shape else {
                    panic!("expected a line")
                };
                assert!(x1 - x0 >= 1.499);
                match e.address(&item.addr).as_str() {
                    "n:mel.1:0/m0" => {
                        assert!(y1 < y0);
                        let glyph = |role| {
                            sys.items
                                .iter()
                                .find(|i| i.role == role)
                                .map(|i| item_bounds(&i.shape, font.font()))
                                .unwrap()
                        };
                        assert!(x0 >= glyph(Role::Dot).x1 + 0.49);
                        assert!(x1 <= glyph(Role::Accidental).x0 - 0.49);
                    }
                    "n:mel.2:0/m0" | "n:mel.3:0/m0" => assert!(y1 > y0),
                    "n:mel.2:2/m0" => assert_eq!(y0, y1),
                    "n:mel.1:2/m0" => assert!(y1 < y0),
                    a => panic!("unexpected source {a}"),
                }
                count += 1;
            }
        }
        assert_eq!(count, 5);
        for a in reply
            .anchors(0, &Lines::new(EXAMPLE))
            .into_iter()
            .filter(|a| a.role == Role::Glissando)
        {
            assert!(
                EXAMPLE.lines().nth(a.line as usize - 1).unwrap()[a.col as usize..]
                    .starts_with(r"\glissando")
            );
        }
    }
}

#[test]
fn a_line_break_preserves_both_pieces_and_their_source_address() {
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        let opts = Options {
            view: View::Pages(PageSetup {
                width_mm: 66.0,
                ..Default::default()
            }),
            ..Default::default()
        };
        let (e, _) = ariolos_engrave::engrave_with_font(EXAMPLE, &opts, font).unwrap();
        let mut appearances = std::collections::HashMap::new();
        for sys in e.pages.iter().flat_map(|p| &p.systems) {
            for item in sys.items.iter().filter(|i| i.role == Role::Glissando) {
                *appearances.entry(e.address(&item.addr)).or_insert(0) += 1;
                let Shape::Line { x0, x1, .. } = item.shape else {
                    panic!()
                };
                assert!(
                    x1 - x0 >= 1.49,
                    "{font:?} {}: {x0}..{x1} system {:?}",
                    e.address(&item.addr),
                    sys.measure_x
                );
            }
        }
        assert_eq!(appearances.len(), 5);
        assert!(appearances.values().any(|&n| n == 2), "{appearances:?}");
    }
}

#[test]
fn the_next_event_must_be_a_single_note_in_the_same_voice() {
    for bad in [
        r"<c' e'>4.\glissando fs'8",
        r"c'4.\glissando <fs' a'>8",
        r"c'4.\glissando r8",
        r"c'4.\glissando s8",
    ] {
        let src = EXAMPLE.replace(r"c'4.\glissando fs'8", bad);
        assert_eq!(
            ariolos_engrave::front::build(&src).unwrap_err().code,
            "music.spanner",
            "{bad}"
        );
    }
    let last = EXAMPLE.replace("mel.4 = { f'1 }", r"mel.4 = { f'1\glissando }");
    assert_eq!(
        ariolos_engrave::front::build(&last).unwrap_err().code,
        "music.spanner"
    );
}

#[test]
fn grace_and_parallel_voices_reach_the_next_written_head() {
    let src = include_str!("fixtures/m8/gliss-grace-branch.ly");
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        let (e, warnings) =
            ariolos_engrave::engrave_with_font(src, &Options::default(), font).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        let lines: Vec<_> = e
            .pages
            .iter()
            .flat_map(|p| &p.systems)
            .flat_map(|s| &s.items)
            .filter(|i| i.role == Role::Glissando)
            .collect();
        assert_eq!(lines.len(), 5);
        for line in lines {
            let Shape::Line { x0, x1, y0, y1, .. } = line.shape else {
                panic!()
            };
            assert!(x1 - x0 >= 1.49, "{} too short", e.address(&line.addr));
            let address = e.address(&line.addr);
            if address == "n:mel.2:2/m0" {
                assert!(y1 > y0, "{address}");
            } else {
                assert!(y1 < y0, "{address}");
            }
        }
    }
}

#[test]
fn broken_lines_keep_their_length_and_clear_courtesy_and_repeated_clefs() {
    let src = include_str!("fixtures/m8/gliss-break-prefix.ly");
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        for width in [54.0, 66.0] {
            let opts = Options {
                view: View::Pages(PageSetup {
                    width_mm: width,
                    ..Default::default()
                }),
                ..Default::default()
            };
            let (e, warnings) = ariolos_engrave::engrave_with_font(src, &opts, font).unwrap();
            assert!(warnings.is_empty(), "{warnings:?}");
            let systems: Vec<_> = e.pages.iter().flat_map(|p| &p.systems).collect();
            assert_eq!(
                systems.len(),
                2,
                "{font:?}, {width}mm must break the two notes"
            );
            for (si, sys) in systems.iter().enumerate() {
                let line = sys
                    .items
                    .iter()
                    .find(|i| i.role == Role::Glissando)
                    .unwrap();
                assert_eq!(e.address(&line.addr), "n:mel.1:0/m0");
                let Shape::Line { x0, x1, .. } = line.shape else {
                    panic!()
                };
                assert!(
                    x1 - x0 >= 1.499,
                    "{font:?}, {width}mm, system {si}: {x0}..{x1}"
                );
                if si == 0 {
                    let courtesy = sys
                        .items
                        .iter()
                        .filter(|i| i.role == Role::Clef)
                        .map(|i| item_bounds(&i.shape, font.font()))
                        .filter(|b| b.x0 > x0)
                        .min_by(|a, b| a.x0.total_cmp(&b.x0))
                        .unwrap();
                    assert!(
                        x1 <= courtesy.x0 - 0.14,
                        "outgoing line crosses courtesy clef"
                    );
                } else {
                    let last_sign = sys
                        .items
                        .iter()
                        .filter(|i| {
                            matches!(
                                i.role,
                                Role::Clef | Role::KeySignature | Role::TimeSignature
                            )
                        })
                        .map(|i| item_bounds(&i.shape, font.font()).x1)
                        .reduce(f32::max)
                        .unwrap();
                    assert!(
                        x0 >= last_sign + 0.49,
                        "incoming line starts inside preamble"
                    );
                    assert!(
                        x0 >= sys.measure_x[0].0,
                        "incoming line starts before the music body"
                    );
                }
            }
        }
    }
}

#[test]
fn glissando_refuses_unpitched_drum_endpoints() {
    let source = r#"\version "2.26.0"
\language "english"
\header { tagline = ##f }
beat.1 = \drummode { hh2\glissando sn2 }
beat = { \clef percussion \time 4/4 \beat.1 | }
\score { \new DrumStaff \beat \layout {} \midi {} }
"#;
    let error = ariolos_engrave::front::build(source).unwrap_err();
    assert_eq!(error.code, "music.spanner");
    assert!(error.message.contains("pitched"));
}

#[test]
fn same_system_glissandi_leave_changes_of_clef_key_and_time_clear() {
    // The change to bass puts the lower second pitch higher on the page.
    // The two visible halves must still point down.
    let src = include_str!("fixtures/m8/gliss-break-prefix.ly")
        .replace("c'''1", "c'1")
        .replace("cs,1", "a1")
        .replace(
            r"\clef bass \mel.2",
            r"\clef bass \key f \major \time 2/2 \mel.2",
        );
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        let (e, warnings) = ariolos_engrave::engrave_with_font(
            &src,
            &Options {
                view: View::Endless,
                ..Options::default()
            },
            font,
        )
        .unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        let s = &e.pages[0].systems[0];
        let parts: Vec<_> = s
            .items
            .iter()
            .filter(|i| i.role == Role::Glissando)
            .collect();
        assert_eq!(parts.len(), 2);
        for p in &parts {
            assert_eq!(e.address(&p.addr), "n:mel.1:0/m0");
            let Shape::Line { x0, y0, x1, y1, .. } = p.shape else {
                panic!()
            };
            assert!(x1 - x0 >= 1.49 && y1 > y0);
            for sign in s.items.iter().filter(|i| {
                matches!(
                    i.role,
                    Role::Clef | Role::KeySignature | Role::TimeSignature
                )
            }) {
                let b = item_bounds(&sign.shape, font.font());
                assert!(
                    x0 >= b.x1 + 0.14 || x1 <= b.x0 - 0.14,
                    "{font:?}: {x0}..{x1}, {b:?}"
                );
            }
        }
    }
}

#[test]
fn mid_bar_glissando_stops_before_the_new_clef() {
    let src = include_str!("fixtures/m8/glissando.ly")
        .replace(r"c''2\glissando g''2", r"c'2\glissando \clef bass a2");
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        let (e, warnings) =
            ariolos_engrave::engrave_with_font(&src, &Options::default(), font).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        let s = &e.pages[0].systems[0];
        let clef = s
            .items
            .iter()
            .filter(|i| i.role == Role::Clef)
            .map(|i| item_bounds(&i.shape, font.font()).x0)
            .reduce(f32::max)
            .unwrap();
        let p = s.items.iter().find(|i| i.role == Role::Glissando).unwrap();
        let Shape::Line { x0, y0, x1, y1, .. } = p.shape else {
            panic!()
        };
        assert!(x1 <= clef - 0.49 && x1 - x0 >= 1.49 && y1 > y0);
    }
}
