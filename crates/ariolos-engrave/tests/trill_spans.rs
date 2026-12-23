//! Independent trill pairing, readable full glyphs, collision lanes and source anchors.
use ariolos_engrave::{
    app::{self, Request},
    dump::item_bounds,
    font::MusicFont,
    front,
    ir::{Mark, Side},
    layout::{trills, Options, PageSetup, View},
    scene::{Engraving, Item, Role, Shape},
    smufl::{ORNAMENT_TRILL, WIGGLE_ARPEGGIATO_UP},
    source::Lines,
};

const BASIC: &str = include_str!("fixtures/m8/trsp.ly");
const BREAK: &str = include_str!("fixtures/m8/trsp-break.ly");
fn items(e: &Engraving) -> impl Iterator<Item = &Item> {
    e.pages
        .iter()
        .flat_map(|p| &p.systems)
        .flat_map(|s| &s.items)
}
fn code(i: &Item, c: u32) -> bool {
    matches!(i.shape, Shape::Glyph {code, ..} if code == c)
}
fn trill(i: &Item) -> bool {
    code(i, ORNAMENT_TRILL) || code(i, WIGGLE_ARPEGGIATO_UP)
}
fn render(src: &str, font: MusicFont, view: View) -> Engraving {
    let (eng, w) = ariolos_engrave::engrave_with_font(
        src,
        &Options {
            view,
            ..Options::default()
        },
        font,
    )
    .unwrap();
    assert!(w.is_empty(), "{w:?}");
    eng
}
#[test]
fn endpoints_are_voice_local_and_stops_precede_starts() {
    let p = front::build(include_str!("fixtures/m8/trsp-chain.ly"))
        .unwrap()
        .0;
    let ts = trills::collect(&p);
    assert_eq!(ts.len(), 2);
    assert_eq!(ts[0].end, Some(ts[1].start));
    let src = include_str!("fixtures/m8/trsp-chain.ly").replace(
        r"\stopTrillSpan\startTrillSpan",
        r"\startTrillSpan\stopTrillSpan",
    );
    let reversed = trills::collect(&front::build(&src).unwrap().0);
    let meaning = |t: &trills::Trill| (t.voice, t.staff, t.start, t.end, t.side);
    assert_eq!(
        reversed.iter().map(meaning).collect::<Vec<_>>(),
        ts.iter().map(meaning).collect::<Vec<_>>()
    );
    assert_ne!(
        reversed[1].mark, ts[1].mark,
        "the source mark index follows written order"
    );
    let p = front::build(include_str!("fixtures/m8/trsp-voices.ly"))
        .unwrap()
        .0;
    let ts = trills::collect(&p);
    assert_eq!(ts.len(), 2);
    assert_eq!(
        ts.iter().map(|t| t.side).collect::<Vec<_>>(),
        [Side::Auto, Side::Below]
    );
    for t in ts {
        let a = &p.measures[0].voices[t.start.voice].events[t.start.event];
        let b = &p.measures[0].voices[t.end.unwrap().voice].events[t.end.unwrap().event];
        assert_eq!(a.sub, b.sub);
    }
}
#[test]
fn graces_and_main_notes_are_distinct_endpoints_even_at_the_same_onset() {
    for music in [
        r"\grace { c''16\startTrillSpan d''16\stopTrillSpan } e''1",
        r"\grace { c''16\startTrillSpan } \grace { d''16\stopTrillSpan } e''1",
        r"\grace { c''16\startTrillSpan } e''1\stopTrillSpan",
        r"c''2\startTrillSpan \grace { d''16\stopTrillSpan } e''2",
    ] {
        let src = BASIC.replace(r"c''4\startTrillSpan d''4 e''4\stopTrillSpan f''4", music);
        let p = front::build(&src).unwrap().0;
        let ts = trills::collect(&p);
        assert_eq!(ts.len(), 1);
        assert_ne!(ts[0].start, ts[0].end.unwrap());
        for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
            let e = render(&src, font, View::Endless);
            assert_eq!(items(&e).filter(|i| code(i, ORNAMENT_TRILL)).count(), 1);
            assert!(
                items(&e).filter(|i| code(i, WIGGLE_ARPEGGIATO_UP)).count() >= 2,
                "{music}"
            );
        }
    }
}
#[test]
fn both_fonts_keep_whole_waves_before_the_stop_and_share_one_baseline() {
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        for src in [BASIC, include_str!("fixtures/m8/trsp-below.ly")] {
            let e = render(src, font, View::Endless);
            let tr: Vec<_> = items(&e).filter(|i| trill(i)).collect();
            assert_eq!(tr.iter().filter(|i| code(i, ORNAMENT_TRILL)).count(), 1);
            assert!(tr.iter().filter(|i| code(i, WIGGLE_ARPEGGIATO_UP)).count() >= 2);
            let stop = items(&e)
                .find(|i| e.address(&i.addr) == "n:mel.1:2/h0")
                .unwrap();
            let target = item_bounds(&stop.shape, font.font()).x0;
            let y = match tr[0].shape {
                Shape::Glyph { y, .. } => y,
                _ => unreachable!(),
            };
            for i in tr {
                assert!(item_bounds(&i.shape, font.font()).x1 <= target - trills::END_GAP + 0.03);
                assert!(
                    matches!(i.shape,Shape::Glyph{y:yy,scale,..} if (yy-y).abs()<1e-4 && scale==1.0)
                );
                assert!(
                    e.address(&i.addr).ends_with("/m0"),
                    "{}",
                    e.address(&i.addr)
                );
            }
        }
    }
}
#[test]
fn explicit_trill_does_not_duplicate_the_span_sign_in_either_written_order() {
    let src = include_str!("fixtures/m8/trsp-trill.ly");
    for text in [
        src.to_owned(),
        src.replace(r"\trill\startTrillSpan", r"\startTrillSpan\trill"),
    ] {
        let p = front::build(&text).unwrap().0;
        assert!(p.measures[0].voices[0].events[0]
            .marks
            .iter()
            .any(|m| matches!(m, Mark::TrillStart { .. })));
        for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
            let e = render(&text, font, View::Endless);
            assert_eq!(items(&e).filter(|i| code(i, ORNAMENT_TRILL)).count(), 1);
        }
    }
}
#[test]
fn broken_fragments_repeat_only_waves_and_keep_the_original_source() {
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        let e = render(
            BREAK,
            font,
            View::Pages(PageSetup {
                width_mm: 90.0,
                ..PageSetup::default()
            }),
        );
        let systems: Vec<_> = e.pages.iter().flat_map(|p| &p.systems).collect();
        assert!(systems.len() > 2);
        assert_eq!(items(&e).filter(|i| code(i, ORNAMENT_TRILL)).count(), 1);
        for s in systems {
            assert!(
                s.items
                    .iter()
                    .filter(|i| code(i, WIGGLE_ARPEGGIATO_UP))
                    .count()
                    >= 2
            );
        }
        let a = app::engrave(
            BREAK,
            &Request {
                font,
                staff_space_mm: Some(2.6),
                ..Request::default()
            },
        )
        .unwrap();
        let lines = Lines::new(BREAK);
        let offsets: Vec<_> = (0..a.engraving.pages.len())
            .flat_map(|p| a.anchors(p, &lines))
            .filter(|i| i.role == Role::Articulation)
            .map(|i| (i.line, i.col))
            .collect();
        assert!(!offsets.is_empty());
        for &(line, col) in &offsets {
            let token: String = BREAK
                .lines()
                .nth(line as usize - 1)
                .unwrap()
                .chars()
                .skip(col as usize)
                .take(15)
                .collect();
            assert_eq!(token, r"\startTrillSpan");
        }
    }
}
#[test]
fn next_bar_stop_has_no_fragment_in_the_stop_measure() {
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        let e = render(
            include_str!("fixtures/m8/trsp-bars.ly"),
            font,
            View::Endless,
        );
        let stop = items(&e)
            .find(|i| e.address(&i.addr) == "n:mel.3:0/h0")
            .unwrap();
        let x = item_bounds(&stop.shape, font.font()).x0;
        assert!(items(&e)
            .filter(|i| trill(i))
            .all(|i| item_bounds(&i.shape, font.font()).x1 < x));
    }
}
#[test]
fn lane_clears_slur_scripts_and_remains_inside_dynamics() {
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        let e = render(
            include_str!("fixtures/m8/trsp-under-slur.ly"),
            font,
            View::Endless,
        );
        let tr: Vec<_> = items(&e)
            .filter(|i| trill(i))
            .map(|i| item_bounds(&i.shape, font.font()))
            .collect();
        assert!(!tr.is_empty());
        for ink in items(&e).filter(|i| {
            !trill(i)
                && matches!(
                    i.role,
                    Role::NoteHead
                        | Role::Stem
                        | Role::Beam
                        | Role::Slur
                        | Role::Articulation
                        | Role::Dynamic
                        | Role::Hairpin
                )
        }) {
            let b = item_bounds(&ink.shape, font.font());
            for t in &tr {
                if t.x0 < b.x1 && t.x1 > b.x0 {
                    let outer = matches!(ink.role, Role::Dynamic | Role::Hairpin);
                    assert!(
                        if outer {
                            b.y1 + 0.25 <= t.y0
                        } else {
                            t.y1 + trills::INK_GAP - 0.02 <= b.y0
                        },
                        "{:?}: {t:?} / {b:?}",
                        ink.role
                    );
                }
            }
        }
    }
}
#[test]
fn open_trill_draws_to_the_end_and_warns_once() {
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        let (e, w) = ariolos_engrave::engrave_with_font(
            include_str!("fixtures/m8/trsp-unclosed.ly"),
            &Options {
                view: View::Endless,
                ..Options::default()
            },
            font,
        )
        .unwrap();
        assert_eq!(
            w.iter().filter(|w| w.code == "layout.unterminated").count(),
            1
        );
        assert_eq!(items(&e).filter(|i| code(i, ORNAMENT_TRILL)).count(), 1);
        let last = items(&e)
            .find(|i| e.address(&i.addr) == "n:mel.2:0/h0")
            .unwrap();
        let x = item_bounds(&last.shape, font.font()).x1;
        assert!(items(&e)
            .any(|i| code(i, WIGGLE_ARPEGGIATO_UP) && item_bounds(&i.shape, font.font()).x1 > x));
    }
}

#[test]
fn combined_players_keep_independent_trills_and_hidden_closing_marks() {
    use ariolos_engrave::{
        combine::{self, Spec},
        notation,
    };
    let source = |a: &str, b: &str| {
        format!(
            r#"\language "english"
fla.1 = {{ {a} }}
flb.1 = {{ {b} }}
fluteOne = {{ \clef treble \key c \major \time 4/4 \fla.1 | }}
fluteTwo = {{ \clef treble \key c \major \time 4/4 \flb.1 | }}
\score {{ << \new Staff \with {{ instrumentName = "Flute 1" midiInstrument = "flute" }} \fluteOne
\new Staff \with {{ instrumentName = "Flute 2" midiInstrument = "flute" }} \fluteTwo >> \layout {{}} \midi {{}} }}"#
        )
    };
    for (a, b, want) in [
        (
            r"c''4\startTrillSpan d''4 e''4\stopTrillSpan f''4",
            r"c''4\startTrillSpan d''4 e''4\stopTrillSpan f''4",
            1,
        ),
        (
            r"c''4\startTrillSpan d''4 e''4\stopTrillSpan f''4",
            r"a'4\startTrillSpan b'4 c''4\stopTrillSpan d''4",
            2,
        ),
        (
            r"c''4\startTrillSpan d''4 e''4\stopTrillSpan f''4",
            r"c''4\startTrillSpan d''4 e''4 f''4\stopTrillSpan",
            2,
        ),
    ] {
        let p = front::build(&source(a, b)).unwrap().0;
        let c = combine::apply(
            &p,
            &Spec {
                auto: true,
                ..Spec::default()
            },
        );
        assert_eq!(c.pairs.len(), 1);
        let ts = trills::collect(&c.piece);
        assert_eq!(ts.len(), want);
        assert!(ts.iter().all(|t| t.end.is_some()));
        let n = notation::notate(&c.piece);
        for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
            let e = ariolos_engrave::layout::layout(
                &c.piece,
                &n,
                font.font(),
                &Options {
                    view: View::Endless,
                    ..Options::default()
                },
            );
            assert_eq!(items(&e).filter(|i| code(i, ORNAMENT_TRILL)).count(), want);
        }
    }
}

#[test]
fn final_open_trill_on_a_short_note_keeps_two_complete_waves_before_the_bar_line() {
    let src = BASIC.replace(
        r"c''4\startTrillSpan d''4 e''4\stopTrillSpan f''4",
        r"c''2. d''8 e''16 f''16\startTrillSpan",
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
        assert_eq!(
            warnings
                .iter()
                .filter(|w| w.code == "layout.unterminated")
                .count(),
            1
        );
        let waves: Vec<_> = items(&e)
            .filter(|i| code(i, WIGGLE_ARPEGGIATO_UP))
            .collect();
        assert!(waves.len() >= 2, "{font:?}");
        let bar_x = e.pages[0].systems[0].measure_x[0].1;
        let last = item_bounds(&waves.last().unwrap().shape, font.font()).x1;
        assert!(
            last <= bar_x - 0.14 && last >= bar_x - 1.5,
            "{font:?}, {last}, {bar_x}"
        );
    }
}

#[test]
fn ottava_bracket_clears_the_trill_and_its_waves() {
    let src = BASIC.replace(r"\mel.1 |", r"\ottava #1 \mel.1 |");
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        let e = render(&src, font, View::Endless);
        let mut overlaps = 0;
        for bracket in items(&e).filter(|i| i.role == Role::Ottava) {
            let b = item_bounds(&bracket.shape, font.font());
            for tr in items(&e).filter(|i| trill(i)) {
                let t = item_bounds(&tr.shape, font.font());
                if t.x0 < b.x1 && t.x1 > b.x0 {
                    assert!(b.y1 + 0.45 <= t.y0, "{font:?}: {b:?} vs {t:?}");
                    overlaps += 1;
                }
            }
        }
        assert!(overlaps > 0);
    }
}

#[test]
fn successive_trills_keep_a_single_row_and_clear_the_next_sign() {
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        let e = render(
            include_str!("fixtures/m8/trsp-chain.ly"),
            font,
            View::Endless,
        );
        let signs: Vec<_> = items(&e)
            .filter(|i| code(i, ORNAMENT_TRILL))
            .map(|i| item_bounds(&i.shape, font.font()))
            .collect();
        assert_eq!(signs.len(), 2);
        assert!(
            (signs[0].y0 - signs[1].y0).abs() < 0.001,
            "{font:?}: {signs:?}"
        );
        let waves: Vec<_> = items(&e)
            .filter(|i| code(i, WIGGLE_ARPEGGIATO_UP) && e.address(&i.addr) == "n:mel.1:0/m0")
            .collect();
        assert!(waves.len() >= 2);
        for wave in waves {
            assert!(item_bounds(&wave.shape, font.font()).x1 + 0.49 < signs[1].x0);
        }
    }
}

#[test]
fn a_trill_closing_after_a_grace_group_in_the_next_measure_covers_the_graces() {
    let src = include_str!("fixtures/m8/trsp-bars.ly").replace(
        r"e''1\stopTrillSpan",
        r"\grace { c''16 d''16 } e''1\stopTrillSpan",
    );
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        let e = render(&src, font, View::Endless);
        let last = items(&e)
            .filter(|i| code(i, WIGGLE_ARPEGGIATO_UP))
            .map(|i| item_bounds(&i.shape, font.font()).x1)
            .reduce(f32::max)
            .unwrap();
        let head = |id| {
            item_bounds(
                &items(&e).find(|i| e.address(&i.addr) == id).unwrap().shape,
                font.font(),
            )
            .x0
        };
        assert!(
            last > head("n:mel.3:0/h0") && last <= head("n:mel.3:2/h0") - 0.49,
            "{font:?}"
        );
    }
}
