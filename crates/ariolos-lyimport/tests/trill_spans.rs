//! Trill span export/import preserves endpoint, side, sounding pitches and MIDI timing.
use ariolos_import::{read_musicxml, Options};
use ariolos_lyimport::{meaning, report::Report, smf, strict};
use ariolos_midi::{render_source_with, Options as MidiOptions};
fn source(music: &str) -> String {
    format!(
        r#"\version "2.26.0"
\language "english"
\header {{ tagline = ##f }}
mel.1 = {{ {music} }}
mel = {{ \clef treble \key c \major \time 4/4 \tempo 4 = 60 \mel.1 | }}
\score {{ \new Staff \with {{ instrumentName = "Violin" midiInstrument = "violin" }} \mel \layout {{}} \midi {{}} }}"#
    )
}
#[test]
fn actual_musicxml_roundtrips_preserve_the_trill_in_both_readings() {
    for music in [
        r"c''2\startTrillSpan d''2\stopTrillSpan",
        r"c''2_\startTrillSpan d''2\stopTrillSpan",
        r"c''4^\startTrillSpan d''4 e''4\stopTrillSpan f''4",
        r"<c'' e''>2_\startTrillSpan <d'' f''>2\stopTrillSpan",
        r"c''4\trill\startTrillSpan d''4\stopTrillSpan\startTrillSpan e''4 f''4\stopTrillSpan",
        r"\grace { c''16\startTrillSpan d''16\stopTrillSpan } e''1",
        r"\grace { c''16\startTrillSpan } e''1\stopTrillSpan",
        r"c''2\startTrillSpan \grace { d''16\stopTrillSpan } e''2",
        r"<< { c''2\startTrillSpan d''2\stopTrillSpan } \\ { c'4_\startTrillSpan d'4 e'4 f'4\stopTrillSpan } >>",
    ] {
        let src = source(music);
        let out: serde_json::Value =
            serde_json::from_str(&ariolos_musicxml::export_source(&src).unwrap()).unwrap();
        let r = read_musicxml(
            out["musicxml"].as_str().unwrap().as_bytes(),
            &Options::default(),
        )
        .unwrap();
        assert!(r.report.is_empty(), "{music}: {:?}", r.report);
        // The raw MusicXML reader leaves the initial clef, meter and key
        // inside bar one. The import runs the same strict conversion.
        let gated = ariolos_lyimport::import_ly(&r.text, &Default::default())
            .unwrap_or_else(|e| panic!("{music}: {e:?}\n{}", r.text));
        let verdict = strict::check_source(&gated.text).unwrap();
        assert!(
            verdict.errors.is_empty() && verdict.engravable,
            "{music}: {verdict:?}\n{}",
            r.text
        );
        meaning::compare(&src, &gated.text, &Report::default())
            .unwrap_or_else(|e| panic!("{music}: {e:?}\n{}", r.text));
        for opts in [MidiOptions::reference(), MidiOptions::default()] {
            let a = render_source_with(&src, &opts).unwrap().midi;
            let b = render_source_with(&gated.text, &opts).unwrap().midi;
            assert_eq!(smf::compare(&a, &b), None, "{music}\n{}", r.text);
        }
    }
}
#[test]
fn direction_change_is_a_meaning_change_but_duplicate_sign_is_not() {
    let below = source(r"c''2_\startTrillSpan d''2\stopTrillSpan");
    let above = below.replace(r"_\startTrillSpan", r"^\startTrillSpan");
    assert!(meaning::compare(&below, &above, &Report::default()).is_err());
    let duplicate = below.replace(r"_\startTrillSpan", r"_\startTrillSpan\trill");
    assert!(strict::check_source(&duplicate).unwrap().engravable);
    meaning::compare(&below, &duplicate, &Report::default()).unwrap();
}

#[test]
fn the_stop_and_restart_on_one_note_are_independent_of_post_order() {
    let a =
        source(r"c''4\startTrillSpan d''4\stopTrillSpan\startTrillSpan e''4 f''4\stopTrillSpan");
    let b = a.replace(
        r"\stopTrillSpan\startTrillSpan",
        r"\startTrillSpan\stopTrillSpan",
    );
    meaning::compare(&a, &b, &Report::default()).unwrap();
}
