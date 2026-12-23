//! The gate on slurs and ties: independent slur channels, directed ties and meaningful half-tie
//! placement.
use ariolos_lyimport::{report, strict};

fn score(bar: &str) -> String {
    format!(
        r#"\version "2.26.0"
\language "english"
\header {{ tagline = ##f }}
mel.1 = {{ {bar} }}
mel = {{ \clef treble \key c \major \time 4/4 \mel.1 | \bar "|." }}
\score {{ \new Staff \with {{ midiInstrument = "violin" }} \mel \layout {{}} \midi {{}} }}
"#
    )
}

fn accepted(bar: &str) {
    let source = score(bar);
    let verdict = strict::check_source(&source).expect("strict source parses");
    assert!(verdict.errors.is_empty(), "{bar}: {:?}", verdict.errors);
    assert!(verdict.engravable, "{bar}: {:?}", verdict.warnings);
    assert!(
        verdict.warnings.iter().all(|w| w.code != "later"),
        "{bar}: {:?}",
        verdict.warnings
    );
    let (_, warnings) = ariolos_engrave::engrave(&source, &Default::default())
        .unwrap_or_else(|e| panic!("{bar}: {e}"));
    assert!(warnings.is_empty(), "{bar}: {warnings:?}");
}

#[test]
fn directed_and_neutral_spanners_are_accepted() {
    for bar in [
        r"c''2^( d''2)",
        r"c''2_( d''2)",
        r"c''2-( d''2-)",
        r"c''2^~ c''2",
        r"c''2_~ c''2",
        r"c''2-~ c''2",
        r"<c'' e''>2^~ <c'' e''>2",
        r"<c''^~ e''_~>2 <c'' e''>2",
        r"c''4\( d''4( e''4) f''4\)",
        r"c''2(\( d''2)\)",
        r"c''2_(^\( d''2)\)",
        r"c''2^(_\( d''2)\)",
        r"c''2-\( d''2-\)",
        r"c''4(\( \tuplet 3/2 { d''8 e''8 f''8 } )\) g''2",
        r"\tuplet 3/2 { c''8 d''8 e''8 } ^( f''2.)",
        r"\tuplet 3/2 { c''8 d''8 e''8 } ^~ e''2.",
        r"<< { c''2^\( d''2\) } \\ { c'2_( d'2) } >>",
    ] {
        accepted(bar);
    }
}

#[test]
fn half_ties_belong_to_the_marked_head_or_whole_chord() {
    for bar in [
        r"c''1\repeatTie",
        r"cs''1^\repeatTie",
        r"c''1_\repeatTie",
        r"c''1-\repeatTie",
        r"c''2.\laissezVibrer r4",
        r"c''1^\laissezVibrer",
        r"c''1_\laissezVibrer",
        r"c''1-\laissezVibrer",
        r"<c'' e''>1\repeatTie",
        r"<c'' e''>1_\laissezVibrer",
        r"<c''\repeatTie e''>1",
        r"<c'' e''\laissezVibrer>1",
        r"<c''^\repeatTie e''_\laissezVibrer>1",
        r"<c'' e''>1^\repeatTie _\laissezVibrer",
        r"c''2~ c''2\repeatTie",
        r"c''2\laissezVibrer~ c''2",
        r"<c''^~ e''>2 <c''\repeatTie e''>2",
        r"<c''\laissezVibrer~ e''\laissezVibrer>2 <c'' e''>2",
        r"c''4~ c''4\repeatTie~ c''2\repeatTie",
    ] {
        accepted(bar);
    }
}

#[test]
fn half_ties_on_silence_have_a_named_placement_fix() {
    for event in ["r1", "R1", "s1", r"a'1\rest"] {
        for command in [r"\repeatTie", r"\laissezVibrer"] {
            for direction in ["", "^", "_", "-"] {
                // A command such as \rest needs a token boundary before the '_' direction.
                let bar = format!("{event} {direction}{command}");
                let verdict = strict::check_source(&score(&bar)).expect("source parses");
                assert_eq!(verdict.errors.len(), 1, "{bar}: {:?}", verdict.errors);
                let error = &verdict.errors[0];
                assert_eq!(
                    (error.code.as_str(), error.what.as_deref()),
                    ("music.unattached", Some("half-tie:rest")),
                    "{bar}"
                );
                assert_eq!(error.at.as_deref(), Some("mel.1"));
                let message = report::message(error).expect("concrete fix");
                assert!(
                    message.contains(command) && message.contains("rest or spacer"),
                    "{message}"
                );
                assert!(!verdict.engravable);
            }
        }
    }
    for command in [r"\repeatTie", r"\laissezVibrer"] {
        accepted(&format!("c''1{command}"));
        let source = score(&format!("{command} c''1"));
        let verdict = strict::check_source(&source).expect("unattached post is a text-only bar");
        assert!(
            verdict.errors.iter().any(|e| e.code == "L3.text_only"),
            "{command}: {:?}",
            verdict.errors
        );
        assert!(!verdict.engravable);
    }
}

#[test]
fn normal_and_phrasing_slurs_must_each_pair_in_their_own_voice() {
    for bar in [
        r"c''1\(",
        r"c''1\)",
        r"c''2\( d''2\(",
        r"c''2(\( d''2)",
        r"c''2(\( d''2\)",
        r"c''4\( d''4\( e''4\) f''4\)",
        r"<< { c''2\( d''2 } \\ { c'2 d'2\) } >>",
    ] {
        let verdict = strict::check_source(&score(bar)).expect("source parses");
        assert!(!verdict.errors.is_empty(), "{bar}");
        assert!(
            verdict.errors.iter().all(|e| e.code == "music.spanner"),
            "{bar}: {:?}",
            verdict.errors
        );
        assert!(!verdict.engravable);
    }
}

#[test]
fn only_openings_take_a_forced_side_and_dynamics_stay_on_the_staff_line() {
    for (bar, what) in [
        (r"c''2( d''2^)", ")"),
        (r"c''2( d''2_)", ")"),
        (r"c''2\( d''2^\)", r"\)"),
        (r"c''2\( d''2_\)", r"\)"),
        (r"c''1^\p", r"\p"),
        (r"c''1_\f", r"\f"),
        (r"c''2^\< d''2\!", r"\<"),
        (r"c''2\< d''2_\!", r"\!"),
        (r"c''2^\cresc d''2\f", "\\cresc"),
    ] {
        let verdict = strict::check_source(&score(bar)).expect("source parses");
        assert!(
            verdict
                .errors
                .iter()
                .any(|e| e.code == "music.side" && e.what.as_deref() == Some(what)),
            "{bar}: {:?}",
            verdict.errors
        );
        assert!(
            !verdict.errors.iter().any(|e| e.code == "self_check.strict"),
            "{bar}: {:?}",
            verdict.errors
        );
        assert!(!verdict.engravable);
    }
    accepted(r"c''1-\p");
    accepted(r"c''2-\< d''2-\!");
}
