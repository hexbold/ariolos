//! `\change Staff`: the rules of the strict check, and the import of LilyPond files that use it.

use ariolos_lyimport::{import_ly, strict, Options};

const UPPER: &str = r#"\change Staff = "upper""#;
const LOWER: &str = r#"\change Staff = "lower""#;

/// Two bars of piano; `<lower>` and `<upper>` in a bar stand for the changes.
fn piano(upper: [&str; 2], lower: [&str; 2]) -> String {
    let bar = |s: &str| s.replace("<lower>", LOWER).replace("<upper>", UPPER);
    format!(
        r#"\version "2.26.0"
\language "english"

\header {{ title = "Staves" tagline = ##f }}

upper.1 = {{ {} }}
lower.1 = {{ {} }}

upper.2 = {{ {} }}
lower.2 = {{ {} }}

upper = {{
  \clef treble \key c \major \time 4/4
  \upper.1 | \upper.2 | \bar "|."
}}
lower = {{
  \clef bass \key c \major \time 4/4
  \lower.1 | \lower.2 | \bar "|."
}}

\score {{
  \new PianoStaff \with {{ midiInstrument = "acoustic grand" }} <<
    \new Staff = "upper" \upper
    \new Staff = "lower" \lower
  >>
  \layout {{}}
  \midi {{}}
}}
"#,
        bar(upper[0]),
        bar(lower[0]),
        bar(upper[1]),
        bar(lower[1])
    )
}

fn first(bar: &str) -> String {
    piano([bar, "c''1"], ["c1", "c1"])
}

/// Code and `what` of the errors.
fn errors(text: &str) -> Vec<(String, Option<String>)> {
    let verdict = strict::check_source(text).unwrap();
    let mut out: Vec<_> = verdict
        .errors
        .into_iter()
        .map(|i| (i.code, i.what))
        .collect();
    out.sort();
    out
}

const ACCEPTED: &[&str] = &[
    "c''8 g'8 <lower> e8 c8 <upper> c''2",
    "<lower> c4 e4 <upper> c''2",
    "c''2( <lower> c2) <upper>",
    r"\tuplet 3/2 { c''8 <lower> g8 <upper> e''8 } r4 <lower> r4 g4 <upper>",
    r"\acciaccatura { d''8 } <lower> g2 <upper> \grace { d''16 } c''2",
    r"\grace { d''16 } <lower> \grace { d'16 } g2 <upper> c''2",
    r"<< { c''4 <lower> g4 c4 e4 } \\ { e'2 e'2 } >>",
    r"<< { c''4 <lower> g4 } \\ { e'2 } >> << { c''2 } \\ { e'2 } >>",
    r"<lower> << { g4 <upper> c''4 } \\ { c2 } >> e2 <upper>",
    r"c''4\p\< <lower> c4 g4\f <upper> c''4",
    r"c''4\glissando <lower> c4 g2 <upper>",
    r"c''2 <upper> c''2 <upper>",
    r"c''2 \clef bass c'4 <lower> c4 <upper>",
];

#[test]
fn every_valid_form_is_accepted() {
    for bar in ACCEPTED {
        let text = first(bar);
        assert_eq!(errors(&text), [], "{bar}");
        assert!(strict::check_source(&text).unwrap().engravable, "{bar}");
    }
    // Over the bar line: a slur and a tie, each bar with its own changes.
    let over = ["c''2 <lower> g2( <upper>", "<lower> f2) g2~ <upper>"];
    assert_eq!(errors(&piano(over, ["c1", "c1"])).len(), 1); // the last tie is open
    let over = ["c''2 <lower> g2~ <upper>", "<lower> g2( f2) <upper>"];
    assert_eq!(errors(&piano(over, ["c1", "c1"])), []);
    // The stream of the lower staff goes up.
    let up = piano(["c''1", "c''1"], ["c2 <upper> c'2 <lower>", "c1"]);
    assert_eq!(errors(&up), []);
}

#[test]
fn what_the_form_leaves_out_is_refused_with_its_own_message() {
    let change = |what: &str| ("staff.change".to_string(), Some(what.to_string()));
    let own = ("staff.change".to_string(), None);
    for (bar, expected) in [
        // The bar ends on the other staff.
        ("c''2 <lower> c2", own.clone()),
        (r#"c''2 \change Staff = "left" c'2"#, own.clone()),
        (
            r#"c''2 \change Voice = "lower" c'2"#,
            change("change:staves"),
        ),
        (
            r"c''2 \grace { d''16 <lower> g16 } c4 <upper> c''4",
            change("change:group"),
        ),
        (
            r"\repeat tremolo 8 { c''32 <lower> c32 } <upper> c''2",
            change("change:group"),
        ),
        (
            r"c''2 <lower> \clef treble c'2 <upper>",
            change("change:clef"),
        ),
        (
            r"c''2 <lower> \ottava #1 c'2 <upper>",
            change("change:clef"),
        ),
        (r"<lower> R1 <upper>", change("change:rest")),
        (
            "c'2~ <lower> c'2 <upper>",
            ("music.tie".into(), Some("tie:staff".into())),
        ),
        (
            r"c''2\startTrillSpan <lower> c2\stopTrillSpan <upper>",
            ("music.spanner".into(), Some("trill:staff".into())),
        ),
        (
            r"c''2\sustainOn <lower> c2\sustainOff <upper>",
            ("music.spanner".into(), Some("pedal:close".into())),
        ),
    ] {
        assert_eq!(errors(&first(bar)), [expected], "{bar}");
    }
}

#[test]
fn only_a_stream_of_a_named_pair_of_keyboard_staves_changes_staff() {
    let text = first("c''2 <lower> c2 <upper>");
    let staves = [(
        "staff.change".to_string(),
        Some("change:staves".to_string()),
    )];
    let refused = |text: &str| assert_eq!(errors(text), staves, "{text}");
    refused(&text.replace(r#"\new Staff = "lower" \lower"#, r"\new Staff \lower"));
    refused(&text.replace(
        r#"\new Staff = "upper" \upper"#,
        r#"\new Staff = "lower" \upper"#,
    ));
    let sung = text
        .replace(
            r#""upper" \upper"#,
            r#""upper" { \new Voice = "tune" \upper } \new Lyrics \lyricsto "tune" \verse"#,
        )
        .replace(
            "upper = {",
            "verse = \\lyricmode { one two three }\n\nupper = {",
        );
    refused(&sung);
}

#[test]
fn spacers_under_a_visitor_give_no_warning() {
    let warned = |upper: &str| {
        let text = piano([upper, "c''1"], ["s1", "c1"]);
        let verdict = strict::check_source(&text).unwrap();
        verdict.warnings.iter().any(|i| i.code == "bar.rest")
    };
    assert!(warned("c''1"));
    assert!(!warned("c''2 <lower> c2 <upper>"));
}

#[test]
fn messages_name_the_staves_and_the_repair() {
    let message = |bar: &str| {
        let verdict = strict::check_source(&first(bar)).unwrap();
        ariolos_lyimport::report::message(&verdict.errors[0]).unwrap()
    };
    let text = message("c''2 <lower> c2");
    assert!(
        text.contains(r#"Write \change Staff = "upper" as the last item"#),
        "{text}"
    );
    let text = message(r#"c''2 \change Staff = "left" c'2"#);
    assert!(
        text.contains(r#""left" is not a staff"#) && text.contains(LOWER),
        "{text}"
    );
}

/// Imports `text` (two pianos of LilyPond notation).
fn imported(text: &str) -> (String, Vec<String>) {
    let done = import_ly(text, &Options::default())
        .unwrap_or_else(|e| panic!("{e:?}\n{text}"));
    let codes = done.report.iter().map(|e| e.code.to_string()).collect();
    // The meaning check compared the staves of all notes; the result imports to itself.
    let again = import_ly(&done.text, &Options::default()).unwrap();
    assert_eq!(again.text, done.text);
    assert!(again.report.is_empty(), "{:?}", again.report);
    (done.text, codes)
}

fn bars<'t>(text: &'t str, stream: &str) -> Vec<&'t str> {
    let head = format!("{stream}.");
    text.lines()
        .filter(|l| l.starts_with(&head))
        .map(|l| l.split_once('{').unwrap().1.trim_end_matches('}').trim())
        .collect()
}

#[test]
fn a_change_that_holds_over_bar_lines_is_written_in_every_bar() {
    let (text, codes) = imported(
        r#"\version "2.26.0"
\language "english"
\score {
  \new PianoStaff <<
    \new Staff = "up" \relative c'' { c4 b \change Staff = "down" g, e | c1 | d2( e2 \change Staff = "up" | c''1) }
    \new Staff = "down" { \clef bass R1 | R1 | s1 | c1 }
  >>
}
"#,
    );
    let upper: Vec<Vec<&str>> = bars(&text, "up")
        .iter()
        .map(|b| b.split_whitespace().collect())
        .collect();
    let one = |s: &str| s.split_whitespace().map(str::to_string).collect::<Vec<_>>();
    let expected = [
        r#"c''4 b'4 \change Staff = "down" g4 e4 \change Staff = "up""#,
        r#"\change Staff = "down" c1 \change Staff = "up""#,
        r#"\change Staff = "down" d2( e2 \change Staff = "up""#,
        "c''1)",
    ];
    assert_eq!(upper.len(), 4, "{text}");
    for (got, want) in upper.iter().zip(expected) {
        assert_eq!(*got, one(want), "{text}");
    }
    assert!(codes.contains(&"ly.staff_change".to_string()), "{codes:?}");
}

#[test]
fn changes_in_assemblies_repeats_tuplets_and_voices_are_placed_in_their_bars() {
    let (text, _) = imported(
        r#"\version "2.26.0"
\language "english"
upper.1 = { c''2 c''2 }
upper.2 = { g2 g2 }
upper.3 = { \tuplet 3/2 { g4 \change Staff = "u" c''4 e''4 } c''2 }
upper.4 = { << { c''4 \change Staff = "l" g4 e4 g4 } \\ { e'1 } >> }
lower.1 = { c1 }
lower.2 = { s1 }
lower.3 = { c1 }
lower.4 = { c1 }
upper = {
  \clef treble \key c \major \time 4/4
  \upper.1 |
  \repeat volta 2 { \change Staff = "l" \upper.2 | \upper.3 | }
  \upper.4 | \bar "|."
}
lower = {
  \clef bass \key c \major \time 4/4
  \lower.1 | \repeat volta 2 { \lower.2 | \lower.3 | } \lower.4 | \bar "|."
}
\score {
  \new PianoStaff <<
    \new Staff = "u" \upper
    \new Staff = "l" \lower
  >>
  \layout {}
}
"#,
    );
    assert_eq!(
        bars(&text, "upper"),
        [
            "c''2 c''2",
            r#"\change Staff = "l" g2 g2 \change Staff = "u""#,
            r#"\change Staff = "l" \tuplet 3/2 { g4 \change Staff = "u" c''4 e''4 } c''2"#,
            r#"<< { c''4 \change Staff = "l" g4 e4 g4 } \\ { e'1 } >>"#,
        ],
        "{text}"
    );
}

#[test]
fn staves_that_share_a_name_get_their_own() {
    // LilyPond finds the staff of the name in the same piano; ours needs no guess either.
    let piano = |n: &str| {
        format!(
            r#"\new PianoStaff \with {{ instrumentName = "{n}" }} <<
      \new Staff = "u" {{ c''2 \change Staff = "l" c'2 }}
      \new Staff = "l" {{ \clef bass c1 }}
    >>
"#
        )
    };
    let (text, _) = imported(&format!(
        "\\version \"2.26.0\"\n\\language \"english\"\n\\score {{ <<\n{}{}>> }}\n",
        piano("One"),
        piano("Two")
    ));
    assert_eq!(text.matches(r#"\change Staff = "l""#).count(), 2, "{text}");

    // The staff that is left by a voice needs a name for the way back.
    let (text, _) = imported(
        r#"\version "2.26.0"
\language "english"
\score {
  \new PianoStaff <<
    \new Staff { c''2 \change Staff = "l" c'2 }
    \new Staff = "l" { \clef bass c1 }
  >>
}
"#,
    );
    let staff = text.split(r"\new Staff = ").nth(1).unwrap();
    let name = staff.split('"').nth(1).unwrap();
    assert!(
        text.contains(&format!(r#"c'2 \change Staff = "{name}""#)),
        "{text}"
    );
}

/// Moment, staff of the part, length, pitches or rest, and marks of every event of the piano.
fn played(text: &str) -> Vec<String> {
    use ariolos_musicxml::timeline::EvKind;
    let read = ariolos_musicxml::interpret_source(text).unwrap();
    let tl = &read.timeline;
    let mut out = Vec::new();
    for v in &tl.voices {
        for e in &v.events {
            let what = match &e.kind {
                EvKind::Note(heads) => {
                    let heads: Vec<_> = heads.iter().map(|h| format!("{:?}", h.pitch)).collect();
                    heads.join(" ")
                }
                EvKind::Rest { .. } => "rest".to_string(),
                _ => continue,
            };
            let mut marks: Vec<_> = e.marks.iter().map(|m| format!("{m:?}")).collect();
            marks.sort();
            out.push(format!(
                "{:?} staff {} {:?} {what} {marks:?}",
                e.onset, e.staff, e.dur
            ));
        }
    }
    out.sort();
    out
}

#[test]
fn musicxml_keeps_the_voice_and_its_staves_both_ways() {
    for bar in ACCEPTED {
        let text = first(bar);
        let reply = ariolos_musicxml::export_source(&text).unwrap();
        let reply: serde_json::Value = serde_json::from_str(&reply).unwrap();
        let xml = reply["musicxml"].as_str().unwrap();
        assert!(!xml.contains("after-barline"), "{bar}");
        let back = ariolos_import::read_musicxml(
            xml.as_bytes(),
            &ariolos_import::Options::default(),
        )
        .unwrap();
        assert!(!back.text.contains(r"\clef treble \clef"), "{}", back.text);
        // The LilyPond import only lays the result out bar by bar.
        let done = import_ly(&back.text, &Options::default())
            .unwrap_or_else(|e| panic!("{bar}: {e:?}\n{}", back.text));
        assert_eq!(errors(&done.text), [], "{bar}\n{}", done.text);
        assert_eq!(played(&back.text), played(&text), "{bar}\n{}", back.text);
        assert!(back.report.is_empty(), "{bar}: {:?}", back.report);
    }
}

/// `(tick, status byte, data)` of every channel message of a MIDI file, whatever its track.
fn sounded(midi: &[u8]) -> Vec<(usize, u8, [u8; 2])> {
    let number = |d: &[u8]| d.iter().fold(0usize, |n, b| n << 8 | usize::from(*b));
    let mut out = Vec::new();
    let mut at = 14;
    while at < midi.len() {
        let end = at + 8 + number(&midi[at + 4..at + 8]);
        let (mut i, mut tick, mut status) = (at + 8, 0, 0u8);
        while i < end {
            let mut delta = 0;
            loop {
                delta = delta << 7 | usize::from(midi[i] & 127);
                i += 1;
                if midi[i - 1] < 128 {
                    break;
                }
            }
            tick += delta;
            if midi[i] >= 128 {
                status = midi[i];
                i += 1;
            }
            match status >> 4 {
                15 => i += 2 + usize::from(midi[i + 1]),
                12 | 13 => {
                    out.push((tick, status, [midi[i], 0]));
                    i += 1;
                }
                _ => {
                    out.push((tick, status, [midi[i], midi[i + 1]]));
                    i += 2;
                }
            }
        }
        at = end;
    }
    out.sort();
    out
}

#[test]
fn a_note_on_the_other_staff_keeps_the_sound_of_its_own_voice() {
    // Dynamics on both staves at the same moments, pedal and an accent.
    let bars = [
        r"c''4\ff\sustainOn a'4 <lower> g4\f a4->\< <upper>",
        // Two voices that part on the other staff.
        r"c''2\ff <lower> << { g4 a4 } \\ { c4 d4-> } >> <upper>",
    ];
    for (crossing, expressive) in bars.iter().flat_map(|b| [(*b, false), (*b, true)]) {
        let staying = crossing.replace("<lower> ", "").replace(" <upper>", "");
        let options = ariolos_midi::Options {
            expressive,
            ..Default::default()
        };
        let render = |upper: &str| {
            let text = piano([upper, r"c''1\!"], [r"c4\pp d4 e4\p f4", "c1"]);
            sounded(
                &ariolos_midi::render_source_with(&text, &options)
                    .unwrap()
                    .midi,
            )
        };
        assert_eq!(render(crossing), render(&staying));
    }
}
