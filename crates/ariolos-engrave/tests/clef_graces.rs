//! Clef state, accidentals and glyph columns follow exact written grace moments.
use ariolos_engrave::app::{self, Request};
use ariolos_engrave::dump::item_bounds;
use ariolos_engrave::font::MusicFont;
use ariolos_engrave::ir::Piece;
use ariolos_engrave::layout::columns::measure_columns;
use ariolos_engrave::notation::{self, Item, Sign};
use ariolos_engrave::scene::{MeasurePart, Role, Target};
use ariolos_engrave::{checks, front};
use ariolos_score::frac::Frac;

fn source(body: &str) -> String {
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
fn positions(p: &Piece, voice: usize) -> Vec<i32> {
    notation::notate(p).measures[0].voices[voice]
        .events
        .iter()
        .filter_map(|e| {
            if let Item::Chord(h) = &e.item {
                Some(h[0].pos)
            } else {
                None
            }
        })
        .collect()
}
fn two_voices(upper: &str, lower: &str) -> String {
    format!(
        r#"\version "2.26.0"
\language "english"
\header {{ tagline = ##f }}
upper.1 = {{ {upper} }}
lower.1 = {{ {lower} }}
upper = {{ \voiceOne \clef treble \key c \major \time 4/4 \upper.1 | }}
lower = {{ \voiceTwo \clef treble \key c \major \time 4/4 \lower.1 | }}
\score {{ \new Staff \with {{ midiInstrument = "violin" }} << \new Voice \upper \new Voice \lower >> \layout {{}} \midi {{}} }}"#
    )
}

#[test]
fn clefs_before_between_and_after_graces_match_written_order() {
    // Positions measured on LilyPond 2.26's grobs, not taken from the engraver's IR.
    for (body, want, phase) in [
        (
            r"c'4 \grace { c'16 } \clef bass c'4 c'2",
            vec![-6, -6, 6, 6],
            Frac::ZERO,
        ),
        (
            r"c'4 \clef bass \grace { c'16 } c'4 c'2",
            vec![-6, 6, 6, 6],
            Frac::new(1, 16).unwrap(),
        ),
        (
            r"c'4 \grace { c'16 } \clef bass \grace { c'16 } c'4 c'2",
            vec![-6, -6, 6, 6, 6],
            Frac::new(1, 16).unwrap(),
        ),
        (
            r"\grace { c'16 } \clef bass \grace { c'16 } c'1",
            vec![-6, 6, 6],
            Frac::new(1, 16).unwrap(),
        ),
        (
            r"c'4 \grace { c'16 \clef bass c'16 } c'4 c'2",
            vec![-6, -6, 6, 6, 6],
            Frac::new(1, 16).unwrap(),
        ),
    ] {
        let p = build(&source(body));
        assert_eq!(positions(&p, 0), want, "{body}");
        assert_eq!(p.measures[0].clef_changes.len(), 1);
        assert_eq!(p.measures[0].clef_changes[0].grace_before, phase);
    }
}

#[test]
fn clef_resets_accidentals_only_after_the_written_change() {
    use Sign::{Natural as N, Sharp as S};
    for (body, want) in [
        (
            r"cs'4 \grace { cs'16 } \clef bass cs'4 c'2",
            vec![Some(S), None, Some(S), Some(N)],
        ),
        (
            r"cs'4 \clef bass \grace { cs'16 } cs'4 c'2",
            vec![Some(S), Some(S), None, Some(N)],
        ),
        (
            r"cs'4 \grace { cs'16 } \clef bass \grace { cs'16 } cs'4 c'2",
            vec![Some(S), None, Some(S), None, Some(N)],
        ),
    ] {
        let p = build(&source(body));
        let n = notation::notate(&p);
        let signs: Vec<_> = n.measures[0].voices[0]
            .events
            .iter()
            .filter_map(|e| {
                if let Item::Chord(h) = &e.item {
                    Some(h[0].accidental.map(|a| a.sign))
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(signs, want, "{body}");
    }
}

#[test]
fn unequal_grace_durations_share_the_correct_clef_and_physical_column() {
    let p = build(&two_voices(
        r"c'4 \grace { c'16 } \clef bass \grace { c'16 } c'4 c'2",
        r"c'4 \grace { c'8 } c'4 c'2",
    ));
    assert_eq!(positions(&p, 0), [-6, -6, 6, 6, 6]);
    assert_eq!(positions(&p, 1), [-6, -6, 6, 6]);
    let n = notation::notate(&p);
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        let mc = measure_columns(&p, 0, &n.measures[0], font.font());
        let early = mc
            .columns
            .iter()
            .find(|c| c.grace_before == Frac::new(1, 8).unwrap())
            .unwrap();
        assert!(early.notes.iter().any(|n| n.voice == 0 && n.event == 1));
        assert!(early.notes.iter().any(|n| n.voice == 1 && n.event == 1));
        assert!(early.clefs.is_empty());
        let late = mc
            .columns
            .iter()
            .find(|c| c.grace_before == Frac::new(1, 16).unwrap())
            .unwrap();
        assert_eq!(late.notes.len(), 1);
        assert_eq!(late.notes[0].event, 2);
        assert_eq!(late.clefs.len(), 1);
        assert_eq!(late.clefs[0].change, 0);
    }
}

#[test]
fn two_changes_at_one_onset_have_distinct_clear_glyphs_and_selection_targets() {
    let src = source(r"c'4 \grace { c'16 } \clef bass \grace { c'16 } \clef treble c'4 c'2");
    let p = build(&src);
    assert_eq!(positions(&p, 0), [-6, -6, 6, -6, -6]);
    assert_eq!(p.measures[0].clef_changes.len(), 2);
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        for staff_space_mm in [1.75, 2.6] {
            let a = app::engrave(
                &src,
                &Request {
                    font,
                    staff_space_mm: Some(staff_space_mm),
                    ..Request::default()
                },
            )
            .unwrap();
            assert!(checks::check(&a.engraving, font.font()).is_empty());
            let all: Vec<_> = a
                .engraving
                .pages
                .iter()
                .flat_map(|p| &p.systems)
                .flat_map(|s| &s.items)
                .collect();
            let head = |event: usize| {
                let id = format!("mel.1:{event}");
                let el = a
                    .engraving
                    .elements
                    .iter()
                    .position(|e| e.id == id)
                    .unwrap() as u32;
                item_bounds(
                    &all.iter()
                        .find(|i| i.role == Role::NoteHead && i.element == Some(el))
                        .unwrap()
                        .shape,
                    font.font(),
                )
            };
            for (change, before, after) in [(0, 1, 2), (1, 2, 3)] {
                let target = Target::Measure {
                    label: 1,
                    part: MeasurePart::ClefChange { staff: 0, change },
                };
                let glyph = all
                    .iter()
                    .find(|i| i.role == Role::Clef && i.addr.target == target && !i.addr.derived)
                    .unwrap();
                let b = item_bounds(&glyph.shape, font.font());
                assert!(
                    head(before).x1 < b.x0,
                    "{font:?} clef {change} precedes old note"
                );
                assert!(
                    b.x1 < head(after).x0,
                    "{font:?} clef {change} reaches new note"
                );
            }
        }
    }
}

#[test]
fn parallel_clef_changes_compare_exact_grace_moments() {
    let valid = two_voices(
        r"c'4 \clef bass \grace { c'16 c'16 } c'4 c'2",
        r"c'4 \grace { c'16 } \clef treble \grace { c'16 } c'4 c'2",
    );
    let p = build(&valid);
    assert_eq!(p.measures[0].clef_changes.len(), 2);
    assert_eq!(positions(&p, 0), [-6, 6, -6, -6, -6]);
    assert_eq!(positions(&p, 1), [-6, 6, -6, -6, -6]);
    let invalid = two_voices(
        r"c'4 \clef bass \grace { c'16 c'16 } c'4 c'2",
        r"c'4 \clef treble \grace { c'8 } c'4 c'2",
    );
    assert_eq!(front::build(&invalid).unwrap_err().code, "front.clef");
}
