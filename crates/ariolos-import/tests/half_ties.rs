//! Graphic half ties must not turn into extra sounding ties during a round trip.
use ariolos_import::{read_musicxml, Options};
use ariolos_musicxml::{export_source, interpret_source, timeline::EvKind};

fn score(music: &str) -> String {
    format!("\\language \"english\" \\score {{ \\new Staff {{ {music} }} \\layout {{}} }}")
}

fn xml(source: &str) -> String {
    let reply: serde_json::Value = serde_json::from_str(&export_source(source).unwrap()).unwrap();
    reply["musicxml"].as_str().unwrap().to_owned()
}

fn heads(source: &str) -> Vec<String> {
    let music = interpret_source(source).unwrap();
    music
        .timeline
        .voices
        .iter()
        .flat_map(|v| &v.events)
        .flat_map(|e| match &e.kind {
            EvKind::Note(heads) => heads
                .iter()
                .map(|h| {
                    format!(
                        "{:?} {:?} {:?} {} {} {:?} {:?}",
                        e.onset,
                        e.dur,
                        h.pitch,
                        h.tie_start,
                        h.tie_stop,
                        h.repeat_tie.then_some(h.repeat_tie_dir),
                        h.let_ring.then_some(h.let_ring_dir),
                    )
                })
                .collect(),
            _ => Vec::new(),
        })
        .collect()
}

#[test]
fn half_ties_roundtrip_with_real_ties_member_ownership_and_direction() {
    for music in [
        "c'2 c'2\\repeatTie",
        "c'2~ c'2\\repeatTie",
        "c'4~ c'4\\repeatTie~ c'2",
        "c'2_\\repeatTie~ c'2",
        "<c'~ e'>2 <c'^\\repeatTie e'>2",
        "<c'~ e'>2 <c' e'>2\\repeatTie",
        "<c'^\\laissezVibrer e'>2 <c' e'>2",
        "<c'~_\\laissezVibrer e'>2 <c' e'>2",
        "c'2~ c'2^\\laissezVibrer",
    ] {
        let source = score(music);
        let imported = read_musicxml(xml(&source).as_bytes(), &Options::default()).unwrap();
        assert!(imported.report.is_empty(), "{music}: {:?}", imported.report);
        assert_eq!(
            heads(&source),
            heads(&imported.text),
            "{music}\n{}",
            imported.text
        );
    }
}

#[test]
fn unnumbered_orphan_stops_are_incoming_half_ties_without_a_new_start() {
    let original = score("c'2 c'2\\repeatTie");
    let xml = xml(&original)
        .replace("<tied type=\"start\" number=\"2\"/>", "")
        .replace(
            "<tied type=\"stop\" number=\"2\"/>",
            "<tied type=\"stop\"/>",
        );
    let imported = read_musicxml(xml.as_bytes(), &Options::default()).unwrap();
    assert_eq!(heads(&original), heads(&imported.text));
    assert!(!imported.text.contains('~'));
}

#[test]
fn a_let_ring_mark_follows_the_final_piece_of_a_split_note() {
    let source = score("c'2. d'2\\laissezVibrer r4");
    let imported = read_musicxml(xml(&source).as_bytes(), &Options::default()).unwrap();
    let exported = xml(&imported.text);
    let notes: Vec<_> = exported.split("<note>").skip(1).collect();
    assert!(!notes[1]
        .split("</note>")
        .next()
        .unwrap()
        .contains("let-ring"));
    assert!(notes[2]
        .split("</note>")
        .next()
        .unwrap()
        .contains("let-ring"));
    assert_eq!(exported.matches("type=\"let-ring\"").count(), 1);
}
