//! Slurs as LilyPond pairs them (one slur and one phrasing slur per Voice, a `)` before a `(`
//! at one moment): what `slur_reads` says LilyPond engraves, the interpretation with the
//! engraved slurs, and the MusicXML they come from. Each case's verdict was checked against
//! LilyPond 2.26 (its warnings, and the SVG with the dropped marks removed).
//!
//! Also the instrument names: `midiInstrument` in any case, and the drums an unknown name
//! stands for.

use ariolos_musicxml::timeline::{Mark, Side};
use ariolos_musicxml::{
    export_source, gm_name, gm_program, instrument_drum, interpret_source,
    interpret_source_engraved_slurs, slur_reads, SlurDrop,
};
use ariolos_score::{parse_export, NoteNames};

fn score(music: &str, lyrics: Option<&str>) -> String {
    let words = lyrics.map_or(String::new(), |w| {
        format!("\\new Lyrics \\lyricsto \"v\" {{ {w} }}\n")
    });
    format!(
        "\\version \"2.26.0\"\n\\language \"english\"\n\\score {{\n<<\n\\new Staff \\new Voice = \"v\" {{ {music} }}\n{words}>>\n\\layout {{}}\n}}\n"
    )
}

/// The verdicts of every slur post-event, in walk order: `(` or `)` (`\(` `\)` for phrasing
/// slurs), then `!a` (already have slur), `!e` (cannot end), `!u` (unterminated) when
/// LilyPond drops it, and `~` in a voice with lyrics.
fn verdicts(src: &str) -> Vec<String> {
    let parsed = parse_export(src).unwrap();
    let reads = slur_reads(&parsed.parsed.score, NoteNames::English).unwrap();
    reads
        .iter()
        .map(|r| {
            let side = match (r.phrasing, r.side) {
                (false, Side::Start) => "(",
                (false, Side::Stop) => ")",
                (true, Side::Start) => "\\(",
                (true, Side::Stop) => "\\)",
            };
            let why = match r.dropped {
                None => "",
                Some(SlurDrop::Already) => "!a",
                Some(SlurDrop::CannotEnd) => "!e",
                Some(SlurDrop::Unterminated) => "!u",
            };
            let lyrics = if r.lyrics { "~" } else { "" };
            format!("{side}{why}{lyrics}")
        })
        .collect()
}

#[test]
fn a_slur_opened_while_one_is_open_is_dropped() {
    let src = score("g'2.( b'8( d''8 g''2)", None);
    assert_eq!(verdicts(&src), ["(", "(!a", ")"]);
}

#[test]
fn a_slur_end_with_none_open_is_dropped() {
    let src = score("c''4( d''4) e''4) f''4", None);
    assert_eq!(verdicts(&src), ["(", ")", ")!e"]);
}

#[test]
fn a_slur_never_ended_is_dropped() {
    let src = score("c''4( d''4) e''4( f''4", None);
    assert_eq!(verdicts(&src), ["(", ")", "(!u"]);
}

#[test]
fn an_end_before_a_start_at_one_note_is_engraved_in_either_order() {
    // LilyPond ends the open slur at d'' and starts the next there, however they are written.
    for music in ["c''4( d''4() e''2)", "c''4( d''4)( e''2)"] {
        let src = score(music, None);
        assert!(
            verdicts(&src).iter().all(|v| !v.contains('!')),
            "{music}: {:?}",
            verdicts(&src)
        );
        let xml = export_source(&src).unwrap();
        assert_eq!(
            xml.matches("<slur type=\\\"start\\\"").count(),
            2,
            "{music}"
        );
    }
    // `()` with no slur open: the end is dropped, and the start never ends.
    assert_eq!(verdicts(&score("c''4() d''4", None)), ["(!u", ")!e"]);
}

#[test]
fn phrasing_slurs_pair_apart_from_slurs() {
    let src = score("c''4\\( d''4( e''4) f''4\\( g''1\\)", None);
    assert_eq!(verdicts(&src), ["\\(", "(", ")", "\\(!a", "\\)"]);
}

#[test]
fn a_voice_with_lyrics_is_marked() {
    let src = score("c''4( d''4( e''4) f''4", Some("a b c"));
    assert_eq!(verdicts(&src), ["(~", "(!a~", ")~"]);
}

#[test]
fn the_engraved_reading_has_the_slurs_of_the_musicxml() {
    let src = score("g'2.( b'8( d''8 g''2) c''4) d''4( e''4", None);
    let starts = |marks: &mut dyn Iterator<Item = &Mark>| {
        marks
            .filter(|m| matches!(m, Mark::Slur(Side::Start, _)))
            .count()
    };
    let played = interpret_source(&src).unwrap();
    let engraved = interpret_source_engraved_slurs(&src).unwrap();
    let all = |it: &ariolos_musicxml::Interpreted| -> Vec<Mark> {
        it.timeline
            .voices
            .iter()
            .flat_map(|v| v.events.iter())
            .flat_map(|e| e.marks.iter().cloned())
            .collect()
    };
    assert_eq!(starts(&mut all(&played).iter()), 3);
    assert_eq!(starts(&mut all(&engraved).iter()), 1);
    let xml = export_source(&src).unwrap();
    assert_eq!(xml.matches("<slur type=\\\"start\\\"").count(), 1);
    // The same voices and events, one for one.
    let shape = |it: &ariolos_musicxml::Interpreted| -> Vec<usize> {
        it.timeline.voices.iter().map(|v| v.events.len()).collect()
    };
    assert_eq!(shape(&played), shape(&engraved));
}

#[test]
fn implicit_grace_slurs_end_at_the_next_group_in_either_order() {
    // Checked against LilyPond 2.26 SVG: acci -> slashed ends on the second grace;
    // slashed -> acci starts there and ends on the main note. Inside one group the
    // second grace does not end the slur. Adjacent slurred groups share a stop/start.
    let cases: &[(&str, &[&[&str]])] = &[
        (
            "\\acciaccatura { d'8 } \\slashedGrace { e'8 } c'4",
            &[&["start"], &["stop"], &[]],
        ),
        (
            "\\slashedGrace { d'8 } \\acciaccatura { e'8 } c'4",
            &[&[], &["start"], &["stop"]],
        ),
        (
            "\\acciaccatura { d'16 e'16 } \\slashedGrace { f'16 g'16 } c'4",
            &[&["start"], &[], &["stop"], &[], &[]],
        ),
        (
            "\\acciaccatura { d'16 e'16 } c'4",
            &[&["start"], &[], &["stop"]],
        ),
        (
            "\\acciaccatura { d'8 } \\acciaccatura { e'8 } c'4",
            &[&["start"], &["stop", "start"], &["stop"]],
        ),
    ];
    for (music, expected) in cases {
        let out = export_source(&score(music, None)).unwrap();
        let envelope: serde_json::Value = serde_json::from_str(&out).unwrap();
        let xml = envelope["musicxml"].as_str().unwrap();
        let slurs: Vec<Vec<&str>> = xml
            .split("<note")
            .skip(1)
            .map(|note| {
                note.split("</note>")
                    .next()
                    .unwrap()
                    .split("<slur type=\"")
                    .skip(1)
                    .map(|slur| slur.split('"').next().unwrap())
                    .collect()
            })
            .collect();
        assert_eq!(slurs, *expected, "{music}: {xml}");
    }
}

#[test]
fn instrument_names_are_read_in_any_case_as_lilypond_reads_them() {
    assert_eq!(gm_program("violin"), Some(41));
    assert_eq!(gm_program("Violin"), Some(41));
    assert_eq!(gm_program("ACOUSTIC GRAND"), Some(1));
    assert_eq!(gm_name("Violin").as_deref(), Some("violin"));
    assert_eq!(gm_name("bass drum"), None);
    let src = "\\version \"2.26.0\"\n\\language \"english\"\n\\score { \\new Staff \\with { midiInstrument = \"Violin\" } { c''1 } \\layout {} }\n";
    let xml = export_source(src).unwrap();
    assert!(xml.contains("<midi-program>41</midi-program>"), "{xml}");
}

#[test]
fn an_unknown_instrument_may_name_a_drum() {
    assert_eq!(instrument_drum("bass drum"), Some("bassdrum"));
    assert_eq!(instrument_drum("Bass-Drums"), Some("bassdrum"));
    assert_eq!(instrument_drum("snare drum"), Some("snare"));
    assert_eq!(instrument_drum("crash cymbals"), Some("crashcymbal"));
    assert_eq!(instrument_drum("Triangle"), Some("triangle"));
    // General MIDI names, short drum names, other words and a drum without a key are not.
    for name in [
        "timpani",
        "woodblock",
        "bd",
        "cl",
        "piano",
        "drums",
        "tamtam",
    ] {
        assert_eq!(instrument_drum(name), None, "{name}");
    }
}
