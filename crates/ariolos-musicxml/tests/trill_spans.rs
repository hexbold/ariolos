//! Trill span directions, exact stops and one sign per starting event.
use ariolos_musicxml::export_source;
fn xml(body: &str) -> String {
    let out = export_source(&format!(
        r#"\language "english" \score {{ \new Staff {{ {body} }} \layout {{}} }}"#
    ))
    .unwrap();
    serde_json::from_str::<serde_json::Value>(&out).unwrap()["musicxml"]
        .as_str()
        .unwrap()
        .to_owned()
}
fn tags<'a>(text: &'a str, name: &str) -> Vec<&'a str> {
    text.match_indices(&format!("<{name}"))
        .filter_map(|(i, _)| {
            let t = &text[i + name.len() + 1..];
            t.starts_with([' ', '/', '>'])
                .then(|| t.split('>').next().unwrap())
        })
        .collect()
}
fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    tag.split(&format!("{name}=\""))
        .nth(1)
        .and_then(|s| s.split('"').next())
}
#[test]
fn placement_is_explicit_only_when_written_and_is_shared_by_sign_and_line() {
    for (side, place) in [
        ("_", Some("below")),
        ("^", Some("above")),
        ("", None),
        ("-", None),
    ] {
        let x = xml(&format!(r"c''2{side}\startTrillSpan d''2\stopTrillSpan"));
        let signs = tags(&x, "trill-mark");
        assert_eq!(signs.len(), 1);
        assert_eq!(attr(signs[0], "placement"), place);
        let lines = tags(&x, "wavy-line");
        let line = lines
            .iter()
            .find(|n| attr(n, "type") == Some("start"))
            .unwrap();
        assert_eq!(attr(line, "placement"), place);
    }
}
#[test]
fn final_and_chained_stops_belong_to_the_actual_target_note() {
    let x = xml(r"c''2\startTrillSpan d''2\stopTrillSpan\startTrillSpan | e''1\stopTrillSpan");
    let pairs: Vec<_> = x
        .split("<note>")
        .skip(1)
        .map(|n| {
            tags(n.split("</note>").next().unwrap(), "wavy-line")
                .into_iter()
                .map(|t| attr(t, "type").unwrap())
                .collect::<Vec<_>>()
        })
        .collect();
    assert_eq!(pairs, [vec!["start"], vec!["stop", "start"], vec!["stop"]]);
}
#[test]
fn an_explicit_trill_beside_the_span_and_chord_heads_do_not_duplicate_the_sign() {
    for body in [
        r"<c'' e''>2\trill\startTrillSpan <d'' f''>2\stopTrillSpan",
        r"<c'' e''>2\startTrillSpan\trill <d'' f''>2\stopTrillSpan",
    ] {
        let x = xml(body);
        assert_eq!(tags(&x, "trill-mark").len(), 1);
        assert_eq!(tags(&x, "wavy-line").len(), 2);
    }
}

#[test]
fn an_open_end_keeps_the_existing_last_note_approximation() {
    // A wavy-line is attached to note/notations/ornaments, with no duration or
    // time offset. Export retains a balanced pair at the last note; that cannot
    // distinguish its onset from the end of the music. The Ariolos engraver can.
    assert_eq!(
        xml(r"c''2\startTrillSpan d''2"),
        xml(r"c''2\startTrillSpan d''2\stopTrillSpan")
    );
}
