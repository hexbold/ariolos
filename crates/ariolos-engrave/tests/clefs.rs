//! Clefs: pitches, key signatures and glyphs of every clef, the accidentals a clef change
//! restates, and octave state.
use ariolos_engrave::app::{self, Request};
use ariolos_engrave::font::MusicFont;
use ariolos_engrave::ir::{Clef, KeySig, Pitch};
use ariolos_engrave::layout::{columns::measure_columns, spacing::clef_glyph, staff_y};
use ariolos_engrave::notation::{self, Item, Sign};
use ariolos_engrave::smufl::*;
use ariolos_engrave::{checks, front};
use std::path::PathBuf;

fn fixture(name: &str) -> String {
    std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/m8/{name}.ly")),
    )
    .unwrap()
}
fn source(body: &str) -> String {
    format!(
        r#"\version "2.26.0"
\language "english"
\header {{ tagline = ##f }}
mel.1 = {{ {body} }}
mel = {{ \clef treble \key c \major \time 4/4 \mel.1 | }}
\score {{ \new Staff \mel \layout {{}} \midi {{}} }}"#
    )
}
fn positions(c: Clef, fifths: i8) -> Vec<i32> {
    notation::key_signature(c, KeySig { fifths })
        .iter()
        .map(|a| a.pos)
        .collect()
}
#[test]
fn the_seven_existing_clefs_keep_their_pitches_keys_and_glyphs() {
    // The mappings, checked against LilyPond 2.26.
    for (clef, middle, glyph, change, line, sharps, flats) in [
        (
            Clef::Treble,
            34,
            G_CLEF,
            Some(G_CLEF_CHANGE),
            -2,
            [4, 1, 5, 2, -1, 3, 0],
            [0, 3, -1, 2, -2, 1, -3],
        ),
        (
            Clef::Bass,
            22,
            F_CLEF,
            Some(F_CLEF_CHANGE),
            2,
            [2, -1, 3, 0, -3, 1, -2],
            [-2, 1, -3, 0, -4, -1, -5],
        ),
        (
            Clef::Alto,
            28,
            C_CLEF,
            Some(C_CLEF_CHANGE),
            0,
            [3, 0, 4, 1, -2, 2, -1],
            [-1, 2, -2, 1, -3, 0, -4],
        ),
        (
            Clef::Tenor,
            26,
            C_CLEF,
            Some(C_CLEF_CHANGE),
            2,
            [-2, 2, -1, 3, 0, 4, 1],
            [1, 4, 0, 3, -1, 2, -2],
        ),
        (
            Clef::Treble8,
            27,
            G_CLEF_8VB,
            None,
            -2,
            [4, 1, 5, 2, -1, 3, 0],
            [0, 3, -1, 2, -2, 1, -3],
        ),
        (
            Clef::Bass8,
            15,
            F_CLEF_8VB,
            None,
            2,
            [2, -1, 3, 0, -3, 1, -2],
            [-2, 1, -3, 0, -4, -1, -5],
        ),
        (
            Clef::Percussion,
            28,
            UNPITCHED_PERCUSSION_CLEF_1,
            None,
            0,
            [3, 0, 4, 1, -2, 2, -1],
            [-1, 2, -2, 1, -3, 0, -4],
        ),
    ] {
        for octave in 0..=8 {
            for step in 0..7 {
                let p = Pitch {
                    octave,
                    step,
                    alter: 0,
                };
                assert_eq!(
                    notation::staff_pos(clef, p),
                    i32::from(octave) * 7 + i32::from(step) - middle
                );
            }
        }
        for fifths in -7i8..=7 {
            let expected = if fifths >= 0 { &sharps } else { &flats };
            assert_eq!(
                positions(clef, fifths),
                expected[..usize::from(fifths.unsigned_abs())]
            );
        }
        for (font, ratio) in [
            (MusicFont::Emmentaler, 5.996f32 / 7.316),
            (MusicFont::Bravura, 4.648 / 7.024),
        ] {
            assert_eq!(clef_glyph(clef, false, font.font()), (glyph, line, 1.0));
            let (got, pos, scale) = clef_glyph(clef, true, font.font());
            assert_eq!((got, pos), (change.unwrap_or(glyph), line));
            assert!((scale - if change.is_some() { 1.0 } else { ratio }).abs() < 0.00001);
        }
    }
}
#[test]
fn new_clefs_match_the_reference_scales_keys_and_small_changes_in_both_fonts() {
    // Actual head/key positions measured from LilyPond's grobs (seven sharps/flats).
    for (clef, name, c4, sharps, flats) in [
        (
            Clef::Soprano,
            "soprano",
            -4,
            [-1, -4, 0, -3, 1, -2, 2],
            [2, -2, 1, -3, 0, -4, -1],
        ),
        (
            Clef::Mezzosoprano,
            "mezzosoprano",
            -2,
            [1, -2, 2, -1, -4, 0, -3],
            [-3, 0, -4, -1, 2, -2, 1],
        ),
        (
            Clef::Baritone,
            "baritone",
            4,
            [0, -3, 1, -2, 2, -1, 3],
            [-4, -1, -5, -2, 1, -3, 0],
        ),
        (
            Clef::Varbaritone,
            "varbaritone",
            4,
            [0, -3, 1, -2, 2, -1, 3],
            [-4, -1, -5, -2, 1, -3, 0],
        ),
        (
            Clef::Subbass,
            "subbass",
            8,
            [4, 1, 5, 2, -1, 3, 0],
            [0, 3, -1, 2, -2, 1, -3],
        ),
        (
            Clef::French,
            "french",
            -8,
            [2, -1, 3, 0, -3, 1, -2],
            [-2, 1, -3, 0, -4, -1, -5],
        ),
        (
            Clef::TrebleUp8,
            "treble-up8",
            -13,
            [4, 1, 5, 2, -1, 3, 0],
            [0, 3, -1, 2, -2, 1, -3],
        ),
        (
            Clef::BassUp8,
            "bass-up8",
            -1,
            [2, -1, 3, 0, -3, 1, -2],
            [-2, 1, -3, 0, -4, -1, -5],
        ),
    ] {
        for step in 0..7 {
            assert_eq!(
                notation::staff_pos(
                    clef,
                    Pitch {
                        octave: 4,
                        step,
                        alter: 0
                    }
                ),
                c4 + i32::from(step)
            );
        }
        assert_eq!(positions(clef, 7), sharps);
        assert_eq!(positions(clef, -7), flats);
        assert!(front::clef_names().contains(&clef.data().name));
        let src = fixture(&format!("clef-{name}"));
        let (p, warnings) = front::build(&src).unwrap();
        assert!(warnings.is_empty(), "{name}: {warnings:?}");
        let n = notation::notate(&p);
        assert_eq!(n.measures[0].staves[0].clef, clef);
        for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
            let columns = measure_columns(&p, 2, &n.measures[2], font.font());
            let changes: Vec<_> = columns.columns.iter().flat_map(|c| &c.clefs).collect();
            assert_eq!(changes.len(), 1);
            let (glyph, line, scale) = clef_glyph(clef, true, font.font());
            assert_eq!(
                (changes[0].glyph, changes[0].y, changes[0].scale),
                (glyph, staff_y(line as f32), scale)
            );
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
                assert!(
                    checks::check(&e.engraving, font.font()).is_empty(),
                    "{name} {font:?}"
                );

            }
        }
    }
}
fn signs(body: &str) -> Vec<Option<Sign>> {
    let (p, _) = front::build(&source(body)).unwrap();
    notation::notate(&p).measures[0].voices[0]
        .events
        .iter()
        .filter_map(|e| match &e.item {
            Item::Chord(h) => Some(h[0].accidental.map(|a| a.sign)),
            _ => None,
        })
        .collect()
}
#[test]
fn a_clef_change_reestablishes_accidentals_including_ties_and_graces() {
    use Sign::{Natural as N, Sharp as S};
    for (body, want) in [
        (
            r"cs'4 \clef bass cs'4 \clef treble cs'4 c'4",
            vec![Some(S), Some(S), Some(S), Some(N)],
        ),
        (
            r"cs'4 \clef treble cs'4 cs'4 c'4",
            vec![Some(S), None, None, Some(N)],
        ),
        (
            r"cs'4~ \clef bass cs'4 cs'4 c'4",
            vec![Some(S), Some(S), Some(S), Some(N)],
        ),
        (
            r"cs'4 \clef bass \slashedGrace { cs'16 } cs'4 cs'4 c'4",
            vec![Some(S), Some(S), None, None, Some(N)],
        ),
        (r"cs'4 s4 \clef bass s4 cs'4", vec![Some(S), Some(S)]),
    ] {
        assert_eq!(signs(body), want, "{body}");
    }
    assert_eq!(
        signs(r"cs'4 \clef bass c'4 c'4 c'4"),
        [Some(S), Some(N), None, None]
    );
    assert_eq!(
        signs(r"cs'4 c'4 \clef bass c'4 c'4"),
        [Some(S), Some(N), None, None]
    );
    let src = fixture("mid-acc");
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        let e = app::engrave(
            &src,
            &Request {
                font,
                ..Request::default()
            },
        )
        .unwrap();
        assert!(checks::check(&e.engraving, font.font()).is_empty());
    }
}

#[test]
fn accidental_reset_is_shared_by_voices_but_local_to_the_changed_staff() {
    let src = r#"\version "2.26.0"
\language "english"
\header { tagline = ##f }
high.1 = { cs'4 \clef bass cs'4 cs'4 c'4 }
low.1 = { cs4 cs4 cs4 c4 }
high = { \clef treble \key c \major \time 4/4 \high.1 | }
low = { \clef bass \key c \major \time 4/4 \low.1 | }
\score { \new PianoStaff << \new Staff \high \new Staff \low >> \layout {} \midi {} }
"#;
    let (p, _) = front::build(src).unwrap();
    let n = notation::notate(&p);
    let accidental_rows: Vec<Vec<_>> = n.measures[0]
        .voices
        .iter()
        .map(|v| {
            v.events
                .iter()
                .filter_map(|e| match &e.item {
                    Item::Chord(h) => Some(h[0].accidental.map(|a| a.sign)),
                    _ => None,
                })
                .collect()
        })
        .collect();
    use Sign::{Natural as N, Sharp as S};
    assert_eq!(
        accidental_rows,
        [
            vec![Some(S), Some(S), None, Some(N)],
            vec![Some(S), None, None, Some(N)]
        ]
    );
    assert_eq!(
        signs(r"<< { cs'4 \clef bass cs'4 cs'4 c'4 } \\ { cs'4 cs'4 cs'4 c'4 } >>"),
        [
            Some(S),
            Some(S),
            None,
            Some(N),
            Some(S),
            Some(S),
            None,
            Some(N)
        ]
    );
}

#[test]
fn a_clef_reset_keeps_key_defaults_but_reestablishes_changed_notes() {
    let src = source(r"fs'4 \clef bass fs'4 f'4 \clef treble fs'4")
        .replace("\\key c \\major", "\\key g \\major");
    let (p, _) = front::build(&src).unwrap();
    let n = notation::notate(&p);
    let signs: Vec<_> = n.measures[0].voices[0]
        .events
        .iter()
        .filter_map(|e| match &e.item {
            Item::Chord(h) => Some(h[0].accidental.map(|a| a.sign)),
            _ => None,
        })
        .collect();
    assert_eq!(signs, [None, None, Some(Sign::Natural), Some(Sign::Sharp)]);
}

#[test]
fn ottava_state_shifts_only_the_written_positions_and_keeps_accidental_memory() {
    use ariolos_engrave::ir::{ClefChange, OttavaChange};
    use ariolos_score::frac::Frac;
    let q = |n, d| Frac::new(n, d).unwrap();
    let (mut p, _) = front::build(&source("cs''4 cs''4 cs''4 cs''4")).unwrap();
    let positions = |p: &ariolos_engrave::ir::Piece| -> Vec<i32> {
        notation::notate(p).measures[0].voices[0]
            .events
            .iter()
            .filter_map(|e| match &e.item {
                Item::Chord(h) => Some(h[0].pos),
                _ => None,
            })
            .collect()
    };
    for level in -2..=2 {
        p.measures[0].staves[0].ottava = level;
        assert_eq!(positions(&p), [1 - 7 * i32::from(level); 4]);
    }
    p.measures[0].staves[0].ottava = 0;
    p.measures[0].ottava_changes = vec![
        OttavaChange {
            staff: 0,
            onset: q(1, 4),
            grace_before: ariolos_score::frac::Frac::ZERO,
            level: 1,
        },
        OttavaChange {
            staff: 0,
            onset: q(1, 2),
            grace_before: ariolos_score::frac::Frac::ZERO,
            level: -1,
        },
        OttavaChange {
            staff: 0,
            onset: q(3, 4),
            grace_before: ariolos_score::frac::Frac::ZERO,
            level: 0,
        },
    ];
    assert_eq!(positions(&p), [1, -6, 8, 1]);
    let n = notation::notate(&p);
    let signs: Vec<_> = n.measures[0].voices[0]
        .events
        .iter()
        .filter_map(|e| match &e.item {
            Item::Chord(h) => Some(h[0].accidental.map(|a| a.sign)),
            _ => None,
        })
        .collect();
    assert_eq!(signs, [Some(Sign::Sharp), None, None, None]);
    p.measures[0].clef_changes.push(ClefChange {
        staff: 0,
        onset: q(3, 4), grace_before: Frac::ZERO,
        clef: Clef::Bass,
    });
    assert_eq!(positions(&p), [1, -6, 8, 13]);
    assert_eq!(
        notation::staff_state(&p.measures[0], 0, q(3, 4)),
        (Clef::Bass, 0)
    );
}

#[test]
fn ottava_applies_before_graces_and_to_pitched_rests_but_not_plain_rests() {
    use ariolos_engrave::ir::OttavaChange;
    use ariolos_score::frac::Frac;
    let (mut p, _) = front::build(&source(
        r"c''4\rest \slashedGrace { c''16 } c''4 r4 c''4\rest",
    ))
    .unwrap();
    p.measures[0].ottava_changes.push(OttavaChange {
        staff: 0,
        onset: Frac::new(1, 4).unwrap(),
        grace_before: Frac::new(1, 16).unwrap(),
        level: 1,
    });
    let n = notation::notate(&p);
    let events = &n.measures[0].voices[0].events;
    assert!(matches!(events[0].item, Item::Rest(r) if r.pos == 1 && r.fixed));
    assert!(matches!(&events[1].item, Item::Chord(h) if h[0].pos == -6));
    assert!(matches!(&events[2].item, Item::Chord(h) if h[0].pos == -6));
    assert!(matches!(events[3].item, Item::Rest(r) if r.pos == 0 && !r.fixed));
    assert!(matches!(events[4].item, Item::Rest(r) if r.pos == -6 && r.fixed));
}

#[test]
fn only_ties_that_cross_a_change_restate_their_alteration() {
    use Sign::Sharp as S;
    // The change precedes the first tie target only. The second tie continues
    // under the same clef, even though its pitch still needs a sign on reattack.
    assert_eq!(
        signs(r"cs'4~ \clef bass cs'4~ cs'4 cs'4"),
        [Some(S), Some(S), None, Some(S)]
    );
    // A longer tie in the other branch spans the change and an intervening note.
    assert_eq!(
        signs(r"<< { g'4 \clef bass a4 b4 c'4 } \\ { cs'2~ cs'2 } >>")
            .iter().filter(|s| **s == Some(S)).count(),
        2
    );
    let src = source(r"<< { c'2 \clef bass c'2 } \\ { cs'1~ } >>")
        .replace("mel = ", "mel.2 = { << { c'1 } \\\\ { cs'2~ cs'2 } >> }\nmel = ")
        .replace(r"\mel.1 |", r"\mel.1 | \mel.2 |");
    let (piece, _) = front::build(&src).unwrap();
    let n = notation::notate(&piece);
    let carried: Vec<_> = n.measures[1].voices[0].events.iter().filter_map(|e| match &e.item {
        Item::Chord(h) if h[0].tied => Some(h[0].accidental.map(|a| a.sign)),
        _ => None,
    }).collect();
    assert_eq!(carried, [Some(S), None]);
}
