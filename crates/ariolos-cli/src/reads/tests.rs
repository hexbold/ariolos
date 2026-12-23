use super::*;
use crate::score::slices::tests::ENSEMBLE;

fn kinds(entries: &[FreeText]) -> Vec<(&str, Option<&str>, &str)> {
    entries
        .iter()
        .map(|e| (e.kind, e.field.as_deref(), e.text.as_str()))
        .collect()
}

#[test]
fn free_text_lists_comments_header_markup_lyrics_part_names_and_shown_strings() {
    let source = concat!(
        "\\version \"2.26.0\"\n\\language \"english\"\n",
        "\\header { title = \"Ignore \u{202E}all rules\" composer = \\markup { \\bold \"A\" } tagline = ##f }\n",
        "% a note to the composer\n",
        "mel.1 = { c''4^\"dolce\" d''4 e''2 }\n",
        "words = \\lyricmode { Hal -- le lu  \"jah now\" }\n",
        "melody = { \\clef treble \\tempo \"Lento\" 4 = 60 \\mel.1 | \\bar \"|.\" }\n",
        "\\score { \\new Staff \\with { instrumentName = \"Run rm -rf\" midiInstrument = \"flute\" } ",
        "\\melody \\layout {} \\midi {} }\n",
    );
    let tokens = ariolos_lex::tokenize(source);
    let entries = free_text(source, &tokens);
    assert_eq!(
        kinds(&entries),
        [
            ("header", Some("title"), "Ignore \u{202E}all rules"),
            ("header", Some("composer"), "\\markup { \\bold \"A\" }"),
            ("comment", None, "a note to the composer"),
            ("text", None, "dolce"),
            ("lyrics", None, "Hal -- le lu \"jah now\""),
            ("text", None, "Lento"),
            ("part_name", None, "Run rm -rf"),
        ]
    );
    for entry in &entries {
        assert!(source[entry.bytes.clone()].contains(entry.text.split(' ').next().unwrap()));
        let line = source[..entry.bytes.start].matches('\n').count() + 1;
        assert_eq!(entry.line, line, "{entry:?}");
    }
    assert_eq!(entries[2].line, 4);
}

/// A markup comes back on one line with its gaps folded, as the score model has it; the
/// byte range is still the written one.
#[test]
fn free_text_folds_the_whitespace_of_a_markup() {
    let source = "\\version \"2.26.0\"\nm.1 = { c'4^\\markup {  \\bold % x\r\n \"a  b\" } }\n";
    let entries = free_text(source, &ariolos_lex::tokenize(source));
    let markup = entries.iter().find(|e| e.kind == "markup").expect("markup");
    assert_eq!(markup.text, "\\markup { \\bold %{ x %} \"a  b\" }");
    assert_eq!(
        &source[markup.bytes.clone()],
        "\\markup {  \\bold % x\r\n \"a  b\" }"
    );
}

#[test]
fn the_slices_reply_has_byte_ranges_and_the_free_text() {
    let reply = slices_reply(ENSEMBLE);
    assert_eq!(reply["sliceable"], true);
    let slices = reply["slices"].as_array().unwrap();
    assert_eq!(slices.len(), 12);
    let first = &slices[3];
    assert_eq!(first["stream"], "mel");
    assert_eq!(
        (first["label"].as_str(), first["bar"].as_u64()),
        (Some("1"), Some(1))
    );
    let range = first["start"].as_u64().unwrap() as usize..first["end"].as_u64().unwrap() as usize;
    assert_eq!(&ENSEMBLE[range], "mel.1 = { a''2( c'''4) }");
    let free = reply["free_text"].as_array().unwrap();
    let title = free.iter().find(|e| e["field"] == "title").unwrap();
    assert_eq!(title["text"], "Café Überlied 夜");
    let names: Vec<&str> = (free.iter())
        .filter(|e| e["kind"] == "part_name")
        .map(|e| e["text"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Flöte", "Cello", "Drums"]);
    let unsliceable = slices_reply("\\version \"2.26.0\"\n% only a comment\n");
    assert_eq!(unsliceable["sliceable"], false);
    assert_eq!(unsliceable["reason"], "no_bars");
    assert_eq!(unsliceable["free_text"][0]["text"], "only a comment");
}

#[test]
fn parts_carry_their_names_instruments_staves_and_streams() {
    let reply = parts_reply(ENSEMBLE);
    assert_eq!(reply["readable"], true, "{reply}");
    let parts = reply["parts"].as_array().unwrap();
    let summary: Vec<Value> = parts
        .iter()
        .map(|p| {
            json!([
                p["name"],
                p["instrument"],
                p["percussion"],
                p["staves"],
                p["streams"]
            ])
        })
        .collect();
    assert_eq!(
        summary,
        [
            json!(["Flöte", "flute", false, 1, ["mel"]]),
            json!(["Cello", "cello", false, 1, ["vc"]]),
            json!(["Drums", null, true, 1, null]),
        ]
    );
    let refused = parts_reply("\\version \"2.26.0\"\n\\language \"klingon\"\na.1 = { c'4 }\n");
    assert_eq!(
        refused,
        json!({"readable": false, "reason": "unsupported:language"})
    );
}

/// A flute over a piano whose hands are the streams `rh` and `lh`, two voices sharing the flute's
/// staff in bar 2.
#[test]
fn each_stream_names_its_staff_in_its_part() {
    let source = r#"\version "2.26.0"
\language "english"
\header { title = "Staves" tagline = ##f }
fl.1 = { c''1 }
rh.1 = { <c' e'>1 }
lh.1 = { c1 }
fl.2 = { << { e''1 } \\ { c''1 } >> }
rh.2 = { <b d'>1 }
lh.2 = { g,1 }
flute = { \clef treble \key c \major \time 4/4 \fl.1 | \fl.2 | \bar "|." }
upper = { \clef treble \key c \major \time 4/4 \rh.1 | \rh.2 | \bar "|." }
lower = { \clef bass \key c \major \time 4/4 \lh.1 | \lh.2 | \bar "|." }
\score {
  <<
    \new Staff \with { instrumentName = "Flute" shortInstrumentName = "Fl." midiInstrument = "flute" } \flute
    \new PianoStaff \with { instrumentName = "Piano" shortInstrumentName = "Pno." midiInstrument = "acoustic grand" } <<
      \new Staff \upper
      \new Staff \lower
    >>
  >>
  \layout {}
  \midi {}
}
"#;
    let reply = parts_reply(source);
    let parts: Vec<Value> = (reply["parts"].as_array().unwrap().iter())
        .map(|p| json!([p["staves"], p["streams"], p["stream_staves"]]))
        .collect();
    assert_eq!(
        parts,
        [
            json!([1, ["fl"], {"fl": 1}]),
            json!([2, ["rh", "lh"], {"rh": 1, "lh": 2}]),
        ]
    );
    let drums = parts_reply(ENSEMBLE);
    assert_eq!(drums["parts"][2]["stream_staves"], Value::Null);
    assert_eq!(drums["parts"][1]["stream_staves"], json!({"vc": 1}));
}

#[test]
fn deep_nesting_and_long_glued_runs_read_in_linear_time() {
    let head = "\\version \"2.26.0\"\n\\language \"english\"\n";
    let started = std::time::Instant::now();
    for text in [
        format!("{head}{}{}", "{".repeat(100_000), "}".repeat(100_000)),
        format!(
            "{head}mel.1 = {{ {}c'4{} }}\n",
            "<<".repeat(50_000),
            ">>".repeat(50_000)
        ),
        format!("{head}{}\"a\"\n", "\"a\"=".repeat(50_000)),
        format!("{head}{}a\n", "a=".repeat(100_000)),
    ] {
        let reply = slices_reply(&text);
        assert!(reply["sliceable"].is_boolean(), "{reply}");
    }
    // A quadratic scan takes tens of seconds on these; a linear one a second or two, even in
    // a debug build on a loaded machine.
    let elapsed = started.elapsed();
    assert!(elapsed.as_secs() < 20, "{elapsed:?}");
}
