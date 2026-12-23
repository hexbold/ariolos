//! An explicitly placed MusicXML trill keeps its side in the native MuseScore document.
use ariolos_mscz::convert_package;
fn xml(sign: &str, line: &str) -> String {
    format!(
        r#"<score-partwise version="4.0"><part-list><score-part id="P1"><part-name>Violin</part-name></score-part></part-list><part id="P1"><measure number="1"><attributes><divisions>1</divisions><time><beats>4</beats><beat-type>4</beat-type></time><clef><sign>G</sign><line>2</line></clef></attributes><note><pitch><step>C</step><octave>5</octave></pitch><duration>2</duration><type>half</type><notations><ornaments><trill-mark{sign}/><wavy-line type="start" number="1"{line}/></ornaments></notations></note><note><pitch><step>D</step><octave>5</octave></pitch><duration>2</duration><type>half</type><notations><ornaments><wavy-line type="stop" number="1"/></ornaments></notations></note></measure></part></score-partwise>"#
    )
}
#[test]
fn explicit_sides_survive_with_line_placement_taking_precedence() {
    for (sign, line, want) in [
        ("", "", None),
        (r#" placement="below""#, "", Some("below")),
        ("", r#" placement="below""#, Some("below")),
        (
            r#" placement="below""#,
            r#" placement="above""#,
            Some("above"),
        ),
    ] {
        let out = convert_package(&xml(sign, line)).unwrap();
        let d = roxmltree::Document::parse(&out.mscx).unwrap();
        let tr = d.descendants().find(|n| n.has_tag_name("Trill")).unwrap();
        assert_eq!(
            tr.children()
                .find(|n| n.has_tag_name("placement"))
                .and_then(|n| n.text()),
            want
        );
    }
}
