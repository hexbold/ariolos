//! Musical form in the MusicXML: `\repeat segno` as segno, coda and D.C./D.S. marks with
//! their `<sound>` jumps (not as volta repeats), `\fine`, `\jump` and `\textEndMark` at the
//! end of their measure, percent repeats as measure and beat repeat signs, repeat ties.

use ariolos_musicxml::export_source;

fn xml(music: &str) -> String {
    let source = format!(
        "\\version \"2.24.0\"\n\\language \"english\"\n\\score {{ \\new Staff {music} \\layout {{}} }}\n"
    );
    let out = export_source(&source).unwrap_or_else(|e| panic!("{e}"));
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    v["musicxml"].as_str().unwrap().to_string()
}

/// The text of measure `n` (1-based, in written order).
fn measure(xml: &str, n: usize) -> &str {
    let start = xml
        .match_indices("<measure ")
        .nth(n - 1)
        .expect("measure")
        .0;
    let end = xml[start..].find("</measure>").expect("end") + start;
    &xml[start..end]
}

#[test]
fn dal_segno_al_coda_marks_and_jumps() {
    let x = xml(
        "{ c'1 | \\repeat segno 2 { d'1 | \\alternative { \\volta 1 { e'1 | } \
         \\volta 2 \\volta #'() { \\section \\sectionLabel \"Coda\" } } } f'1 | \\fine }",
    );
    assert!(!x.contains("<repeat "), "no repeat barlines");
    assert!(!x.contains("<ending "), "no volta brackets");
    assert_eq!(x.matches("<segno/>").count(), 1);
    assert_eq!(
        x.matches("<coda/>").count(),
        1,
        "the empty final alternative has no sign"
    );
    let m2 = measure(&x, 2);
    assert!(m2.find("<segno/>").unwrap() < m2.find("<note").unwrap());
    assert!(m2.contains("<sound segno=\"segno1\"/>"));
    let m3 = measure(&x, 3);
    assert!(m3.find("<coda/>").unwrap() < m3.find("<note").unwrap());
    assert!(m3.contains("<sound tocoda=\"coda1\"/>"));
    let ds = m3.find("<words>D.S. al Coda</words>").expect("instruction");
    assert!(
        ds > m3.rfind("</note>").unwrap(),
        "at the end of the to-coda bar"
    );
    assert!(m3.contains("<sound dalsegno=\"segno1\"/>"));
    assert!(m3.contains("<bar-style>light-light</bar-style>"));
    assert!(measure(&x, 4).contains("<sound coda=\"coda1\"/>"));
    // \fine at the written end: only the final bar line.
    assert!(!x.contains(">Fine<") && !x.contains("fine="));
}

#[test]
fn da_capo_al_fine_with_volta_music_in_the_body() {
    let x = xml(
        "{ \\time 3/4 \\repeat segno 2 { c'2. | d'2. | \\volta 2 \\fine \
         \\volta 1 { e'2. | f'2. | } } }",
    );
    assert!(!x.contains("<repeat ") && !x.contains("<segno/>"));
    let m2 = measure(&x, 2);
    let fine = m2.find("<words>Fine</words>").expect("Fine");
    assert!(fine > m2.rfind("</note>").unwrap());
    assert!(m2.contains("<sound fine=\"yes\"/>"));
    assert!(m2.contains("<bar-style>light-heavy</bar-style>"));
    let m4 = measure(&x, 4);
    assert!(m4.contains("<words>D.C. al Fine</words>"));
    assert!(m4.contains("<sound dacapo=\"yes\"/>"));
}

#[test]
fn segno_repeated_three_times_returns_twice() {
    let x = xml("{ c'1 | \\repeat segno 3 { d'1 | } e'1 }");
    let m2 = measure(&x, 2);
    assert!(m2.contains("<words>D.S. 2 V.</words>"));
    assert!(m2.contains("<sound dalsegno=\"segno1\" time-only=\"1, 2\"/>"));
}

#[test]
fn segno_alternatives_of_three_passes() {
    let x = xml("{ \\repeat segno 3 { c'1 | \\alternative { { d'1 | } { e'1 | } } } }");
    let m2 = measure(&x, 2);
    assert!(m2.contains("<sound tocoda=\"coda1\" time-only=\"3\"/>"));
    assert!(m2.contains("<words>D.C. 2 V. al Coda</words>"));
    assert!(m2.contains("<sound dacapo=\"yes\" time-only=\"1, 2\"/>"));
    let m3 = measure(&x, 3);
    assert!(
        m3.contains("<coda/>"),
        "a final alternative with music keeps its sign"
    );
    assert!(m3.contains("<sound coda=\"coda1\"/>"));
}

#[test]
fn segno_alternatives_out_of_order_keep_their_brackets() {
    let x = xml(
        "{ \\repeat segno 4 { c'1 | \\alternative { \\volta 1,3 { d'1 | } \
         \\volta 2,4 { e'1 | } } } }",
    );
    assert!(x.contains("<ending number=\"1, 3\" type=\"start\">"));
    assert!(!x.contains("<repeat "), "still no repeat barlines");
    assert!(!x.contains("<coda/>"));
}

#[test]
fn a_last_alternative_that_returns_has_its_repeat_sign() {
    // Three passes: 1 and 3 take the first ending, 2 the second, which returns (LilyPond
    // prints :|. after both endings).
    let x = xml(
        "{ c'1 | \\repeat volta 3 { d'1 | \\alternative { \\volta 1,3 { e'1 | } \\volta 2 { f'1 | } } } g'1 }",
    );
    for m in [3, 4] {
        let bar = measure(&x, m);
        assert!(
            bar.contains("<repeat direction=\"backward\" times=\"3\"/>"),
            "{bar}"
        );
        assert!(bar.contains("type=\"stop\"/>"), "{bar}");
    }
    assert!(!measure(&x, 5).contains("<repeat "));
    // The usual last ending plays on the last pass only: no repeat sign, no end hook.
    let x = xml("{ \\repeat volta 3 { d'1 | \\alternative { { e'1 | } { f'1 | } } } g'1 }");
    let last = measure(&x, 3);
    assert!(!last.contains("<repeat "), "{last}");
    assert!(
        last.contains("<ending number=\"3\" type=\"discontinue\"/>"),
        "{last}"
    );
}

#[test]
fn text_instructions_sit_at_the_end_of_their_measure() {
    let x = xml("{ c'1 | d'1 | \\textEndMark \"Fine\" e'1 | \\jump \"D.C. al Fine\" f'1 | }");
    let m2 = measure(&x, 2);
    assert!(m2.find("<words>Fine</words>").unwrap() > m2.rfind("</note>").unwrap());
    let m3 = measure(&x, 3);
    assert!(!m3.contains("<words>Fine</words>"));
    assert!(m3.find("<words>D.C. al Fine</words>").unwrap() > m3.rfind("</note>").unwrap());
    // A text naming a da capo is played as one; "Fine" as text is no playback mark.
    assert!(m3.contains("<sound dacapo=\"yes\"/>"));
    assert!(!x.contains("fine="));
}

#[test]
fn fine_before_a_da_capo_text_is_printed_and_played() {
    let x = xml("{ c'1 | \\fine d'1 | \\jump \"Menuetto D.C. al Fine\" }");
    let m1 = measure(&x, 1);
    assert!(m1.contains("<words>Fine</words>"));
    assert!(m1.contains("<sound fine=\"yes\"/>"));
    assert!(measure(&x, 2).contains("<sound dacapo=\"yes\"/>"));
}

#[test]
fn percent_repeats_print_measure_and_beat_repeat_signs() {
    let x = xml(
        "{ \\repeat percent 3 { c'4 d' e' f' | } \\repeat percent 2 { g'2 a' | b'1 | } \
         \\repeat percent 4 { c''8 d'' } | c''1 }",
    );
    // The music stays written out.
    assert_eq!(x.matches("<note").count(), 12 + 6 + 8 + 1);
    let start1 = "<measure-repeat type=\"start\">1</measure-repeat>";
    assert!(measure(&x, 2).contains(start1));
    assert!(measure(&x, 4).contains("<measure-repeat type=\"stop\"/>"));
    assert!(measure(&x, 6).contains("<measure-repeat type=\"start\">2</measure-repeat>"));
    assert!(measure(&x, 8).contains("<measure-repeat type=\"stop\"/>"));
    let m8 = measure(&x, 8);
    let beat = m8
        .find("<beat-repeat type=\"start\"/>")
        .expect("beat repeat");
    assert_eq!(
        m8[..beat].matches("<note").count(),
        2,
        "after the written first beat"
    );
    assert!(m8.find("<beat-repeat type=\"stop\"/>").unwrap() > m8.rfind("</note>").unwrap());
    assert!(!measure(&x, 9).contains("repeat"));
}

#[test]
fn percent_repeats_of_sixteenths_and_mixed_values() {
    let x =
        xml("{ \\repeat percent 4 { c'16 d' e' f' } | \\repeat percent 2 { c'8. d'16 e'4 } | }");
    assert!(measure(&x, 1).contains("<beat-repeat type=\"start\" slashes=\"2\"/>"));
    assert!(measure(&x, 2).contains("<beat-repeat type=\"start\" use-dots=\"yes\"/>"));
}

#[test]
fn repeat_tie_stops_without_a_start() {
    let x = xml(
        "{ \\repeat volta 2 { c'2 fs'2~ | } \\alternative { { fs'2 r2 | } \
         { fs'2\\repeatTie e'2 | } } }",
    );
    let m3 = measure(&x, 3);
    let first = &m3[m3.find("<note").unwrap()..m3.find("</note>").unwrap()];
    assert!(first.contains("<tie type=\"stop\"/>"));
    assert!(first.contains("<tied type=\"start\" number=\"2\"/>"));
    assert!(first.contains("<tied type=\"stop\" number=\"2\"/>"));
    assert!(!first.contains("<tie type=\"start\""));
    // LilyPond prints the accidental of a repeat-tied note.
    assert!(first.contains("<accidental>sharp</accidental>"));
}

#[test]
fn segno_mark_at_the_start_forces_a_dal_segno() {
    let x = xml("{ \\repeat segno 2 { \\volta #'() { \\segnoMark \\default } c'1 | } d'1 }");
    assert_eq!(x.matches("<segno/>").count(), 1, "the written mark only");
    let m1 = measure(&x, 1);
    assert!(m1.contains("<sound segno=\"segno1\"/>"));
    assert!(m1.contains("<words>D.S.</words>"));
    assert!(m1.contains("<sound dalsegno=\"segno1\"/>"));
}

#[test]
fn segno_mark_in_a_global_line_forces_a_dal_segno() {
    // The \global line has no notes; it is walked after the music beside it.
    let x = xml("<< { \\segnoMark \\default s1*2 } { \\repeat segno 2 { c'1 | d'1 | } e'1 } >>");
    assert_eq!(x.matches("<segno/>").count(), 1);
    let m1 = measure(&x, 1);
    let segno = m1.find("<segno/>").unwrap();
    let sound = m1.find("<sound segno=\"segno1\"/>").expect("segno sound");
    assert!(
        sound > segno && m1[segno..sound].find("</direction>").is_none(),
        "one direction"
    );
    let m2 = measure(&x, 2);
    assert!(m2.contains("<words>D.S.</words>"));
    assert!(m2.contains("<sound dalsegno=\"segno1\"/>"));
    assert!(!x.contains("dacapo"));
}

#[test]
fn written_coda_marks_are_not_doubled() {
    let x = xml(
        "{ c'1 | \\repeat segno 2 { d'1 | \\alternative { \\volta 1 { \\codaMark 1 e'1 | } \
         \\volta 2 { \\codaMark 2 f'1 | } } } g'1 }",
    );
    assert_eq!(x.matches("<coda/>").count(), 2);
    let m3 = measure(&x, 3);
    assert_eq!(m3.matches("<coda/>").count(), 1);
    assert!(m3.contains("<sound tocoda=\"coda1\"/>"));
    let m4 = measure(&x, 4);
    assert_eq!(m4.matches("<coda/>").count(), 1);
    assert!(m4.contains("<sound coda=\"coda1\"/>"));
}

#[test]
fn coda_jumps_of_three_alternatives_count_their_passes() {
    let x = xml(
        "{ c'1 | \\repeat segno 4 { d'1 | \\alternative { \\volta 1 { e'1 | } \
         \\volta 2,3 { f'1 | } \\volta 4 { g'1 | } } } a'1 }",
    );
    // Alternative 1 is reached on every pass and jumps from the second on.
    assert!(measure(&x, 3).contains("<sound tocoda=\"coda1-1\" time-only=\"2, 3, 4\"/>"));
    // Alternative 2 is reached from pass 2 on and jumps on pass 4, its third time.
    let m4 = measure(&x, 4);
    assert!(m4.contains("<sound coda=\"coda1-1\" tocoda=\"coda1-2\" time-only=\"3\"/>"));
    assert!(m4.contains("<sound dalsegno=\"segno1\" time-only=\"1, 2\"/>"));
    assert!(measure(&x, 5).contains("<sound coda=\"coda1-2\"/>"));
}

#[test]
fn unfold_repeats_right_after_the_context() {
    // `\new Staff \unfoldRepeats { .. }`: the function and its music belong to the staff.
    let x = xml("\\unfoldRepeats { \\repeat volta 2 { c'1 | } d'1 }");
    assert!(!x.contains("<repeat "));
    assert_eq!(x.matches("<measure ").count(), 3);
    assert_eq!(x.matches("<part ").count(), 1);
    let source = "\\version \"2.24.0\"\n\\language \"english\"\n\\score { << \
        \\new Staff \\unfoldRepeats { \\repeat volta 2 { c'1 | } } \
        \\new Staff \\transpose c d { e'1 | f'1 | } >> \\layout {} }\n";
    let out = ariolos_musicxml::export_source(source).unwrap();
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    let x = v["musicxml"].as_str().unwrap();
    assert_eq!(x.matches("<part ").count(), 2);
    assert_eq!(x.matches("<measure ").count(), 4, "two measures per part");
    assert!(!x.contains("<repeat "));
    // The second staff is transposed up a whole tone: F sharp, G.
    let second = &x[x.match_indices("<part ").nth(1).unwrap().0..];
    let steps: Vec<&str> = second
        .match_indices("<step>")
        .map(|(i, _)| &second[i + 6..i + 7])
        .collect();
    assert_eq!(steps, ["F", "G"]);
    assert!(second.contains("<alter>1</alter>"));
}

/// The repeat signs and endings of each measure of a strict engraver fixture
/// (`crates/ariolos-engrave/tests/fixtures/m8/<name>.ly`), in the order the MusicXML writes
/// them: `F` a forward repeat, `B` a backward one (`B3` with `times="3"`), `[n` an ending's
/// start with its numbers, `n]` its stop, `n)` its discontinue (no closing hook).
fn repeat_signs(name: &str) -> Vec<String> {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../ariolos-engrave/tests/fixtures/m8")
        .join(format!("{name}.ly"));
    let out = ariolos_musicxml::export_source(&std::fs::read_to_string(path).unwrap())
        .unwrap_or_else(|e| panic!("{name}: {e}"));
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    let x = v["musicxml"].as_str().unwrap().to_string();
    let attr = |tag: &str, a: &str| {
        tag.split(&format!("{a}=\""))
            .nth(1)
            .and_then(|r| r.split('"').next())
            .unwrap_or("")
            .to_string()
    };
    let n = x.matches("<measure ").count();
    (1..=n)
        .map(|k| {
            let m = measure(&x, k);
            let mut out = Vec::new();
            for (i, _) in m.match_indices('<') {
                let tag = &m[i..i + m[i..].find('>').unwrap() + 1];
                if tag.starts_with("<repeat ") {
                    let times = attr(tag, "times");
                    out.push(match attr(tag, "direction").as_str() {
                        "forward" => "F".to_string(),
                        _ => format!("B{times}"),
                    });
                } else if tag.starts_with("<ending ") {
                    let num = attr(tag, "number").replace(", ", ",");
                    out.push(match attr(tag, "type").as_str() {
                        "start" => format!("[{num}"),
                        "stop" => format!("{num}]"),
                        _ => format!("{num})"),
                    });
                }
            }
            out.join(" ")
        })
        .collect()
}

/// Repeats: the MusicXML shows what the Ariolos engraver prints (and the MIDI plays,
/// `crates/ariolos-midi/tests/form.rs`): a lone ending closes with its hook and the repeat
/// sign and numbers every pass; a count of three or more is the backward repeat's `times`; a
/// repeat with endings in another's repeated music has its endings before the outer ones,
/// never overlapping them (one ending per bar line).
#[test]
fn strict_repeats_export_their_signs_endings_and_counts() {
    let cases: [(&str, &[&str]); 6] = [
        (
            "repeat-one-ending",
            &["F", "[1,2 1,2] B", "", "F", "[1,2,3 1,2,3] B3", ""],
        ),
        ("repeat-count-text", &["F", "B3", "F B4", "F", "B", ""]),
        (
            "repeat-volta4-two-endings",
            &["F", "", "[1,2,3 1,2,3] B4", "[4 4)"],
        ),
        (
            "repeat-count-in-ending",
            &["F", "[1 F B3", "1] B", "[2 2)", ""],
        ),
        (
            "repeat-nested-endings",
            &["", "F", "F", "[1 1] B", "[2 2)", "[1 1] B", "[2 2)"],
        ),
        (
            "repeat-nested-endings-deep",
            &[
                "F", "F", "F", "[1 1] B", "[2 2)", "[1 1] B", "[2 2)", "[1 1] B", "[2 2)",
            ],
        ),
    ];
    for (name, want) in cases {
        assert_eq!(repeat_signs(name), want, "{name}");
    }
}
