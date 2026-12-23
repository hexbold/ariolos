//! Clefs and ottava change the written staff position; the explicitly written pitch
//! keeps its sound through both MIDI readings and a MusicXML round trip.
use ariolos_engrave::{front, ir::EventKind};
use ariolos_import::{read_musicxml, Options as ImportOptions};
use ariolos_lyimport::smf;
use ariolos_midi::{render_source_with, Options as MidiOptions};
use ariolos_musicxml::{export_source, interpret_source, timeline::EvKind};

fn score(clef: &str, level: i8) -> String {
    format!(
        r#"\version "2.26.0"
\language "english"
\header {{ title = "Written octaves" tagline = ##f }}
mel.1 = {{ cs''2~ \ottava #{level} cs''4 \slashedGrace {{ d''16 }} <e'' g''>4 }}
mel.2 = {{ <e'' g''>2 \ottava #0 c''2 }}
mel = {{ \clef "{clef}" \key c \major \time 4/4 \mel.1 | \mel.2 | }}
\score {{ \new Staff \with {{ midiInstrument = "violin" }} \mel \layout {{}} \midi {{}} }}"#
    )
}

fn pitches(src: &str) -> Vec<String> {
    let it = interpret_source(src).unwrap();
    it.timeline
        .voices
        .iter()
        .flat_map(|v| &v.events)
        .filter_map(|e| match &e.kind {
            EvKind::Note(h) => Some(format!(
                "{:?} {:?} {:?} {:?}",
                e.onset,
                e.dur,
                e.grace.is_some(),
                h.iter()
                    .map(|h| (h.pitch, h.tie_start, h.tie_stop))
                    .collect::<Vec<_>>()
            )),
            _ => None,
        })
        .collect()
}

#[test]
fn clef_and_ottava_do_not_transpose_midi_or_the_interpreted_pitches() {
    let plain = score("treble", 0);
    let expected = pitches(&plain);
    for opts in [MidiOptions::reference(), MidiOptions::default()] {
        let midi = render_source_with(&plain, &opts).unwrap().midi;
        for clef in front::clef_names()
            .iter()
            .filter(|name| **name != "percussion")
        {
            for level in -2..=2 {
                let src = score(clef, level);
                assert_eq!(pitches(&src), expected, "{clef} {level}");
                assert_eq!(
                    smf::compare(&render_source_with(&src, &opts).unwrap().midi, &midi),
                    None,
                    "{clef} {level}"
                );
            }
        }
    }
}

#[test]
fn new_clefs_and_all_octave_shift_levels_survive_musicxml_without_sounding_changes() {
    for (clef, level) in [
        ("soprano", 1),
        ("mezzosoprano", -1),
        ("baritone", 2),
        ("varbaritone", -2),
        ("subbass", 0),
        ("french", 1),
        ("treble^8", -1),
        ("bass^8", 2),
    ] {
        let src = score(clef, level);
        let (p, w) = front::build(&src).unwrap();
        assert!(w.is_empty(), "{w:?}");
        // Ottava metadata changes no absolute pitch in the engraved IR either.
        let plain = front::build(&score(clef, 0)).unwrap().0;
        let sounds = |p: &ariolos_engrave::ir::Piece| -> Vec<_> {
            p.measures
                .iter()
                .flat_map(|m| &m.voices)
                .flat_map(|v| &v.events)
                .filter_map(|e| match &e.kind {
                    EventKind::Chord(h) => Some(h.iter().map(|h| h.sound).collect::<Vec<_>>()),
                    _ => None,
                })
                .collect()
        };
        assert_eq!(sounds(&p), sounds(&plain));
        let out: serde_json::Value = serde_json::from_str(&export_source(&src).unwrap()).unwrap();
        let xml = out["musicxml"].as_str().unwrap();
        let imported = read_musicxml(xml.as_bytes(), &ImportOptions::default()).unwrap();
        assert!(
            imported.report.is_empty(),
            "{clef} {level}: {:?}",
            imported.report
        );
        assert_eq!(
            pitches(&src),
            pitches(&imported.text),
            "{clef} {level}\n{}",
            imported.text
        );
        assert!(imported.text.contains(clef), "{clef}: {}", imported.text);
        let midi = render_source_with(&src, &MidiOptions::reference())
            .unwrap()
            .midi;
        assert_eq!(
            smf::compare(
                &render_source_with(&imported.text, &MidiOptions::reference())
                    .unwrap()
                    .midi,
                &midi
            ),
            None,
            "{clef} {level}"
        );
    }
}

#[test]
fn switching_or_restating_a_bracket_survives_export_import_and_the_strict_gate() {
    // A visual direction in MusicXML, with its position relative to the following notes.
    fn shifts(xml: &str) -> Vec<(usize, &str)> {
        let mut notes = 0;
        xml.lines()
            .filter_map(|line| {
                let line = line.trim();
                if line.starts_with("<note>") {
                    notes += 1;
                }
                line.starts_with("<octave-shift ").then_some((notes, line))
            })
            .collect()
    }
    for source in [
        include_str!("../../ariolos-engrave/tests/fixtures/m8/ott-switch.ly"),
        include_str!("../../ariolos-engrave/tests/fixtures/m8/ott-restate.ly"),
        include_str!("../../ariolos-engrave/tests/fixtures/m8/ott-piano.ly"),
    ] {
        let exported = |text: &str| -> String {
            let json: serde_json::Value =
                serde_json::from_str(&export_source(text).unwrap()).unwrap();
            json["musicxml"].as_str().unwrap().to_owned()
        };
        let xml = exported(source);
        let imported = read_musicxml(xml.as_bytes(), &ImportOptions::default()).unwrap();
        assert!(imported.report.is_empty(), "{:?}", imported.report);
        let strict = ariolos_lyimport::import_ly(&imported.text, &Default::default()).unwrap();
        assert!(strict.engravable, "{:?}", strict.warnings);
        let expected = shifts(&xml);
        assert!(expected.len() >= 4);
        assert_eq!(
            shifts(&exported(&imported.text)),
            expected,
            "{}",
            imported.text
        );
        assert_eq!(shifts(&exported(&strict.text)), expected, "{}", strict.text);
        assert_eq!(pitches(source), pitches(&strict.text));
    }
}

#[test]
fn exported_and_reimported_changes_stay_between_the_written_grace_heads() {
    let src = r#"\version "2.26.0"
\language "english"
\header { tagline = ##f }
mel.1 = { c''4 \grace { d''16 } \ottava #1 \grace { e'''16 } \ottava #0 f''4
          \grace { f'16 } \clef bass \grace { a16 } b2 }
mel = { \clef treble \key c \major \time 4/4 \mel.1 | }
\score { \new Staff \with { midiInstrument = "violin" } \mel \layout {} \midi {} }"#;
    let export = |src: &str| {
        let reply: serde_json::Value = serde_json::from_str(&export_source(src).unwrap()).unwrap();
        reply["musicxml"].as_str().unwrap().to_owned()
    };
    let marks = |xml: &str| {
        xml.lines()
            .map(str::trim)
            .filter(|line| {
                line.starts_with("<step>")
                    || line.starts_with("<octave-shift ")
                    || line.starts_with("<sign>")
            })
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let expected = [
        "<sign>G</sign>",
        "<step>C</step>",
        "<step>D</step>",
        r#"<octave-shift type="down" size="8"/>"#,
        "<step>E</step>",
        r#"<octave-shift type="stop" size="8"/>"#,
        "<step>F</step>",
        "<step>F</step>",
        "<sign>F</sign>",
        "<step>A</step>",
        "<step>B</step>",
    ];
    let xml = export(src);
    assert_eq!(marks(&xml), expected);
    let imported = read_musicxml(xml.as_bytes(), &Default::default()).unwrap();
    assert!(imported.report.is_empty(), "{:?}", imported.report);
    assert_eq!(
        marks(&export(&imported.text)),
        expected,
        "{}",
        imported.text
    );
    let gated = ariolos_lyimport::import_ly(&imported.text, &Default::default()).unwrap();
    assert!(gated.engravable, "{:?}", gated.warnings);
    assert_eq!(marks(&export(&gated.text)), expected, "{}", gated.text);
}

#[test]
fn moving_a_staff_change_across_a_grace_is_a_notation_change_even_with_equal_midi() {
    for command in [r"\ottava #1", r"\clef bass"] {
        let wrap = |body: &str| {
            format!(
                r#"\language "english" \score {{ \new Staff {{ c'2 {body} a'2 }} \layout {{}} }}"#
            )
        };
        let before = wrap(&format!(r"{command} \grace {{ c'16 d'16 }}"));
        let middle = wrap(&format!(r"\grace {{ c'16 }} {command} \grace {{ d'16 }}"));
        let after = wrap(&format!(r"\grace {{ c'16 d'16 }} {command}"));
        for (a, b) in [(&before, &middle), (&middle, &after)] {
            let issue =
                ariolos_lyimport::meaning::compare(a, b, &ariolos_lyimport::report::Report::new())
                    .unwrap_err();
            assert_eq!(issue.code, "meaning.notation");
        }
    }
}
