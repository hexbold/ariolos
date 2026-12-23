//! End-to-end export checks. Each fixture is a complete `ariolos score musicxml` request
//! (model, source and head offsets); the expectations come from the
//! LilyPond source and MusicXML rules, not from a snapshot of this exporter.

use serde_json::{json, Value};

fn request(name: &str) -> String {
    let path = format!("{}/tests/fixtures/{name}.json", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(path).expect("fixture")
}

fn export(name: &str) -> (String, Value, String) {
    let req = request(name);
    let out = ariolos_musicxml::export_request(req.as_bytes()).expect("export succeeds");
    let v: Value = serde_json::from_str(&out).expect("json reply");
    let src = serde_json::from_str::<Value>(&req).unwrap()["source"]
        .as_str()
        .unwrap()
        .to_string();
    (
        v["musicxml"].as_str().unwrap().to_string(),
        v["srcmap"].clone(),
        src,
    )
}

fn count(hay: &str, needle: &str) -> usize {
    hay.matches(needle).count()
}

/// The text of `<tag>` elements in document order.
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
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(i) = rest.find(&open) {
        let after = &rest[i + open.len()..];
        let j = after.find(&close).unwrap();
        out.push(after[..j].to_string());
        rest = &after[j..];
    }
    out
}

fn slice(src: &str, span: &Value) -> String {
    let s = span[0].as_u64().unwrap() as usize;
    let e = span[1].as_u64().unwrap() as usize;
    src.chars().skip(s).take(e - s).collect()
}

#[test]
fn pickup_key_tempo_beams_and_header() {
    let (xml, map, src) = export("pickup_key_beams");
    assert!(xml.contains("<score-partwise version=\"4.0\">"));
    assert!(xml.contains("<measure number=\"0\" implicit=\"yes\">"));
    assert_eq!(texts(&xml, "fifths"), vec!["2"]);
    assert_eq!(texts(&xml, "beats"), vec!["3"]);
    // F sharp and C sharp are in the key: no printed accidental.
    assert_eq!(count(&xml, "<accidental"), 0);
    // 3/4: eighths beam together (one group of two here).
    assert_eq!(count(&xml, "<beam number=\"1\">begin</beam>"), 1);
    assert_eq!(count(&xml, "<beam number=\"1\">end</beam>"), 1);
    assert_eq!(texts(&xml, "per-minute"), vec!["96"]);
    assert!(xml.contains("<sound tempo=\"96\"/>"));
    assert_eq!(count(&xml, "<bar-style>light-heavy</bar-style>"), 1);
    assert_eq!(texts(&xml, "part-name"), vec!["Flute"]);
    assert_eq!(texts(&xml, "midi-program"), vec!["74"]);
    assert_eq!(texts(&xml, "movement-title"), vec!["Pickup"]);
    assert!(xml.contains("<creator type=\"composer\">A. Composer</creator>"));
    assert!(!xml.contains("<rights"));
    // Source map: every event addressed, spans slice the pitch tokens.
    let events = map["events"].as_array().unwrap();
    let spans: Vec<String> = events.iter().map(|e| slice(&src, &e["span"])).collect();
    assert_eq!(spans, vec!["a'", "fs'", "g'", "a'", "b'", "cs''"]);
    assert_eq!(events[0]["measure"], 0);
    assert_eq!(events[5]["pitch"]["alter"], 1);
    let kinds: Vec<&str> = map["objects"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["kind"].as_str().unwrap())
        .collect();
    for k in ["key", "time", "clef", "tempo"] {
        assert!(kinds.contains(&k), "{k} object");
    }
    let title = &map["header"]["title"];
    assert_eq!(slice(&src, title), "\"Pickup\"");
}

#[test]
fn piano_voices_ties_and_staff_change() {
    let (xml, map, src) = export("piano_voices_ties");
    assert_eq!(texts(&xml, "staves"), vec!["2"]);
    let voices = texts(&xml, "voice");
    assert!(voices.contains(&"1".to_string()));
    assert!(voices.contains(&"2".to_string()));
    assert!(voices.contains(&"5".to_string()));
    assert_eq!(count(&xml, "<tie type=\"start\"/>"), 1);
    assert_eq!(count(&xml, "<tie type=\"stop\"/>"), 1);
    // C sharp outside the key prints its sign.
    assert_eq!(texts(&xml, "accidental"), vec!["sharp"]);
    // The voice crossing to the lower staff keeps voice 1.
    let g = xml
        .split("<note>")
        .find(|n| n.contains("<step>G</step>") && n.contains("<octave>3</octave>"))
        .unwrap();
    assert!(g.contains("<voice>1</voice>") && g.contains("<staff>2</staff>"));
    // Every note and rest is addressed in the source map.
    let events = map["events"].as_array().unwrap();
    assert_eq!(events.len(), count(&xml, "<note"));
    for e in events {
        assert!(e.get("span").is_some(), "span for {e}");
        if e["kind"] == "note" {
            let token = slice(&src, &e["span"]);
            assert!(token.starts_with(&e["pitch"]["step"].as_str().unwrap().to_lowercase()));
        }
    }
}

#[test]
fn lyrics_melisma_tuplets_dynamics_repeats() {
    let (xml, map, _) = export("lyrics_tuplets_dynamics");
    assert_eq!(texts(&xml, "text"), vec!["Hal", "le", "lu", "jah", "now"]);
    assert_eq!(
        texts(&xml, "syllabic"),
        vec!["begin", "end", "begin", "end", "single"]
    );
    assert_eq!(count(&xml, "<actual-notes>3</actual-notes>"), 3);
    assert_eq!(count(&xml, "<tuplet type=\"start\""), 1);
    assert_eq!(count(&xml, "<tuplet type=\"stop\""), 1);
    assert_eq!(count(&xml, "<p/>"), 1);
    assert_eq!(count(&xml, "<f/>"), 1);
    assert_eq!(count(&xml, "<wedge type=\"crescendo\"/>"), 1);
    assert_eq!(count(&xml, "<wedge type=\"stop\"/>"), 1);
    assert_eq!(count(&xml, "<repeat direction=\"forward\"/>"), 1);
    assert_eq!(count(&xml, "<repeat direction=\"backward\"/>"), 1);
    assert_eq!(count(&xml, "<slur type=\"start\""), 1);
    let attach: Vec<String> = map["events"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|e| e["attach"].as_array().cloned().unwrap_or_default())
        .map(|a| format!("{}:{}", a[0].as_str().unwrap(), a[1].as_str().unwrap()))
        .collect();
    assert_eq!(
        attach,
        vec![
            "dyn:p",
            "slur:start",
            "slur:stop",
            "wedge:crescendo",
            "dyn:f"
        ]
    );
}

#[test]
fn text_only_bars_are_refused() {
    let err = ariolos_musicxml::export_request(request("text_only_bar").as_bytes()).unwrap_err();
    assert_eq!(err.code(), "unsupported_score");
}

#[test]
fn malformed_requests_are_refused_without_echo() {
    let model =
        serde_json::from_str::<Value>(&request("pickup_key_beams")).unwrap()["model"].clone();
    let cases: Vec<(String, &str)> = vec![
        ("not json".into(), "invalid_request"),
        (serde_json::json!({"model": model, "extra": 1}).to_string(), "invalid_request"),
        (serde_json::json!({"model": model, "positions": []}).to_string(), "invalid_request"),
        (
            serde_json::json!({"model": model, "source": "c'4", "positions": [["/head/0", 0], ["/head/0", 1]]}).to_string(),
            "invalid_request",
        ),
        (
            serde_json::json!({"model": model, "source": "c'4", "positions": [["/measures/0/bars/mel/items/0", 99]]}).to_string(),
            "invalid_request",
        ),
        (
            serde_json::json!({"model": model, "source": "c'4", "positions": [["/head/0", 0]]}).to_string(),
            "invalid_request",
        ),
        (serde_json::json!({"model": {"format": "x"}}).to_string(), "invalid_model"),
    ];
    for (input, code) in cases {
        let err = ariolos_musicxml::export_request(input.as_bytes()).unwrap_err();
        assert_eq!(err.code(), code, "{input:.60}");
        assert!(!err.message().contains("c'4"));
    }
    let huge = vec![b' '; ariolos_musicxml::MAX_REQUEST_BYTES + 1];
    assert_eq!(
        ariolos_musicxml::export_request(&huge).unwrap_err().code(),
        "export_limit"
    );
}

#[test]
fn export_without_source_has_no_spans() {
    let model =
        serde_json::from_str::<Value>(&request("pickup_key_beams")).unwrap()["model"].clone();
    let out = ariolos_musicxml::export_request(
        serde_json::json!({"model": model}).to_string().as_bytes(),
    )
    .unwrap();
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["srcmap"]["positions_valid"], false);
    assert!(v["srcmap"]["events"]
        .as_array()
        .unwrap()
        .iter()
        .all(|e| e.get("span").is_none()));
    assert!(v["musicxml"].as_str().unwrap().contains("<step>C</step>"));
}

#[test]
fn drums_are_unpitched_at_the_engravers_places_with_gm_keys() {
    let (xml, map, _) = export("drums");
    // Bass drum F4 (-3), hi-hat G5 (+5, cross head), snare C5 (+1).
    assert_eq!(texts(&xml, "display-step"), vec!["F", "G", "C", "F", "G"]);
    assert_eq!(texts(&xml, "display-octave"), vec!["4", "5", "5", "4", "5"]);
    assert_eq!(texts(&xml, "notehead"), vec!["x", "x"]);
    assert_eq!(texts(&xml, "midi-unpitched"), vec!["37", "39", "43"]);
    assert!(xml.contains("<instrument id=\"P1-I42\"/>"));
    assert!(xml.contains("<sign>percussion</sign>"));
    assert_eq!(count(&xml, "<pitch>"), 0);
    // Drum notes are addressed but carry no pitch in the source map.
    let events = map["events"].as_array().unwrap();
    assert_eq!(events.len(), 5);
    assert!(events
        .iter()
        .all(|e| e.get("span").is_some() && e.get("pitch").is_none()));
}

#[test]
fn midi_instruments_keep_off_the_drum_channel_and_name_their_sound() {
    let (xml, _, _) = export("many_midi_parts");
    let channels = texts(&xml, "midi-channel");
    assert_eq!(channels.len(), 25);
    // As the MIDI plays them: the first 15 parts on the 15 melodic channels (never 10), the
    // other cellos on the first cello's channel, each on a port of its own.
    let mut expected: Vec<String> = (1..=16)
        .filter(|c| *c != 10)
        .map(|c| c.to_string())
        .collect();
    expected.extend(std::iter::repeat_n("2".to_string(), 10));
    assert_eq!(channels, expected);
    let ports: Vec<&str> = xml
        .split("<midi-device ")
        .skip(1)
        .map(|d| d.split('"').nth(3).unwrap())
        .collect();
    assert_eq!(ports, ["2", "3", "4", "5", "6", "7", "8", "9", "10", "11"]);
    assert_eq!(texts(&xml, "midi-program")[..2], ["41", "43"]);
    let sounds = texts(&xml, "instrument-sound");
    assert_eq!(sounds.len(), 25);
    assert_eq!(sounds[..2], [gm("violin"), gm("cello")]);
}

/// Beam states (level 1) per measure, `-` for an unbeamed note or rest.
fn beams_by_measure(xml: &str) -> Vec<Vec<String>> {
    xml.split("<measure ")
        .skip(1)
        .map(|m| {
            m.split("<note")
                .skip(1)
                .map(|n| {
                    let open = "<beam number=\"1\">";
                    n.find(open)
                        .map(|i| {
                            let rest = &n[i + open.len()..];
                            rest[..rest.find('<').unwrap()].to_string()
                        })
                        .unwrap_or_else(|| "-".into())
                })
                .collect()
        })
        .collect()
}

#[test]
fn no_beam_rests_in_manual_beams_and_dotted_starts() {
    let (xml, _, _) = export("beams_nobeam_rests");
    let b = beams_by_measure(&xml);
    assert_eq!(b[0], ["begin", "end", "-", "-", "-", "-"]);
    assert_eq!(b[1], ["-", "begin", "continue", "end", "-"]);
    assert_eq!(
        b[2],
        ["begin", "end", "-", "begin", "continue", "end", "-", "-"]
    );
    assert_eq!(b[3], ["-", "-", "begin", "end", "-"]);
}

#[test]
fn line_and_page_breaks_reach_every_part() {
    let (xml, _, _) = export("layout_breaks");
    assert_eq!(count(&xml, "<print new-system=\"yes\"/>"), 2);
    assert_eq!(count(&xml, "<print new-page=\"yes\"/>"), 2);
    for part in xml.split("<part id=").skip(1) {
        let m2 = part.split("<measure number=\"2\"").nth(1).unwrap();
        assert!(m2
            .trim_start_matches('>')
            .trim_start()
            .starts_with("<print new-system"));
    }
}

#[test]
fn open_beams_end_with_their_voice_context() {
    let (xml, _, _) = export("beams_voice_end");
    let b = beams_by_measure(&xml);
    // Voice "1" ends off the beat: its eighths stay unbeamed.
    assert!(b[0].iter().all(|s| s == "-"));
    // It ends on beat 3, where the beam ends anyway.
    assert_eq!(b[1], ["begin", "continue", "continue", "end", "-", "-"]);
    // The next block continues Voice "1" and "2": one beam, one second voice.
    assert_eq!(
        b[2],
        ["begin", "continue", "continue", "end", "-", "-", "-", "-"]
    );
    let m3 = xml.split("<measure ").nth(3).unwrap();
    assert_eq!(count(m3, "<voice>2</voice>"), 2);
    assert_eq!(count(m3, "<voice>3</voice>"), 0);
    // Voice "2" ends before its block: no beam.
    assert!(b[3].iter().all(|s| s == "-"));
}

#[test]
fn a_time_change_inside_a_bar_keeps_the_bar_running() {
    let (xml, map, src) = export("meter_change_mid_measure");
    // 4/4 for two beats, then 3/4: the bar ends after three beats, as the bar checks say.
    assert_eq!(count(&xml, "<measure "), 3);
    let m1 = xml.split("<measure ").nth(1).unwrap();
    assert_eq!(texts(m1, "beats"), ["4", "3"]);
    let (before, after) = m1.split_at(m1.rfind("<attributes>").unwrap());
    assert_eq!(texts(before, "step"), ["C", "D", "E"]);
    assert_eq!(texts(after, "step"), ["F", "G"]);
    assert_eq!(count(&xml, "<tie "), 0);
    // The 3/4 beam rules apply from the change: d e f g form one beam.
    let b = beams_by_measure(&xml);
    assert_eq!(b[0], ["-", "begin", "continue", "continue", "end"]);
    assert_eq!(b[1], ["begin", "continue", "continue", "end", "-"]);
    // The mid-bar signature maps to its \time directive.
    let times: Vec<&Value> = map["objects"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|o| o["kind"] == "time")
        .collect();
    assert_eq!(times.len(), 2);
    let three = times.iter().find(|o| o["time"] == json!([3, 4])).unwrap();
    assert_eq!(three["measure"], 1);
    assert_eq!(slice(&src, &three["span"]), "\\time 3/4");
}
