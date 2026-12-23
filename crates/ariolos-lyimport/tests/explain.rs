//! The messages that name one mistake (`explain.rs`): each typical mistake of whoever writes a
//! score by hand or with an AI agent gives its code, line, place and the words that say what to
//! change. The fix a message names is taken by the gate.

use ariolos_lyimport::explain::refusal;
use ariolos_lyimport::report::{message, Issue};
use ariolos_lyimport::strict::check_source;

const BAR: &str = "g''4 f''4 e''4 d''4";

/// Two staves of three bars; `mel.2` stands on line 9 and holds `bar`.
fn score(bar: &str) -> String {
    format!(
        r#"\version "2.26.0"
\language "english"

\header {{ title = "T" tagline = ##f }}

mel.1 = {{ c''4 d''4 e''4 f''4 }}
bass.1 = {{ c2 g2 }}

mel.2 = {{ {bar} }}
bass.2 = {{ c2 g2 }}

mel.3 = {{ c''1 }}
bass.3 = {{ c1 }}

melody = {{
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \bar "|."
}}
lower = {{
  \clef bass \key c \major \time 4/4
  \bass.1 | \bass.2 | \bass.3 | \bar "|."
}}

\score {{
  \new PianoStaff \with {{ instrumentName = "Piano" midiInstrument = "acoustic grand" }} <<
    \new Staff \melody
    \new Staff \lower
  >>
  \layout {{}}
  \midi {{}}
}}
"#
    )
}

fn issues(source: &str) -> Vec<Issue> {
    match check_source(source) {
        Ok(verdict) => verdict.errors,
        Err(refused) => vec![refusal(source, &refused)],
    }
}

/// The message of the first issue with `code` at `at`, and its line.
#[track_caller]
fn told(source: &str, code: &str, at: &str) -> (Option<u32>, String) {
    let found = issues(source);
    let issue = found
        .iter()
        .find(|i| i.code == code && i.at.as_deref().unwrap_or("") == at)
        .unwrap_or_else(|| panic!("no {code} at {at}: {found:#?}"));
    (issue.line, message(issue).unwrap())
}

#[test]
fn the_base_score_is_valid() {
    assert_eq!(issues(&score(BAR)), []);
}

#[test]
fn a_bar_that_cannot_be_read_names_the_word_and_the_fix() {
    let cases: &[(&str, &[&str])] = &[
        ("g''4 fis''4 e''4 d''4", &["fis ", "Write fs."]),
        ("g''4 h'4 e''4 d''4", &["h ", "Write b."]),
        ("g''4 bb'4 e''4 d''4", &["bb ", "Write bf."]),
        ("g''4 csharp''4 e''4 d''4", &["csharp ", "Write cs."]),
        ("g''4 f♯''4 e''4 d''4", &["Write fs."]),
        ("g''4 c#''4 e''4 d''4", &["c# ", "cs"]),
        (
            "g''4 Eb''4 e''4 d''4",
            &["Eb ", "Write ef in small letters"],
        ),
        (
            "g''4 F#''4 e''4 d''4",
            &["F# ", "Write fs in small letters"],
        ),
        ("C4 D4 E4 F4", &["C ", "c'4"]),
        ("g''4 rest4 e''4 d''4", &["r4"]),
        ("g''4 xyz4 e''4 d''4", &["xyz is not a note name"]),
        (
            r"\relative c'' { g4 f e d }",
            &[r"\relative", "octave marks"],
        ),
        (
            r"\transpose c d { g''1 }",
            &[r"\transpose", "Write the notes out"],
        ),
        (r"\chordmode { c1 }", &[r"\chordmode", "<c' e' g'>4"]),
        (
            r"\repeat unfold 4 { g''4 }",
            &[r"\repeat tremolo", "Write other repeated notes out"],
        ),
        (
            r"<< \new Voice { g''1 } \new Voice { c''1 } >>",
            &[r"<< { … } \\ { … } >>"],
        ),
        (r"g''4 \foo f''4 e''4 d''4", &[r"\foo is not a command"]),
        (r"g''4\mff f''4 e''4 d''4", &[r"\mff ", r"\ff", r"\mf"]),
        (
            r"g''4\fermatta f''4 e''4 d''4",
            &[r"\fermatta ", r"Write \fermata"],
        ),
        (
            r"\p g''4 f''4 e''4 d''4",
            &[r"\p has no note before it", r"c'4\p"],
        ),
        ("(g''4 f''4 e''4) d''4", &["( has no note before it"]),
        ("<g'' b'' f''4 e''4 d''4", &["Close the chord with >"]),
        ("<g''4 b''4> f''4 e''2", &["one duration after it"]),
        ("g''4 b''> f''4 e''4 d''4", &["> closes no chord"]),
        ("g''3 f''4 e''4 d''4", &["3 is not a duration"]),
        ("g''4, f''4, e''4, d''4", &["Separate notes with spaces"]),
        (r"\tuplet { g''4 f''4 e''4 } d''2", &[r"\tuplet 3/2"]),
        (r#"g''4 "dolce" f''4 e''4 d''4"#, &[r#"c'4^"dolce""#]),
        ("g''4^dolce f''4 e''4 d''4", &["needs quotes"]),
    ];
    for (bar, words) in cases {
        let (line, text) = told(&score(bar), "L3.text_only", "mel.2");
        assert_eq!(line, Some(9), "{bar}: {text}");
        for word in *words {
            assert!(text.contains(word), "{bar}: no {word} in: {text}");
        }
    }
}

/// The assembly holds the bar that names it. The reader stops at its depth limit, which takes
/// more than a test thread's 2 MB in a build without optimisation.
#[test]
fn a_bar_that_names_its_own_assembly_is_refused() {
    let check = || {
        let (line, text) = told(
            &score(r"g''4 \melody f''4 e''4 d''4"),
            "L3.text_only",
            "mel.2",
        );
        assert_eq!(line, Some(9), "{text}");
        assert!(text.contains(r"\melody is a variable"), "{text}");
    };
    let thread = std::thread::Builder::new().stack_size(8 << 20);
    thread.spawn(check).unwrap().join().unwrap();
}

#[test]
fn the_line_is_the_word_s_in_a_bar_of_several_lines() {
    let bar = "\n  g''4 f''4\n  e''4 fis''4\n";
    let (line, text) = told(&score(bar), "L3.text_only", "mel.2");
    assert_eq!(line, Some(11), "{text}");
}

#[test]
fn a_bar_length_says_how_much_is_missing_or_too_much() {
    let cases = [
        (
            "g''4 f''4 e''4 d''4 c''8",
            "an eighth note too long: it lasts 9/8 and its \\time 4/4 holds 8/8",
        ),
        (
            "g''4 f''4 e''4",
            "a quarter note too short: it lasts 3/4 and its \\time is 4/4",
        ),
        ("g''8 f''8", "a dotted half note too short"),
        (
            r"\tuplet 3/2 { g''8 f''8 } e''4 d''2",
            "it lasts 11/12 and its \\time 4/4 holds 12/12. Check the tuplets",
        ),
        (
            r"<< { g''1 } \\ { c''1 c''4 } >>",
            "Voice 2 of the bar is a quarter note too long",
        ),
        ("", "The bar is empty"),
    ];
    for (bar, words) in cases {
        let (_, text) = told(&score(bar), "L1.bar_length", "mel.2");
        assert!(text.contains(words), "{bar}: {text}");
    }
}

/// The bar lasts its meter, but one of its voices ends early: LilyPond stops it there without
/// a word. What the message says to write is accepted.
#[test]
fn a_voice_shorter_than_its_group_is_refused() {
    let cases = [
        (
            "<< { g''1 } \\\\ { c''2 c''4 } >>",
            "Voice 2",
            "or s4 if",
            "c''4 s4 }",
        ),
        (
            "<< { g''4 } \\\\ { c''1 } >>",
            "Voice 1",
            "or s2 s4 if",
            "g''4 s2 s4 }",
        ),
        (
            "<< { g''1 } \\\\ { c''1 } \\\\ { e'8 } >>",
            "Voice 3",
            "or s2 s4 s8 if",
            "e'8 s2 s4 s8 }",
        ),
        (
            "c''2 << { e''2 } \\\\ { g'4 } >>",
            "lasts 1/4 and not 2/4",
            "or s4 if",
            "g'4 s4 }",
        ),
        (
            "<< { g''1 } \\\\ { } >>",
            "Voice 2 of this bar is empty",
            "or s1 if",
            "{ s1 }",
        ),
    ];
    for (bar, voice, spacer, fixed) in cases {
        let (line, text) = told(&score(bar), "L1.bar_length", "mel.2");
        assert_eq!(line, Some(9), "{bar}: {text}");
        assert!(
            text.contains(voice) && text.contains(spacer),
            "{bar}: {text}"
        );
        let end = fixed.split(" s").next().unwrap();
        let right = bar.replace(&format!("{end} }}"), fixed);
        assert_ne!(right, bar);
        assert_eq!(issues(&score(&right)), [], "{right}");
    }
    let (_, text) = told(
        &score("<< { g''1 } \\\\ { \\tuplet 3/2 { c''4 c''4 } c''2 } >>"),
        "L1.bar_length",
        "mel.2",
    );
    assert!(text.contains(r"\tuplet 3/2 { … }"), "{text}");
    let grace = score("<< { g''1 } \\\\ { \\grace { c''8 } c''1 } >>");
    assert_eq!(issues(&grace), []);
}

#[test]
fn a_bar_length_names_the_head_when_the_notes_are_not_at_fault() {
    let head = |time: &str| score(BAR).replace(r"\time 4/4", time);
    let zero = |time: &str| {
        head(time)
            .replace("mel.1 =", "mel.0 = { c''4 }\nbass.0 = { r4 }\n\nmel.1 =")
            .replace(r"\mel.1 |", r"\mel.0 | \mel.1 |")
            .replace(r"\bass.1 |", r"\bass.0 | \bass.1 |")
    };
    let cases = [
        (head(r"\time 4/4 \partial 4"), "mel.1", "mel.0 = { … }"),
        (zero(r"\time 4/4"), "mel.0", r"Write \partial 4"),
        (
            head("").replace(BAR, "g''2."),
            "mel.2",
            r"gives no \time before it",
        ),
        (head(r"\time 5/6"), "mel.2", r"its \time is not possible"),
        (score("g''1 | f''1"), "mel.2", "holds 2 bars"),
        (score("g'' f''4 e''2"), "mel.2", "is not certain"),
        (
            score(r"\tuplet 2/3 { g''8 f''8 e''8 } d''4 c''2"),
            "mel.2",
            r"\tuplet 3/2 { … }",
        ),
    ];
    for (source, at, words) in &cases {
        let (_, text) = told(source, "L1.bar_length", at);
        assert!(text.contains(words), "{text}");
    }
    let with_partial = zero(r"\time 4/4 \partial 4");
    assert_eq!(issues(&with_partial), []);
}

/// One mistake that hides the rest of the file: the errors after it name its line, and none
/// asks for a change of a correct place.
#[test]
fn errors_that_only_follow_name_the_line_of_the_cause() {
    let base = score(BAR);
    let cases = [
        (score("g''1 }"), 9),
        (score("<g'' b''>>4 f''2."), 9),
        (base.replace("mel.2 = {", "mel.2 {"), 9),
        (base.replace("mel.2 = {", "mel.2 ="), 9),
        (base.replace("bass.1 =", "text\nbass.1 ="), 7),
        (score("g''4^\"dolce f''2."), 9),
        (score(r#"g''4^\"dolce\" f''2."#), 9),
        (score(r"\mel.1"), 9),
    ];
    for (source, line) in &cases {
        let cause = format!("the mistake on line {line}.");
        for issue in issues(source) {
            let text = message(&issue).unwrap();
            assert!(
                text.contains(&cause)
                    || matches!(
                        issue.code.as_str(),
                        "L3.text_only" | "string.newline" | "file.forbidden"
                    )
                    || text.contains("stands inside the bar mel.2"),
                "{issue:?}: {text}"
            );
        }
    }
}

#[test]
fn a_mistake_outside_the_bars_names_its_place_and_fix() {
    let base = score(BAR);
    let with = |from: &str, to: &str| {
        assert!(base.contains(from), "{from}");
        base.replacen(from, to, 1)
    };
    let cases = [
        (
            with("title = \"T\"", "title = \"The \"Big\" One\""),
            "self_check.strict",
            "",
            Some(4),
            "quote sign",
        ),
        (
            with(r"\new Staff \lower", r"\new Staff { \clef bass \lower }"),
            "bar.placement",
            r"\score",
            Some(27),
            r"\clef stands in \score",
        ),
        (
            with(r#"\bar "|.""#, r"\bar |."),
            "L2.verbatim",
            "melody",
            Some(17),
            "in quotes",
        ),
        (
            with(r"\clef bass", r"\clef bass_8"),
            "clef.unknown",
            "lower",
            Some(20),
            r#"Write \clef "bass_8""#,
        ),
        (
            with(r"\key c \major", r"\key c major"),
            "L2.verbatim",
            "melody",
            Some(16),
            r"Write \key c \major",
        ),
        (
            format!("\u{feff}{base}"),
            "file.version",
            "",
            Some(1),
            "byte order mark",
        ),
        (
            with("\\clef treble", "\u{a0}\\clef treble"),
            "L2.verbatim",
            "melody",
            Some(16),
            "invisible character",
        ),
        (
            with(r"\version", r"\\version"),
            "unsupported:no_language",
            "",
            Some(1),
            "Two backslashes",
        ),
        (
            base.replace("mel.", "mel_one."),
            "file.forbidden",
            "mel_one.2",
            Some(9),
            "letters only",
        ),
    ];
    for (source, code, at, line, words) in &cases {
        let (found, text) = told(source, code, at);
        assert!(text.contains(words), "{code} {at}: {text}");
        assert_eq!(found, *line, "{code} {at}: {text}");
    }
}

/// A bar that cannot be read may hold the other end of a slur.
#[test]
fn a_slur_across_an_unreadable_bar_points_to_that_bar() {
    let source = score("g''4 fis''4) e''2").replace("mel.1 = { c''4 ", "mel.1 = { c''4( ");
    let (_, text) = told(&source, "music.spanner", "mel.1");
    assert!(text.contains("Correct mel.2 first"), "{text}");
}

/// The time grows with the length of a text and not with its square: every bar is wrong.
#[test]
fn a_long_text_full_of_mistakes_is_checked_in_seconds() {
    let bars = 4000;
    let mut nested = String::new();
    let mut unknown = String::new();
    let mut refs = String::new();
    for n in 1..=bars {
        nested += &format!("mel.{n} = {{ \\mel.1 }}\n\n");
        unknown += &format!("mel.{n} = {{ fis''1 }}\n\n");
        refs += &format!("\\mle.{n} | ");
    }
    for body in [nested, unknown] {
        let source = format!(
            "\\version \"2.26.0\"\n\\language \"english\"\n\\header {{ title = \"T\" tagline = ##f }}\n{body}melody = {{ \\clef treble \\key c \\major \\time 4/4 {refs} }}\n\\score {{ \\new Staff \\with {{ midiInstrument = \"flute\" }} \\melody \\layout {{}} \\midi {{}} }}\n"
        );
        let start = std::time::Instant::now();
        assert!(!issues(&source).is_empty());
        let took = start.elapsed().as_secs_f32();
        assert!(took < 20.0, "{took} s");
    }
}

#[test]
fn spellings_with_one_fix_name_it() {
    let cases = [
        ("L1.duration", "g''4 f'' e'' d''", "f'' has no duration"),
        (
            "L1.duration",
            "<g'' b''> f''4 e''2",
            "A chord has no duration",
        ),
        ("L1.syntax", "g''4 c-sharp''4 e''4 d''4", "Write cs."),
        (
            "L1.syntax",
            r"\times 2/3 { g''4 f''4 e''4 } d''2",
            r"\tuplet 3/2 { … }",
        ),
        ("L1.syntax", r"\skip 1", "s4"),
        ("L1.syntax", r"g''4\staccato f''4 e''4 d''4", "Write c'4-."),
        (
            "music.spanner",
            "g''4( f''4 e''4 d''4",
            "A slur starts in this bar and never ends",
        ),
        (
            "music.spanner",
            "g''4 f''4) e''4 d''4",
            "A slur ends in this bar",
        ),
        (
            "L2.verbatim",
            r"\once \override NoteHead.color = #red g''1",
            r"\override is a setting",
        ),
        (
            "bar.placement",
            r"\key g \major g''1",
            r"\key stands inside a bar",
        ),
    ];
    for (code, bar, words) in cases {
        let (_, text) = told(&score(bar), code, "mel.2");
        assert!(text.contains(words), "{bar}: {text}");
    }
}

#[test]
fn a_text_the_parser_refuses_names_the_line_and_the_bar() {
    let open = score(BAR).replace("d''4 }\nbass.2", "d''4\nbass.2");
    let (line, text) = told(&open, "unsupported:unterminated", "mel.2");
    assert_eq!(line, Some(9), "{text}");
    assert!(text.contains("missing } before line 10"), "{text}");

    let assembly = score(BAR).replace("\\bar \"|.\"\n}\nlower", "\\bar \"|.\"\nlower");
    let (line, text) = told(&assembly, "unsupported:unterminated", "melody");
    assert_eq!(line, Some(15), "{text}");

    let end = score(BAR).trim_end().trim_end_matches('}').to_string();
    let (line, text) = told(&end, "unsupported:unterminated", "");
    assert_eq!(line, Some(24), "{text}");
    assert!(text.contains("missing }"), "{text}");

    let (_, text) = told(
        &score(r"<< { g''1 } \\ { c''1 }"),
        "unsupported:unbalanced",
        "mel.2",
    );
    assert!(
        text.contains("<< of line 9") && text.contains(">>"),
        "{text}"
    );

    let (line, text) = told(
        &score("g''1 }\nmel.2 = { g''1"),
        "unsupported:duplicate_bar",
        "mel.2",
    );
    assert_eq!(line, Some(10), "{text}");
    assert!(text.contains("already defined on line 9"), "{text}");

    let (_, text) = told(
        &score("g''256 f''1"),
        "unsupported:unrepresentable",
        "mel.2",
    );
    assert!(text.starts_with("256 "), "{text}");

    let fenced = format!("```lilypond\n{}```\n", score(BAR));
    let (line, text) = told(&fenced, "unsupported:no_language", "");
    assert_eq!(line, Some(1), "{text}");
    assert!(text.contains(r"before \version on line 2"), "{text}");
}

#[test]
fn assemblies_name_the_bar_that_is_missing_or_wrong() {
    let with = |from: &str, to: &str| score(BAR).replacen(from, to, 1);
    let cases = [
        (
            with(r"\mel.2 | ", ""),
            "asm.coverage",
            "melody",
            "melody leaves out bar 2",
        ),
        (
            with(r"\mel.2 | ", ""),
            "asm.unreferenced",
            "mel.2",
            "No assembly references mel.2",
        ),
        (
            with(r"\mel.3 |", r"\mel.3 | \mel.4 |"),
            "asm.undefined",
            "mel.4",
            r"\mel.4 is referenced but never defined",
        ),
        (
            with(r"\mel.2 |", r"\mle.2 |"),
            "asm.shape",
            "melody",
            r"Write \mel.2",
        ),
        (
            with(r"\mel.2 |", r"\bass.2 |"),
            "asm.shape",
            "melody",
            r"references \bass.2 among the bars of mel. Write \mel.2",
        ),
        (
            with(r"\mel.1 | \mel.2", r"\mel.2 | \mel.1"),
            "asm.order",
            "melody",
            r"\mel.1 stands after a later bar",
        ),
        (
            with(r"\mel.2 |", r"\mel.1 |"),
            "asm.order",
            "melody",
            r"\mel.1 is referenced twice",
        ),
        (
            with(r"\mel.1 |", r"\mel.1"),
            "asm.shape",
            "melody",
            r"\mel.1 has no | after it",
        ),
        (
            with(r" \time 4/4", ""),
            "asm.shape",
            "melody",
            r"does not give \time",
        ),
        (
            with(r"\new Staff \melody", r"\new Staff \melodie"),
            "asm.undefined",
            "melodie",
            r"Write \melody",
        ),
        (
            with("\"acoustic grand\"", "\"Piano\""),
            "inst.gm",
            "melody",
            "\"acoustic grand\"",
        ),
        (
            with(r"\key c", r"\key C"),
            "L2.verbatim",
            "melody",
            r"\key bf \major",
        ),
    ];
    for (source, code, at, words) in &cases {
        let (_, text) = told(source, code, at);
        assert!(text.contains(words), "{code} {at}: {text}");
    }
}

/// Every message on a score cut off at any place, or with any one character left out, is
/// text the notation made: no panic, and no title of the file in it.
#[test]
fn messages_never_quote_the_file() {
    let source = score(BAR).replace("title = \"T\"", "title = \"Süßer Geheimtitel\"");
    let chars: Vec<char> = source.chars().collect();
    for k in 0..chars.len() {
        let cut: String = chars[..k].iter().collect();
        let mut without = chars.clone();
        without.remove(k);
        for text in [cut, without.into_iter().collect()] {
            for issue in issues(&text) {
                let m = message(&issue).unwrap();
                assert!(!m.contains("heimtitel") && !m.is_empty(), "{k}: {m}");
            }
        }
    }
}

/// Copied as written, the correction a message shows does not change what was meant.
#[test]
fn the_example_of_a_message_fits_the_place() {
    let bars = |mel: &str, bass: &str| {
        score(BAR)
            .replace(r"\mel.1 | \mel.2 | \mel.3 |", mel)
            .replace(r"\bass.1 | \bass.2 | \bass.3 |", bass)
    };
    let bass = r"\repeat volta 2 { \bass.1 | } \alternative { { \bass.2 | } { \bass.3 | } }";
    let base = score(BAR);
    let cases = [
        (
            score("c\u{2019}\u{2019}4 c''2."),
            "L3.text_only",
            "mel.2",
            "c''4",
        ),
        (score("c\u{201d}4 c''2."), "L3.text_only", "mel.2", "c''4"),
        (score("c##4 c''2."), "scheme", "", "css"),
        (score("C##4 c''2."), "scheme", "", "css"),
        (score("cs##''4 c''2."), "L3.text_only", "mel.2", "css"),
        (score("R"), "L1.duration", "mel.2", "R1 in 4/4"),
        (
            score(r#"g''^"dolce"4 f''2."#),
            "L1.duration",
            "mel.2",
            r#"c'4^"dolce""#,
        ),
        (
            base.replace("mel.2 =", "mel_2 ="),
            "file.forbidden",
            "",
            "Write bar 2 of mel as mel.2",
        ),
        (
            bars(
                r"\mel1 | \mel.2 | \mel.3 |",
                r"\bass.1 | \bass.2 | \bass.3 |",
            ),
            "asm.shape",
            "melody",
            "Write bar 1 of mel as mel.1",
        ),
        (
            bars(
                r"\repeat volta 2 { \mel.1 | } \alternative { \mel.2 | \mel.3 | }",
                bass,
            ),
            "repeat.alternative",
            "melody",
            r"{ { \mel.2 | } { \mel.3 | } }",
        ),
        (
            bars(
                r"\mel.1 | \mark A \mel.2 | \mel.3 |",
                r"\bass.1 | \bass.2 | \bass.3 |",
            ),
            "music.unsupported",
            "melody",
            r"\mark \default",
        ),
        (
            base.replace(r"\score", r"\Score"),
            "file.forbidden",
            "",
            r"Write \score",
        ),
        (
            base.replace(r"\new Staff \lower", r"\new Staff { \voiceOne \lower }"),
            "bar.placement",
            r"\score",
            r"\new Staff \lower",
        ),
        (
            base.replace(r"\major \time 4/4", r"\major \time C"),
            "asm.shape",
            "melody",
            "no second one",
        ),
    ];
    for (source, code, at, words) in &cases {
        let (_, text) = told(source, code, at);
        assert!(text.contains(words), "{code} {at}: {text}");
    }
}

/// A `}` too many or a `{` too few in an assembly: the closing `}` of the assembly is correct.
#[test]
fn braces_that_do_not_pair_name_the_line_where_the_assembly_ends_too_early() {
    let bars = |mel: &str| score(BAR).replace(r"\mel.1 | \mel.2 | \mel.3 |", mel);
    for source in [
        bars(r"\mel.1 | \mel.2 } | \mel.3 |"),
        bars(r"\repeat volta 2 \mel.1 | } \mel.2 | \mel.3 |"),
    ] {
        let found = issues(&source);
        let first = found.iter().find(|i| i.line == Some(17)).unwrap();
        let text = message(first).unwrap();
        assert!(
            text.contains("a } on line 17 closes it too early"),
            "{text}"
        );
        for issue in found.iter().filter(|i| i.line != Some(17)) {
            let text = message(issue).unwrap();
            assert!(text.contains("the mistake on line 17."), "{text}");
        }
    }
}

/// An invisible character breaks the word it touches; the word itself is correct.
#[test]
fn an_invisible_character_is_named_wherever_it_stands() {
    let base = score(BAR);
    for word in [
        "mel.2 =",
        "bass.2 =",
        "melody =",
        r"\clef treble",
        r"\mel.2 |",
        r"\new Staff \melody",
        "f''4 e''4",
    ] {
        for sign in ["\u{a0}", "\u{200b}"] {
            let source = base.replacen(word, &format!("{sign}{word}"), 1);
            let found = issues(&source);
            let texts: Vec<String> = found.iter().map(|i| message(i).unwrap()).collect();
            assert!(
                texts.iter().any(|t| t.contains("invisible character")),
                "{word}: {texts:#?}"
            );
            assert!(
                texts.iter().all(
                    |t| t.contains("invisible character") || t.contains("the mistake on line")
                ),
                "{word}: {texts:#?}"
            );
        }
    }
}

/// The correction of a message, done exactly as it says, gives a valid score.
#[test]
fn a_score_corrected_as_the_message_says_is_valid() {
    let base = score(BAR);
    let refs = r"\mel.1 | \mel.2 | \mel.3 |";
    let mel = |text: &str| base.replace(refs, text);
    let both = |text: &str| {
        mel(text).replace(
            r"\bass.1 | \bass.2 | \bass.3 |",
            &text.replace("mel", "bass"),
        )
    };
    let endings = r"\repeat volta 2 { \mel.1 | } \alternative { { \mel.2 | } { \mel.3 | } }";
    let pickup = |head: &str| {
        base.replace(r"\time 4/4", head)
            .replace("mel.1 =", "mel.0 = { c''4 }\nbass.0 = { r4 }\n\nmel.1 =")
            .replace(r"\mel.1 |", r"\mel.0 | \mel.1 |")
            .replace(r"\bass.1 |", r"\bass.0 | \bass.1 |")
    };
    let bar = |wrong: &str, right: &str| (score(wrong), score(right));
    let cases = [
        // A `}` too many, and a missing `{`.
        (mel(r"\mel.1 | \mel.2 } | \mel.3 |"), base.clone()),
        (
            both(endings).replace(r"volta 2 { \mel", r"volta 2 \mel"),
            both(endings),
        ),
        (
            both(endings).replace(r"{ { \mel.2 | } { \mel.3 | } }", r"{ \mel.2 | \mel.3 | }"),
            both(endings),
        ),
        (base.replace("mel.2 =", "mel_2 ="), base.clone()),
        (base.replace("mel.2 =", "mel2 ="), base.clone()),
        (mel(r"\mel1 | \mel.2 | \mel.3 |"), base.clone()),
        (
            mel(r"\mel.1 | \mark A \mel.2 | \mel.3 |"),
            mel(r"\mel.1 | \mark \default \mel.2 | \mel.3 |"),
        ),
        (pickup(r"\time 4/4"), pickup(r"\time 4/4 \partial 4")),
        (
            base.replacen(r"\clef treble", r"\clef treble_8", 1),
            base.replacen(r"\clef treble", r#"\clef "treble_8""#, 1),
        ),
        bar("c##4 c''2.", "css4 c''2."),
        bar("c\u{2019}\u{2019}4 c''2.", "c''4 c''2."),
        bar(r#"c''^"a"4 d''4 e''2"#, r#"c''4^"a" d''4 e''2"#),
        bar(r"c''\p4 d''4 e''2", r"c''4\p d''4 e''2"),
        bar("R", "R1"),
        bar("g''4 f'' e'' d''", "g''4 f''4 e''4 d''4"),
        bar("c''4 mf c''2.", r"c''4\mf c''2."),
        bar("<g'' b''>>4 f''2.", "<g'' b''>4 f''2."),
        bar("<g'' b''->>4 f''2.", "<g'' b''-> >4 f''2."),
        bar("{ g''1 } \\\\ { c''1 }", "<< { g''1 } \\\\ { c''1 } >>"),
        bar(
            r"\tuplet 2/3 { g''8 f''8 e''8 } d''4 c''2",
            r"\tuplet 3/2 { g''8 f''8 e''8 } d''4 c''2",
        ),
    ];
    for (wrong, right) in &cases {
        assert_ne!(issues(wrong), []);
        assert_eq!(issues(right), []);
    }
}

/// `>>` for `>` in a chord ends the bar for the reader; no message speaks of its braces.
#[test]
fn a_chord_closed_with_two_signs_is_no_brace_mistake() {
    for chord in ["<g'' b''>>4 f''2.", "<g'' b''->>4 f''2."] {
        for issue in issues(&score(chord)) {
            let text = message(&issue).unwrap();
            assert!(!text.contains("braces"), "{text}");
        }
    }
}

#[test]
fn one_mistake_gives_the_same_message_once_per_line() {
    let base = score(BAR);
    for source in [
        base.replace(r"\time 4/4", r"\time C"),
        base.replace(r"\time 4/4", r"\time 4/4 \tempo 90"),
        base.replace(r#"\bar "|.""#, r"\bar |."),
        base.replace(r"\clef treble", "\u{a0}\\clef treble"),
        score("c''4( d''4( e''2)"),
    ] {
        let found = issues(&source);
        let mut seen = std::collections::HashSet::new();
        for i in &found {
            let key = (i.code.clone(), i.at.clone(), i.line, message(i));
            assert!(seen.insert(key), "{found:#?}");
        }
    }
    assert_eq!(issues(&score("c''4( d''4( e''2)")).len(), 1);
}
