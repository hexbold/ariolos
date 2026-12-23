//! Beams: accepted contexts, named refusals and notation-preserving import.
use ariolos_lyimport::{import_ly, report, strict};

fn score(bars: &[&str], assembly: Option<&str>) -> String {
    let definitions = bars
        .iter()
        .enumerate()
        .map(|(i, bar)| format!("mel.{} = {{ {bar} }}\n", i + 1))
        .collect::<String>();
    let refs = (1..=bars.len())
        .map(|i| format!("\\mel.{i} | "))
        .collect::<String>();
    let assembly = assembly.unwrap_or(&refs);
    format!(
        r#"\version "2.26.0"
\language "english"
\header {{ tagline = ##f }}
{definitions}mel = {{ \clef treble \key c \major \time 4/4 {assembly} \bar "|." }}
\score {{ \new Staff \with {{ midiInstrument = "violin" }} \mel \layout {{}} \midi {{}} }}
"#
    )
}

fn accepted(source: &str) {
    let verdict = strict::check_source(source).expect("source parses");
    assert!(verdict.errors.is_empty(), "{source}\n{:?}", verdict.errors);
    assert!(verdict.engravable, "{source}\n{:?}", verdict.warnings);
    assert!(
        verdict.warnings.iter().all(|w| w.code != "later"),
        "{:?}",
        verdict.warnings
    );
    ariolos_engrave::engrave(source, &Default::default()).expect("accepted beams render");
}

#[test]
fn beams_follow_written_voice_and_grace_boundaries() {
    for bar in [
        r"c''8[ d''8 e''8 f''8] g''2",
        r"<c'' e''>8[ <d'' f''>8] g''2.",
        r"c''8\noBeam d''8 e''4 f''2",
        r"c''4\noBeam r4\noBeam s2\noBeam",
        r"\autoBeamOff c''8 d''8 \autoBeamOn e''4 f''2",
        r"c''8[ \tuplet 3/2 { d''8 e''8 f''8 } g''8] a''2",
        r"\tuplet 3/2 { c''8[ d''8 e''8 } ] f''2.",
        r"c''8[ \grace { d''16[ e''16] } f''8] g''2.",
        r"<< { c''8[ d''8] e''2. } \\ { c'8[ d'8] e'2. } >>",
        r"c''8:32[ d''8:32] e''2.",
    ] {
        accepted(&score(&[bar], None));
    }
    accepted(&score(
        &[r"c''8[ d''8] e''2.", r"f''8 g''8 a''2."],
        Some(r"\autoBeamOff \mel.1 | \autoBeamOn \mel.2 |"),
    ));
}

#[test]
fn malformed_beams_give_named_errors_instead_of_front_failures() {
    for (bar, what) in [
        (r"c''8[ d''8[ e''8] f''8] g''2", "beam:pair"),
        (r"c''8] d''8 e''4 f''2", "beam:pair"),
        (r"c''8[ d''8 e''4 f''2", "beam:boundary"),
        (r"c''8[ r8 d''8] e''8 f''2", "beam:note"),
        (r"c''8[ s8 d''8] e''8 f''2", "beam:note"),
        (r"c''8[ R2 d''8] e''4", "beam:note"),
        (r"c''8[ d''4 e''8] f''2", "beam:note"),
        (r"c''8[ d''8\noBeam e''8] f''8 g''2", "beam:nobeam"),
        (r"c''8[] d''8 e''4 f''2", "beam:event"),
        (r"<c''[ e''>8 <d'' f''>8] g''2.", "beam:chord"),
        (r"<c''\noBeam e''>8 d''8 g''2.", "beam:chord"),
        (r"\tuplet 3/2 { c''8[ d''8 e''8] } ] f''2.", "beam:event"),
        (r"c''8[ d''8][ e''8 f''8] g''2", "beam:event"),
        (r"\grace { c''16[ } \grace { d''16] } e''1", "beam:boundary"),
        (r"\grace { c''16[ } d''8] e''8 f''2.", "beam:boundary"),
        (
            r"<< { c''8[ d''8 e''2. } \\ { c'8 d'8] e'2. } >>",
            "beam:boundary",
        ),
        (
            r"c''8[ << { d''8] e''4 } \\ { f'4. } >> g''2",
            "beam:boundary",
        ),
        (r"\repeat tremolo 4 { c''16[ d''16] } c''2", "beam:note"),
        (
            r"c''8[ \repeat tremolo 2 { d''16 e''16 } f''8] g''2",
            "beam:boundary",
        ),
    ] {
        let verdict = strict::check_source(&score(&[bar], None)).expect("source parses");
        assert!(!verdict.engravable, "{bar}");
        assert!(
            verdict.errors.iter().all(|e| e.code == "music.beam"),
            "{bar}: {:?}",
            verdict.errors
        );
        let error = verdict
            .errors
            .iter()
            .find(|e| e.what.as_deref() == Some(what))
            .unwrap_or_else(|| panic!("{bar}: {:?}", verdict.errors));
        assert!(report::message(error).is_some());
    }
    let source = score(&[r"c''8[ d''8 e''4 f''2", r"c''8] d''8 e''4 f''2"], None);
    let verdict = strict::check_source(&source).unwrap();
    assert!(verdict
        .errors
        .iter()
        .any(|e| e.code == "music.beam" && e.what.as_deref() == Some("beam:boundary")));
}

#[test]
fn automatic_beam_settings_stay_outside_nested_music() {
    for bar in [
        r"\tuplet 3/2 { \autoBeamOff c''8 d''8 e''8 } f''2.",
        r"\grace { \autoBeamOn c''16 } d''1",
        r"<< { \autoBeamOff c''1 } \\ { d'1 } >>",
    ] {
        let verdict = strict::check_source(&score(&[bar], None)).expect("source parses");
        assert!(
            verdict
                .errors
                .iter()
                .any(|e| e.code == "bar.placement" && e.what.as_deref() == Some("beam:setting")),
            "{bar}: {:?}",
            verdict.errors
        );
        assert!(!verdict.errors.iter().any(|e| e.code == "self_check.strict"));
    }
}

#[test]
fn arbitrary_nested_braces_keep_the_existing_text_only_boundary() {
    let source = score(&[r"{ \autoBeamOff c''8 d''8 } \autoBeamOn e''4 f''2"], None);
    let verdict = strict::check_source(&source).expect("source parses as text-only");
    assert_eq!(verdict.errors.len(), 1, "{:?}", verdict.errors);
    assert_eq!(verdict.errors[0].code, "L3.text_only");
    assert!(!verdict.engravable);
}

#[test]
fn lilypond_import_preserves_manual_and_automatic_beam_controls() {
    let source = score(
        &[
            r"\autoBeamOff c''8[ d''8 e''8 f''8] g''2",
            r"c''8\noBeam d''8 e''4 \autoBeamOn f''2",
        ],
        None,
    );
    let imported = import_ly(&source, &Default::default()).expect("notation-preserving import");
    accepted(&imported.text);
    for word in [r"\autoBeamOff", r"\autoBeamOn", r"\noBeam", "[", "]"] {
        assert_eq!(
            imported.text.matches(word).count(),
            source.matches(word).count(),
            "{word}: {}",
            imported.text
        );
    }
    assert!(imported
        .report
        .iter()
        .all(|r| r.code != "ly.layout_removed"));
}

#[test]
fn pitched_rests_are_no_longer_pending() {
    accepted(&score(&[r"a'4\rest b'4\rest c''2\rest"], None));
}
