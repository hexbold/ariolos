//! Written beam groups, voice-local automatic state and rendered ownership.

use std::path::PathBuf;

use ariolos_engrave::app::{self, Request};
use ariolos_engrave::font::MusicFont;
use ariolos_engrave::ir::{BeamMark, Piece};
use ariolos_engrave::layout::Options;
use ariolos_engrave::scene::{EventPart, Role, Shape, Target};
use ariolos_engrave::source::Lines;
use ariolos_engrave::{checks, front, notation};

fn fixture(name: &str) -> String {
    std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/m8/{name}.ly")),
    )
    .unwrap()
}

fn score(body: &str) -> String {
    format!(
        r#"\version "2.26.0"
\language "english"
\header {{ tagline = ##f }}
mel.1 = {{ {body} }}
mel = {{ \clef treble \key c \major \time 4/4 \mel.1 | }}
\score {{ \new Staff \with {{ midiInstrument = "violin" }} \mel \layout {{}} \midi {{}} }}"#
    )
}

fn build(src: &str) -> Piece {
    let (p, w) = front::build(src).unwrap();
    assert!(w.is_empty(), "{w:?}");
    p
}

fn groups(p: &Piece) -> Vec<Vec<Vec<usize>>> {
    notation::notate(p)
        .measures
        .iter()
        .map(|m| m.voices[0].beams.iter().map(|b| b.events.clone()).collect())
        .collect()
}

#[test]
fn written_groups_override_meter_and_tuplets_but_not_their_neighbors() {
    for (name, want) in [
        (
            "beam-manual",
            vec![vec![0, 1, 2, 3], vec![4, 5], vec![6, 7]],
        ),
        ("beam-long", vec![(0..8).collect()]),
        ("beam-tuplet", vec![(0..5).collect()]),
        (
            "beam-poly",
            vec![
                vec![0, 1, 2, 3],
                vec![4, 5, 6, 7],
                vec![9, 10, 11, 12, 13],
                vec![14, 15],
            ],
        ),
        (
            "beam-grace",
            vec![vec![0, 6], vec![1, 2], vec![4, 5], vec![8, 9]],
        ),
        ("no-beam", vec![vec![2, 3]]),
        ("no-beam2", vec![vec![2, 3], vec![6, 7]]),
        ("auto-beam", vec![vec![4, 5, 6, 7]]),
    ] {
        let p = build(&fixture(name));
        assert_eq!(groups(&p), vec![want], "{name}");
    }
    let p = build(&fixture("beam-long"));
    let n = notation::notate(&p);
    let b = &n.measures[0].voices[0].beams[0];
    assert_eq!(b.counts, vec![2; 8]);
    assert_eq!(
        b.segments
            .iter()
            .map(|s| (s.level, s.first, s.last, s.hook))
            .collect::<Vec<_>>(),
        [(1, 0, 7, None), (2, 0, 7, None)]
    );
    let plain = fixture("beam-long").replace(['[', ']'], "");
    assert_eq!(
        groups(&build(&plain)),
        vec![vec![vec![0, 1, 2, 3], vec![4, 5, 6, 7]]]
    );
}

#[test]
fn automatic_state_persists_across_bars_and_assembly_settings() {
    let p = build(&fixture("auto-beam-bars"));
    assert_eq!(
        groups(&p),
        vec![
            vec![],
            vec![vec![0, 1, 2, 3]],
            vec![vec![0, 1, 2, 3], vec![4, 5, 6, 7]],
            vec![vec![0, 1, 2, 3]],
            vec![],
        ]
    );
    assert!(p.measures[0].voices[0]
        .events
        .iter()
        .all(|e| e.beam == Some(BeamMark::Off)));
    assert!(p.measures[4].voices[0]
        .events
        .iter()
        .all(|e| e.beam == Some(BeamMark::Off)));
    let p = build(&score(
        r"\autoBeamOff << { c''8[ d''8] e''4 f''2 } \\ { c'8 d'8 e'4 f'2 } >>",
    ));
    assert_eq!(groups(&p), vec![vec![vec![0, 1]]]);
    assert!(p.measures[0].voices[0].events[4..6]
        .iter()
        .all(|e| e.beam == Some(BeamMark::Off)));
}

#[test]
fn manual_melisma_captures_the_opening_state_and_includes_the_end() {
    for (body, held) in [
        (
            r"\autoBeamOff c''8[ d''8 \autoBeamOn e''8 f''8] g''2",
            vec![false, true, true, true, false],
        ),
        (r"c''8[ d''8 \autoBeamOff e''8 f''8] g''2", vec![false; 5]),
        (
            r"\autoBeamOff c''8[ \grace { d''16[ e''16] } f''8] g''2.",
            vec![false, false, false, true, false],
        ),
    ] {
        let p = build(&score(body));
        assert_eq!(
            p.measures[0].voices[0]
                .events
                .iter()
                .map(|e| e.beam_holds)
                .collect::<Vec<_>>(),
            held,
            "{body}"
        );
    }
    let p = build(&score(r"\tuplet 3/2 { c''8[ d''8 e''8 }] f''2."));
    assert_eq!(
        groups(&p),
        vec![vec![vec![0, 1, 2]]],
        "tuplet posts close the last event"
    );
    let p = build(&score(
        r"\autoBeamOff \tuplet 3/2 { c''8 d''8 e''8 }[ f''8] g''8 a''2",
    ));
    assert_eq!(
        groups(&p),
        vec![vec![vec![2, 3]]],
        "tuplet posts can open a group"
    );
}

#[test]
fn direct_front_refuses_broken_groups_and_nested_auto_commands() {
    for body in [
        "c''8[ d''8 e''2.",
        "c''8] d''8 e''2.",
        "c''8[] d''8 e''2.",
        "c''8[ d''8][ e''8 f''8] g''2",
        "c''8[ d''8[ e''8] f''8] g''2",
        "c''8[ r8 e''8 f''8] g''2",
        "c''8[ s8 e''8 f''8] g''2",
        "c''8[ d''4 e''8] f''2",
        "c''4[ d''4] e''2",
        r"c''8[ d''8\noBeam e''8 f''8] g''2",
        r"\grace { c''16[ d''16 } e''1",
        r"c''8[ << { d''8] e''4 f''2 } \\ { d'8 e'4 f'2 } >>",
        r"\repeat tremolo 8 { c''16[ d''16] }",
        r"\tuplet 3/2 { c''8[ d''8 e''8] }] f''2.",
    ] {
        let err = front::build(&score(body)).unwrap_err();
        assert_eq!(err.code, "front.beam", "{body}: {err}");
    }
    for body in [
        r"\tuplet 3/2 { \autoBeamOff c''8 d''8 e''8 } f''2.",
        r"\grace { \autoBeamOn c''16 d''16 } e''1",
        r"<< { \autoBeamOff c''1 } \\ { c'1 } >>",
    ] {
        assert_eq!(
            front::build(&score(body)).unwrap_err().code,
            "front.placement",
            "{body}"
        );
    }
    build(&score(r"r4\noBeam s4\noBeam c''4\noBeam d''4"));
}

#[test]
fn continuous_secondary_beams_and_source_ownership_survive_both_fonts_and_views() {
    let src = fixture("beam-long");
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        for opts in [Options::default(), Options::endless()] {
            let (eng, warnings) = ariolos_engrave::engrave_with_font(&src, &opts, font).unwrap();
            assert!(warnings.is_empty(), "{warnings:?}");
            assert!(checks::check(&eng, font.font()).is_empty(), "{font:?}");
            let items: Vec<_> = eng
                .pages
                .iter()
                .flat_map(|p| &p.systems)
                .flat_map(|s| &s.items)
                .collect();
            let beams: Vec<_> = items.iter().filter(|it| it.role == Role::Beam).collect();
            assert_eq!(beams.len(), 2);
            for beam in beams {
                let Target::Event {
                    element,
                    part: EventPart::Beam,
                } = &beam.addr.target
                else {
                    panic!("beam owns first source event")
                };
                assert_eq!(eng.elements[*element as usize].id, "mel.1:0");
                let Shape::Polygon { points } = &beam.shape else {
                    panic!("beam polygon")
                };
                let left = points.iter().map(|p| p.0).fold(f32::MAX, f32::min);
                let right = points.iter().map(|p| p.0).fold(f32::MIN, f32::max);
                let stems: Vec<_> = items.iter().filter(|it| it.role == Role::Stem).collect();
                assert_eq!(stems.len(), 8);
                for stem in stems {
                    let Shape::Line { x0, .. } = stem.shape else {
                        panic!("stem line")
                    };
                    assert!(
                        left - 0.2 <= x0 && x0 <= right + 0.2,
                        "every stem meets both full beams"
                    );
                }
            }
        }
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
            .collect();
        for (index, token) in [(0, "c''"), (7, "c'''"), (8, "r")] {
            let suffix = if index == 8 { "" } else { "/h0" };
            let addr = format!("n:mel.1:{index}{suffix}");
            let a = anchors
                .iter()
                .find(|a| a.addr == addr)
                .unwrap_or_else(|| panic!("missing {addr}"));
            let actual: String = src
                .lines()
                .nth(a.line as usize - 1)
                .unwrap()
                .chars()
                .skip(a.col as usize)
                .take(token.len())
                .collect();
            assert_eq!(actual, token);
        }
    }
}

#[test]
fn combining_keeps_different_groups_and_removes_hidden_twins_beams() {
    use ariolos_engrave::combine::{self, PairSpec, Spec};
    use ariolos_engrave::ir::EventKind;
    let a = "c''8[ d''8 e''8 f''8 g''8 a''8 b''8 c'''8]";
    for (b, equal) in [
        (a, true),
        ("c''8[ d''8 e''8 f''8] g''8[ a''8 b''8 c'''8]", false),
    ] {
        let src = format!(
            r#"\version "2.26.0"
\language "english"
\header {{ tagline = ##f }}
up.1 = {{ {a} }}
down.1 = {{ {b} }}
up = {{ \clef treble \key c \major \time 4/4 \up.1 | }}
down = {{ \clef treble \key c \major \time 4/4 \down.1 | }}
\score {{ << \new Staff \with {{ midiInstrument = "flute" }} \up \new Staff \with {{ midiInstrument = "flute" }} \down >> \layout {{}} \midi {{}} }}"#
        );
        let p = build(&src);
        let spec = Spec {
            pairs: vec![PairSpec {
                streams: ["up".into(), "down".into()],
                name: None,
                short: None,
            }],
            ..Spec::default()
        };
        let result = combine::apply(&p, &spec);
        assert_eq!(result.pairs.len(), 1);
        let lower = &result.piece.measures[0].voices[1].events;
        assert!(lower
            .iter()
            .all(|e| matches!(e.kind, EventKind::Spacer) == equal));
        if equal {
            assert!(lower.iter().all(|e| e.beam.is_none() && !e.beam_holds));
        }
        let n = notation::notate(&result.piece);
        assert_eq!(n.measures[0].voices[0].beams.len(), 1);
        assert_eq!(
            n.measures[0].voices[1].beams.len(),
            if equal { 0 } else { 2 }
        );
    }
}
