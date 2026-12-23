//! The Muse Sounds of a converted score: its `audiosettings.json` and the list of assignments, on
//! small MusicXML documents of the exporter's vocabulary.

use ariolos_mscz::{convert, convert_with_muse_sounds, muse_sounds, zip, Assignment};

const ATTR: &str = "<attributes><divisions>4</divisions><key><fifths>0</fifths><mode>major</mode></key>\
    <time><beats>4</beats><beat-type>4</beat-type></time><clef><sign>G</sign><line>2</line></clef></attributes>";

const WHOLE: &str = "<note><pitch><step>C</step><octave>4</octave></pitch><duration>16</duration>\
    <voice>1</voice><type>whole</type></note>";

/// One score-part with one score instrument.
fn part(n: usize, name: &str, gm: &str, sound: &str, program: u8) -> String {
    let sound = if sound.is_empty() {
        String::new()
    } else {
        format!("<instrument-sound>{sound}</instrument-sound>")
    };
    format!(
        "<score-part id=\"P{n}\"><part-name>{name}</part-name>\
         <score-instrument id=\"P{n}-I1\"><instrument-name>{gm}</instrument-name>{sound}</score-instrument>\
         <midi-instrument id=\"P{n}-I1\"><midi-channel>{n}</midi-channel><midi-program>{program}</midi-program>\
         </midi-instrument></score-part>"
    )
}

/// A score of one-measure parts.
fn score(parts: &[String]) -> String {
    let mut s = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><score-partwise version=\"4.0\"><part-list>{}</part-list>",
        parts.concat()
    );
    for i in 1..=parts.len() {
        s.push_str(&format!(
            "<part id=\"P{i}\"><measure number=\"1\">{ATTR}{WHOLE}</measure></part>"
        ));
    }
    s.push_str("</score-partwise>");
    s
}

fn orchestra() -> String {
    score(&[
        part(1, "Violins I", "violin", "strings.violin", 41),
        part(2, "Violins II", "violin", "strings.violin", 41),
        part(3, "Violin Solo", "violin", "strings.violin", 41),
        part(4, "Harp", "orchestral harp", "pluck.harp", 47),
        part(5, "Piano", "acoustic grand", "keyboard.piano", 1),
        part(
            6,
            "Bass Clarinet",
            "clarinet",
            "wind.reed.clarinet.bass",
            72,
        ),
    ])
}

fn members(mscz: &[u8]) -> Vec<(String, String)> {
    zip::read(mscz)
        .expect("a readable archive")
        .into_iter()
        .map(|(name, data)| (name, String::from_utf8(data).unwrap()))
        .collect()
}

/// (part id, instrument id, sound number) of each assignment.
fn rows(rows: &[Assignment]) -> Vec<(&str, &str, Option<u32>)> {
    rows.iter()
        .map(|r| (r.part_id.as_str(), r.instrument_id, r.sound.map(|s| s.uid)))
        .collect()
}

#[test]
fn the_plain_file_gains_only_the_audio_settings() {
    let xml = orchestra();
    let plain = members(&convert(xml.as_bytes()).unwrap());
    let with = members(&convert_with_muse_sounds(xml.as_bytes()).unwrap());
    assert_eq!(with[..3], plain[..]);
    assert_eq!(with.len(), 4);
    assert_eq!(with[3].0, "audiosettings.json");
}

#[test]
fn every_part_gets_one_track_bound_to_its_sound() {
    let xml = score(&[
        part(1, "Violins II", "violin", "strings.violin", 41),
        part(2, "Harp", "orchestral harp", "pluck.harp", 47),
    ]);
    let audio = &members(&convert_with_muse_sounds(xml.as_bytes()).unwrap())[3].1;
    let out = "      \"out\": {\n        \"auxSends\": [],\n        \"balance\": 0,\n        \
               \"forceMute\": false,\n        \"fxChain\": {},\n        \"muted\": false,\n        \
               \"solo\": false,\n        \"volumeDb\": 0\n      }\n";
    let expected = format!(
        "{{\n  \"tracks\": [\n    {{\n      \"partId\": \"1\",\n      \"instrumentId\": \"violin\",\n      \
         \"in\": {{\n        \"resourceMeta\": {{\n          \"id\": \"92\",\n          \
         \"type\": \"muse_sampler_sound_pack\",\n          \"vendor\": \"MuseSounds\",\n          \
         \"hasNativeEditorSupport\": false,\n          \"attributes\": {{\n            \
         \"museUID\": \"92\",\n            \"museName\": \"Violins 2\",\n            \
         \"musePack\": \"Muse Strings\",\n            \"museCategory\": \"Muse Strings\",\n            \
         \"museVendorName\": \"Muse\"\n          }}\n        }},\n        \
         \"unitConfiguration\": {{}}\n      }},\n{out}    }},\n    {{\n      \"partId\": \"2\",\n      \
         \"instrumentId\": \"harp\",\n      \"in\": {{\n        \"resourceMeta\": {{\n          \
         \"id\": \"MS Basic\",\n          \"type\": \"fluid_soundfont\",\n          \
         \"vendor\": \"Fluid\",\n          \"hasNativeEditorSupport\": false,\n          \
         \"attributes\": {{\n            \"playbackSetupData\": \"last.last.last\",\n            \
         \"soundFontName\": \"MS Basic\"\n          }}\n        }},\n        \
         \"unitConfiguration\": {{}}\n      }},\n{out}    }}\n  ],\n  \
         \"activeSoundProfile\": \"MuseScore Basic\"\n}}"
    );
    assert_eq!(*audio, expected);
}

#[test]
fn every_part_has_its_sound_or_none() {
    let xml = orchestra();
    let sounds = muse_sounds(xml.as_bytes()).unwrap();
    assert_eq!(
        rows(&sounds),
        [
            ("1", "violin", Some(91)),
            ("2", "violin", Some(92)),
            ("3", "violin", Some(103)),
            ("4", "harp", None),
            ("5", "piano", Some(167)),
            ("6", "bass-clarinet", Some(128)),
        ]
    );
    assert_eq!(sounds[1].part, "Violins II");
    assert_eq!(sounds[1].sound.unwrap().name, "Violins 2");
}

#[test]
fn the_list_names_a_part_without_the_space_around_its_name() {
    let xml = score(&[part(1, "\n Violins  II\t", "violin", "strings.violin", 41)]);
    let sounds = muse_sounds(xml.as_bytes()).unwrap();
    assert_eq!(rows(&sounds), [("1", "violin", Some(92))]);
    assert_eq!(sounds[0].part, "Violins  II");
}

#[test]
fn an_instrument_change_is_a_track_of_its_own_without_the_parts_role() {
    // Violins II change to the viola and back: the viola is not a second anything, and the
    // part's label does not make it a section beyond what its own long name says.
    let list = "<score-part id=\"P1\"><part-name>Violins II</part-name>\
        <score-instrument id=\"P1-I1\"><instrument-name>violin</instrument-name><instrument-sound>strings.violin</instrument-sound></score-instrument>\
        <score-instrument id=\"P1-I2\"><instrument-name>viola</instrument-name><instrument-sound>strings.viola</instrument-sound></score-instrument>\
        <score-instrument id=\"P1-I3\"><instrument-name>flute</instrument-name><instrument-sound>wind.flutes.flute</instrument-sound></score-instrument>\
        <midi-instrument id=\"P1-I1\"><midi-channel>1</midi-channel><midi-program>41</midi-program></midi-instrument>\
        <midi-instrument id=\"P1-I2\"><midi-channel>1</midi-channel><midi-program>42</midi-program></midi-instrument>\
        <midi-instrument id=\"P1-I3\"><midi-channel>1</midi-channel><midi-program>74</midi-program></midi-instrument></score-part>";
    let change = |id: &str, program: u8| {
        format!(
            "<sound><midi-instrument id=\"{id}\"><midi-program>{program}</midi-program></midi-instrument></sound>{WHOLE}"
        )
    };
    let xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><score-partwise version=\"4.0\"><part-list>{list}{}</part-list>\
         <part id=\"P1\"><measure number=\"1\">{ATTR}{WHOLE}</measure><measure number=\"2\">{}</measure>\
         <measure number=\"3\">{}</measure><measure number=\"4\">{}</measure><measure number=\"5\">{}</measure></part>\
         <part id=\"P2\"><measure number=\"1\">{ATTR}{WHOLE}</measure><measure number=\"2\">{WHOLE}</measure>\
         <measure number=\"3\">{WHOLE}</measure><measure number=\"4\">{WHOLE}</measure><measure number=\"5\">{WHOLE}</measure></part>\
         </score-partwise>",
        part(2, "Viola", "viola", "strings.viola", 42),
        change("P1-I3", 74),
        change("P1-I2", 42),
        change("P1-I1", 41),
        change("P1-I2", 42),
    );
    let sounds = muse_sounds(xml.as_bytes()).unwrap();
    assert_eq!(
        rows(&sounds),
        [
            ("1", "violin", Some(92)),
            ("1", "flute", Some(118)),
            // Its long name is the part's ("Violins II"): a section, but no second viola.
            ("1", "viola", Some(93)),
            ("2", "viola", Some(105)),
        ]
    );
    assert!(sounds[..3].iter().all(|r| r.part == "Violins II"));
    let audio = &members(&convert_with_muse_sounds(xml.as_bytes()).unwrap())[3].1;
    assert_eq!(audio.matches("\"partId\": \"1\"").count(), 3);
    assert_eq!(audio.matches("\"partId\": \"2\"").count(), 1);
}

#[test]
fn a_refused_score_has_no_list_and_no_file() {
    for refused in [
        convert_with_muse_sounds(b"\xff").unwrap_err(),
        muse_sounds(b"\xff").unwrap_err(),
    ] {
        assert_eq!(refused.code, ariolos_mscz::Code::Unreadable);
    }
}
