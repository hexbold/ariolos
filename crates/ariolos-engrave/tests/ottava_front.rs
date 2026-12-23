//! Staff-wide ottava state, exact written starts and source positions.
use ariolos_engrave::{front, ir::*, notation};
use ariolos_score::frac::Frac;

const HEAD: &str =
    "\\version \"2.26.0\"\n\\language \"english\"\n\\header { title = \"Ottava\" tagline = ##f }\n";

fn source(bars: &str, assembly: &str) -> String {
    format!("{HEAD}{bars}\nmel = {{ \\clef treble \\key c \\major \\time 4/4 {assembly} }}\n\\score {{ \\new Staff \\mel \\layout {{}} \\midi {{}} }}\n")
}
fn q(n: i128, d: i128) -> Frac {
    Frac::new(n, d).unwrap()
}
fn build(src: &str) -> Piece {
    let (p, w) = front::build(src).unwrap_or_else(|e| panic!("{e}\n{src}"));
    assert!(w.is_empty(), "{w:?}");
    p
}

#[test]
fn levels_persist_and_explicit_restatements_remain_distinct() {
    let src = source(
        r"mel.1 = { \ottava #1 c'''2 \ottava #-1 c'2 }
mel.2 = { c'2 \ottava #0 c''2 }
mel.3 = { c'''1 }
mel.4 = { c'''1 }
mel.5 = { c'''1 }",
        r"\mel.1 | \mel.2 | \ottava #1 \mel.3 | \ottava #1 \mel.4 | \mel.5 | \ottava #0",
    );
    let p = build(&src);
    let starts: Vec<_> = p
        .measures
        .iter()
        .map(|m| (m.staves[0].ottava, m.staves[0].ottava_change))
        .collect();
    assert_eq!(
        starts,
        [(1, true), (-1, false), (1, true), (1, true), (1, false)]
    );
    let changes: Vec<Vec<_>> = p
        .measures
        .iter()
        .map(|m| {
            m.ottava_changes
                .iter()
                .map(|c| (c.staff, c.onset, c.level))
                .collect()
        })
        .collect();
    assert_eq!(
        changes,
        [
            vec![(0, q(1, 2), -1)],
            vec![(0, q(1, 2), 0)],
            vec![],
            vec![],
            vec![(0, q(1, 1), 0)]
        ]
    );
    assert_eq!(
        notation::staff_state(&p.measures[0], 0, q(0, 1)),
        (Clef::Treble, 1)
    );
    assert_eq!(
        notation::staff_state(&p.measures[0], 0, q(1, 2)),
        (Clef::Treble, -1)
    );
}

#[test]
fn a_reset_written_inside_the_last_bar_is_not_carried_past_the_score() {
    let p = build(&source(
        r"mel.1 = { c'''1 \ottava #0 }",
        r"\ottava #1 \mel.1 |",
    ));
    let m = &p.measures[0];
    assert_eq!(m.staves[0].ottava, 1);
    assert_eq!(m.ottava_changes.len(), 1);
    assert_eq!(
        (m.ottava_changes[0].onset, m.ottava_changes[0].level),
        (q(1, 1), 0)
    );
}

#[test]
fn each_command_source_is_exact_even_after_unicode_comments_and_quotes() {
    let src = source(
        r#"% Sänger: ignored \ottava #2
mel.1 = { \ottava #1 c'''4^"not \\ottava" \ottava #-1 c'4 \ottava #0 c''2 }
mel.2 = { c'''1 }
mel.3 = { c'''2 \ottava #1 c'''2 }"#,
        r"\mel.1 | \ottava #2 \mel.2 | \mel.3 | \ottava #0",
    );
    let (p, w, map) = front::build_with_sources(&src).unwrap();
    assert!(w.is_empty(), "{w:?}");
    let anchor = |label, change, suffix: &str| {
        let offset = map.ottavas[&(label, 0, change)];
        let byte = src.find(suffix).unwrap();
        assert_eq!(offset, src[..byte].chars().count(), "{suffix}");
        assert_eq!(
            src.chars().skip(offset).take(7).collect::<String>(),
            r"\ottava"
        );
    };
    anchor(1, None, r"\ottava #1 c'''4");
    anchor(1, Some(0), r"\ottava #-1 c'4");
    anchor(1, Some(1), r"\ottava #0 c''2");
    anchor(2, None, r"\ottava #2 \mel.2");
    anchor(3, Some(0), r"\ottava #1 c'''2");
    anchor(3, Some(1), r"\ottava #0 }");
    assert_eq!(map.ottavas.len(), 6);
    assert_eq!(p.measures[2].ottava_changes.len(), 2);
}

fn two_voices(a: &str, b: &str) -> String {
    format!(
        r#"{HEAD}
up.1 = {{ {a} }}
down.1 = {{ {b} }}
upper = {{ \clef treble \key c \major \time 4/4 \up.1 | }}
lower = {{ \clef treble \key c \major \time 4/4 \down.1 | }}
\score {{ \new Staff << \new Voice = "up" \upper \new Voice = "down" \lower >> \layout {{}} \midi {{}} }}"#
    )
}

#[test]
fn one_voices_change_applies_to_all_voices_of_the_staff() {
    let p = build(&two_voices(r"c'''2 \ottava #1 d'''2", r"c''2 d''2"));
    let m = &p.measures[0];
    assert_eq!(m.ottava_changes.len(), 1);
    assert_eq!(m.voices.len(), 2);
    for vm in &m.voices {
        let staff = p.voices[vm.voice].staff;
        assert_eq!(notation::staff_state(m, staff, vm.events[0].onset).1, 0);
        assert_eq!(notation::staff_state(m, staff, vm.events[1].onset).1, 1);
    }
    let equal = build(&two_voices(
        r"c'''2 \ottava #1 d'''2",
        r"c''2 \ottava #1 d''2",
    ));
    assert_eq!(equal.measures[0].ottava_changes.len(), 1);
}

#[test]
fn conflicting_simultaneous_voice_settings_are_refused() {
    for (a, b) in [
        (r"\ottava #1 c'''1", r"\ottava #-1 c'1"),
        (r"c'''2 \ottava #1 d'''2", r"c'2 \ottava #-1 d'2"),
    ] {
        let err = front::build(&two_voices(a, b)).unwrap_err();
        assert_eq!(err.code, "front.ottava", "{err}");
    }
    let both = source(
        r"mel.1 = { << { c'''2 \ottava #1 d'''2 } \\ { c'2 \ottava #-1 d'2 } >> }",
        r"\mel.1 |",
    );
    assert_eq!(front::build(&both).unwrap_err().code, "front.ottava");
    let equal = both.replace(r"\ottava #-1", r"\ottava #1");
    assert_eq!(build(&equal).measures[0].ottava_changes.len(), 1);
}

#[test]
fn repeated_and_replaced_commands_at_one_onset_have_one_final_source() {
    let src = source(r"mel.1 = { c''2 \ottava #2 \ottava #1 c'''2 }", r"\mel.1 |");
    let (p, _, map) = front::build_with_sources(&src).unwrap();
    let c = &p.measures[0].ottava_changes;
    assert_eq!(c.len(), 1);
    assert_eq!(c[0].level, 1);
    let offset = map.ottavas[&(1, 0, Some(0))];
    assert!(src
        .chars()
        .skip(offset)
        .collect::<String>()
        .starts_with(r"\ottava #1"));
    let p = build(&source(
        r"mel.1 = { \ottava #1 c'''2 \ottava #1 d'''2 }",
        r"\mel.1 |",
    ));
    assert!(p.measures[0].staves[0].ottava_change);
    assert_eq!(p.measures[0].ottava_changes.len(), 1);
    assert_eq!(p.measures[0].ottava_changes[0].level, 1);
}

#[test]
fn legal_levels_and_drum_refusals_are_explicit() {
    for level in -2..=2 {
        let src = source(
            &format!("mel.1 = {{ \\ottava #{level} c'''1 }}"),
            r"\mel.1 |",
        );
        assert_eq!(build(&src).measures[0].staves[0].ottava, level);
    }
    for level in [-3, 3] {
        let src = source(
            &format!("mel.1 = {{ \\ottava #{level} c'''1 }}"),
            r"\mel.1 |",
        );
        assert_eq!(front::build(&src).unwrap_err().code, "front.ottava");
    }
    for (bar, assembly) in [
        (r"\ottava #1 bd1", r"\dr.1 |"),
        (r"bd1", r"\ottava #-1 \dr.1 |"),
    ] {
        let src = format!(
            r#"{HEAD}
dr.1 = \drummode {{ {bar} }}
drumPart = {{ \clef percussion \time 4/4 {assembly} }}
\score {{ \new DrumStaff \drumPart \layout {{}} \midi {{}} }}"#
        );
        assert_eq!(front::build(&src).unwrap_err().code, "front.ottava");
    }
}

fn head_positions(piece: &Piece, voice: usize) -> Vec<i32> {
    notation::notate(piece).measures[0].voices[voice]
        .events
        .iter()
        .filter_map(|e| {
            if let notation::Item::Chord(heads) = &e.item {
                Some(heads[0].pos)
            } else {
                None
            }
        })
        .collect()
}

#[test]
fn ottava_changes_keep_their_order_before_between_and_after_graces() {
    // Actual LilyPond 2.26 NoteHead.staff-position probes: before 1/1, after 8/1,
    // between adjacent grace blocks 8/1/1. The written C6 does not change pitch.
    let cases: &[(&str, &[i32])] = &[
        (r"\ottava #1 \grace { c'''16 } c'''1", &[1, 1]),
        (r"\grace { c'''16 } \ottava #1 c'''1", &[8, 1]),
        (
            r"\grace { c'''16 } \ottava #1 \grace { c'''16 } c'''1",
            &[8, 1, 1],
        ),
        (r"c'''2 \grace { d'''16 } \ottava #-1 d'''2", &[8, 9, 16]),
    ];
    for (music, expected) in cases {
        let src = source(&format!("mel.1 = {{ {music} }}"), r"\mel.1 |");
        let p = build(&src);
        assert_eq!(head_positions(&p, 0), *expected, "{music}");
        for font in [
            ariolos_engrave::font::MusicFont::Emmentaler,
            ariolos_engrave::font::MusicFont::Bravura,
        ] {
            let (eng, warnings) = ariolos_engrave::engrave_with_font(
                &src,
                &ariolos_engrave::layout::Options::endless(),
                font,
            )
            .unwrap();
            assert!(warnings.is_empty(), "{font:?}: {warnings:?}");
            let heads: Vec<_> = eng
                .pages
                .iter()
                .flat_map(|p| &p.systems)
                .flat_map(|s| &s.items)
                .filter(|i| i.role == ariolos_engrave::scene::Role::NoteHead)
                .collect();
            let y = |event| {
                let addr = format!("n:mel.1:{event}/h0");
                let head = heads.iter().find(|i| eng.address(&i.addr) == addr).unwrap();
                let ariolos_engrave::scene::Shape::Glyph { y, .. } = head.shape else {
                    panic!("head glyph")
                };
                y
            };
            for i in 1..expected.len() {
                assert!(
                    (y(i) - y(0) + (expected[i] - expected[0]) as f32 / 2.0).abs() < 1e-4,
                    "{font:?} {music}"
                );
            }
        }
    }
}

#[test]
fn staff_wide_grace_phase_uses_duration_not_the_number_of_grace_notes() {
    let src = two_voices(
        r"\grace { c'''16 } \ottava #1 \grace { c'''16 } c'''1",
        r"\grace { d'''8 } d'''1",
    );
    let p = build(&src);
    assert_eq!(head_positions(&p, 0), [8, 1, 1]);
    assert_eq!(head_positions(&p, 1), [9, 2]);
    let m = &p.measures[0];
    assert_eq!(
        m.voices[0]
            .events
            .iter()
            .map(|e| e.grace_before)
            .collect::<Vec<_>>(),
        [q(1, 8), q(1, 16), q(0, 1)]
    );
    assert_eq!(
        m.voices[1]
            .events
            .iter()
            .map(|e| e.grace_before)
            .collect::<Vec<_>>(),
        [q(1, 8), q(0, 1)]
    );
    assert_eq!(m.staves[0].ottava, 0);
    assert_eq!(m.ottava_changes[0].grace_before, q(1, 16));
    // A command before a main note in another voice does not reach back into its grace.
    let p = build(&two_voices(r"\ottava #1 c'''1", r"\grace { d'''16 } d'''1"));
    assert_eq!(head_positions(&p, 0), [1]);
    assert_eq!(head_positions(&p, 1), [9, 2]);
    assert_eq!(p.measures[0].ottava_changes[0].grace_before, Frac::ZERO);
}

#[test]
fn simultaneous_grace_commands_compare_actual_moments_and_keep_all_source_anchors() {
    let conflict = two_voices(
        r"\ottava #1 \grace { c'''16 c'''16 } c'''1",
        r"\ottava #-1 \grace { d'''8 } d'''1",
    );
    assert_eq!(front::build(&conflict).unwrap_err().code, "front.ottava");
    let src = source(
        r"% Sänger
mel.1 = { \ottava #-1 \grace { c'''16 } \ottava #1 \grace { c'''16 } \ottava #0 c'''1 }",
        r"\mel.1 |",
    );
    let (p, warnings, map) = front::build_with_sources(&src).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(p.measures[0].staves[0].ottava, -1);
    assert_eq!(
        p.measures[0]
            .ottava_changes
            .iter()
            .map(|c| (c.grace_before, c.level))
            .collect::<Vec<_>>(),
        [(q(1, 16), 1), (Frac::ZERO, 0)]
    );
    for (change, command) in [
        (None, r"\ottava #-1"),
        (Some(0), r"\ottava #1"),
        (Some(1), r"\ottava #0"),
    ] {
        let byte = src.find(command).unwrap();
        assert_eq!(
            map.ottavas[&(1, 0, change)],
            src[..byte].chars().count(),
            "{command}"
        );
    }
}
