//! Bar marks in the MusicXML, as the Ariolos engraver prints them: `\textMark` and
//! `\segnoMark` at the start of the measure after them, `\textEndMark`, `\jump`, `\fine` and
//! `\codaMark` at the end of the measure before them; `\jump` and `\fine` below the staff, the
//! others above; a second segno or coda as two signs; `\fine` on the last bar as its final bar
//! line alone. The strict form: the marks stand between bar references in an assembly.

use std::path::PathBuf;

use ariolos_musicxml::export_source;

/// A strict piece of four bars whose assembly is `asm`.
fn strict(asm: &str) -> String {
    format!(
        "\\version \"2.26.0\"\n\\language \"english\"\n\\header {{ title = \"t\" tagline = ##f }}\n\
         mel.1 = {{ c''4 d''4 e''4 f''4 }}\nmel.2 = {{ g''1 }}\nmel.3 = {{ e''1 }}\nmel.4 = {{ c''1 }}\n\
         mel = {{\n  \\clef treble \\key c \\major \\time 4/4\n  {asm}\n}}\n\
         \\score {{\n  \\new Staff \\with {{ midiInstrument = \"violin\" }} \\mel\n  \\layout {{}}\n  \\midi {{}}\n}}\n"
    )
}

fn xml(source: &str) -> String {
    let out = export_source(source).unwrap_or_else(|e| panic!("{e}"));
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

/// The `<direction>` of measure text `m` that holds `inner`.
fn direction<'x>(m: &'x str, inner: &str) -> &'x str {
    let at = m.find(inner).unwrap_or_else(|| panic!("no {inner} in {m}"));
    let start = m[..at].rfind("<direction ").expect("direction");
    let end = m[at..].find("</direction>").expect("end") + at;
    &m[start..end]
}

fn before_notes(m: &str, inner: &str) -> bool {
    m.find(inner).unwrap() < m.find("<note>").unwrap()
}

fn after_notes(m: &str, inner: &str) -> bool {
    m.find(inner).unwrap() > m.rfind("</note>").unwrap()
}

#[test]
fn every_bar_mark_fixture_exports() {
    let dir =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../ariolos-engrave/tests/fixtures/m8");
    let words = [
        "\\textMark",
        "\\textEndMark",
        "\\jump",
        "\\fine",
        "\\segnoMark",
        "\\codaMark",
    ];
    let mut n = 0;
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        let src = std::fs::read_to_string(&path).unwrap();
        if path.extension().is_some_and(|e| e == "ly") && words.iter().any(|w| src.contains(w)) {
            export_source(&src).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            n += 1;
        }
    }
    assert!(n >= 20, "{n} fixtures");
}

#[test]
fn text_marks_stand_above_at_their_bar_line() {
    let x = xml(&strict(
        "\\mel.1 | \\textMark \"Solo\" \\mel.2 | \\mel.3 | \\textEndMark \"to Coda\" \\mel.4 | \\bar \"|.\"",
    ));
    let m2 = measure(&x, 2);
    assert!(direction(m2, "<words>Solo</words>").contains("placement=\"above\""));
    assert!(before_notes(m2, "<words>Solo</words>"));
    let m3 = measure(&x, 3);
    assert!(direction(m3, "<words>to Coda</words>").contains("placement=\"above\""));
    assert!(after_notes(m3, "<words>to Coda</words>"));
}

#[test]
fn jump_and_fine_stand_below_at_the_end_of_their_bar() {
    let x = xml(&strict(
        "\\mel.1 | \\mel.2 | \\fine \\mel.3 | \\mel.4 | \\jump \"D.C. al Fine\" \\bar \"|.\"",
    ));
    let m2 = measure(&x, 2);
    let fine = direction(m2, "<words>Fine</words>");
    assert!(fine.contains("placement=\"below\""), "{fine}");
    assert!(after_notes(m2, "<words>Fine</words>"));
    // `\fine` turns the bar line into the final one.
    assert!(m2.contains("<bar-style>light-heavy</bar-style>"));
    let m4 = measure(&x, 4);
    let jump = direction(m4, "<words>D.C. al Fine</words>");
    assert!(jump.contains("placement=\"below\""), "{jump}");
    assert!(after_notes(m4, "<words>D.C. al Fine</words>"));
}

#[test]
fn fine_on_the_last_bar_is_its_final_bar_line_alone() {
    let x = xml(&strict("\\mel.1 | \\mel.2 | \\mel.3 | \\mel.4 | \\fine"));
    assert!(!x.contains("<words>Fine</words>"));
    assert!(measure(&x, 4).contains("<bar-style>light-heavy</bar-style>"));
}

#[test]
fn the_second_segno_is_two_signs_at_the_start_of_its_bar() {
    let x = xml(&strict(
        "\\mel.1 | \\segnoMark \\default \\mel.2 | \\mel.3 | \\segnoMark \\default \\mel.4 | \\bar \"|.\"",
    ));
    let m2 = measure(&x, 2);
    assert_eq!(m2.matches("<segno/>").count(), 1);
    assert!(direction(m2, "<segno/>").contains("placement=\"above\""));
    assert!(before_notes(m2, "<segno/>"));
    let m4 = measure(&x, 4);
    assert_eq!(direction(m4, "<segno/>").matches("<segno/>").count(), 2);
    assert!(before_notes(m4, "<segno/>"));
}

#[test]
fn coda_signs_stand_at_the_end_of_the_bar_before_them_numbered_on() {
    let x = xml(&strict(
        "\\mel.1 | \\codaMark 1 \\mel.2 | \\mel.3 | \\codaMark \\default \\mel.4 | \\bar \"|.\"",
    ));
    let m1 = measure(&x, 1);
    assert_eq!(m1.matches("<coda/>").count(), 1);
    assert!(after_notes(m1, "<coda/>"));
    assert!(!measure(&x, 2).contains("<coda/>"));
    let m3 = measure(&x, 3);
    assert_eq!(direction(m3, "<coda/>").matches("<coda/>").count(), 2);
    assert!(after_notes(m3, "<coda/>"));
    assert!(!measure(&x, 4).contains("<coda/>"));
}

/// A `\textMark` is printed only: a form direction of the part, with no staff and
/// no sound, written once in a part whose streams both write it (a piano's upper and lower
/// staff), as the other bar marks.
#[test]
fn a_text_mark_is_one_score_direction_per_part() {
    let piano = "\\version \"2.26.0\"\n\\language \"english\"\n\\header { title = \"t\" tagline = ##f }\n\
         upper.1 = { c''1 }\nlower.1 = { c1 }\nupper.2 = { d''1 }\nlower.2 = { d1 }\n\
         upper = {\n  \\clef treble \\key c \\major \\time 4/4\n  \\upper.1 | \\textMark \"Trio\" \\upper.2 | \\bar \"|.\"\n}\n\
         lower = {\n  \\clef bass \\key c \\major \\time 4/4\n  \\lower.1 | \\textMark \"Trio\" \\lower.2 | \\bar \"|.\"\n}\n\
         \\score {\n  \\new PianoStaff \\with { midiInstrument = \"acoustic grand\" } <<\n    \\new Staff \\upper\n    \\new Staff \\lower\n  >>\n  \\layout {}\n  \\midi {}\n}\n";
    let x = xml(piano);
    assert_eq!(x.matches("<words>Trio</words>").count(), 1, "{x}");
    let d = direction(measure(&x, 2), "<words>Trio</words>");
    assert!(!d.contains("<staff>") && !d.contains("<sound"), "{d}");
}

/// A bar line of MusicXML holds one ending, each stopping before the next starts: endings
/// inside an ending (the gate's `alternative:nested`) are refused, not written unbalanced.
#[test]
fn endings_inside_an_ending_are_refused() {
    let src = strict(
        "\\repeat volta 2 { \\mel.1 | } \\alternative { { \\repeat volta 2 { \\mel.2 | } \\alternative { { \\mel.3 | } { \\mel.4 | } } } { \\mel.4 | } } \\bar \"|.\"",
    );
    let err = export_source(&src).expect_err("refused");
    assert!(
        err.to_string().contains("endings inside an ending"),
        "{err}"
    );
}
