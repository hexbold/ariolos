//! Invisible rhythmic anchors must not move a slur to an earlier note or disappear
//! when trailing spacers are shortened to a MusicXML forward.

use ariolos_musicxml::export_source;

fn xml(music: &str) -> String {
    let source = format!(
        "\\version \"2.26.0\"\n\\language \"english\"\n\\score {{ \\new Staff {{ {music} }} \\layout {{}} }}"
    );
    let out = export_source(&source).unwrap();
    let envelope: serde_json::Value = serde_json::from_str(&out).unwrap();
    envelope["musicxml"].as_str().unwrap().to_owned()
}

fn notes(xml: &str) -> Vec<&str> {
    xml.split("<note")
        .skip(1)
        .map(|note| note.split("</note>").next().unwrap())
        .collect()
}

fn marks(note: &str) -> Vec<(&str, &str)> {
    note.split("<slur ")
        .skip(1)
        .map(|tag| {
            let attr = |name| {
                tag.split(&format!("{name}=\""))
                    .nth(1)
                    .unwrap()
                    .split('"')
                    .next()
                    .unwrap()
            };
            (attr("type"), attr("number"))
        })
        .collect()
}

#[track_caller]
fn endpoints(xml: &str, expected: &[&[&str]]) {
    let ns = notes(xml);
    let actual: Vec<Vec<&str>> = ns
        .iter()
        .map(|note| marks(note).into_iter().map(|(ty, _)| ty).collect())
        .collect();
    assert_eq!(actual, expected, "{xml}");
    let mut open = Vec::new();
    for note in ns {
        for (ty, number) in marks(note) {
            match ty {
                "start" => {
                    assert!(!open.contains(&number), "number already open: {xml}");
                    open.push(number);
                }
                "stop" => {
                    let at = open.iter().position(|n| *n == number).expect("open slur");
                    open.remove(at);
                }
                _ => panic!("unexpected slur type {ty}"),
            }
        }
    }
    assert!(open.is_empty(), "unclosed slurs: {xml}");
}

#[test]
fn ordinary_and_phrasing_slurs_keep_their_invisible_endpoints() {
    for (start, stop) in [("(", ")"), ("\\(", "\\)")] {
        let cases: &[(&str, &[&[&str]])] = &[
            ("c''2START s2STOP", &[&["start"], &["stop"]]),
            ("s2START d''2STOP", &[&["start"], &["stop"]]),
            (
                "c''4START d''4 s4STOP r4",
                &[&["start"], &[], &["stop"], &[]],
            ),
            (
                "s4START r4 c''4 d''4STOP",
                &[&["start"], &[], &[], &["stop"]],
            ),
            (
                "c''2 r2 | s2START s2STOP",
                &[&[], &[], &["start"], &["stop"]],
            ),
            // A visible rest cannot move the stop before the spacer that starts it.
            (
                "c''4 s4START r4STOP d''4",
                &[&[], &["start"], &["stop"], &[]],
            ),
            // A slur ending on a visible rest stops on the note before it.
            (
                "c''4START d''4 r4STOP e''4",
                &[&["start"], &["stop"], &[], &[]],
            ),
            (
                "c''4START s4STOPSTART d''2STOP",
                &[&["start"], &["stop", "start"], &["stop"]],
            ),
        ];
        for (music, expected) in cases {
            let out = xml(&music.replace("START", start).replace("STOP", stop));
            endpoints(&out, expected);
            for note in notes(&out) {
                if note.contains("print-object=\"no\"") {
                    assert!(note.contains("<rest"), "{out}");
                }
            }
        }
    }
}

#[test]
fn a_trailing_spacer_in_a_second_voice_retains_its_slur_stop() {
    let out = xml("<< { c''1 } \\\\ { c'2( s2) } >>");
    endpoints(&out, &[&[], &["start"], &["stop"]]);
    assert!(notes(&out)[2].contains("print-object=\"no\""), "{out}");
    assert!(notes(&out)[2].contains("<voice>2</voice>"), "{out}");
}

#[test]
fn spacer_slurs_of_separate_voices_close_in_their_own_voice() {
    let out = xml("<< { c''2( s2) } \\\\ { s2\\( c'2\\) } >>");
    endpoints(&out, &[&["start"], &["stop"], &["start"], &["stop"]]);
    let ns = notes(&out);
    assert!(
        ns[..2].iter().all(|n| n.contains("<voice>1</voice>")),
        "{out}"
    );
    assert!(
        ns[2..].iter().all(|n| n.contains("<voice>2</voice>")),
        "{out}"
    );
}
