//! Lyric labels and elisions survive MusicXML import and export without changing notes.

use ariolos_import::{read_musicxml, ImportResult, Options};

fn song(lyrics: &[&str]) -> ImportResult {
    let notes: String = lyrics
        .iter()
        .map(|l| {
            format!(
                "<note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration>\
                 <voice>1</voice><type>quarter</type>{l}</note>"
            )
        })
        .collect();
    let xml = format!(
        "<score-partwise version=\"4.0\"><part-list><score-part id=\"P1\">\
         <part-name>Voice</part-name></score-part></part-list><part id=\"P1\">\
         <measure number=\"1\"><attributes><divisions>1</divisions>\
         <time><beats>4</beats><beat-type>4</beat-type></time></attributes>\
         {notes}</measure></part></score-partwise>"
    );
    read_musicxml(xml.as_bytes(), &Options::default()).unwrap()
}

fn exported(imported: &ImportResult) -> String {
    let reply = ariolos_musicxml::export_source(&imported.text).unwrap();
    let reply: serde_json::Value = serde_json::from_str(&reply).unwrap();
    reply["musicxml"].as_str().unwrap().to_string()
}

fn document(xml: &str) -> roxmltree::Document<'_> {
    // The trusted exporter includes MusicXML's doctype. roxmltree reads it without
    // fetching the external DTD; permit that declaration when inspecting the result.
    roxmltree::Document::parse_with_options(
        xml,
        roxmltree::ParsingOptions {
            allow_dtd: true,
            ..Default::default()
        },
    )
    .unwrap()
}

#[test]
fn names_and_explicit_numbers_become_labels_once_and_at_changes() {
    let res = song(&[
        r#"<lyric number="1" name="Verse 1"><text>one</text></lyric><lyric number="2"><text>un</text></lyric>"#,
        r#"<lyric number="1" name="Verse 1"><text>two</text></lyric><lyric number="2"><text>deux</text></lyric>"#,
        r#"<lyric number="1" name="Refrain"><text>three</text></lyric><lyric number="2"><text>trois</text></lyric>"#,
        r#"<lyric number="1" name="Refrain"><text>four</text></lyric><lyric number="2"><text>quatre</text></lyric>"#,
    ]);
    for label in ["Verse 1", "Refrain", "2"] {
        assert_eq!(
            res.text
                .matches(&format!("\\set stanza = \"{label}\""))
                .count(),
            1,
            "{}",
            res.text
        );
    }
    let xml = exported(&res);
    let doc = document(&xml);
    let labels: Vec<_> = doc
        .descendants()
        .filter(|n| n.has_tag_name("lyric") && n.attribute("number") == Some("1"))
        .map(|n| n.attribute("name"))
        .collect();
    assert_eq!(
        labels,
        [
            Some("Verse 1"),
            Some("Verse 1"),
            Some("Refrain"),
            Some("Refrain")
        ]
    );
    assert_eq!(
        doc.descendants().filter(|n| n.has_tag_name("note")).count(),
        4
    );
    assert!(res.report.is_empty());
}

#[test]
fn an_explicit_empty_name_resets_a_label_without_falling_back_to_its_number() {
    let res = song(&[
        r#"<lyric number="1" name="1."><text>one</text></lyric>"#,
        r#"<lyric number="1" name=""><text>two</text></lyric>"#,
        r#"<lyric number="1" name=""><text>three</text></lyric>"#,
        r#"<lyric number="1" name=""><text>four</text></lyric>"#,
    ]);
    assert!(
        res.text
            .contains(r#"\set stanza = "1." one \set stanza = "" two three four"#),
        "{}",
        res.text
    );
    let xml = exported(&res);
    let doc = document(&xml);
    let names: Vec<_> = doc
        .descendants()
        .filter(|n| n.has_tag_name("lyric"))
        .map(|n| n.attribute("name"))
        .collect();
    assert_eq!(names, [Some("1."), Some(""), Some(""), Some("")]);
    let again = read_musicxml(xml.as_bytes(), &Options::default()).unwrap();
    assert_eq!(again.text.matches(r#"\set stanza = """#).count(), 1);
    assert!(!again.text.contains(r#"\set stanza = "1""#));
}

#[test]
fn an_unlabeled_source_does_not_gain_a_visible_number_in_a_roundtrip() {
    let original = song(&[
        "<lyric><text>one</text></lyric>",
        "<lyric><text>two</text></lyric>",
        "<lyric><text>three</text></lyric>",
        "<lyric><text>four</text></lyric>",
    ]);
    assert!(!original.text.contains("\\set stanza"));
    let xml = exported(&original);
    let roundtrip = read_musicxml(xml.as_bytes(), &Options::default()).unwrap();
    // Only an empty label may be introduced to carry the absence of a printed
    // number. The strict engraver gives that setting no ink and no spacing.
    assert_eq!(roundtrip.text.matches("\\set stanza").count(), 1);
    assert!(
        roundtrip
            .text
            .contains(r#"\set stanza = "" one two three four"#),
        "{}",
        roundtrip.text
    );
    let again = exported(&roundtrip);
    let doc = document(&again);
    let labels: Vec<_> = doc
        .descendants()
        .filter(|n| n.has_tag_name("lyric"))
        .map(|n| n.attribute("name"))
        .collect();
    assert_eq!(labels, [Some(""), Some(""), Some(""), Some("")]);
}

#[test]
fn name_only_verse_lines_do_not_overwrite_each_other_on_the_same_note() {
    let res = song(&[
        r#"<lyric name="Verse"><text>one</text></lyric><lyric name="Chorus"><text>un</text></lyric>"#,
        r#"<lyric name="Verse"><text>two</text></lyric><lyric name="Chorus"><text>deux</text></lyric>"#,
        r#"<lyric name="Verse"><text>three</text></lyric><lyric name="Chorus"><text>trois</text></lyric>"#,
        r#"<lyric name="Verse"><text>four</text></lyric><lyric name="Chorus"><text>quatre</text></lyric>"#,
    ]);
    assert_eq!(res.text.matches("\\new Lyrics").count(), 2, "{}", res.text);
    let xml = exported(&res);
    let doc = document(&xml);
    let names: Vec<_> = doc
        .descendants()
        .filter(|n| n.has_tag_name("lyric"))
        .map(|n| n.attribute("name").unwrap())
        .collect();
    assert_eq!(
        names,
        ["Verse", "Chorus", "Verse", "Chorus", "Verse", "Chorus", "Verse", "Chorus"]
    );
    for (name, wanted) in [
        ("Verse", ["one", "two", "three", "four"]),
        ("Chorus", ["un", "deux", "trois", "quatre"]),
    ] {
        let texts: Vec<_> = doc
            .descendants()
            .filter(|n| n.has_tag_name("lyric") && n.attribute("name") == Some(name))
            .map(|n| {
                n.children()
                    .find(|t| t.has_tag_name("text"))
                    .unwrap()
                    .text()
                    .unwrap()
            })
            .collect();
        assert_eq!(texts, wanted);
    }
    let roundtrip = read_musicxml(xml.as_bytes(), &Options::default()).unwrap();
    let again = exported(&roundtrip);
    let doc = document(&again);
    let again_names: Vec<_> = doc
        .descendants()
        .filter(|n| n.has_tag_name("lyric"))
        .map(|n| n.attribute("name").unwrap())
        .collect();
    assert_eq!(again_names, names);
    assert!(res.report.is_empty());
}

#[test]
fn explicitly_numbered_verses_keep_numeric_order_despite_xml_order() {
    let parts =
        r#"<lyric number="10"><text>ten</text></lyric><lyric number="2"><text>two</text></lyric>"#;
    let res = song(&[parts; 4]);
    let xml = exported(&res);
    let doc = document(&xml);
    let names: Vec<_> = doc
        .descendants()
        .filter(|n| n.has_tag_name("lyric"))
        .map(|n| n.attribute("name").unwrap())
        .collect();
    assert_eq!(names, ["2", "10", "2", "10", "2", "10", "2", "10"]);
}

#[test]
fn named_verse_order_uses_its_first_note_not_later_element_positions() {
    let both =
        r#"<lyric name="Alpha"><text>a</text></lyric><lyric name="Zed"><text>z</text></lyric>"#;
    let res = song(&[
        r#"<lyric name="Zed"><text>z</text></lyric>"#,
        both,
        both,
        both,
    ]);
    let xml = exported(&res);
    let doc = document(&xml);
    let names: Vec<_> = doc
        .descendants()
        .filter(|n| n.has_tag_name("lyric"))
        .map(|n| n.attribute("name").unwrap())
        .collect();
    assert_eq!(
        names,
        ["Zed", "Zed", "Alpha", "Zed", "Alpha", "Zed", "Alpha"]
    );
}

#[test]
fn elisions_join_words_but_formatted_runs_stay_one_word() {
    let res = song(&[
        r#"<lyric><text font-weight="bold">hel</text><text>lo</text></lyric>"#,
        r#"<lyric><text>che a</text><elision>‿</elision><text font-style="italic">me</text><text>no</text></lyric>"#,
        r#"<lyric><text>two </text><text>words</text><elision/><text>and</text><elision/><text>three</text></lyric>"#,
        r#"<lyric><text>quoted &quot;word&quot;</text><elision/><text>a_b</text></lyric>"#,
    ]);
    assert!(
        res.text
            .contains(r#"hello "che a~meno" "two words~and~three" "quoted \"word\"~a_b""#),
        "{}",
        res.text
    );
    assert!(
        !res.text.contains("\\set stanza"),
        "unnumbered lyrics have no invented label"
    );
    let xml = exported(&res);
    let doc = document(&xml);
    let lyrics: Vec<_> = doc
        .descendants()
        .filter(|n| n.has_tag_name("lyric"))
        .collect();
    let parts: Vec<Vec<_>> = lyrics
        .iter()
        .map(|l| {
            l.children()
                .filter(|n| n.has_tag_name("text"))
                .map(|n| n.text().unwrap())
                .collect()
        })
        .collect();
    assert_eq!(
        parts,
        [
            vec!["hello"],
            vec!["che a", "meno"],
            vec!["two words", "and", "three"],
            vec!["quoted \"word\"", "a_b"]
        ]
    );
    assert_eq!(
        doc.descendants()
            .filter(|n| n.has_tag_name("elision"))
            .count(),
        4
    );
    assert!(res.report.is_empty());
}

#[test]
fn a_hyphen_after_the_last_elided_part_reaches_the_next_note() {
    let res = song(&[
        r#"<lyric><syllabic>begin</syllabic><text>pre</text></lyric>"#,
        r#"<lyric><syllabic>end</syllabic><text>che</text><elision/><syllabic>begin</syllabic><text>a</text></lyric>"#,
        r#"<lyric><syllabic>end</syllabic><text>men</text></lyric>"#,
        r#"<lyric><text>end</text></lyric>"#,
    ]);
    assert!(res.text.contains("pre -- che~a -- men end"), "{}", res.text);
    let xml = exported(&res);
    let doc = document(&xml);
    let syllabics: Vec<_> = doc
        .descendants()
        .filter(|n| n.has_tag_name("syllabic"))
        .map(|n| n.text().unwrap())
        .collect();
    assert_eq!(syllabics, ["begin", "end", "begin", "end", "single"]);
}

#[test]
fn empty_elision_parts_are_dropped_and_reported_without_dangling_labels() {
    let res = song(&[
        r#"<lyric number="1"><text></text></lyric>"#,
        r#"<lyric number="1"><text>~che~~a~</text></lyric>"#,
        r#"<lyric number="1"><text>b</text><elision/><text> </text></lyric>"#,
        r#"<lyric number="1"><text>end</text></lyric>"#,
    ]);
    assert!(
        res.text.contains(r#""" \set stanza = "1" che~a b end"#),
        "{}",
        res.text
    );
    assert_eq!(res.text.matches("\\set stanza").count(), 1);
    let report = res.report.iter().find(|r| r.code == "other").unwrap();
    assert_eq!(report.count, 2);
    assert_eq!(report.details, ["lyric"]);
    let xml = exported(&res);
    assert_eq!(xml.matches("<elision>").count(), 1);
}
