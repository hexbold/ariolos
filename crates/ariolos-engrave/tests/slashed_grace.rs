//! Acciaccatura-sized slashes without an implicit slur, with editable source anchors.

use std::path::PathBuf;

use ariolos_engrave::app::{self, Request};
use ariolos_engrave::dump::item_bounds;
use ariolos_engrave::font::MusicFont;
use ariolos_engrave::ir::GraceKind;
use ariolos_engrave::layout::columns::GRACE_SCALE;
use ariolos_engrave::layout::Options;
use ariolos_engrave::scene::{Engraving, EventPart, Item, Role, Shape, Target};
use ariolos_engrave::source::Lines;
use ariolos_engrave::{checks, front, notation};

fn fixture(name: &str) -> String {
    std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/m8/{name}.ly")),
    )
    .unwrap()
}

fn items(e: &Engraving) -> impl Iterator<Item = &Item> {
    e.pages
        .iter()
        .flat_map(|p| &p.systems)
        .flat_map(|s| &s.items)
}

fn line(it: &Item) -> (f32, f32, f32, f32, f32) {
    let Shape::Line {
        x0,
        y0,
        x1,
        y1,
        width,
    } = it.shape
    else {
        panic!("expected a line")
    };
    (x0, y0, x1, y1, width)
}

#[test]
fn slashed_graces_keep_the_main_onset_and_written_duration() {
    let (piece, warnings) = front::build(&fixture("slashed-grace-multi")).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    let events = &piece.measures[0].voices[0].events;
    assert_eq!(events.len(), 5);
    for e in &events[..3] {
        assert_eq!(e.grace, Some(GraceKind::Slashed));
        assert!(e.dur.is_zero());
        assert_eq!(e.onset, events[3].onset);
        assert_eq!(e.written.base, 4, "the printed sixteenth is preserved");
    }
    assert_eq!(events[3].grace, None);
    assert_eq!(
        events[4].src.index, 4,
        "graces retain their source event slots"
    );
}

#[test]
fn adjacent_grace_commands_keep_their_own_implicit_slur_endpoints() {
    let src = fixture("slashed-grace-adjacent");
    let (piece, warnings) = front::build(&src).unwrap();
    assert!(warnings.is_empty());
    let slurs = ariolos_engrave::layout::slurs::collect(&piece, &notation::notate(&piece));
    let endpoints: Vec<_> = slurs
        .iter()
        .map(|s| (s.start.measure, s.start.event, s.end.event))
        .collect();
    assert_eq!(
        endpoints,
        [
            (0, 0, 1),
            (1, 1, 2),
            (2, 0, 2),
            (2, 2, 4),
            (3, 0, 1),
            (4, 0, 2),
            (8, 0, 2)
        ]
    );
    assert!(slurs.iter().all(|s| s.grace));
    // All notes inside a multi-note block remain obstacles along that slur's path.
    assert_eq!(
        slurs[2].events.iter().map(|e| e.event).collect::<Vec<_>>(),
        [0, 1, 2]
    );
    assert_eq!(
        slurs[3].events.iter().map(|e| e.event).collect::<Vec<_>>(),
        [2, 3, 4]
    );
    assert_eq!(
        piece.measures[2].voices[0]
            .grace_groups
            .iter()
            .map(|g| (g.first, g.last))
            .collect::<Vec<_>>(),
        [(0, 1), (2, 3)]
    );
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        for opts in [Options::default(), Options::endless()] {
            let (eng, warnings) = ariolos_engrave::engrave_with_font(&src, &opts, font).unwrap();
            assert!(warnings.is_empty(), "{font:?}: {warnings:?}");
            assert!(checks::check(&eng, font.font()).is_empty());
            assert_eq!(
                items(&eng).filter(|it| it.role == Role::Slur).count(),
                7,
                "{font:?}"
            );
        }
    }
}

#[test]
fn adjacent_blocks_keep_separate_beams_and_each_slashed_block_keeps_its_slash() {
    let src = fixture("slashed-grace-adjacent");
    let (piece, _) = front::build(&src).unwrap();
    let notated = notation::notate(&piece);
    let beams = |bar: usize| {
        notated.measures[bar].voices[0]
            .beams
            .iter()
            .map(|b| b.events.clone())
            .collect::<Vec<_>>()
    };
    for bar in [0, 1, 3, 5, 6] {
        assert!(
            beams(bar).is_empty(),
            "bar {}: adjacent singles keep their flags",
            bar + 1
        );
    }
    for bar in [2, 7, 8, 9] {
        assert_eq!(beams(bar), [vec![0, 1], vec![2, 3]], "bar {}", bar + 1);
    }
    assert_eq!(beams(4), [vec![0, 1]], "the one-block control stays beamed");
    let mut expected = [
        "n:mel.1:0",
        "n:mel.1:1",
        "n:mel.2:0",
        "n:mel.2:1",
        "n:mel.3:0",
        "n:mel.3:2",
        "n:mel.4:1",
        "n:mel.5:0",
        "n:mel.6:1",
        "n:mel.7:0",
        "n:mel.7:1",
        "n:mel.8:2",
        "n:mel.9:2",
        "n:mel.10:0",
        "n:mel.10:2",
    ]
    .map(str::to_owned)
    .to_vec();
    expected.sort();
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        for opts in [Options::default(), Options::endless()] {
            let (eng, warnings) = ariolos_engrave::engrave_with_font(&src, &opts, font).unwrap();
            assert!(warnings.is_empty());
            let mut slashes: Vec<_> = items(&eng)
                .filter(|it| it.role == Role::GraceSlash)
                .map(|it| eng.address(&it.addr))
                .collect();
            slashes.sort();
            assert_eq!(
                slashes, expected,
                "{font:?}: each written slashed block retains its first stem's slash"
            );
        }
    }
}

#[test]
fn single_and_beamed_slashes_cross_the_stem_without_touching_heads_or_beams() {
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        for name in ["slashed-grace", "slashed-grace-multi"] {
            for opts in [
                Options::default(),
                Options::endless(),
                Options {
                    staff_space_mm: 2.6,
                    ..Options::default()
                },
            ] {
                let (eng, warnings) =
                    ariolos_engrave::engrave_with_font(&fixture(name), &opts, font).unwrap();
                assert!(warnings.is_empty(), "{name}, {font:?}: {warnings:?}");
                assert!(
                    checks::check(&eng, font.font()).is_empty(),
                    "{name}, {font:?}"
                );
                let slashes: Vec<_> = items(&eng)
                    .filter(|it| it.role == Role::GraceSlash)
                    .collect();
                assert_eq!(slashes.len(), if name == "slashed-grace" { 1 } else { 4 });
                // Only the written '(' in bar 4 creates a slur; a slash alone implies none.
                let slurs: Vec<_> = items(&eng).filter(|it| it.role == Role::Slur).collect();
                assert_eq!(slurs.len(), usize::from(name == "slashed-grace-multi"));
                assert!(slurs.iter().all(|s| !s.addr.derived));
                let mut down = false;
                for sys in eng.pages.iter().flat_map(|p| &p.systems) {
                    for slash in sys.items.iter().filter(|it| it.role == Role::GraceSlash) {
                        assert!(matches!(
                            slash.addr.target,
                            Target::Event {
                                part: EventPart::Whole,
                                ..
                            }
                        ));
                        assert!(!slash.addr.derived);
                        let stem = sys
                            .items
                            .iter()
                            .find(|it| it.role == Role::Stem && it.element == slash.element)
                            .unwrap();
                        let (sx, sy0, _, sy1, sw) = line(stem);
                        let (x0, y0, x1, y1, width) = line(slash);
                        assert!(x0.min(x1) < sx && sx < x0.max(x1), "slash crosses stem x");
                        let y = y0 + (y1 - y0) * (sx - x0) / (x1 - x0);
                        assert!(
                            sy0.min(sy1) < y && y < sy0.max(sy1),
                            "slash crosses inside stem"
                        );
                        assert!((width - sw).abs() < 1e-5);
                        let bounds = item_bounds(&slash.shape, font.font());
                        for head in sys
                            .items
                            .iter()
                            .filter(|it| it.role == Role::NoteHead && it.element == slash.element)
                        {
                            let Shape::Glyph { scale, .. } = head.shape else {
                                panic!("head glyph")
                            };
                            assert_eq!(scale, GRACE_SCALE);
                            let b = item_bounds(&head.shape, font.font());
                            assert!(bounds.y1 < b.y0 || bounds.y0 > b.y1, "slash touches a head");
                            down |= bounds.y0 > b.y1;
                        }
                        for beam in sys
                            .items
                            .iter()
                            .filter(|it| it.role == Role::Beam && it.staff == slash.staff)
                        {
                            let Shape::Polygon { points } = &beam.shape else {
                                panic!("beam polygon")
                            };
                            let (a, b, c, d) = (points[0], points[1], points[2], points[3]);
                            for i in 0..=32 {
                                let t = i as f32 / 32.0;
                                let x = x0 + t * (x1 - x0);
                                if x <= a.0.min(b.0) || x >= a.0.max(b.0) {
                                    continue;
                                }
                                let u = (x - a.0) / (b.0 - a.0);
                                let top = a.1 + u * (b.1 - a.1);
                                let bottom = d.1 + u * (c.1 - d.1);
                                let y = y0 + t * (y1 - y0);
                                assert!(
                                    y + width / 2.0 < top.min(bottom)
                                        || y - width / 2.0 > top.max(bottom),
                                    "slash touches beam"
                                );
                            }
                        }
                    }
                }
                if name == "slashed-grace-multi" {
                    assert!(down, "the lower voice exercises a downward slash");
                }
            }
        }
    }
}

#[test]
fn grace_heads_and_a_tuplet_beginning_with_grace_keep_their_source_targets() {
    let src = fixture("slashed-grace-multi");
    let (_, _, sources) = front::build_with_sources(&src).unwrap();
    let chars: Vec<_> = src.chars().collect();
    let start = sources.events["mel.3:0"]
        .tuplets[0]
        .expect("tuplet keyword before slashedGrace");
    assert_eq!(
        chars[start..start + 7].iter().collect::<String>(),
        "\\tuplet"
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
            .collect();
        for (addr, token) in [
            ("n:mel.3:0/h0", "cs''"),
            ("n:mel.3:1/h0", "d''"),
            ("n:mel.3:0/tuplet", "\\tuplet"),
        ] {
            let hits: Vec<_> = anchors.iter().filter(|a| a.addr == addr).collect();
            assert_eq!(hits.len(), 1, "{font:?}: {addr}");
            let a = hits[0];
            let text = src
                .lines()
                .nth(a.line as usize - 1)
                .unwrap()
                .chars()
                .skip(a.col as usize)
                .take(token.chars().count())
                .collect::<String>();
            assert_eq!(text, token, "{font:?}: {addr}");
        }
    }
}
