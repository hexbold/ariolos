//! Independent pairing, forced side, outer geometry and original mark addresses.

use ariolos_engrave::app::{self, Request};
use ariolos_engrave::combine::{self, PairSpec, Spec};
use ariolos_engrave::font::MusicFont;
use ariolos_engrave::front;
use ariolos_engrave::ir::{EventKind, Mark, Side};
use ariolos_engrave::layout::{self, slurs, Options};
use ariolos_engrave::notation::{self, Dir};
use ariolos_engrave::scene::{Engraving, Item, PathCmd, Role, Shape};
use ariolos_engrave::source::Lines;

const NESTED: &str = include_str!("fixtures/m8/phrasing-nested.ly");
const BREAK: &str = include_str!("fixtures/m8/phrasing-break.ly");

fn build(src: &str) -> ariolos_engrave::ir::Piece {
    let (p, w) = front::build(src).unwrap();
    assert!(w.is_empty(), "{w:?}");
    p
}

fn items(e: &Engraving) -> impl Iterator<Item = &Item> {
    e.pages
        .iter()
        .flat_map(|p| &p.systems)
        .flat_map(|s| &s.items)
}

// Filled outline with dense sampling, independent of the layout's obstacle sampling.
fn outline(item: &Item) -> Vec<(f32, f32)> {
    let Shape::Path { cmds } = &item.shape else {
        panic!("slur path")
    };
    let mut out = Vec::new();
    let mut last = (0.0, 0.0);
    for cmd in cmds {
        match *cmd {
            PathCmd::Move(x, y) | PathCmd::Line(x, y) => {
                last = (x, y);
                out.push(last);
            }
            PathCmd::Cubic(ax, ay, bx, by, x, y) => {
                for k in 1..=128 {
                    let t = k as f32 / 128.0;
                    let u = 1.0 - t;
                    out.push((
                        u * u * u * last.0
                            + 3.0 * u * u * t * ax
                            + 3.0 * u * t * t * bx
                            + t * t * t * x,
                        u * u * u * last.1
                            + 3.0 * u * u * t * ay
                            + 3.0 * u * t * t * by
                            + t * t * t * y,
                    ));
                }
                last = (x, y);
            }
            PathCmd::Close => {}
        }
    }
    out
}

fn edges(points: &[(f32, f32)], x: f32) -> Option<(f32, f32)> {
    let mut ys = Vec::new();
    for k in 0..points.len() {
        let (a, b) = (points[k], points[(k + 1) % points.len()]);
        if x < a.0.min(b.0) || x > a.0.max(b.0) {
            continue;
        }
        if (b.0 - a.0).abs() < 1e-6 {
            ys.extend([a.1, b.1]);
        } else {
            ys.push(a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0));
        }
    }
    (!ys.is_empty()).then(|| {
        (
            ys.iter().copied().fold(f32::INFINITY, f32::min),
            ys.iter().copied().fold(f32::NEG_INFINITY, f32::max),
        )
    })
}

#[test]
fn kinds_pair_independently_and_each_start_controls_its_side() {
    let p = build(NESTED);
    let n = notation::notate(&p);
    let ss = slurs::collect(&p, &n);
    assert_eq!(ss.len(), 9);
    let got: Vec<_> = ss
        .iter()
        .map(|s| {
            (
                s.start.measure,
                s.start.event,
                s.end.event,
                s.phrasing,
                s.dir,
            )
        })
        .collect();
    assert_eq!(
        got,
        [
            (0, 1, 2, false, Dir::Up),
            (0, 0, 3, true, Dir::Up),
            (1, 0, 3, false, Dir::Up),
            (1, 0, 3, true, Dir::Up),
            (2, 0, 3, false, Dir::Down),
            (2, 0, 3, true, Dir::Up),
            (3, 0, 3, false, Dir::Up),
            (3, 0, 3, true, Dir::Down),
            (4, 0, 3, true, Dir::Up),
        ]
    );
    assert_eq!(slurs::pairs(&p).len(), 9);
    assert_eq!(
        p.measures[1].voices[0].events[0].marks,
        [
            Mark::SlurStart { side: Side::Above },
            Mark::PhrasingStart { side: Side::Above }
        ]
    );
    let p = build(include_str!("fixtures/m8/phrasing-poly.ly"));
    let ss = slurs::collect(&p, &notation::notate(&p));
    assert_eq!(
        ss.iter().map(|s| (s.phrasing, s.dir)).collect::<Vec<_>>(),
        [(true, Dir::Down), (false, Dir::Up)]
    );
    let p = build(include_str!("fixtures/m8/phrasing-lyrics.ly"));
    assert_eq!(p.lyrics[0].syllables.len(), 4);
    assert_eq!(
        p.lyrics[0]
            .syllables
            .iter()
            .map(|s| s.at.event)
            .collect::<Vec<_>>(),
        [0, 1, 2, 3]
    );
}

#[test]
fn outer_curves_clear_inner_curves_in_both_fonts_and_views() {
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        for options in [Options::default(), Options::endless()] {
            let (eng, w) = ariolos_engrave::engrave_with_font(NESTED, &options, font).unwrap();
            assert!(w.is_empty(), "{w:?}");
            for sys in eng.pages.iter().flat_map(|p| &p.systems) {
                for (bar, inner_addr, outer_addr, up) in [
                    (1, "n:mel.1:1/m0", "n:mel.1:0/m0", true),
                    (2, "n:mel.2:0/m0", "n:mel.2:0/m1", true),
                    (3, "n:mel.3:0/m0", "n:mel.3:0/m1", true),
                    (4, "n:mel.4:0/m0", "n:mel.4:0/m1", false),
                ] {
                    let find = |addr: &str| {
                        sys.items
                            .iter()
                            .find(|it| it.role == Role::Slur && eng.address(&it.addr) == addr)
                    };
                    let (Some(inner), Some(outer)) = (find(inner_addr), find(outer_addr)) else {
                        continue;
                    };
                    let inner = outline(inner);
                    let outer = outline(outer);
                    let lo = inner
                        .iter()
                        .map(|p| p.0)
                        .fold(f32::INFINITY, f32::min)
                        .max(outer.iter().map(|p| p.0).fold(f32::INFINITY, f32::min));
                    let hi = inner
                        .iter()
                        .map(|p| p.0)
                        .fold(f32::NEG_INFINITY, f32::max)
                        .min(outer.iter().map(|p| p.0).fold(f32::NEG_INFINITY, f32::max));
                    for k in 1..128 {
                        let x = lo + (hi - lo) * k as f32 / 128.0;
                        let (Some(i), Some(o)) = (edges(&inner, x), edges(&outer, x)) else {
                            continue;
                        };
                        let white = if up { i.0 - o.1 } else { o.0 - i.1 };
                        assert!(
                            white >= 0.12,
                            "{font:?} bar {bar}: curves meet at x={x}, white={white}"
                        );
                    }
                }
            }
            assert_eq!(items(&eng).filter(|i| i.role == Role::Slur).count(), 9);
        }
    }
}

#[test]
fn simultaneous_starts_keep_distinct_exact_source_tokens() {
    let lines = Lines::new(NESTED);
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        let e = app::engrave(
            NESTED,
            &Request {
                font,
                ..Request::default()
            },
        )
        .unwrap();
        let anchors: Vec<_> = (0..e.engraving.pages.len())
            .flat_map(|p| e.anchors(p, &lines))
            .collect();
        for (addr, token) in [("n:mel.2:0/m0", "^("), ("n:mel.2:0/m1", r"^\(")] {
            let a = anchors.iter().find(|a| a.addr == addr).unwrap();
            let got: String = NESTED
                .lines()
                .nth(a.line as usize - 1)
                .unwrap()
                .chars()
                .skip(a.col as usize)
                .take(token.len())
                .collect();
            assert_eq!(got, token, "{addr}");
        }
    }
}

#[test]
fn both_broken_slurs_keep_the_forced_side_and_distinct_addresses() {
    let p = build(BREAK);
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        let options = Options {
            view: layout::View::Pages(layout::PageSetup {
                width_mm: 90.0,
                ..layout::PageSetup::default()
            }),
            ..Options::default()
        };
        let n = notation::notate(&p);
        let e = layout::layout(&p, &n, font.font(), &options);
        assert!(e.pages.iter().flat_map(|p| &p.systems).count() > 1);
        for sys in e.pages.iter().flat_map(|p| &p.systems) {
            let curves: Vec<_> = sys.items.iter().filter(|i| i.role == Role::Slur).collect();
            assert_eq!(curves.len(), 2);
            let mut addresses: Vec<_> = curves.iter().map(|c| e.address(&c.addr)).collect();
            addresses.sort();
            assert_eq!(addresses, ["n:mel.1:0/m0", "n:mel.1:0/m1"]);
            for c in curves {
                let Shape::Path { cmds } = &c.shape else {
                    panic!()
                };
                let (PathCmd::Move(_, y), PathCmd::Cubic(_, a, _, b, _, z)) = (&cmds[0], &cmds[1])
                else {
                    panic!()
                };
                assert!(a + b < y + z, "broken piece still curves above");
            }
        }
    }
}

fn duo(a: &str, b: &str) -> String {
    format!(
        r#"\version "2.26.0"
\language "english"
\header {{ tagline = ##f }}
up.1 = {{ {a} }}
down.1 = {{ {b} }}
up = {{ \clef treble \key c \major \time 4/4 \up.1 | }}
down = {{ \clef treble \key c \major \time 4/4 \down.1 | }}
\score {{ << \new Staff \with {{ midiInstrument = "flute" }} \up \new Staff \with {{ midiInstrument = "flute" }} \down >> \layout {{}} \midi {{}} }}"#
    )
}

#[test]
fn combining_preserves_each_kind_and_side_but_hides_equal_twins() {
    for (a, b, equal) in [
        (
            r"c''4^\( d''4 e''4 f''4\)",
            r"c''4^\( d''4 e''4 f''4\)",
            true,
        ),
        (
            r"c''4^\( d''4 e''4 f''4\)",
            r"c''4_\( d''4 e''4 f''4\)",
            false,
        ),
        (r"c''4^( d''4 e''4 f''4)", r"c''4_( d''4 e''4 f''4)", false),
        (
            r"c''4^\( d''4 e''4 f''4\)",
            r"c''4^( d''4 e''4 f''4)",
            false,
        ),
    ] {
        let p = build(&duo(a, b));
        let spec = Spec {
            pairs: vec![PairSpec {
                streams: ["up".into(), "down".into()],
                name: None,
                short: None,
            }],
            ..Spec::default()
        };
        let p = combine::apply(&p, &spec).piece;
        assert!(
            p.measures[0].voices[1]
                .events
                .iter()
                .all(|e| matches!(e.kind, EventKind::Spacer) == equal),
            "{a} versus {b}"
        );
        let ss = slurs::collect(&p, &notation::notate(&p));
        assert_eq!(ss.len(), if equal { 1 } else { 2 });
    }
}

#[test]
fn phrasing_keeps_a_rest_only_middle_measure_visible() {
    use ariolos_engrave::layout::visibility::{HideEmpty, Visibility};
    let src = r#"\version "2.26.0"
\language "english"
\header { tagline = ##f }
mel.1 = { c''1\( }
mel.2 = { R1 }
mel.3 = { d''1\) }
mel = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \mel.3 | }
\score { \new Staff \with { midiInstrument = "violin" } \mel \layout {} \midi {} }"#;
    let p = build(src);
    assert!(Visibility::new(&p, HideEmpty::All).busy(1, 0));
    let plain = src.replace(r"\(", "").replace(r"\)", "");
    assert!(!Visibility::new(&build(&plain), HideEmpty::All).busy(1, 0));
}

#[test]
fn neutral_dash_forms_are_automatic_and_forced_closing_sides_are_refused() {
    for music in [r"c''4-( d''4 e''4 f''4-)", r"c''4-\( d''4 e''4 f''4-\)"] {
        let p = build(&duo(music, music));
        let ss = slurs::collect(&p, &notation::notate(&p));
        assert_eq!(ss.len(), 2);
        assert!(p.measures[0].voices.iter().all(|vm| matches!(
            vm.events[0].marks[0],
            Mark::SlurStart { side: Side::Auto } | Mark::PhrasingStart { side: Side::Auto }
        )));
    }
    for music in [r"c''4( d''4 e''4 f''4^)", r"c''4\( d''4 e''4 f''4_\)"] {
        assert_eq!(
            front::build(&duo(music, music)).unwrap_err().code,
            "front.post"
        );
    }
}

#[test]
fn invisible_endpoints_close_at_their_own_time_without_following_a_later_rest() {
    const SRC: &str = include_str!("fixtures/m8/slur-spacer.ly");
    let p = build(SRC);
    assert_eq!(
        slurs::pairs(&p).iter().map(|s| s.2).collect::<Vec<_>>(),
        [Some(0), Some(1), Some(2), Some(3), Some(4)]
    );
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        let (eng, warnings) =
            ariolos_engrave::engrave_with_font(SRC, &Options::endless(), font).unwrap();
        assert!(warnings.is_empty(), "{font:?}: {warnings:?}");
        let curves: Vec<_> = items(&eng).filter(|i| i.role == Role::Slur).collect();
        assert_eq!(
            curves.len(),
            4,
            "the all-spacer pair is closed but invisible"
        );
        let by_addr = |addr: &str, role| {
            items(&eng)
                .find(|i| i.role == role && eng.address(&i.addr) == addr)
                .unwrap()
        };
        let curve = by_addr("n:mel.3:0/m0", Role::Slur);
        let path = outline(curve);
        let right = path.iter().map(|p| p.0).fold(f32::NEG_INFINITY, f32::max);
        let previous = ariolos_engrave::dump::item_bounds(
            &by_addr("n:mel.3:1/h0", Role::NoteHead).shape,
            font.font(),
        );
        let following = ariolos_engrave::dump::item_bounds(
            &by_addr("n:mel.3:3", Role::Rest).shape,
            font.font(),
        );
        assert!(
            right > previous.x1 && right < following.x0,
            "{font:?}: spacer end must precede following rest"
        );
        let path = outline(by_addr("n:mel.2:0/m0", Role::Slur));
        let left = path.iter().map(|p| p.0).fold(f32::INFINITY, f32::min);
        let head = ariolos_engrave::dump::item_bounds(
            &by_addr("n:mel.2:1/h0", Role::NoteHead).shape,
            font.font(),
        );
        assert!(
            left < head.x0 - 0.5,
            "{font:?}: spacer start keeps its earlier rhythmic position"
        );
        let app = app::engrave(
            SRC,
            &Request {
                font,
                ..Request::default()
            },
        )
        .unwrap();
        let anchors: Vec<_> = (0..app.engraving.pages.len())
            .flat_map(|p| app.anchors(p, &Lines::new(SRC)))
            .collect();
        let anchor = anchors.iter().find(|a| a.addr == "n:mel.2:0/m0").unwrap();
        let line = SRC.lines().nth(anchor.line as usize - 1).unwrap();
        assert_eq!(
            line.chars()
                .skip(anchor.col as usize)
                .take(2)
                .collect::<String>(),
            r"\("
        );
    }
}

#[test]
fn forced_inner_polyphonic_curves_stay_by_their_own_heads_and_clear_both_voices() {
    let src = include_str!("fixtures/m8/phrasing-poly.ly");
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        let (eng, warnings) =
            ariolos_engrave::engrave_with_font(src, &Options::default(), font).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        let curves: Vec<_> = items(&eng)
            .filter(|i| i.role == Role::Slur)
            .map(outline)
            .collect();
        assert_eq!(curves.len(), 2);
        for (start, end) in [(0, 3), (4, 7)] {
            let curve = items(&eng)
                .find(|i| {
                    i.role == Role::Slur && eng.address(&i.addr) == format!("n:mel.1:{start}/m0")
                })
                .unwrap();
            let Shape::Path { cmds } = &curve.shape else {
                panic!()
            };
            let (
                PathCmd::Move(_, y0),
                PathCmd::Cubic(_, _, _, _, _, y3),
                PathCmd::Line(_, y3i),
                PathCmd::Cubic(_, _, _, _, _, y0i),
            ) = (&cmds[0], &cmds[1], &cmds[2], &cmds[3])
            else {
                panic!()
            };
            for (event, y) in [(start, (y0 + y0i) / 2.0), (end, (y3 + y3i) / 2.0)] {
                let head = items(&eng)
                    .find(|i| {
                        i.role == Role::NoteHead
                            && eng.address(&i.addr) == format!("n:mel.1:{event}/h0")
                    })
                    .unwrap();
                let b = ariolos_engrave::dump::item_bounds(&head.shape, font.font());
                assert!(
                    (y - (b.y0 + b.y1) / 2.0).abs() < 1.3,
                    "{font:?}: an inner slur endpoint must remain at its own voice's head"
                );
            }
        }
        for curve in &curves {
            let top = curve.iter().map(|p| p.1).fold(f32::INFINITY, f32::min);
            let bottom = curve.iter().map(|p| p.1).fold(f32::NEG_INFINITY, f32::max);
            assert!(
                bottom - top < 3.0,
                "{font:?}: forced inner slur must not become a tall oval"
            );
            for ink in items(&eng).filter(|i| matches!(i.role, Role::NoteHead | Role::Stem)) {
                let b = ariolos_engrave::dump::item_bounds(&ink.shape, font.font());
                for k in 0..=256 {
                    let x = b.x0 + (b.x1 - b.x0) * k as f32 / 256.0;
                    if let Some((top, bottom)) = edges(curve, x) {
                        assert!(
                            bottom + 0.12 <= b.y0 || b.y1 + 0.12 <= top,
                            "{font:?}: slur meets {:?} at {x}",
                            ink.role
                        );
                    }
                }
            }
        }
        let lo = curves
            .iter()
            .flat_map(|p| p.iter().map(|p| p.0))
            .fold(f32::INFINITY, f32::min);
        let hi = curves
            .iter()
            .flat_map(|p| p.iter().map(|p| p.0))
            .fold(f32::NEG_INFINITY, f32::max);
        for k in 0..=512 {
            let x = lo + (hi - lo) * k as f32 / 512.0;
            if let (Some(a), Some(b)) = (edges(&curves[0], x), edges(&curves[1], x)) {
                assert!(
                    a.1 + 0.18 <= b.0 || b.1 + 0.18 <= a.0,
                    "{font:?}: opposite curves touch at {x}"
                );
            }
        }
    }
}

#[test]
fn combining_preserves_different_spacer_attachments_and_hides_only_equal_spans() {
    for phrasing in [false, true] {
        for (a, b, equal) in [
            ("c''4( d''4 s4) s4", "c''4( d''4 s4 s4)", false),
            ("s8( s8 c''4 d''4 e''4)", "s8 s8( c''4 d''4 e''4)", false),
            ("c''4( d''4 s4) e''4", "c''4( d''4 s4 e''4)", false),
            ("c''4( d''4 s4) s4", "c''4( d''4 s4) s4", true),
            ("s4( c''4 d''4 e''4)", "s4( c''4 d''4 e''4)", true),
        ] {
            let music = |s: &str| {
                if phrasing {
                    s.replace('(', r"\(").replace(')', r"\)")
                } else {
                    s.into()
                }
            };
            let src = duo(&music(a), &music(b));
            let before = build(&src);
            let spec = Spec {
                pairs: vec![PairSpec {
                    streams: ["up".into(), "down".into()],
                    name: None,
                    short: None,
                }],
                ..Spec::default()
            };
            let after = combine::apply(&before, &spec).piece;
            let spans = |p: &ariolos_engrave::ir::Piece| {
                let mut found: Vec<_> = slurs::collect(p, &notation::notate(p))
                    .iter()
                    .map(|s| {
                        let a = &p.measures[s.start.measure].voices[s.start.voice].events
                            [s.start.event];
                        let b = &p.measures[s.end.measure].voices[s.end.voice].events[s.end.event];
                        (a.src.stream.clone(), a.onset, b.onset, s.phrasing)
                    })
                    .collect();
                found.sort();
                found
            };
            let mut want = spans(&before);
            if equal {
                want.retain(|s| s.0 == "up");
            }
            assert_eq!(spans(&after), want, "{a} versus {b}, phrasing={phrasing}");
            for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
                let n = notation::notate(&after);
                let eng = layout::layout(&after, &n, font.font(), &Options::default());
                assert_eq!(
                    items(&eng).filter(|i| i.role == Role::Slur).count(),
                    if equal { 1 } else { 2 }
                );
            }
        }
    }
}
