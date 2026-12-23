//! Strict syntax and placement: clefs, staff-wide ottava, and precise refusals.
use ariolos_lyimport::{report, strict};

fn score(bar: &str) -> String {
    format!(
        r#"\version "2.26.0"
\language "english"
\header {{ tagline = ##f }}
mel.1 = {{ {bar} }}
mel = {{ \clef treble \key c \major \time 4/4 \mel.1 | }}
\score {{ \new Staff \with {{ midiInstrument = "violin" }} \mel \layout {{}} \midi {{}} }}
"#
    )
}

fn accepted(source: &str) {
    let v = strict::check_source(source).expect("strict source parses");
    assert!(v.errors.is_empty(), "{source}: {:?}", v.errors);
    assert!(v.engravable, "{source}: {:?}", v.warnings);
    assert!(
        v.warnings.iter().all(|w| w.code != "later"),
        "{:?}",
        v.warnings
    );
}

fn refused(source: &str, code: &str) {
    let v = strict::check_source(source).expect("refused source parses");
    assert_eq!(
        v.errors.iter().map(|e| e.code.as_str()).collect::<Vec<_>>(),
        [code],
        "{source}: {:?}",
        v.errors
    );
    assert!(!v.engravable);
    assert!(report::message(&v.errors[0]).is_some());
}

#[test]
fn canonical_clefs_work_at_the_head_and_inside_a_bar() {
    for clef in strict::ENGRAVED_CLEFS {
        let quoted = format!("\"{clef}\"");
        accepted(
            &score("cs''4 d''4 ef''4 f''4").replace("\\clef treble", &format!("\\clef {quoted}")),
        );
        accepted(&score(&format!("cs''2 \\clef {quoted} cs''2")));
    }
    // Accepted syntax; the engraver's accidental placement is not checked here.
    accepted(&score(r"cs'4 \clef bass cs'4 \clef treble cs'4 c'4"));
}

#[test]
fn aliases_and_other_octave_clefs_remain_named_refusals() {
    for clef in strict::CLEF_SPELLINGS.iter().copied().chain([
        "treble^15",
        "treble_15",
        "bass^15",
        "bass_15",
        "alto_8",
        "treble_(8)",
        "tab",
    ]) {
        let source = score("c''1").replace("\\clef treble", &format!("\\clef \"{clef}\""));
        refused(&source, "clef.unknown");
        let v = strict::check_source(&source).unwrap();
        assert_eq!(v.errors[0].what.as_deref(), Some(clef));
    }
}

/// LilyPond reads `\clef treble_8` as `\clef "treble_8"`, but the notation quotes names with
/// `_` or `^`; the unquoted spelling is refused at the head and inside a bar.
#[test]
fn octave_clefs_without_quotes_are_refused() {
    for clef in ["treble_8", "bass_8", "treble^8", "bass^8"] {
        for source in [
            score("c''1").replace("\\clef treble", &format!("\\clef {clef}")),
            score(&format!("c''2 \\clef {clef} c''2")),
        ] {
            refused(&source, "clef.unknown");
            let v = strict::check_source(&source).unwrap();
            assert_eq!(v.errors[0].what.as_deref(), Some(clef), "{source}");
        }
    }
    accepted(&score(r"c''2 \clef bass c'2"));
}

#[test]
fn octave_warning_still_only_checks_the_contrabass_head() {
    for clef in ["treble_8", "bass_8", "treble^8", "bass^8"] {
        let source = score("c''1").replace("\\clef treble", &format!("\\clef \"{clef}\""));
        let v = strict::check_source(&source).unwrap();
        assert!(!v.warnings.iter().any(|w| w.code == "clef.octave"));
        let v = strict::check_source(&source.replace("violin", "contrabass")).unwrap();
        assert_eq!(
            v.warnings.iter().any(|w| w.code == "clef.octave"),
            clef != "bass_8"
        );
    }
}

#[test]
fn ottava_levels_bar_starts_tuplets_and_explicit_final_closes() {
    for level in -2..=2 {
        accepted(&score(&format!("\\ottava #{level} c'''2 \\ottava #0 c''2")));
        accepted(&score("c'''1").replace(
            "\\mel.1 |",
            &format!("\\ottava #{level} \\mel.1 | \\ottava #0"),
        ));
    }
    for bar in [
        r"c'''2 \ottava #1 d'''4 \ottava #1 e'''4 \ottava #0",
        r"\ottava #1 \ottava #-1 c''1 \ottava #0",
        r"\tuplet 3/2 { c'''4 \ottava #1 d'''4 e'''4 } f'''2 \ottava #0",
        r"<< { c'''2 \ottava #1 d'''2 } \\ { c''2 \ottava #1 d''2 } >> \ottava #0",
        r"<< { \ottava #1 \ottava #-1 c''1 } \\ { \ottava #-1 c'1 } >> \ottava #0",
    ] {
        accepted(&score(bar));
    }
}

#[test]
fn a_setting_at_a_bar_end_acts_at_the_next_bar() {
    let source = score(r"c'''1 \ottava #1")
        .replace("\nmel =", "\nmel.2 = { d'''1 \\ottava #0 }\nmel =")
        .replace(r"\mel.1 |", r"\mel.1 | \mel.2 |");
    accepted(&source);
}

fn voices(upper: &str, lower: &str, first: &str, second: &str) -> String {
    format!(
        r#"\version "2.26.0"
\language "english"
\header {{ tagline = ##f }}
upper.1 = {{ {upper} }}
lower.1 = {{ {lower} }}
upper = {{ \clef treble \key c \major \time 4/4 {first} \upper.1 | }}
lower = {{ \clef treble \key c \major \time 4/4 {second} \lower.1 | }}
\score {{ \new Staff \with {{ midiInstrument = "violin" }} << \new Voice \upper \new Voice \lower >> \layout {{}} \midi {{}} }}
"#
    )
}

#[test]
fn one_staff_shares_ottava_and_simultaneous_settings_agree() {
    accepted(&voices("c'''1", "c''1", r"\ottava #1", ""));
    accepted(&voices("c'''1", "c''1", r"\ottava #1", r"\ottava #1"));
    accepted(&voices(r"c'''2 \ottava #1 d'''2", "c''2 d''2", "", ""));
    refused(
        &voices("c'''1", "c''1", r"\ottava #1", r"\ottava #-1"),
        "ottava.differs",
    );
    refused(
        &voices(r"c'''2 \ottava #1 d'''2", r"c''2 \ottava #2 d''2", "", ""),
        "ottava.differs",
    );
    refused(
        &score(r"<< { c'''2 \ottava #1 d'''2 } \\ { c''2 \ottava #-1 d''2 } >>"),
        "ottava.differs",
    );
}

#[test]
fn simultaneous_voices_compare_the_effective_last_ottava_setting() {
    accepted(&voices(
        "c'''1",
        "c''1",
        r"\ottava #1 \ottava #2",
        r"\ottava #2",
    ));
    refused(
        &voices("c'''1", "c''1", r"\ottava #1 \ottava #2", r"\ottava #1"),
        "ottava.differs",
    );
    accepted(&voices(
        r"\ottava #0 c'''1",
        "c''1",
        r"\ottava #2",
        r"\ottava #0",
    ));
    let source = voices(r"c'''1 \ottava #1", "c''1", "", "")
        .replace(
            "\nupper =",
            "\nupper.2 = { \\ottava #-1 d'''1 }\nlower.2 = { d''1 }\nupper =",
        )
        .replace(r"\upper.1 |", r"\upper.1 | \ottava #2 \upper.2 |")
        .replace(r"\lower.1 |", r"\lower.1 | \ottava #-1 \lower.2 |");
    accepted(&source);
    refused(
        &source.replace(r"\ottava #-1 \lower.2", r"\ottava #1 \lower.2"),
        "ottava.differs",
    );
}

#[test]
fn ottava_range_and_effectless_final_starts_have_specific_errors() {
    for level in [-3, 3, 99] {
        refused(
            &score(&format!("c'''2 \\ottava #{level} d'''2")),
            "ottava.level",
        );
        refused(
            &score("c'''1").replace("\\mel.1 |", &format!("\\ottava #{level} \\mel.1 |")),
            "ottava.level",
        );
    }
    refused(&score(r"c'''1 \ottava #1"), "bar.placement");
    refused(
        &score("c'''1").replace("\\mel.1 |", r"\mel.1 | \ottava #1"),
        "asm.shape",
    );
    // The equivalent existing clef/tempo cases establish the same final-placement rule.
    refused(&score(r"c'''1 \clef bass"), "bar.placement");
    refused(&score(r"c'''1 \tempo 4 = 72"), "bar.placement");
    accepted(&score(r"\ottava #1 c'''1 \ottava #0"));
}

#[test]
fn drums_refuse_ottava_even_when_it_only_turns_the_level_off() {
    let drum = r#"\version "2.26.0"
\language "english"
\header { tagline = ##f }
beat.1 = \drummode { hh2 hh2 }
beat = { \clef percussion \time 4/4 \beat.1 | }
\score { \new DrumStaff \beat \layout {} \midi {} }
"#;
    refused(
        &drum.replace("hh2 hh2", r"hh2 \ottava #0 hh2"),
        "meaning.notation",
    );
    refused(
        &drum.replace(r"\beat.1 |", r"\ottava #1 \beat.1 |"),
        "meaning.notation",
    );
    refused(
        &drum.replace(r"\clef percussion", r"\clef soprano"),
        "meaning.notation",
    );
}

#[test]
fn staff_changes_distinguish_exact_grace_moments() {
    accepted(&voices(
        r"c'4 \clef bass \grace { c'16 c'16 } c'4 c'2",
        r"c'4 \grace { c'16 } \clef treble \grace { c'16 } c'4 c'2",
        "",
        "",
    ));
    refused(
        &voices(
            r"c'4 \clef bass \grace { c'16 c'16 } c'4 c'2",
            r"c'4 \clef treble \grace { c'8 } c'4 c'2",
            "",
            "",
        ),
        "clef.differs",
    );
    accepted(&voices(
        r"c'''4 \ottava #1 \grace { c'''16 c'''16 } c'''4 c'''2",
        r"c'''4 \grace { c'''16 } \ottava #-1 \grace { c'''16 } c'''4 c'''2",
        "",
        "",
    ));
    refused(
        &voices(
            r"c'''4 \ottava #1 \grace { c'''16 c'''16 } c'''4 c'''2",
            r"c'''4 \ottava #-1 \grace { c'''8 } c'''4 c'''2",
            "",
            "",
        ),
        "ottava.differs",
    );
    accepted(&voices(
        r"\ottava #1 \grace { c'''16 c'''16 } c'''1",
        r"\grace { c'''16 } \ottava #-1 \grace { c'''16 } c'''1",
        "",
        "",
    ));
    accepted(&score(r"c'4 \grace { c'16 \clef bass c'16 } c'4 c'2"));
    accepted(&score(
        r"<< { c'''4 \ottava #1 \grace { c'''16 c'''16 } c'''4 c'''2 } \\ { c'''4 \grace { c'''16 } \ottava #-1 \grace { c'''16 } c'''4 c'''2 } >>",
    ));
    refused(
        &score(
            r"<< { c'''4 \ottava #1 \grace { c'''16 c'''16 } c'''4 c'''2 } \\ { c'''4 \ottava #-1 \grace { c'''8 } c'''4 c'''2 } >>",
        ),
        "ottava.differs",
    );
}
