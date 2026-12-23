//! `export_source`: LilyPond text through the lexer, parser and exporter gives exactly what
//! `export_request` gives for the stored requests' model, source and positions, and reads
//! what only the export parse reads (other note-name languages, `\relative`, text-only bars).

use ariolos_musicxml::{export_request, export_source, SourceError};
use ariolos_score::Category;

fn fixtures() -> Vec<(String, String)> {
    let dir = format!("{}/tests/fixtures", env!("CARGO_MANIFEST_DIR"));
    let mut out: Vec<(String, String)> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .map(|p| {
            let name = p.file_stem().unwrap().to_string_lossy().into_owned();
            (name, std::fs::read_to_string(p).unwrap())
        })
        .collect();
    out.sort();
    assert!(out.len() >= 10);
    out
}

#[test]
fn source_path_matches_the_model_request_byte_for_byte() {
    for (name, request) in fixtures() {
        let value: serde_json::Value = serde_json::from_str(&request).unwrap();
        let source = value["source"].as_str().unwrap();
        let from_model = export_request(request.as_bytes());
        let from_source = export_source(source);
        match (from_model, from_source) {
            (Ok(a), Ok(b)) => assert_eq!(a, b, "{name}"),
            // A text-only bar: the model keeps it as text and the model path refuses it; the
            // source path reads its music.
            (Err(a), Ok(_)) => assert_eq!(a.code(), "unsupported_score", "{name}"),
            (a, b) => panic!(
                "{name}: model path {:?}, source path {:?}",
                a.err(),
                b.err()
            ),
        }
    }
}

#[test]
fn parser_refusals_carry_the_category_and_no_source() {
    let head = "\\version \"2.24.0\"\n\\language \"english\"\n";
    for (source, category, line) in [
        (
            "\\language \"italiano\"\nrh.1 = { do'4 secret-token }\n".to_string(),
            Category::Language,
            "unsupported:language",
        ),
        (
            format!("{head}rh.1 = {{ c'4 }}\nrh.1 = {{ d'4 }}\n"),
            Category::DuplicateBar,
            "unsupported:duplicate_bar",
        ),
        (
            format!("{head}x = {{ c'4 <c e\n"),
            Category::Unterminated,
            "unsupported:unterminated",
        ),
    ] {
        let err = export_source(&source).unwrap_err();
        match err {
            SourceError::Unsupported(u) => assert_eq!(u.category(), category),
            SourceError::Export(e) => panic!("expected a parser refusal, got {e}"),
        }
        assert_eq!(err.to_string(), line);
    }
    let big = "%".repeat(ariolos_score::parser::MAX_SOURCE_BYTES + 1);
    assert_eq!(
        export_source(&big).unwrap_err().to_string(),
        "unsupported:too_large"
    );
}

/// The MusicXML of a source (no source map).
fn xml(source: &str) -> String {
    let out = export_source(source).unwrap_or_else(|e| panic!("{e}"));
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    v["musicxml"].as_str().unwrap().to_string()
}

fn score(head: &str, music: &str) -> String {
    format!("\\version \"2.24.0\"\n{head}\n\\score {{ \\new Staff {music} \\layout {{}} }}\n")
}

#[test]
fn note_name_languages_read_as_their_english_spelling() {
    let english = xml(&score(
        "\\language \"english\"",
        "{ c'4 cs' df' ef' af' bf' b' bss' }",
    ));
    // No \language: LilyPond's default nederlands.
    let dutch = xml(&score("", "{ c'4 cis' des' es' as' bes' b' bisis' }"));
    let german = xml(&score(
        "\\language \"deutsch\"",
        "{ c'4 cis' des' es' as' b' h' hisis' }",
    ));
    assert_eq!(dutch, english);
    assert_eq!(german, english);
}

#[test]
fn relative_and_fixed_music_reads_as_absolute_pitches() {
    let lang = "\\language \"english\"";
    let absolute = xml(&score(
        lang,
        "{ c'4 e' g' c'' <c'' e'' g''> q b d' a' c'' f' f'' }",
    ));
    // Nearest pitch within a fourth, marks move octaves, a chord's first note is the next
    // reference, q repeats the chord, an octave check corrects the octave.
    let relative = xml(&score(
        lang,
        "\\relative c' { c4 e g c <c e g> q b, d a' c f,,=' f' }",
    ));
    assert_eq!(relative, absolute);
    let fixed = xml(&score(
        lang,
        "\\fixed c' { c4 e g c' <c' e' g'> q b, d a c' f f' }",
    ));
    assert_eq!(fixed, absolute);
    // Without a reference pitch the first note reads as absolute.
    assert_eq!(
        xml(&score(lang, "\\relative { c''4 d }")),
        xml(&score(lang, "{ c''4 d'' }"))
    );
    // Inside << >> each element goes on from the previous one, and so does the music after
    // it (LilyPond 2.24 and 2.26 place the A below relative to the last E).
    assert_eq!(
        xml(&score(
            lang,
            "\\relative c'' { << { c4 g } \\\\ { e,4 e } >> a }"
        )),
        xml(&score(lang, "{ << { c''4 g' } \\\\ { e4 e } >> a }"))
    );
    // Outside \relative an octave check changes nothing.
    assert_eq!(
        xml(&score(lang, "{ c'4 g'='' }")),
        xml(&score(lang, "{ c'4 g' }"))
    );
}

#[test]
fn text_only_bar_music_is_exported() {
    let head = "\\version \"2.24.0\"\n\\language \"english\"\n";
    let source = format!(
        "{head}rh.1 = {{ c'1 }}\nrh.2 = {{ << \\new Voice {{ e'1 }} \\new Voice {{ g'1 }} >> }}\n\
         rh.3 = {{ \\repeat unfold 2 {{ c'2 }} }}\n\
         \\score {{ \\new Staff {{ \\rh.1 | \\rh.2 | \\rh.3 | }} \\layout {{}} }}\n"
    );
    let parsed = ariolos_score::parse_export(&source).unwrap();
    assert_eq!(parsed.text_bars.len(), 2);
    let out = xml(&source);
    assert_eq!(out.matches("<note").count(), 5);
    assert_eq!(out.matches("<measure").count(), 3);
    assert!(out.contains("<voice>2</voice>"));
}

#[test]
fn book_blocks_post_event_variables_and_dotted_variables() {
    let head = "\\version \"2.24.0\"\n\\language \"english\"\n";
    let source = format!(
        "{head}ped = _\\markup {{ Ped. }}\nrh.1 = {{ c'2\\ped d'2 }}\nrh.2 = \\rh.1\n\
         \\book {{ \\score {{ \\new Staff {{ \\rh.1 | \\rh.2 | }} \\layout {{}} }} }}\n"
    );
    let parsed = ariolos_score::parse_export(&source).unwrap();
    // `\ped` keeps the bar text-only, as in the editor; its music reads `\ped` as a post-event.
    assert_eq!(parsed.text_bars.len(), 1);
    let out = xml(&source);
    assert_eq!(out.matches("<note").count(), 4);
}

#[test]
fn post_events_kept_as_text_write_their_marks() {
    let head = "\\version \"2.24.0\"\n\\language \"english\"\n";
    // A post-event variable, a markup variable with a direction, `\finger` in a text-only
    // bar and `\finger` the editor keeps as its own item after a note.
    let source = format!(
        "{head}ped = _\\markup {{ \\italic \"Ped.\" }}\nup = \\markup {{ dolce }}\n\
         rh.1 = {{ c'4\\ped d'4^\\up e'4\\finger \"4-5\" f'4 }}\nrh.2 = {{ g'2 a'4\\finger \"3\" b'4 }}\n\
         \\score {{ \\new Staff {{ \\rh.1 | \\rh.2 | }} \\layout {{}} }}\n"
    );
    let out = xml(&source);
    assert!(out.contains("<direction placement=\"below\">"));
    assert!(out.contains("<words font-style=\"italic\">Ped.</words>"));
    assert!(out.contains("<words>dolce</words>"));
    assert!(out.contains("<fingering>4-5</fingering>"));
    assert!(out.contains("<fingering>3</fingering>"));
    assert_eq!(out.matches("<note").count(), 7);
}

#[test]
fn after_ornaments_go_to_the_note_they_fall_in() {
    let head = "\\version \"2.24.0\"\n\\language \"english\"\n";
    // A turn after the note's start is a delayed turn; a mordent at the start of a note in
    // the lower voice belongs to that note.
    let source = format!(
        "{head}rh.1 = {{ \\after 2. \\turn c''1 }}\n\
         rh.2 = {{ g'4 a'4 << {{ b'2 }} \\\\ {{ \\after 16.. \\parenthesize \\mordent g'2 }} >> }}\n\
         \\score {{ \\new Staff {{ \\rh.1 | \\rh.2 | }} \\layout {{}} }}\n"
    );
    let out = xml(&source);
    assert_eq!(out.matches("<delayed-turn/>").count(), 1);
    assert!(!out.contains("<turn/>"));
    assert_eq!(out.matches("<mordent/>").count(), 1);
    let mordent = out.find("<mordent/>").unwrap();
    let note = out[..mordent].rfind("<note>").unwrap();
    assert!(out[note..mordent].contains("<step>G</step>"));
    assert!(out[note..mordent].contains("<type>half</type>"));
    assert_eq!(out.matches("<note").count(), 5);
}

#[test]
fn after_takes_shorthand_articulations() {
    let head = "\\version \"2.24.0\"\n\\language \"english\"\n";
    let source = format!(
        "{head}\\score {{ \\new Staff {{ \\after 4 -. d''2 \\after 4 ^> e''2 | }} \\layout {{}} }}\n"
    );
    let out = xml(&source);
    assert_eq!(out.matches("<staccato/>").count(), 1);
    assert_eq!(out.matches("<accent/>").count(), 1);
    assert_eq!(out.matches("<note").count(), 2);
}

#[test]
fn standalone_post_events_go_to_the_next_note() {
    // As LilyPond engraves them: after a bar check or a command they belong to the next note;
    // after a space, or after a group, to the note before.
    let head = "\\version \"2.24.0\"\n\\language \"english\"\n";
    let with = |music: &str| {
        xml(&format!(
            "{head}\\score {{ \\new Staff {{ {music} }} \\layout {{}} }}\n"
        ))
    };
    let pairs = [
        ("a'2( b'2 | )c''2 d''2 |", "a'2( b'2 | c''2) d''2 |"),
        ("a'2 b'2 | -> c''2 d''2 |", "a'2 b'2 | c''2-> d''2 |"),
        (
            "a'2 b'2 \\clef bass \\p c2 d2 |",
            "a'2 b'2 \\clef bass c2\\p d2 |",
        ),
        ("a'2 b'2 -. c''2 d''2 |", "a'2 b'2-. c''2 d''2 |"),
        ("{ a'2( b'2 } )c''2 d''2 |", "{ a'2( b'2) } c''2 d''2 |"),
    ];
    for (written, explicit) in pairs {
        assert_eq!(with(written), with(explicit), "{written}");
    }
}

#[test]
fn text_spans_are_written_as_words_and_dashes_and_read_for_playback() {
    use ariolos_musicxml::interpret_source;
    use ariolos_musicxml::timeline::{DirKind, Side};
    let head = "\\version \"2.24.0\"\n\\language \"english\"\n";
    let with = |music: &str| {
        format!("{head}rit = \\override TextSpanner.bound-details.left.text = \"poco rit.\"\n\\score {{ \\new Staff {{ {music} }} \\layout {{}} }}\n")
    };
    let spanned = with("\\rit a'2\\startTextSpan b'2 | c''1\\stopTextSpan |");
    let out = xml(&spanned);
    // The text is italic (LilyPond's TextSpanner style) and above, its dashes end at C5.
    assert!(
        out.contains("<direction placement=\"above\">\n        <direction-type>\n          <words font-style=\"italic\">poco rit.</words>\n        </direction-type>\n        <direction-type>\n          <dashes type=\"start\"/>"),
        "{out}"
    );
    assert_eq!(out.matches("<dashes type=\"stop\"/>").count(), 1, "{out}");
    let it = interpret_source(&spanned).unwrap_or_else(|e| panic!("{e}"));
    let spans: Vec<(Side, String)> = it
        .timeline
        .voices
        .iter()
        .flat_map(|v| v.events.iter())
        .flat_map(|e| e.dirs.iter())
        .filter_map(|d| match &d.kind {
            DirKind::TextSpan { side, words } => Some((*side, words[0].text.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(spans.len(), 2, "{spans:?}");
    assert_eq!(
        (spans[0].0, spans[0].1.as_str()),
        (Side::Start, "poco rit.")
    );
    assert_eq!((spans[1].0, spans[1].1.as_str()), (Side::Stop, "poco rit."));
    // A markup text, a context prefix, and no left text (the dashed line alone).
    for (over, expect) in [
        (
            "\\override Voice.TextSpanner.bound-details.left.text = \\markup { \\italic \"rit.\" }",
            2,
        ),
        ("\\override TextSpanner.bound-details.right.text = \"x\"", 2),
        // `\once` names the first span only; the second is the dashed line alone.
        (
            "\\once \\override TextSpanner.bound-details.left.text = \"rit.\" a'1\\startTextSpan | b'1\\stopTextSpan |",
            4,
        ),
        ("", 2),
    ] {
        let src = format!("{head}\\score {{ \\new Staff {{ {over} a'1\\startTextSpan | b'1\\stopTextSpan }} \\layout {{}} }}\n");
        let it = interpret_source(&src).unwrap_or_else(|e| panic!("{e}"));
        let n = it
            .timeline
            .voices
            .iter()
            .flat_map(|v| v.events.iter())
            .flat_map(|e| e.dirs.iter())
            .filter(|d| matches!(d.kind, DirKind::TextSpan { .. }))
            .count();
        assert_eq!(n, expect, "{over}");
    }
}

#[test]
fn drum_bars_in_short_polyphonic_form_are_exported() {
    let head = "\\version \"2.24.0\"\n\\language \"english\"\n";
    let source = format!(
        "{head}dr.1 = \\drummode {{ << {{ hh8 hh8 hh8 hh8 hh8 hh8 hh8 hh8 }} \\\\ {{ bd4 sn4 bd4 sn4 }} >> }}\n\
         dr.2 = \\drummode {{ <bd hh>4 <sn hh>4 <bd hh>4 <sn hh>4 }}\n\
         drumsPart = {{ \\time 4/4 \\dr.1 | \\dr.2 | }}\n\
         \\score {{ \\new DrumStaff \\drumsPart \\layout {{}} }}\n"
    );
    let out = xml(&source);
    assert_eq!(out.matches("<measure ").count(), 2);
    assert_eq!(out.matches("<unpitched>").count(), 12 + 8);
    assert_eq!(out.matches("<voice>2</voice>").count(), 4);
    assert_eq!(out.matches("<backup>").count(), 1);
    assert_eq!(out.matches("<chord/>").count(), 4);
    assert!(out.contains("<sign>percussion</sign>"));
}

#[test]
fn chord_mode_on_a_staff_is_exported_as_note_chords() {
    let head = "\\version \"2.24.0\"\n\\language \"english\"\n";
    let source = format!(
        "{head}pad = \\chordmode {{ c1:m7 f,1:7/a }}\n\\score {{ \\new Staff \\pad \\layout {{}} }}\n"
    );
    let out = xml(&source);
    let pitches: Vec<String> = out
        .split("<pitch>")
        .skip(1)
        .map(|p| {
            let p = &p[..p.find("</pitch>").unwrap()];
            let field = |name: &str| {
                p.split(&format!("<{name}>"))
                    .nth(1)
                    .and_then(|r| r.split('<').next())
                    .unwrap_or("")
                    .to_string()
            };
            format!("{}{}{}", field("step"), field("alter"), field("octave"))
        })
        .collect();
    // C4 Eb4 G4 Bb4, then F7 with A at the bottom: A2 C3 Eb3 F3.
    assert_eq!(
        pitches,
        ["C4", "E-14", "G4", "B-14", "A2", "C3", "E-13", "F3"]
    );
    assert_eq!(out.matches("<chord/>").count(), 6);
    assert!(!out.contains("<harmony"));
}

#[test]
fn drums_take_heads_signs_and_sounds_from_one_table() {
    let head = "\\version \"2.24.0\"\n\\language \"english\"\n";
    // The open hi-hat carries its sign; the closed and the plain one are written alike. The
    // half-open sign is not written: this export has no element for it, so that note
    // differs from the plain one by its instrument alone.
    let kit = xml(&format!(
        "{head}\\score {{ \\new DrumStaff \\drummode {{ hhc4 hho4 hh4 hhho4 }} \\layout {{}} }}\n"
    ));
    assert_eq!(kit.matches("<open-string/>").count(), 1);
    assert_eq!(kit.matches("<stopped/>").count(), 0);
    assert_eq!(kit.matches("<technical>").count(), 1);
    assert_eq!(kit.matches("<notehead>x</notehead>").count(), 4);
    assert_eq!(kit.matches("<display-step>G</display-step>").count(), 4);
    let notes: Vec<&str> = kit.split("<note>").skip(1).collect();
    assert_eq!(notes.len(), 4);
    assert!(notes[1].contains("<open-string/>") && !notes[3].contains("<notations>"));
    assert!(notes[2].contains("<instrument id=\"P1-I42\"/>"));
    assert!(notes[3].contains("<instrument id=\"P1-I46\"/>"));
    // Triangles with their heads and the muted one's sign; the tam-tam, which has no
    // General MIDI key, prints without an instrument.
    let source = format!(
        "{head}\\score {{ \\new DrumStaff \\drummode {{ trim4 trio4 tri4 tt4 }} \\layout {{}} }}\n"
    );
    let perc = xml(&source);
    assert_eq!(perc.matches("<notehead>triangle</notehead>").count(), 3);
    assert_eq!(perc.matches("<stopped/>").count(), 1);
    assert_eq!(perc.matches("<open-string/>").count(), 0);
    assert_eq!(perc.matches("<unpitched>").count(), 4);
    assert_eq!(perc.matches("<instrument ").count(), 3);
    assert_eq!(perc.matches("<midi-unpitched>").count(), 2);
    // A `drumStyleTable` setting is read without effect, in `\with` and by `\set`.
    let with = source.replace(
        "DrumStaff \\drummode",
        "DrumStaff \\with { drumStyleTable = #percussion-style } \\drummode",
    );
    assert_ne!(with, source);
    assert_eq!(xml(&with), perc);
    let set = source.replace(
        "{ trim4",
        "{ \\set DrumStaff.drumStyleTable = #percussion-style trim4",
    );
    assert_ne!(set, source);
    assert_eq!(xml(&set), perc);
}

/// LilyPond reads `\endcr`, `\enddecr`, `\endcresc`, `\enddim` and `\enddecresc` as `\!`: the
/// source map attaches each to its note as the hairpin's end.
#[test]
fn every_hairpin_end_word_is_attached_as_the_wedge_stop() {
    for end in ["!", "endcr", "enddecr", "endcresc", "enddim", "enddecresc"] {
        let src = format!(
            "\\version \"2.26.0\"\n\\language \"english\"\n\\score {{ \\new Staff {{ c'4\\< d'4\\{end} e'2 }} \\layout {{}} }}\n"
        );
        let out: serde_json::Value = serde_json::from_str(&export_source(&src).unwrap()).unwrap();
        let at = src.find(&format!("\\{end}")).unwrap();
        assert_eq!(
            out["srcmap"]["events"][1]["attach"],
            serde_json::json!([["wedge", "stop", at, at + 1 + end.len()]]),
            "{end}"
        );
        assert!(
            out["musicxml"]
                .as_str()
                .unwrap()
                .contains("<wedge type=\"stop\"/>"),
            "{end}"
        );
    }
}

/// LilyPond reads `\clef G2`, `\clef treble_8` and `\clef treble^8` like the quoted names; the
/// source map's clef span covers the whole name.
#[test]
fn an_unquoted_clef_name_is_spanned_to_its_end() {
    for clef in ["G2", "treble_8", "treble^8", "\"treble_8\"", "bass"] {
        let src = format!(
            "\\version \"2.26.0\"\n\\language \"english\"\n\\score {{ \\new Staff {{ \\clef {clef} c'1 }} \\layout {{}} }}\n"
        );
        let out: serde_json::Value = serde_json::from_str(&export_source(&src).unwrap()).unwrap();
        let at = src.find("\\clef").unwrap();
        let spans: Vec<&serde_json::Value> = out["srcmap"]["objects"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|o| o["kind"] == "clef")
            .map(|o| &o["span"])
            .collect();
        let end = at + "\\clef ".len() + clef.chars().count();
        assert_eq!(spans, [&serde_json::json!([at, end])], "{clef}");
    }
}
