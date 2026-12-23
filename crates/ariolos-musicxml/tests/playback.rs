//! What the MusicXML states about playback, as the playback MIDI plays it (`src/playback.rs`):
//! `<sound dynamics>` from the MIDI's level table, the starting tempo, and the instrument,
//! channel and program of an unnamed part without `midiInstrument`.

use ariolos_musicxml::export_source;

fn xml(source: &str) -> String {
    let out = export_source(source).unwrap_or_else(|e| panic!("{e}"));
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    v["musicxml"].as_str().unwrap().to_string()
}

fn piece(score: &str) -> String {
    format!(
        "\\version \"2.24.0\"\n\\language \"english\"\n\\score {{\n{score}\n  \\layout {{}}\n}}\n"
    )
}

/// The start tags `<tag ...>` / `<tag .../>` of every `tag` element, in document order.
fn tags(xml: &str, tag: &str) -> Vec<String> {
    let open = format!("<{tag}");
    xml.match_indices(&open)
        .filter(|(i, _)| xml[i + open.len()..].starts_with([' ', '>', '/']))
        .map(|(i, _)| {
            let end = xml[i..].find('>').unwrap();
            xml[i..=i + end].to_string()
        })
        .collect()
}

/// The text of every `<tag>` element (no attributes), in document order.
/// The sound id the shared program table gives a `midiInstrument` name.
fn gm(name: &str) -> &'static str {
    ariolos_gm::PROGRAMS
        .iter()
        .find(|(n, _)| *n == name)
        .and_then(|(_, sound)| *sound)
        .unwrap()
}

fn texts(xml: &str, tag: &str) -> Vec<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    xml.match_indices(&open)
        .map(|(i, _)| {
            let body = &xml[i + open.len()..];
            body[..body.find(&close).unwrap()].to_string()
        })
        .collect()
}

#[test]
fn dynamics_sound_at_the_midi_velocity_in_percent_of_forte() {
    let out = xml(&piece(
        "\\new Staff { c'4\\pp d'4\\p e'4\\mf f'4\\f | g'4\\sfz a'4\\fp b'4\\fffff c''4\\ppppp | \
         d''1_\\markup { \\dynamic p \\italic \"dolce\" } }",
    ));
    // Velocity / 90 * 100: pp 35.7, p 49.0, mf 80, f 95.1; sfz its attack at most (ff,
    // 109.8), fp its f attack, fffff 127, ppppp 11.3; a dynamic in a markup plays like the
    // dynamic.
    assert_eq!(
        tags(&out, "sound")
            .into_iter()
            .filter(|t| t.contains("dynamics="))
            .collect::<Vec<_>>(),
        [
            "<sound dynamics=\"39.71\"/>",
            "<sound dynamics=\"54.49\"/>",
            "<sound dynamics=\"88.89\"/>",
            "<sound dynamics=\"105.64\"/>",
            "<sound dynamics=\"122\"/>",
            "<sound dynamics=\"105.64\"/>",
            "<sound dynamics=\"141.11\"/>",
            "<sound dynamics=\"12.56\"/>",
            "<sound dynamics=\"54.49\"/>",
        ]
    );
    // The sound closes its direction (after the starting tempo's, every one is a dynamic).
    let dirs: Vec<&str> = out
        .match_indices("<direction")
        .filter(|(i, _)| out[i + 10..].starts_with([' ', '>']))
        .map(|(i, _)| &out[i..i + out[i..].find("</direction>").unwrap()])
        .collect();
    assert_eq!(dirs.len(), 10);
    assert!(dirs[0].contains("<sound tempo=\"60\"/>"));
    assert!(dirs[1..]
        .iter()
        .all(|d| d.trim_end().ends_with("/>") && d.contains("<sound dynamics=")));
}

#[test]
fn the_midi_starting_tempo_is_written_where_no_metronome_mark_starts() {
    // LilyPond's MIDI plays 60 quarters a minute without a \tempo: once, in the first
    // measure of the first part, before the music.
    let out = xml(&piece(
        "<< \\new Staff { c'1 | d'1 } \\new Staff { e'1 | f'1 } >>",
    ));
    assert_eq!(tags(&out, "sound"), ["<sound tempo=\"60\"/>"]);
    let first =
        &out[out.find("<part id=\"P1\">").unwrap()..out.find("<measure number=\"2\"").unwrap()];
    assert!(first.find("<sound tempo").unwrap() < first.find("<note").unwrap());
    // In a direction, as every tempo is: an unprinted quarter-note metronome mark.
    let start = &first[first.find("<direction").unwrap()..first.find("</direction>").unwrap()];
    let compact: String = start.split_whitespace().collect::<Vec<_>>().join(" ");
    assert_eq!(
        compact,
        "<direction placement=\"above\"> <direction-type> <metronome print-object=\"no\"> \
         <beat-unit>quarter</beat-unit> <per-minute>60</per-minute> </metronome> \
         </direction-type> <sound tempo=\"60\"/>"
    );
    // A tempo without a metronome value, and one later on: the start still plays 60.
    let out = xml(&piece(
        "\\new Staff { \\tempo \"Rubato\" c'1 | \\tempo 4 = 66 d'1 }",
    ));
    assert_eq!(
        tags(&out, "sound"),
        ["<sound tempo=\"60\"/>", "<sound tempo=\"66\"/>"]
    );
    // A metronome mark at the start is the starting tempo.
    let out = xml(&piece("\\new Staff { \\tempo \"Allegro\" 4 = 132 c'1 }"));
    assert_eq!(tags(&out, "sound"), ["<sound tempo=\"132\"/>"]);
}

#[test]
fn a_tempo_range_plays_its_mean_and_a_text_alone_keeps_the_tempo() {
    // As the MIDI plays it: the range is printed whole and sounds at its middle (65, and 43
    // dotted quarters = 64.5 quarters); a text alone writes its words and no sound.
    let out = xml(&piece(
        "\\new Staff { \\tempo 4 = 60-70 c'1 | \\tempo \"Andante\" d'1 | \\tempo \"Lento\" 4. = 40-46 e'1 }",
    ));
    assert_eq!(texts(&out, "per-minute"), ["60-70", "40-46"]);
    assert_eq!(texts(&out, "words"), ["Andante", "Lento"]);
    assert_eq!(
        tags(&out, "sound"),
        ["<sound tempo=\"65\"/>", "<sound tempo=\"64.5\"/>"]
    );
}

#[test]
fn the_midi_block_tempo_is_the_starting_tempo() {
    let src = "\\version \"2.24.0\"\n\\language \"english\"\n\\score {\n\\new Staff { c'1 }\n  \
               \\layout {}\n  \\midi { \\tempo 4. = 108 }\n}\n";
    // 108 dotted quarters: 162 quarters a minute.
    let out = xml(src);
    assert_eq!(tags(&out, "sound"), ["<sound tempo=\"162\"/>"]);
    assert_eq!(texts(&out, "per-minute"), ["162"]);
    let src = "\\version \"2.24.0\"\n\\language \"english\"\n\\score {\n\\new Staff { \
               \\tempo 4 = 80 c'1 }\n  \\layout {}\n  \\midi { \\tempo 4 = 100 }\n}\n";
    assert_eq!(tags(&xml(src), "sound"), ["<sound tempo=\"80\"/>"]);
}

#[test]
fn an_unnamed_part_without_midi_instrument_plays_the_piano() {
    let out = xml(&piece(
        "<< \\new Staff { c'1 } \\new Staff \\with { instrumentName = \"Flute\" } { c''1 } \
         \\new Staff \\with { midiInstrument = \"violin\" } { g'1 } >>",
    ));
    // No part name is invented. The unnamed part's sound and program are the MIDI's piano
    // (General MIDI 1), on the channel the MIDI plays the part. The MIDI plays the named one
    // on the piano too, but it states no instrument: importers choose its sound by the name
    // (a flute, not a piano).
    assert_eq!(texts(&out, "part-name"), ["", "Flute", ""]);
    assert_eq!(texts(&out, "instrument-name"), ["", "violin"]);
    assert_eq!(
        texts(&out, "instrument-sound"),
        [gm("acoustic grand"), gm("violin")]
    );
    assert_eq!(texts(&out, "midi-program"), ["1", "41"]);
    assert_eq!(texts(&out, "midi-channel"), ["1", "3"]);
    let flute = &out[out.find("<score-part id=\"P2\">").unwrap()..];
    let flute = &flute[..flute.find("</score-part>").unwrap()];
    assert!(!flute.contains("<score-instrument") && !flute.contains("<midi-instrument"));
    assert!(!out.contains("<midi-device"));
    // A single instrument needs no `<instrument>` on its notes.
    assert!(!out.contains("<instrument "));
}

#[test]
fn a_named_instrument_without_midi_instrument_names_no_sound() {
    // A change brings in the cello: the flute before it keeps its name and channel only.
    let out = xml(&piece(
        "\\new Staff \\with { instrumentName = \"Flute\" } { c''1 | \
         \\set Staff.midiInstrument = \"cello\" c1 }",
    ));
    assert_eq!(texts(&out, "instrument-name"), ["Flute", "Flute"]);
    assert_eq!(texts(&out, "instrument-sound"), [gm("cello")]);
    // The part list states the cello's program only, and so does the change to it.
    assert_eq!(texts(&out, "midi-program"), ["43", "43"]);
    assert_eq!(texts(&out, "midi-channel"), ["1", "1"]);
    let flute = &out[out.find("<midi-instrument id=\"P1-I1\">").unwrap()..];
    assert!(flute[..flute.find("</midi-instrument>").unwrap()].contains("<midi-channel>1<"));
    assert!(!flute[..flute.find("</midi-instrument>").unwrap()].contains("<midi-program>"));
}

#[test]
fn an_instrument_change_from_no_midi_instrument_starts_on_the_piano() {
    let out = xml(&piece(
        "\\new Staff { c'1 | \\set Staff.midiInstrument = \"cello\" c1 }",
    ));
    assert_eq!(texts(&out, "midi-program"), ["1", "43", "43"]);
    assert_eq!(texts(&out, "midi-channel"), ["1", "1"]);
}

#[test]
fn a_drum_staff_keeps_the_drum_channel() {
    let out = xml(&piece(
        "<< \\new Staff { c'1 } \\new DrumStaff \\drummode { bd4 sn4 bd4 sn4 } \\new Staff { e'1 } >>",
    ));
    // Melodic parts take the melodic channels in order around the drums.
    assert_eq!(texts(&out, "midi-channel"), ["1", "10", "10", "2"]);
}
