//! Fingerings. `\finger` written as its own item: which event LilyPond engraves it on, each
//! case checked against LilyPond 2.26 (its SVG equals that of the spelling named in the case).
//! Finger changes (`\finger "4-5"`) and forced sides: the `<fingering>` they write, and their
//! source positions.

use ariolos_musicxml::timeline::{EvKind, Mark};
use ariolos_musicxml::{export_source, interpret_source};
use serde_json::Value;

/// Every event of the score in voice order: `60` (semitones above C0) for a note, `60+64` for
/// a chord, `r` for a rest, `s` for a skip; `g` before a grace note; `:3` for a fingering of
/// the event.
fn events(music: &str) -> Vec<String> {
    let src = format!(
        "\\version \"2.24.0\"\n\\language \"english\"\n{music}\n\\score {{ \\new Staff \\rhMusic \\layout {{}} }}\n"
    );
    let it = interpret_source(&src).unwrap_or_else(|e| panic!("{e}"));
    let mut out = Vec::new();
    for ev in it.timeline.voices.iter().flat_map(|v| v.events.iter()) {
        let grace = if ev.grace.is_some() { "g" } else { "" };
        let body = match &ev.kind {
            EvKind::Note(heads) => heads
                .iter()
                .map(|h| (h.pitch.height() / 2).to_string())
                .collect::<Vec<_>>()
                .join("+"),
            EvKind::Rest { .. } => "r".to_string(),
            EvKind::Skip => "s".to_string(),
        };
        let fingers: String = ev
            .marks
            .iter()
            .filter_map(|m| match m {
                Mark::Fingering(f, _) => Some(format!(":{f}")),
                _ => None,
            })
            .collect();
        out.push(format!("{grace}{body}{fingers}"));
    }
    out
}

#[test]
fn a_finger_at_the_start_of_a_sequence_goes_to_the_next_event() {
    // At a bar start (as `g'1\finger "3"`), not on the note before the bar line.
    assert_eq!(
        events("rh.1 = { f'1 }\nrh.2 = { \\finger \"3\" g'1 }\nrhMusic = { \\rh.1 | \\rh.2 | }"),
        ["53", "55:3"]
    );
    // After a bar check (as `g'1\finger "3"`).
    assert_eq!(
        events("rhMusic = { c'4 d'4 e'4 f'4 | \\finger \"3\" g'1 }"),
        ["48", "50", "52", "53", "55:3"]
    );
    // After a command (as `d4\finger "3"`).
    assert_eq!(
        events("rhMusic = { c'4 \\clef bass \\finger \"3\" d4 e4 f4 }"),
        ["48", "38:3", "40", "41"]
    );
    // Before a chord (as `<c' e'>4\finger "3"`).
    assert_eq!(
        events("rhMusic = { \\finger \"3\" <c' e'>4 g'2. }"),
        ["48+52:3", "55"]
    );
}

#[test]
fn the_next_event_may_be_a_grace_note_or_a_rest() {
    // On the grace note (as `\grace c''8\finger "3"`), not on the main note.
    assert_eq!(
        events("rhMusic = { \\finger \"3\" \\grace c''8 d''4 e''2. }"),
        ["g60:3", "62", "64"]
    );
    // On the rest (as `r4\finger "3"`), not on the note after it.
    assert_eq!(
        events("rhMusic = { \\finger \"3\" r4 g'4 a'2 }"),
        ["r:3", "55", "57"]
    );
    // On the skip (as `s4\finger "3"`) and on a full-bar rest (as `R1\finger "3"`).
    assert_eq!(
        events("rhMusic = { \\finger \"3\" s4 g'4 a'2 }"),
        ["s:3", "55", "57"]
    );
    assert_eq!(
        events("rhMusic = { \\finger \"3\" R1 | g'1 }"),
        ["r:3", "55"]
    );
    // On the first note of a tuplet (as `c'8\finger "3"` inside it).
    assert_eq!(
        events("rhMusic = { \\finger \"3\" \\tuplet 3/2 { c'8 d'8 e'8 } f'4 g'2 }"),
        ["48:3", "50", "52", "53", "55"]
    );
    // Past a second bar check (as `d'4\finger "3"`).
    assert_eq!(
        events("rhMusic = { c'4 | \\finger \"3\" | d'4 }"),
        ["48", "50:3"]
    );
}

#[test]
fn a_finger_after_music_stays_with_the_event_before_it() {
    // After a group, on the group's last note (as `d'4\finger "3"` inside it).
    assert_eq!(
        events("rhMusic = { { c'4 d'4 } \\finger \"3\" e'4 f'4 }"),
        ["48", "50:3", "52", "53"]
    );
    // Written on its note it is that note's post-event, also after a space.
    assert_eq!(
        events("rhMusic = { c'4 d'4 \\finger \"3\" e'2 }"),
        ["48", "50:3", "52"]
    );
}

const HEAD: &str = "\\version \"2.24.0\"\n\\language \"english\"\n";

/// The exporter's answer for a source: `musicxml` and `srcmap`.
fn export(source: &str) -> Value {
    let out = export_source(source).unwrap_or_else(|e| panic!("{e}"));
    serde_json::from_str(&out).unwrap()
}

fn staff(music: &str) -> String {
    format!("{HEAD}\\score {{ \\new Staff {{ {music} }} \\layout {{}} }}\n")
}

/// Every `<note>`: step and octave, a `^` or `_` for each `placement` of a fingering, and the
/// fingering's text: `C5:4-5`, `F5:_3`.
fn notes(xml: &str) -> Vec<String> {
    let between = |s: &str, a: &str, b: &str| {
        let i = s.find(a).unwrap() + a.len();
        s[i..i + s[i..].find(b).unwrap()].to_string()
    };
    xml.split("<note")
        .skip(1)
        .filter(|n| n.starts_with(['>', ' ']) && n.contains("<pitch>"))
        .map(|n| {
            let n = &n[..n.find("</note>").unwrap()];
            let mut out = between(n, "<step>", "<") + &between(n, "<octave>", "<");
            for f in n.split("<fingering").skip(1) {
                let (attrs, rest) = f.split_once('>').unwrap();
                let text = &rest[..rest.find('<').unwrap()];
                let side = match attrs.trim() {
                    "" => "",
                    "placement=\"above\"" => "^",
                    "placement=\"below\"" => "_",
                    other => panic!("a fingering with {other}"),
                };
                out += &format!(":{side}{text}");
            }
            out
        })
        .collect()
}

fn written(music: &str) -> Vec<String> {
    let v = export(&staff(music));
    notes(v["musicxml"].as_str().unwrap())
}

/// The `attach` records of every event of the source map that has any, in source order, as
/// `kind name "source text"`.
fn attached(source: &str) -> Vec<Vec<String>> {
    let text: Vec<char> = source.chars().collect();
    let v = export(source);
    let mut events: Vec<&Value> = v["srcmap"]["events"].as_array().unwrap().iter().collect();
    events.sort_by_key(|e| e["span"][0].as_u64());
    events
        .iter()
        .filter_map(|e| e["attach"].as_array())
        .map(|records| {
            records
                .iter()
                .map(|a| {
                    let (s, t) = (a[2].as_u64().unwrap(), a[3].as_u64().unwrap());
                    let slice: String = text[s as usize..t as usize].iter().collect();
                    format!(
                        "{} {} {slice:?}",
                        a[0].as_str().unwrap(),
                        a[1].as_str().unwrap()
                    )
                })
                .collect()
        })
        .collect()
}

#[test]
fn a_change_is_one_fingering_on_its_note_before_a_tie() {
    let v = export(&staff("c''8\\finger \"4-5\" ~ c''8 d''4 e''2"));
    let xml = v["musicxml"].as_str().unwrap();
    assert_eq!(notes(xml), ["C5:4-5", "C5", "D5", "E5"]);
    let first = &xml[xml.find("<note").unwrap()..xml.find("</note>").unwrap()];
    assert!(first.contains("<tie type=\"start\""), "{first}");
    assert!(first.contains("<tied type=\"start\""), "{first}");
    assert!(!xml.contains("substitution"), "{xml}");
    assert!(!xml.contains("<words"), "{xml}");
}

#[test]
fn a_change_goes_on_the_chord_member_it_is_written_on() {
    assert_eq!(
        written("<c'' e''\\finger \"3-4\" g''-5>2 <g' c'' e''>2\\finger \"1-2\""),
        ["C5", "E5:3-4", "G5:5", "G4:1-2", "C5", "E5"]
    );
    // A first member is no different, and every spelling of `\finger` stays on its member.
    assert_eq!(
        written("<c''\\finger \"1-2\" e''^\\finger 3 g''_\\finger \"4-5\">1"),
        ["C5:1-2", "E5:^3", "G5:_4-5"]
    );
    // A variable holding the change.
    let source = format!(
        "{HEAD}fingerVar = \\finger \"3-4\"\n\\score {{ \\new Staff {{ <c'' e''^\\fingerVar>1 }} }}\n"
    );
    assert_eq!(
        notes(export(&source)["musicxml"].as_str().unwrap()),
        ["C5", "E5:^3-4"]
    );
}

/// A whole chord's fingering goes on its first note after that member's own: the engraver
/// stacks the member's nearest, and an import reads them back in this order.
#[test]
fn a_chords_own_fingering_follows_its_first_members() {
    assert_eq!(
        written("<c''-1 e''>2-3 <c''\\finger \"1-2\" e''>2\\finger \"4-5\""),
        ["C5:1:3", "E5", "C5:1-2:4-5", "E5"]
    );
}

/// `\finger3` with no space is LilyPond's `\finger 3`, as the engraver draws it.
#[test]
fn a_glued_digit_writes_its_fingering() {
    let music = "c''4\\finger3 d''4^\\finger4 <c''\\finger5 e''>4 f''4\\finger16";
    assert_eq!(written(music), ["C5:3", "D5:^4", "C5:5", "E5", "F5:16"]);
    // The source map attaches what the MusicXML writes.
    let fingerings: Vec<String> = attached(&staff(music))
        .into_iter()
        .flatten()
        .filter(|a| a.starts_with("fingering"))
        .collect();
    assert_eq!(
        fingerings,
        [
            "fingering 3 \"\\\\finger3\"",
            "fingering 4 \"\\\\finger4\"",
            "fingering 5 \"\\\\finger5\"",
            "fingering 16 \"\\\\finger16\""
        ]
    );
}

#[test]
fn placement_is_written_only_when_the_source_forces_a_side() {
    assert_eq!(
        written("d''4^\\finger \"1-2\" e''4_\\finger \"5-4\" f''4_3 g''4^2"),
        ["D5:^1-2", "E5:_5-4", "F5:_3", "G5:^2"]
    );
    assert_eq!(
        written("d''4\\finger \"1-2\" e''4-\\finger \"5-4\" f''4-3 g''4\\finger 2"),
        ["D5:1-2", "E5:5-4", "F5:3", "G5:2"]
    );
    // Both of LilyPond's spacings, and a chord's own and its members' sides.
    assert_eq!(
        written("c''4^ \\finger \"4-5\" d''4_\\finger\"2-1\" <e''_1 g''^5>4 <e'' g''>4_\\finger \"1-2\""),
        ["C5:^4-5", "D5:_2-1", "E5:_1", "G5:^5", "E5:_1-2", "G5"]
    );
    // A fingering in a markup keeps its side too; a voice's own side is no forced side.
    assert_eq!(
        written("c''4_\\markup { \\finger \"54\" } \\voiceOne d''4-1 e''2"),
        ["C5:_54", "D5:1", "E5"]
    );
}

#[test]
fn a_note_split_at_a_bar_line_writes_its_fingering_once() {
    assert_eq!(written("c''1.\\finger \"4-5\" r2"), ["C5:4-5", "C5"]);
    assert_eq!(
        written("<c'' e''\\finger \"3-4\" g''-5>1. r2"),
        ["C5", "E5:3-4", "G5:5", "C5", "E5", "G5"]
    );
}

#[test]
fn a_change_and_the_tie_after_it_have_source_positions() {
    assert_eq!(
        attached(&staff("c''8\\finger \"4-5\" ~ c''8 d''4 e''2")),
        [["fingering 4-5 \"\\\\finger \\\"4-5\\\"\"", "tie ~ \"~\""]]
    );
    // With a direction, on a chord member, on a chord, and with what follows it.
    assert_eq!(
        attached(&staff(
            "c''4^\\finger\"4-5\"( d''4_ \\finger \"2-1\")\\p r2"
        )),
        [
            vec![
                "fingering 4-5 \"\\\\finger\\\"4-5\\\"\"",
                "slur start \"(\""
            ],
            vec![
                "fingering 2-1 \"\\\\finger \\\"2-1\\\"\"",
                "slur stop \")\"",
                "dyn p \"\\\\p\""
            ],
        ]
    );
    assert_eq!(
        attached(&staff(
            "<c'' e''\\finger \"3-4\"~ g''>2\\finger \"1-2\"\\f <c'' e'' g''>2"
        )),
        [
            vec![
                "fingering 1-2 \"\\\\finger \\\"1-2\\\"\"",
                "dyn f \"\\\\f\""
            ],
            vec!["fingering 3-4 \"\\\\finger \\\"3-4\\\"\"", "tie ~ \"~\""],
        ]
    );
}

#[test]
fn other_finger_arguments_are_stepped_over_as_the_parser_reads_them() {
    // The argument is one token, so the tie after it stays mapped; `\\finger 2` takes the
    // number as its argument.
    assert_eq!(
        attached(&staff("c''4\\finger 2 ~ c''4 r2")),
        [["fingering 2 \"\\\\finger 2\"", "tie ~ \"~\""]]
    );
    assert_eq!(
        attached(&staff("c''4\\finger \\markup { 4 } ~ c''4 r2")),
        [["fingering 4 \"\\\\finger \\\\markup { 4 }\"", "tie ~ \"~\""]]
    );
    // `\\rightHandFinger` writes no fingering.
    assert_eq!(
        attached(&staff("c''4\\rightHandFinger #2 ~ c''4 r2")),
        [["tie ~ \"~\""]]
    );
}

/// The MusicXML of a staff holding `music`.
fn staff_xml(music: &str) -> String {
    let src = format!(
        "\\version \"2.26.0\"\n\\language \"english\"\n\\score {{ \\new Staff {{ {music} }} \\layout {{}} }}\n"
    );
    let out: Value = serde_json::from_str(&export_source(&src).expect(music)).unwrap();
    out["musicxml"].as_str().unwrap().to_string()
}

/// LilyPond reads each of these as a chord whose notes carry marks, and `\displayLilyMusic`
/// prints `-\staccato` and `-\accent` on a chord note as `-.` and `->`. The export keeps
/// every note of the chord and writes what it writes for the spelled-out marks.
#[test]
fn marks_on_the_notes_of_a_chord_keep_every_note() {
    for (chord, spelled, expected) in [
        (
            r"<c''-. e''>4 r2.",
            r"<c''-\staccato e''>4 r2.",
            &["60+64", "r"][..],
        ),
        (
            r#"<c'' e''\finger "3-4"-. g''>4 r2."#,
            r#"<c'' e''\finger "3-4"-\staccato g''>4 r2."#,
            &["60+64+67", "r"],
        ),
        // A grace command glued to the chord.
        (
            r"\grace<c''-. e''>8 d''4 r2.",
            r"\grace<c''-\staccato e''>8 d''4 r2.",
            &["g60+64", "62", "r"],
        ),
        (
            r"\appoggiatura<c''-> e''>8 d''2 r2",
            r"\appoggiatura<c''-\accent e''>8 d''2 r2",
            &["g60+64", "62", "r"],
        ),
        (
            r"\acciaccatura<c''-. e''>8 d''2 r2",
            r"\acciaccatura<c''-\staccato e''>8 d''2 r2",
            &["g60+64", "62", "r"],
        ),
        (
            r"\slashedGrace<c''-. e''>8 d''2 r2",
            r"\slashedGrace<c''-\staccato e''>8 d''2 r2",
            &["g60+64", "62", "r"],
        ),
    ] {
        assert_eq!(
            events(&format!("rhMusic = {{ {chord} }}")),
            expected,
            "{chord}"
        );
        assert_eq!(staff_xml(chord), staff_xml(spelled), "{chord}");
    }
}

/// LilyPond reads all of these. The parser leaves the chord as text, and walking the pieces of
/// the text would lose its first notes and break the rhythm: the export refuses.
#[test]
fn a_chord_the_parser_leaves_as_text_is_refused_not_dropped() {
    for chord in [
        r"<\xNote c'' e''>4 r2.",
        r"<c''\tweak color #red -. e''>4 r2.",
        // A grace command glued to the chord leads the text.
        r"\grace<\xNote c'' e''>8 d''4 r2.",
    ] {
        let src = format!(
            "\\version \"2.26.0\"\n\\language \"english\"\n\\score {{ \\new Staff {{ {chord} }} \\layout {{}} }}\n"
        );
        let e = export_source(&src).expect_err(chord);
        assert!(e.to_string().contains("chord"), "{chord}: {e}");
    }
}

/// The digits after `\finger` on a chord member are one finger on that member, whichever
/// digit it is.
#[test]
fn a_bare_finger_on_a_chord_member_keeps_the_chord() {
    for n in 1..=5 {
        assert_eq!(
            events(&format!("rhMusic = {{ <c''\\finger {n} e''>4 r2. }}")),
            ["60+64", "r"],
            "{n}"
        );
        let src = format!(
            "\\version \"2.26.0\"\n\\language \"english\"\n\\score {{ \\new Staff {{ <c'' e''^\\finger {n}~ g''>4 <c'' e'' g''>2. }} \\layout {{}} }}\n"
        );
        let out: Value = serde_json::from_str(&export_source(&src).unwrap()).unwrap();
        let xml = out["musicxml"].as_str().unwrap();
        assert!(
            xml.contains(&format!(r#"<fingering placement="above">{n}</fingering>"#)),
            "{n}: {xml}"
        );
        assert!(xml.contains("<tie "), "{n}: the tie after it stays");
    }
}
