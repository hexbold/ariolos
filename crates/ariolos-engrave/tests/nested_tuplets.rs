//! Nested and long tuplets, their independent ink and exact source targets.

use std::collections::HashSet;
use std::path::PathBuf;

use ariolos_engrave::app::{self, Request};
use ariolos_engrave::dump::item_bounds;
use ariolos_engrave::font::MusicFont;
use ariolos_engrave::scene::{Engraving, EventPart, Item, Role, Shape, Target};
use ariolos_engrave::source::Lines;
use ariolos_engrave::{checks, front};

fn fixture(name: &str) -> String {
    std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/m8")
            .join(format!("{name}.ly")),
    )
    .unwrap()
}

fn items(eng: &Engraving) -> impl Iterator<Item = &Item> {
    eng.pages
        .iter()
        .flat_map(|p| &p.systems)
        .flat_map(|s| &s.items)
}

fn keywords(src: &str) -> Vec<usize> {
    src.match_indices("\\tuplet")
        .map(|(byte, _)| src[..byte].chars().count())
        .collect()
}

fn simple(music: &str) -> String {
    format!(
        r#"\version "2.26.0"
\language "english"
\header {{ tagline = ##f }}
mel.1 = {{ {music} }}
melody = {{ \clef treble \key c \major \time 4/4 \mel.1 | }}
\score {{ \new Staff \melody \layout {{}} \midi {{}} }}
"#
    )
}

#[test]
fn nested_tuplet_ink_is_separate_in_both_fonts_and_views() {
    for (name, count) in [
        ("tuplet-nested-starts", 8),
        ("nested3", 6),
        ("tuplet-six", 2),
        ("../m4/tuplets-nested", 4),
    ] {
        let src = fixture(name);
        for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
            for endless in [false, true] {
                let e = app::engrave(
                    &src,
                    &Request {
                        font,
                        endless,
                        ..Request::default()
                    },
                )
                .unwrap();
                assert!(e.warnings.is_empty(), "{name}: {:?}", e.warnings);
                let numbers: Vec<_> = items(&e.engraving)
                    .filter(|it| it.role == Role::Tuplet && matches!(it.shape, Shape::Text { .. }))
                    .collect();
                assert_eq!(numbers.len(), count, "{name}, {font:?}");
                let targets: HashSet<_> = numbers.iter().map(|it| it.addr.target).collect();
                assert_eq!(targets.len(), count, "independent number addresses: {name}");
                for sys in e.engraving.pages.iter().flat_map(|p| &p.systems) {
                    let tuplets: Vec<_> = sys
                        .items
                        .iter()
                        .filter(|it| it.role == Role::Tuplet)
                        .collect();
                    for (i, a) in tuplets.iter().enumerate() {
                        for b in &tuplets[i + 1..] {
                            if a.addr.target != b.addr.target && a.staff == b.staff {
                                let overlap = item_bounds(&a.shape, font.font())
                                    .overlap(&item_bounds(&b.shape, font.font()));
                                assert!(
                                    overlap < 1e-4,
                                    "{name}, {font:?}: {:?} overlaps {:?} by {overlap}",
                                    a.shape,
                                    b.shape
                                );
                            }
                        }
                    }
                }
                let findings = checks::check(&e.engraving, font.font());
                assert!(findings.is_empty(), "{name}, {font:?}: {findings:?}");
            }
        }
    }
}

#[test]
fn outer_tuplets_get_brackets_even_when_their_event_spans_are_equal() {
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        let e = app::engrave(
            &fixture("nested3"),
            &Request {
                font,
                ..Request::default()
            },
        )
        .unwrap();
        for addr in ["n:mel.2:0/tuplet", "n:mel.2:0/tuplet.1"] {
            let group: Vec<_> = items(&e.engraving)
                .filter(|it| e.engraving.address(&it.addr) == addr)
                .collect();
            assert_eq!(
                group
                    .iter()
                    .filter(|it| matches!(it.shape, Shape::Line { .. }))
                    .count(),
                4,
                "{font:?}: {addr}"
            );
        }
    }
}

#[test]
fn common_starts_and_later_starts_map_each_level_to_its_own_keyword() {
    // Both source paths use the same valid strict fixture, including the grace at
    // a shared start. Lexer-only comments and empty groups live in source.rs tests.
    let src = fixture("tuplet-nested-starts");
    let positions = keywords(&src);
    let (_, warnings, sources) = front::build_with_sources(&src).unwrap();
    assert!(warnings.is_empty());
    for (id, expected) in [
        ("mel.1:0", vec![positions[0], positions[1]]),
        ("mel.2:0", vec![positions[2]]),
        ("mel.2:1", vec![positions[3]]),
        ("mel.3:0", vec![positions[4], positions[5]]),
        ("mel.4:0", vec![positions[6], positions[7]]),
    ] {
        assert_eq!(
            sources.events[id].tuplets,
            expected.into_iter().map(Some).collect::<Vec<_>>(),
            "{id}"
        );
    }
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        let e = app::engrave(
            &src,
            &Request {
                font,
                ..Request::default()
            },
        )
        .unwrap();
        let lines = Lines::new(&src);
        let anchors: Vec<_> = (0..e.engraving.pages.len())
            .flat_map(|p| e.anchors(p, &lines))
            .filter(|a| a.role == Role::Tuplet)
            .collect();
        assert_eq!(anchors.len(), positions.len());
        for (addr, offset) in [
            ("n:mel.1:0/tuplet", positions[0]),
            ("n:mel.1:0/tuplet.1", positions[1]),
            ("n:mel.2:0/tuplet", positions[2]),
            ("n:mel.2:1/tuplet", positions[3]),
            ("n:mel.3:0/tuplet", positions[4]),
            ("n:mel.3:0/tuplet.1", positions[5]),
            ("n:mel.4:0/tuplet", positions[6]),
            ("n:mel.4:0/tuplet.1", positions[7]),
        ] {
            let a = anchors
                .iter()
                .find(|a| a.addr == addr)
                .unwrap_or_else(|| panic!("{font:?}: no {addr}"));
            assert_eq!(
                (a.line, a.col, a.end_col),
                lines.position(offset).unwrap(),
                "{addr}"
            );
        }
    }
}

#[test]
fn three_shared_levels_keep_distinct_source_targets() {
    let src = fixture("nested3");
    let positions = keywords(&src);
    let (_, _, sources) = front::build_with_sources(&src).unwrap();
    assert_eq!(
        sources.events["mel.1:0"].tuplets,
        positions[..3].iter().copied().map(Some).collect::<Vec<_>>()
    );
    assert_eq!(
        sources.events["mel.2:0"].tuplets,
        positions[3..].iter().copied().map(Some).collect::<Vec<_>>()
    );
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        let e = app::engrave(
            &src,
            &Request {
                font,
                ..Request::default()
            },
        )
        .unwrap();
        let lines = Lines::new(&src);
        let anchors: Vec<_> = (0..e.engraving.pages.len())
            .flat_map(|p| e.anchors(p, &lines))
            .filter(|a| a.role == Role::Tuplet)
            .collect();
        for bar in 1..=2 {
            for depth in 0..3 {
                let suffix = if depth == 0 {
                    "/tuplet".into()
                } else {
                    format!("/tuplet.{depth}")
                };
                let addr = format!("n:mel.{bar}:0{suffix}");
                let a = anchors.iter().find(|a| a.addr == addr).unwrap();
                let offset = positions[(bar - 1) * 3 + depth];
                assert_eq!((a.line, a.col, a.end_col), lines.position(offset).unwrap());
            }
        }
    }
}

#[test]
fn single_event_tuplets_render_without_panicking_and_keep_the_old_address() {
    for event in ["c'4.", "<c' e'>4.", "r4."] {
        let src = simple(&format!("\\tuplet 3/2 {{ {event} }} d'2."));
        for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
            let e = app::engrave(
                &src,
                &Request {
                    font,
                    ..Request::default()
                },
            )
            .unwrap();
            assert!(e.warnings.is_empty());
            let tuplets: Vec<_> = items(&e.engraving)
                .filter(|it| it.role == Role::Tuplet)
                .collect();
            assert_eq!(tuplets.len(), 5, "one number and four bracket strokes");
            for it in tuplets {
                assert!(matches!(
                    it.addr.target,
                    Target::Event {
                        part: EventPart::Tuplet(0),
                        ..
                    }
                ));
                assert_eq!(e.engraving.address(&it.addr), "n:mel.1:0/tuplet");
                let b = item_bounds(&it.shape, font.font());
                assert!([b.x0, b.y0, b.x1, b.y1].iter().all(|n| n.is_finite()));
            }
        }
    }
}
