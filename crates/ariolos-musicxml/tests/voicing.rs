//! `\invertChords`, `\dropNote` and `\raiseNote`. Expected pitches are LilyPond 2.26's
//! (`\displayLilyMusic` and its MIDI) for the same music.

use ariolos_musicxml::{export_source, interpret_source};

fn export(body: &str) -> serde_json::Value {
    let src = format!(
        "\\version \"2.24.0\"\n\\language \"english\"\n{body}\n\\score {{\n  \\new Staff \\music\n  \\layout {{}}\n}}\n"
    );
    let out = export_source(&src).unwrap_or_else(|e| panic!("{e}"));
    serde_json::from_str(&out).unwrap()
}

/// Every note's pitch in document order, as `C5`, `Bb5`, `F#4`.
fn pitches(xml: &str) -> Vec<String> {
    let mut out = Vec::new();
    for note in xml.split("<note").skip(1) {
        let note = &note[..note.find("</note>").unwrap_or(note.len())];
        let field = |tag: &str| {
            let open = format!("<{tag}>");
            let i = note.find(&open)? + open.len();
            Some(note[i..i + note[i..].find('<')?].to_string())
        };
        let (Some(step), Some(octave)) = (field("step"), field("octave")) else {
            continue;
        };
        let alter = match field("alter").as_deref() {
            Some("-1") => "b",
            Some("1") => "#",
            _ => "",
        };
        out.push(format!("{step}{alter}{octave}"));
    }
    out
}

fn bars(all: &[String], sizes: &[usize]) -> Vec<Vec<String>> {
    let mut out = Vec::new();
    let mut k = 0;
    for &n in sizes {
        out.push(all[k..k + n].to_vec());
        k += n;
    }
    assert_eq!(k, all.len(), "{all:?}");
    out
}

#[test]
fn chords_are_voiced_in_written_order_and_q_repeats_them_as_voiced() {
    let v = export(
        "music = { \\invertChords 1 <c' e' g'>1 q1 \\invertChords 1 { <c' e' g'>2 q2 } \
         \\dropNote 2 <c' e' g' b'>1 \\raiseNote 1 <c e' g''>1 \\invertChords -2 <c e' g''>1 \
         \\invertChords 1 \\dropNote 2 <c' e' g' b'>1 <c' e' g'>1 \\invertChords 1 q1 \
         \\dropNote #-1 <c' e' g'>1 \\invertChords 1 c'1 }",
    );
    let got = pitches(v["musicxml"].as_str().unwrap());
    let want: Vec<Vec<&str>> = vec![
        vec!["C5", "E4", "G4"],
        vec!["C5", "E4", "G4"],
        vec!["C5", "E4", "G4", "C5", "E4", "G4"],
        vec!["C4", "E4", "G3", "B4"],
        vec!["C6", "E4", "G5"],
        vec!["C3", "E2", "G2"],
        vec!["C4", "E4", "G5", "B4"],
        vec!["C4", "E4", "G4"],
        // `q` is never voiced itself: it repeats the chord as written before it.
        vec!["C4", "E4", "G4"],
        vec!["C4", "E3", "G4"],
        // A single note is no chord.
        vec!["C4"],
    ];
    let sizes: Vec<usize> = want.iter().map(Vec::len).collect();
    assert_eq!(bars(&got, &sizes), want);
    // A moved note keeps its source token, marked as not spelling the sounding octave.
    let events = v["srcmap"]["events"].as_array().unwrap();
    let moved = events
        .iter()
        .filter(|e| e["transposed"] == serde_json::json!(true))
        .count();
    assert_eq!(moved, 8, "{events:#?}");
}

#[test]
fn chord_mode_chords_are_voiced_but_their_names_are_not() {
    let v = export("music = \\chordmode { \\invertChords 1 c'1:7 \\dropNote 2 c'1:maj7 }");
    assert_eq!(
        pitches(v["musicxml"].as_str().unwrap()),
        ["C6", "E5", "G5", "Bb5", "C5", "E5", "G4", "B5"]
    );
    let src = "\\version \"2.24.0\"\n\\language \"english\"\nch = \\chordmode { c2:7 \\invertChords 1 c2 | \\dropNote 2 c1:maj7 | \\invertChords 1 <c' e' g'>1 }\n\\score {\n  <<\n    \\new ChordNames \\ch\n    \\new Staff { \\clef bass c2 g,2 | a,1 | c1 }\n  >>\n}\n";
    let out = export_source(src).unwrap_or_else(|e| panic!("{e}"));
    let xml = serde_json::from_str::<serde_json::Value>(&out).unwrap()["musicxml"]
        .as_str()
        .unwrap()
        .to_string();
    let kinds: Vec<&str> = xml
        .split("<kind")
        .skip(1)
        .map(|k| &k[..k.find("</kind>").unwrap()])
        .collect();
    assert_eq!(
        kinds,
        [
            " text=\"7\">dominant",
            " text=\"\">major",
            " text=\"maj7\">major-seventh",
            " text=\"\">major"
        ]
    );
    assert!(xml.matches("<root-step>C</root-step>").count() == 4);
    assert!(!xml.contains("<bass>") && !xml.contains("<offset>"));
}

#[test]
fn the_played_music_is_voiced_too() {
    let src = "\\version \"2.24.0\"\n\\language \"english\"\n\\score { \\new Staff { \\invertChords 1 <c' e' g'>1 } }\n";
    let it = interpret_source(src).unwrap_or_else(|e| panic!("{e}"));
    let heights: Vec<i32> = it
        .timeline
        .voices
        .iter()
        .flat_map(|v| v.events.iter())
        .flat_map(|e| match &e.kind {
            ariolos_musicxml::timeline::EvKind::Note(heads) => {
                heads.iter().map(|h| h.pitch.height() / 2).collect()
            }
            _ => Vec::new(),
        })
        .collect();
    // Semitones above C0: c'' e' g'.
    assert_eq!(heights, [60, 52, 55]);
}

#[test]
fn voicing_inside_relative_is_refused_and_relative_inside_voicing_is_read() {
    let src = "\\version \"2.24.0\"\n\\language \"english\"\n\\score { \\new Staff \\relative c' { \\invertChords 1 <c e g>1 } }\n";
    let err = export_source(src).expect_err("refused").to_string();
    assert!(err.contains("inside \\relative"), "{err}");
    let v = export("music = { \\invertChords 1 \\relative c' { <c e g>1 q1 d1 } }");
    assert_eq!(
        pitches(v["musicxml"].as_str().unwrap()),
        ["C5", "E4", "G4", "C5", "E4", "G4", "D4"]
    );
}

#[test]
fn the_editor_model_path_voices_chord_mode_text_alike() {
    let src = "\\version \"2.24.0\"\n\\language \"english\"\nch = \\chordmode { c2:7 \\invertChords 1 c2 | \\dropNote 2 c1:maj7 }\nmusic = \\chordmode { \\invertChords 1 c'1:7 q1 }\n\\score {\n  <<\n    \\new ChordNames \\ch\n    \\new Staff \\music\n  >>\n}\n";
    let parsed = ariolos_score::parse_detailed(src).unwrap();
    let request = serde_json::json!({
        "model": serde_json::to_value(&parsed.score).unwrap(),
        "source": src,
        "positions": parsed.positions,
    });
    let from_model = ariolos_musicxml::export_request(request.to_string().as_bytes())
        .unwrap_or_else(|e| panic!("{e}"));
    let from_source = export_source(src).unwrap_or_else(|e| panic!("{e}"));
    let xml_of = |out: &str| {
        let v: serde_json::Value = serde_json::from_str(out).unwrap();
        v["musicxml"].as_str().unwrap().to_string()
    };
    let xml = xml_of(&from_source);
    assert_eq!(xml_of(&from_model), xml);
    assert_eq!(
        pitches(&xml),
        ["C6", "E5", "G5", "Bb5", "C6", "E5", "G5", "Bb5"]
    );
    assert_eq!(xml.matches("<harmony").count(), 3);
}

#[test]
fn q_keeps_the_relative_reference_and_repeats_the_chord_as_voiced_before_it() {
    // A repeated chord does not change the `\relative` reference.
    let v = export(
        "music = { <c' e' g'>1 \\relative c'' { q1 e1 } \\relative c' { <c e g>1 c''1 q1 e1 } \
         <c' e' g'>1 \\relative c'' { 1 e1 } }",
    );
    let got = pitches(v["musicxml"].as_str().unwrap());
    let want: Vec<Vec<&str>> = vec![
        vec!["C4", "E4", "G4"],
        vec!["C4", "E4", "G4"],
        vec!["E5"],
        vec!["C4", "E4", "G4"],
        vec!["C6"],
        vec!["C4", "E4", "G4"],
        vec!["E6"],
        vec!["C4", "E4", "G4"],
        vec!["C4", "E4", "G4"],
        vec!["E5"],
    ];
    let sizes: Vec<usize> = want.iter().map(Vec::len).collect();
    assert_eq!(bars(&got, &sizes), want);
    // Inside a function's `\relative` music, `q` repeats the last chord as it was left,
    // also one from before the function or voiced by another one.
    let v = export(
        "music = { <c' e' g'>1 \\invertChords 1 \\relative c'' { q1 e1 } \
         \\raiseNote 1 { <c' e' g'>1 } \\invertChords 1 \\relative c'' { q1 c1 } \
         \\invertChords 1 { <c' e' g'>1 \\relative c { q1 g1 <c e g>1 } q1 } }",
    );
    let got = pitches(v["musicxml"].as_str().unwrap());
    let want: Vec<Vec<&str>> = vec![
        vec!["C4", "E4", "G4"],
        vec!["C4", "E4", "G4"],
        vec!["E5"],
        vec!["C5", "E4", "G4"],
        vec!["C5", "E4", "G4"],
        vec!["C5"],
        vec!["C5", "E4", "G4"],
        vec!["C5", "E4", "G4"],
        vec!["G2"],
        vec!["C4", "E3", "G3"],
        vec!["C4", "E3", "G3"],
    ];
    let sizes: Vec<usize> = want.iter().map(Vec::len).collect();
    assert_eq!(bars(&got, &sizes), want);
}
