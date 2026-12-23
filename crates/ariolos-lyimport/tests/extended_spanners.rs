//! Written glissando/trill endpoints, branch identity, and lossless strict import.
use ariolos_lyimport::{import_ly, report, strict, Options};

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
fn accepted(source: &str) {
    let v = strict::check_source(source).expect("source parses");
    assert!(v.errors.is_empty(), "{source}: {:?}", v.errors);
    assert!(v.engravable, "{source}: {:?}", v.warnings);
    assert!(
        v.warnings.iter().all(|i| i.code != "later"),
        "{source}: {:?}",
        v.warnings
    );
    let imported = import_ly(source, &Options::default()).expect("strict import preserves spans");
    assert_eq!(imported.text, source);
    assert!(imported.report.is_empty(), "{:?}", imported.report);
    assert!(imported.engravable);
}
fn refused(source: &str, command: &str) {
    let v = strict::check_source(source).expect("refused source parses");
    assert!(!v.errors.is_empty(), "{source}");
    assert!(
        v.errors.iter().all(|i| i.code == "music.spanner"),
        "{source}: {:?}",
        v.errors
    );
    assert!(
        v.errors.iter().any(|i| i.what.as_deref() == Some(command)),
        "{source}: {:?}",
        v.errors
    );
    assert!(!v.engravable);
    for i in &v.errors {
        assert!(report::message(i).is_some());
    }
}

#[test]
fn glissandi_link_consecutive_single_pitched_events() {
    for body in [
        r"c''2\glissando d''2",
        r"c''4\glissando d''4\glissando e''2",
        r"cs''4.\glissando df''8 e''2",
        r"<c''>2\glissando <d''>2",
        r"c''2-\glissando d''2",
        r"\tuplet 3/2 { c''8 d''8 e''8 } \glissando f''2.",
        r"\grace { c''16\glissando d''16 } e''1",
        r"\grace { c''16\glissando } d''1",
        r"\grace { c''16\glissando } \grace { d''16 } e''1",
        r"c''2\glissando \grace { d''16 } e''2",
        r"<< { c''2\glissando d''2 } \\ { e'2\glissando f'2 } >>",
    ] {
        accepted(&score(body));
    }
    let cross_bar = score(r"c''1\glissando")
        .replace("\nmel =", "\nmel.2 = { \\grace { d''16 } e''1 }\nmel =")
        .replace(r"\mel.1 |", r"\mel.1 | \mel.2 |");
    accepted(&cross_bar);
}

#[test]
fn glissandi_refuse_silence_chords_drums_missing_targets_and_member_posts() {
    for body in [
        r"c''1\glissando",
        r"c''4\glissando << { e''4 } \\ { e'4 } >> d''2",
        r"R1\glissando",
        r"c''2\glissando r2",
        r"c''2\glissando s2",
        r"c''2\glissando a'2\rest",
        r"r2\glissando d''2",
        r"s2\glissando d''2",
        r"a'2\rest \glissando d''2",
        r"<c'' e''>2\glissando d''2",
        r"c''2\glissando <d'' f''>2",
        r"<c''\glissando e''>2 d''2",
        r"c''2\glissando\glissando d''2",
        r"<< { c''1\glissando } \\ { d'1 } >>",
    ] {
        refused(&score(body), r"\glissando");
    }
    let drum = r#"\version "2.26.0"
\language "english"
\header { tagline = ##f }
beat.1 = \drummode { hh2\glissando sn2 }
beat = { \clef percussion \time 4/4 \beat.1 | }
\score { \new DrumStaff \beat \layout {} \midi {} }
"#;
    refused(drum, r"\glissando");
}

#[test]
fn trills_span_notes_whole_chords_graces_and_bars_independently_of_dynamics() {
    for body in [
        r"c''2\startTrillSpan d''2\stopTrillSpan",
        r"c''2_\startTrillSpan d''2\stopTrillSpan",
        r"c''2^\startTrillSpan d''2\stopTrillSpan",
        r"c''2-\startTrillSpan d''2-\stopTrillSpan",
        r"<c'' e''>2\startTrillSpan <d'' f''>2\stopTrillSpan",
        r"c''4\startTrillSpan d''4\f e''2\stopTrillSpan",
        r"c''2\trill\startTrillSpan d''2\stopTrillSpan",
        r"c''4\startTrillSpan d''4\stopTrillSpan\startTrillSpan e''2\stopTrillSpan",
        r"c''4\startTrillSpan d''4\startTrillSpan\stopTrillSpan e''2\stopTrillSpan",
        r"\grace { c''16\startTrillSpan d''16\stopTrillSpan } e''1",
        r"\grace { c''16\startTrillSpan } d''1\stopTrillSpan",
        r"\grace { c''16\startTrillSpan } \grace { d''16\stopTrillSpan } e''1",
        r"c''2\startTrillSpan \grace { d''16\stopTrillSpan } e''2",
        r"\tuplet 3/2 { c''8 d''8 e''8 } \startTrillSpan f''2.\stopTrillSpan",
        r"<< { c''2\startTrillSpan d''2\stopTrillSpan } \\ { c'2\startTrillSpan d'2\stopTrillSpan } >>",
    ] {
        accepted(&score(body));
    }
    let cross_bar = score(r"c''1\startTrillSpan")
        .replace("\nmel =", "\nmel.2 = { d''1\\stopTrillSpan }\nmel =")
        .replace(r"\mel.1 |", r"\mel.1 | \mel.2 |");
    accepted(&cross_bar);
    // An explicitly open trill draws to the end and gets the layout warning; it is not
    // a malformed strict span. This also covers an open trill starting on a grace.
    accepted(&score(r"c''1\startTrillSpan"));
    accepted(&score(r"\grace { c''16\startTrillSpan } d''1"));
}

#[test]
fn trills_refuse_unattached_or_reopened_endpoints_in_the_written_voice() {
    for (body, command) in [
        (r"c''1\stopTrillSpan", r"\stopTrillSpan"),
        (r"R1\startTrillSpan", r"\startTrillSpan"),
        (
            r"c''2\startTrillSpan d''2\startTrillSpan",
            r"\startTrillSpan",
        ),
        (r"c''1\startTrillSpan\stopTrillSpan", r"\stopTrillSpan"),
        (r"c''1\stopTrillSpan\startTrillSpan", r"\stopTrillSpan"),
        (r"r2\startTrillSpan d''2", r"\startTrillSpan"),
        (r"s2\startTrillSpan d''2", r"\startTrillSpan"),
        (r"a'2\rest \startTrillSpan d''2", r"\startTrillSpan"),
        (r"c''2\startTrillSpan r2\stopTrillSpan", r"\stopTrillSpan"),
        (r"c''2\startTrillSpan s2\stopTrillSpan", r"\stopTrillSpan"),
        (r"<c''\startTrillSpan e''>1", r"\startTrillSpan"),
        (
            r"<< { c''1\startTrillSpan } \\ { d'1\stopTrillSpan } >>",
            r"\stopTrillSpan",
        ),
    ] {
        refused(&score(body), command);
    }
}

#[test]
fn only_trill_starts_accept_forced_sides() {
    for (body, word) in [
        (r"c''2^\glissando d''2", r"\glissando"),
        (r"c''2_\glissando d''2", r"\glissando"),
        (
            r"c''2\startTrillSpan d''2^\stopTrillSpan",
            r"\stopTrillSpan",
        ),
        (
            r"c''2\startTrillSpan d''2_\stopTrillSpan",
            r"\stopTrillSpan",
        ),
    ] {
        let v = strict::check_source(&score(body)).unwrap();
        assert_eq!(v.errors.len(), 1, "{body}: {:?}", v.errors);
        assert_eq!(v.errors[0].code, "music.side");
        assert_eq!(v.errors[0].what.as_deref(), Some(word));
        assert!(!v.engravable);
    }
}
