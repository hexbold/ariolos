//! Commands at the same beat can have different written times in different voices.
//! Check both the raw MusicXML import and its conversion to strict notation.
use ariolos_import::read_musicxml;
use ariolos_lyimport::{import_ly, strict};
use ariolos_musicxml::export_source;

fn source(first: &str, second: &str, first_change: &str, second_change: &str) -> String {
    format!(
        r#"\version "2.26.0"
\language "english"
\header {{ tagline = ##f }}
upper.1 = {{ c'1 }}
lower.1 = {{ d'1 }}
upper.2 = {{ {first} }}
lower.2 = {{ {second} }}
upper = {{ \clef treble \key c \major \time 4/4 \upper.1 | {first_change} \upper.2 | }}
lower = {{ \clef treble \key c \major \time 4/4 \lower.1 | {second_change} \lower.2 | }}
\score {{ \new Staff \with {{ midiInstrument = "violin" }} << \new Voice \upper \new Voice \lower >> \layout {{}} \midi {{}} }}"#
    )
}

fn xml(src: &str) -> String {
    let output: serde_json::Value = serde_json::from_str(&export_source(src).unwrap()).unwrap();
    output["musicxml"].as_str().unwrap().to_string()
}

fn marks(xml: &str) -> Vec<&str> {
    xml.lines()
        .map(str::trim)
        .filter(|line| {
            line.starts_with("<sign>")
                || line.starts_with("<line>")
                || line.starts_with("<step>")
                || line.starts_with("<octave-shift ")
                || line.starts_with("<type>")
                || line.starts_with("<voice>")
        })
        .collect()
}

fn round_trip(src: &str) -> String {
    let v = strict::check_source(src).unwrap();
    assert!(v.errors.is_empty() && v.engravable, "{src}\n{v:?}");
    let out = xml(src);
    let imported = read_musicxml(out.as_bytes(), &Default::default()).unwrap();
    assert!(imported.report.is_empty(), "{:?}", imported.report);
    assert_eq!(
        marks(&xml(&imported.text)),
        marks(&out),
        "{}",
        imported.text
    );
    let strict = import_ly(&imported.text, &Default::default())
        .unwrap_or_else(|e| panic!("{e:?}\n{}", imported.text));
    assert!(strict.engravable, "{:?}", strict.warnings);
    assert_eq!(marks(&xml(&strict.text)), marks(&out), "{}", strict.text);
    out
}

#[test]
fn octave_changes_before_unequal_graces_keep_their_voices() {
    let a = r"c''4 \ottava #1 \grace { d''8 } e''2.";
    let b = r"f'4 \ottava #-2 \grace { g'16 } a'2. \ottava #0";
    for (first, second) in [(a, b), (b, a)] {
        let out = round_trip(&source(first, second, "", ""));
        assert_eq!(out.matches("<octave-shift ").count(), 4);
        for size in [8, 15] {
            assert_eq!(out.matches(&format!("size=\"{size}\"")).count(), 2);
        }
    }
}

#[test]
fn header_clef_precedes_the_grace_and_second_clef_belongs_to_the_principal() {
    for clef in [r"\clef alto", ""] {
        let a = ("e'1", r"\clef bass");
        let b = (r"\grace { f'16 } a'1", clef);
        for (first, second) in [(a, b), (b, a)] {
            let out = round_trip(&source(first.0, second.0, first.1, second.1));
            assert_eq!(out.matches("<sign>F</sign>").count(), 1);
            assert_eq!(
                out.matches("<sign>C</sign>").count(),
                usize::from(!clef.is_empty())
            );
        }
    }
}

#[test]
fn a_mid_measure_clef_in_a_second_voice_stays_before_its_own_grace() {
    let a = r"c''4 \clef alto \grace { d''8 } e''2.";
    for b in [
        r"f'4 \clef bass \grace { g'16 } a'2.",
        // A return to treble can precede the change to alto in XML order.
        r"f'4 \clef treble \grace { g'16 } a'2.",
    ] {
        for (first, second) in [(a, b), (b, a)] {
            let out = round_trip(&source(first, second, "", ""));
            assert_eq!(out.matches("<sign>").count(), 3);
        }
    }
}

#[test]
fn moving_a_command_across_unequal_graces_changes_the_notation() {
    for command in [r"\clef alto", r"\ottava #1"] {
        let make = |a: &str, b: &str| {
            source(
                &format!(r"c''4 {a} \grace {{ d''8 }} e''2."),
                &format!(r"f'4 {b} \grace {{ g'16 }} a'2."),
                "",
                "",
            )
        };
        let a = make(command, "");
        let b = make("", command);
        let issue = ariolos_lyimport::meaning::compare(&a, &b, &Default::default()).unwrap_err();
        assert_eq!(issue.code, "meaning.notation", "{command}");
    }
}
