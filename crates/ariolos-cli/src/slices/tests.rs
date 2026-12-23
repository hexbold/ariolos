use super::*;

/// Two parts with a pickup, a repeat with alternatives in the assemblies, a drum bar, and text
/// with multibyte characters before and between the bars.
pub(crate) const ENSEMBLE: &str = r#"\version "2.26.0"
\language "english"

\header { title = "Café Überlied 夜" tagline = ##f }

% Form: A (bars 1-2, repeated) — B.

mel.0 = { e''4\p }
vc.0  = { r4 }
dr.0  = \drummode { hh4 }

mel.1 = { a''2( c'''4) } % é ü
vc.1  = { a,4 e4 a4 }
dr.1  = \drummode { bd4 hh4 sn4 }

mel.2 = { d'''2.^"dolce" }
vc.2  = { d2. }
dr.2  = \drummode { bd2. }

mel.3 = { << { b''2 gs''4 } \\ { d''2 e''4 } >> }
vc.3  = { e,2. }
dr.3  = \drummode { R2. }

melody = { \clef treble \key a \minor \time 3/4 \partial 4 \mel.0 | \repeat volta 2 { \mel.1 | \mel.2 | } \mel.3 | \bar "|." }
cello = { \clef bass \key a \minor \time 3/4 \partial 4 \vc.0 | \repeat volta 2 { \vc.1 | \vc.2 | } \vc.3 | \bar "|." }
drums = { \time 3/4 \partial 4 \dr.0 | \repeat volta 2 { \dr.1 | \dr.2 | } \dr.3 | \bar "|." }

\score {
  <<
    \new Staff \with { instrumentName = "Flöte" midiInstrument = "flute" } \melody
    \new Staff \with { instrumentName = "Cello" midiInstrument = "cello" } \cello
    \new DrumStaff \with { instrumentName = "Drums" } \drums
  >>
  \layout {}
  \midi {}
}
"#;

fn splice(source: &str, range: &Range<usize>, text: &str) -> String {
    format!("{}{text}{}", &source[..range.start], &source[range.end..])
}

#[test]
fn every_bar_of_every_stream_is_one_slice_in_source_order() {
    let found = slices(ENSEMBLE).unwrap();
    let names: Vec<String> = found
        .iter()
        .map(|s| format!("{}.{}", s.stream, s.label))
        .collect();
    let mut expected = Vec::new();
    for bar in 0..4 {
        for stream in ["mel", "vc", "dr"] {
            expected.push(format!("{stream}.{bar}"));
        }
    }
    assert_eq!(names, expected);
    assert_eq!(found[3].bar, 1);
    for pair in found.windows(2) {
        assert!(pair[0].bytes.end < pair[1].bytes.start, "{pair:?}");
    }
    for slice in &found {
        let text = &ENSEMBLE[slice.bytes.clone()];
        assert!(
            text.starts_with(&format!("{}.{} ", slice.stream, slice.label)),
            "{text}"
        );
        assert!(text.ends_with('}'), "{text}");
        let chars: String = ENSEMBLE
            .chars()
            .skip(slice.chars.start)
            .take(slice.chars.len())
            .collect();
        assert_eq!(chars, text, "code points and bytes name the same range");
    }
    assert_eq!(
        &ENSEMBLE[found[3].bytes.clone()],
        "mel.1 = { a''2( c'''4) }"
    );
    assert_eq!(
        &ENSEMBLE[found[2].bytes.clone()],
        "dr.0  = \\drummode { hh4 }"
    );
}

#[test]
fn each_slice_is_its_line_without_the_trailing_comment() {
    let found = slices(ENSEMBLE).unwrap();
    let lines: Vec<&str> = ENSEMBLE
        .lines()
        .filter(|line| line.contains(".") && line.contains(" = ") && !line.contains("\\header"))
        .filter(|line| line.split(' ').next().is_some_and(|w| w.contains('.')))
        .map(|line| line.split(" %").next().unwrap().trim_end())
        .collect();
    let texts: Vec<&str> = found.iter().map(|s| &ENSEMBLE[s.bytes.clone()]).collect();
    assert_eq!(texts, lines);
}

#[test]
fn writing_a_slice_back_changes_nothing_and_new_music_changes_only_its_bar() {
    let found = slices(ENSEMBLE).unwrap();
    for slice in &found {
        let same = splice(ENSEMBLE, &slice.bytes, &ENSEMBLE[slice.bytes.clone()]);
        assert_eq!(same, ENSEMBLE);
    }
    let before = parse_detailed(ENSEMBLE).unwrap().score;
    let target = found
        .iter()
        .find(|s| s.stream == "vc" && s.bar == 2)
        .unwrap();
    let changed = splice(ENSEMBLE, &target.bytes, "vc.2 = { f2. }");
    let after = parse_detailed(&changed).unwrap().score;
    assert_eq!(before.measures.len(), after.measures.len());
    for (old, new) in before.measures.iter().zip(&after.measures) {
        for (stream, bar) in &old.bars {
            let same = new.bars.get(stream) == Some(bar);
            assert_eq!(
                same,
                !(old.label == "2" && stream == "vc"),
                "{stream}.{}",
                old.label
            );
        }
    }
    let again = slices(&changed).unwrap();
    assert_eq!(again.len(), found.len());
    assert_eq!(&changed[again[7].bytes.clone()], "vc.2 = { f2. }");
}

#[test]
fn joined_slices_give_each_stream_s_bar_variables() {
    let found = slices(ENSEMBLE).unwrap();
    for stream in ["mel", "vc", "dr"] {
        let joined: Vec<&str> = found
            .iter()
            .filter(|s| s.stream == stream)
            .map(|s| &ENSEMBLE[s.bytes.clone()])
            .collect();
        let bars = ENSEMBLE.matches(&format!("\n{stream}.")).count();
        assert_eq!(joined.len(), bars, "{stream}");
        // The head and only the stream's bar variables still read as its bars, in order.
        let text = format!(
            "\\version \"2.26.0\"\n\\language \"english\"\n{}\n",
            joined.join("\n")
        );
        let parsed = parse_detailed(&text).unwrap_or_else(|e| panic!("{stream}: {e}"));
        let labels: Vec<&str> = (parsed.score.measures.iter())
            .map(|m| m.label.as_str())
            .collect();
        assert_eq!(labels, ["0", "1", "2", "3"], "{stream}");
    }
}

const PLAIN: &str = "\\version \"2.26.0\"\n\\language \"english\"\nmelody = { c'4 d'4 e'4 f'4 }\n\\score { \\new Staff \\melody \\layout {} }\n";

#[test]
fn sources_without_slices_say_why() {
    assert_eq!(slices(PLAIN), Err(NotSliceable::NoBars));
    let twice = ENSEMBLE.replace("vc.2  = { d2. }", "vc.2  = { d2. }\nvc.2 = { d2. }");
    assert_eq!(slices(&twice), Err(NotSliceable::Parse));
    let label = ENSEMBLE.replace("mel.3", "mel.03");
    assert_eq!(slices(&label), Err(NotSliceable::Label));
    let quoted = ENSEMBLE.replace("vc.1  = {", "\"vc.1\" = {");
    assert_eq!(slices(&quoted), Err(NotSliceable::Unmatched));
    let unclosed = ENSEMBLE.replace("mel.3 = { << { b''2", "mel.3 = { << { b''2 {");
    assert!(slices(&unclosed).is_err());
    assert_eq!(
        slices("\\version \"2.26.0\"\n\\language \"deutsch\"\na.1 = { c'4 }\n"),
        Err(NotSliceable::Parse)
    );
    assert_eq!(slices(""), Err(NotSliceable::NoBars));
}

#[test]
fn bar_numbers_are_plain_decimals_up_to_the_cap() {
    assert_eq!(bar_number("0"), Some(0));
    assert_eq!(bar_number("12"), Some(12));
    assert_eq!(bar_number("100000"), Some(MAX_BAR));
    for bad in ["01", "100001", "1a", "", "-1", "１"] {
        assert_eq!(bar_number(bad), None, "{bad}");
    }
    assert_eq!(bar_name("upper.12"), Some(("upper", "12")));
    for bad in ["upper", ".1", "up1.2", "a.b.c", "a."] {
        assert_eq!(bar_name(bad), None, "{bad}");
    }
}
