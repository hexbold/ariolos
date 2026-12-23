//! Imported slides must keep their actual endpoints or report the loss.
use ariolos_import::read_musicxml;
use ariolos_lyimport::import_ly;
use ariolos_musicxml::export_source;

fn export(src: &str) -> String {
    let json: serde_json::Value = serde_json::from_str(&export_source(src).unwrap()).unwrap();
    json["musicxml"].as_str().unwrap().to_string()
}

fn marks(xml: &str) -> Vec<&str> {
    xml.lines()
        .map(str::trim)
        .filter(|line| {
            line.starts_with("<step>")
                || line.starts_with("<glissando ")
                || line.starts_with("<grace")
                || line.starts_with("<type>")
        })
        .collect()
}

#[test]
fn chains_on_graces_and_in_parallel_voices_keep_both_ends() {
    let src = include_str!("../../ariolos-engrave/tests/fixtures/m8/gliss-grace-branch.ly");
    let out = export(src);
    assert_eq!(out.matches("<glissando ").count(), 10);
    let imported = read_musicxml(out.as_bytes(), &Default::default()).unwrap();
    assert!(imported.report.is_empty(), "{:?}", imported.report);
    assert_eq!(
        marks(&export(&imported.text)),
        marks(&out),
        "{}",
        imported.text
    );
    let gated = import_ly(&imported.text, &Default::default()).unwrap();
    assert!(gated.engravable, "{:?}", gated.warnings);
    assert_eq!(marks(&export(&gated.text)), marks(&out), "{}", gated.text);
}

#[test]
fn non_adjacent_or_mismatched_xml_endpoints_are_reported_instead_of_retargeted() {
    let xml =
        export(r#"\language "english" \score { \new Staff { c'4\glissando d'4 e'2 } \layout {} }"#);
    let stop = r#"<glissando type="stop" number="1" line-type="solid"/>"#;
    assert!(xml.contains(stop));
    let missing = xml.replace(stop, "");
    for invalid in [
        xml.replace(stop, r#"<glissando type="stop" number="2"/>"#),
        xml.replace(stop, r#"<slide type="stop" number="1"/>"#),
        missing.replace(
            "<type>half</type>",
            &format!("<type>half</type><notations>{stop}</notations>"),
        ),
        missing,
    ] {
        let r = read_musicxml(invalid.as_bytes(), &Default::default()).unwrap();
        assert!(!r.text.contains(r"\glissando"), "{}", r.text);
        assert!(
            r.report.iter().any(
                |entry| entry.code == "other" && entry.details.iter().any(|d| d == "glissando")
            ),
            "{:?}",
            r.report
        );
        assert!(import_ly(&r.text, &Default::default()).unwrap().engravable);
    }
}
