//! MusicXML trill ends name an onset. Single-note pairs and unsupported rest ends are explicit.
use ariolos_import::{read_musicxml, Options};
fn source(notes: &[(&str, &str)]) -> ariolos_import::ImportResult {
    let notes: String = notes.iter().map(|(pitch,orn)| {
        let kind = if *pitch == "rest" {
            "<rest/>".to_string()
        } else {
            format!("<pitch><step>{pitch}</step><octave>5</octave></pitch>")
        };
        format!("<note>{kind}<duration>1</duration><voice>1</voice><type>quarter</type><notations><ornaments>{orn}</ornaments></notations></note>")
    }).collect();
    let xml = format!(
        r#"<score-partwise version="4.0"><part-list><score-part id="P1"><part-name>Violin</part-name></score-part></part-list><part id="P1"><measure number="1"><attributes><divisions>1</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes>{notes}</measure></part></score-partwise>"#
    );
    read_musicxml(xml.as_bytes(), &Options::default()).unwrap()
}
const START: &str = r#"<trill-mark placement="below"/><wavy-line type="start" number="1"/>"#;
const STOP: &str = r#"<wavy-line type="stop" number="1"/>"#;
fn marks(src: &str) -> Vec<(String, bool, bool)> {
    let it = ariolos_musicxml::interpret_source(src).unwrap();
    it.timeline
        .voices
        .iter()
        .flat_map(|v| &v.events)
        .filter_map(|e| match &e.kind {
            ariolos_musicxml::timeline::EvKind::Note(h) => Some((
                format!("{:?}", h[0].pitch),
                e.marks
                    .contains(&ariolos_musicxml::timeline::Mark::TrillSpan(
                        ariolos_musicxml::timeline::Side::Start,
                    )),
                e.marks
                    .contains(&ariolos_musicxml::timeline::Mark::TrillSpan(
                        ariolos_musicxml::timeline::Side::Stop,
                    )),
            )),
            _ => None,
        })
        .collect()
}
#[test]
fn stops_stay_on_the_named_note_including_the_final_note() {
    for at in [1, 3] {
        let mut notes = vec![("C", START), ("D", ""), ("E", ""), ("F", "")];
        notes[at].1 = STOP;
        let r = source(&notes);
        assert!(r.report.is_empty(), "{:?}", r.report);
        let m = marks(&r.text);
        assert!(m[0].1);
        assert!(m[at].2, "{}", r.text);
        assert_eq!(m.iter().filter(|m| m.2).count(), 1);
        assert!(r.text.contains(r"_\startTrillSpan"), "{}", r.text);
    }
}
#[test]
fn single_note_pair_ends_at_next_note_and_final_pair_can_remain_open() {
    let pair = format!("{START}{STOP}");
    let r = source(&[("C", &pair), ("D", ""), ("E", ""), ("F", "")]);
    let m = marks(&r.text);
    assert!(m[0].1 && m[1].2, "{}", r.text);
    let r = source(&[("C", ""), ("D", ""), ("E", ""), ("F", &pair)]);
    let m = marks(&r.text);
    assert!(m[3].1 && !m[3].2, "{}", r.text);
    assert!(r.report.is_empty());
}
#[test]
fn unsupported_rest_endpoint_reports_a_simplified_ornament() {
    let r = source(&[("C", START), ("D", ""), ("rest", STOP), ("F", "")]);
    assert!(!r.text.contains("TrillSpan"), "{}", r.text);
    assert!(r.text.contains(r"\trill"));
    assert!(r.report.iter().any(|r| r.code == "ornament_simplified"));
}
#[test]
fn a_split_duration_stops_the_trill_on_the_first_piece_and_starts_the_gliss_on_the_last() {
    use ariolos_musicxml::timeline::{Mark, Side};

    // Five eighths in one 4/4 bar need two tied notes in strict notation.
    let xml = r#"<score-partwise version="4.0">
      <part-list><score-part id="P1"><part-name>Violin</part-name></score-part></part-list>
      <part id="P1"><measure number="1">
        <attributes><divisions>2</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes>
        <note><pitch><step>C</step><octave>5</octave></pitch><duration>2</duration><type>quarter</type>
          <notations><ornaments><trill-mark/><wavy-line type="start"/></ornaments></notations></note>
        <note><pitch><step>D</step><octave>5</octave></pitch><duration>5</duration>
          <notations><ornaments><wavy-line type="stop"/></ornaments><glissando type="start"/></notations></note>
        <note><pitch><step>E</step><octave>5</octave></pitch><duration>1</duration><type>eighth</type>
          <notations><glissando type="stop"/></notations></note>
      </measure></part>
    </score-partwise>"#;
    let r = read_musicxml(xml.as_bytes(), &Options::default()).unwrap();
    let m = marks(&r.text);
    assert_eq!(m.len(), 4, "{}", r.text);
    assert_eq!(m[1].0, m[2].0);
    assert!(m[0].1 && m[1].2 && !m[2].2, "{}", r.text);
    let it = ariolos_musicxml::interpret_source(&r.text).unwrap();
    let events = &it.timeline.voices[0].events;
    assert!(
        !events[1].marks.contains(&Mark::Glissando(Side::Start)),
        "{}",
        r.text
    );
    assert!(
        events[2].marks.contains(&Mark::Glissando(Side::Start)),
        "{}",
        r.text
    );
    assert!(
        events[3].marks.contains(&Mark::Glissando(Side::Stop)),
        "{}",
        r.text
    );
}

#[test]
fn consecutive_single_note_pairs_do_not_leave_the_second_trill_open() {
    let pair = format!("{START}{STOP}");
    let r = source(&[("C", &pair), ("D", &pair), ("E", ""), ("F", "")]);
    let m = marks(&r.text);
    assert!(m[0].1 && m[1].2 && m[1].1 && m[2].2, "{}", r.text);
    assert!(r.report.is_empty());
}
