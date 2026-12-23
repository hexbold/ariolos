//! The code lists of `report.rs` and the hints for whoever writes the notation: the lists are
//! sorted and unique, and every refusal and warning code has a hint of one or two sentences
//! that say what to write, without "later" or LilyPond's PDF.

use std::path::PathBuf;

use ariolos_lyimport::report::{
    fix, hint, message, Issue, FIX_KEYS, REFUSAL_CODES, REPORT_CODES, WARNING_CODES,
};

#[test]
fn the_lists_are_sorted_and_unique() {
    for list in [REPORT_CODES, REFUSAL_CODES, WARNING_CODES] {
        assert!(list.windows(2).all(|w| w[0] < w[1]), "{list:?}");
    }
}

/// Sentences of `text`: a stop followed by a space and a capital, a backslash or `{`.
fn sentences(text: &str) -> usize {
    let b = text.as_bytes();
    1 + (2..b.len())
        .filter(|&i| {
            matches!(b[i - 2], b'.' | b'!' | b'?')
                && b[i - 1] == b' '
                && (b[i].is_ascii_uppercase() || matches!(b[i], b'\\' | b'{'))
        })
        .count()
}

/// Says what to write, remove or move: one of these verbs stands in it.
fn instructs(text: &str) -> bool {
    const VERBS: &[&str] = &[
        "begin",
        "check",
        "close",
        "correct",
        "define",
        "end",
        "give",
        "keep",
        "leave",
        "make",
        "move",
        "name",
        "number",
        "put",
        "reference",
        "remove",
        "split",
        "use",
        "write",
    ];
    text.to_lowercase()
        .split(|c: char| !c.is_ascii_alphabetic())
        .any(|w| VERBS.contains(&w))
}

fn clean(text: &str) -> bool {
    let t = text.to_lowercase();
    !t.contains("later") && !t.contains("pdf")
}

#[test]
fn every_code_has_a_hint_that_says_what_to_write() {
    let mut failures = Vec::new();
    for code in REFUSAL_CODES.iter().chain(WARNING_CODES) {
        let Some(h) = hint(code) else {
            failures.push(format!("{code}: no hint"));
            continue;
        };
        // `{what}` opens a sentence, so the message reads with "This" in its place.
        for (i, _) in h.match_indices("{what}") {
            if i != 0 && !h[..i].ends_with(". ") {
                failures.push(format!("{code}: {{what}} inside a sentence"));
            }
        }
        let m = message(&Issue::new(code)).unwrap();
        if !(1..=2).contains(&sentences(&m)) || !instructs(&m) || !clean(&m) || m.contains("{what}")
        {
            failures.push(format!("{code}: {m}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Tokens with a fix line of their own, for `music.unsupported` and for `L1.syntax`.
const FIXED: &[&str] = &[
    "\\longa",
    "\\afterGrace",
    "\\harmonic",
    "\\unaCorda",
    "\\treCorde",
    "\\sostenutoOn",
    "\\sostenutoOff",
    "\\rightHandFinger",
    "\\startTextSpan",
    "\\melisma",
    "\\cadenzaOn",
    "\\volta",
    "\\sforzato",
    "\\cr",
    "\\endcr",
    "\\section",
    "\\context",
    "\\addlyrics",
    "\\small",
    "\\column",
    "\\concat",
    "\\musicglyph",
    "\\dynamic",
    "*3/2",
    "cqs''",
    "\\2",
    "-10",
    "\\heel",
    "\\sp",
];

#[test]
fn every_fix_is_one_instruction_without_later() {
    let mut texts: Vec<String> = FIX_KEYS.iter().map(|(_, t)| t.to_string()).collect();
    for what in FIXED {
        texts.push(fix(what).unwrap_or_else(|| panic!("no fix for {what}")));
    }
    let failures: Vec<&String> = texts
        .iter()
        .filter(|t| sentences(t) != 1 || !instructs(t) || !clean(t))
        .collect();
    assert!(failures.is_empty(), "{failures:#?}");
    assert_eq!(fix("\\noSuchWord"), None);
    assert_eq!(
        fix("\\finger"),
        None,
        "\\finger is v1; its wrong forms are `finger:form`"
    );
}

/// The whole message a refusal with a `what` gives: one or two sentences that say what to
/// write, for every token with a fix, every key of `FIX_KEYS` and a markup command or a word
/// without one, under the codes that carry them.
#[test]
fn every_message_with_a_what_is_one_or_two_sentences() {
    let mut whats: Vec<&str> = FIXED.to_vec();
    whats.extend(FIX_KEYS.iter().map(|(k, _)| *k));
    whats.extend(["\\box", "\\with-color", "\\noSuchWord"]);
    let mut failures = Vec::new();
    for code in ["music.unsupported", "L1.syntax"] {
        for what in &whats {
            let m = message(&Issue::new(code).what(what)).unwrap();
            if !(1..=2).contains(&sentences(&m)) || !instructs(&m) || !clean(&m) {
                failures.push(format!("{code} {what}: {m}"));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The refusals of bar marks (`\textMark`, `\textEndMark`, `\jump`, `\fine`, `\segnoMark`,
/// `\codaMark`) as the gate gives them, each with its `what`: one or two sentences that name a
/// bar mark and say what to write, the refused token first where the hint opens with it.
#[test]
fn bar_mark_refusals_name_the_mark_and_the_fix() {
    const MARKS: &[&str] = &[
        "\\textMark",
        "\\textEndMark",
        "\\jump",
        "\\fine",
        "\\segnoMark",
        "\\codaMark",
    ];
    let cases = [
        ("bar.placement", "mark:bar"),
        ("bar.placement", "mark:edge"),
        ("mark.differs", "\\jump"),
        ("mark.differs", "\\fine"),
        ("mark.markup", "mark:text"),
        ("mark.markup", "\\box"),
        ("music.unsupported", "segno:third"),
        ("music.unsupported", "coda:third"),
    ];
    let mut failures = Vec::new();
    for (code, what) in cases {
        let m = message(&Issue::new(code).what(what)).unwrap();
        let ok = (1..=2).contains(&sentences(&m))
            && instructs(&m)
            && clean(&m)
            && MARKS.iter().any(|w| m.contains(w))
            && (what.contains(':') || m.starts_with(what));
        if !ok {
            failures.push(format!("{code} {what}: {m}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A refused fixture of `tests/fixtures/coverage` without its header lines `% expect:` and
/// `% what:`, which go as the coverage test blanks them.
fn coverage_fixture(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/coverage")
        .join(name);
    let src = std::fs::read_to_string(path).unwrap();
    src.lines()
        .map(|l| {
            if l.starts_with("% expect:") || l.starts_with("% what:") {
                ""
            } else {
                l
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Two refusals, a repeat with endings inside an ending and a tie on a grace note, each with its
/// own whole message; the fix each message writes is taken by the gate (the refused fixture with
/// the fix applied passes).
#[test]
fn nested_ending_and_grace_tie_refusals_say_what_to_write_and_the_fix_passes() {
    let cases = [
        ("repeat.alternative", "alternative:nested", "ending"),
        ("music.tie", "tie:grace", r"\grace"),
    ];
    for (code, what, word) in cases {
        let m = message(&Issue::new(code).what(what)).unwrap();
        assert!(
            sentences(&m) == 1 && instructs(&m) && clean(&m) && m.contains(word),
            "{code} {what}: {m}"
        );
    }
    let fixture = coverage_fixture;
    let fixed = [
        fixture("tie-grace.ly").replace(r"\grace { c''8~ } c''4", r"\grace { c''8 } c''4"),
        fixture("tie-into-grace.ly").replace(r"c''4~ \grace", r"c''4 \grace"),
        // Grace notes of other pitches only: LilyPond carries the tie over them to the main
        // note, as the Ariolos engraver draws it.
        fixture("tie-into-grace-run.ly").replace(r"{ d''16 c''16 }", r"{ d''16 e''16 }"),
        // The inner repeat written out: the four bars it plays (3, 4, 3, 5) as plain bars,
        // each a bar variable of its own (the notes do not matter to the gate).
        fixture("repeat-endings-in-ending.ly")
            .replace("mel.7 = { b''1 }", "mel.7 = { b''1 }\nmel.8 = { c'''1 }\nmel.9 = { d'''1 }")
            .replace(
                r"\repeat volta 2 { \mel.3 | } \alternative { { \mel.4 | } { \mel.5 | } } } { \mel.6 | } } \mel.7 |",
                r"\mel.3 | \mel.4 | \mel.5 | \mel.6 | } { \mel.7 | } } \mel.8 | \mel.9 |",
            ),
    ];
    for src in fixed {
        let v = ariolos_lyimport::strict::check_source(&src).unwrap();
        assert!(v.errors.is_empty() && v.engravable, "{:?}\n{src}", v.errors);
    }
}

/// Refusals of shared repeat signs, spelled ties, `\fine` bar lines and mark labels, each with its
/// own whole message that names what to write (one sentence, no "later"); each refused fixture with
/// the fix its message writes passes.
#[test]
fn shared_repeat_signs_spelled_ties_fine_bars_and_mark_labels_say_what_to_write() {
    let cases = [
        ("repeat.bounds", "repeat:shared", "repeat"),
        ("music.tie", "tie:spelling", "fs''2~ fs''2"),
        ("mark.differs", "fine:bar", r"\fine"),
        ("mark.differs", "mark:one", r"\sectionLabel"),
    ];
    for (code, what, word) in cases {
        let m = message(&Issue::new(code).what(what)).unwrap();
        assert!(
            sentences(&m) == 1 && instructs(&m) && clean(&m) && m.contains(word),
            "{code} {what}: {m}"
        );
    }
    let fixture = coverage_fixture;
    let fixed = [
        // A bar of the outer repeat before the inner one, or after it.
        fixture("repeat-shared-start.ly")
            .replace(
                r"\repeat volta 2 { \repeat volta 3 { \mel.1 | } \mel.2 | }",
                r"\repeat volta 2 { \mel.1 | \repeat volta 3 { \mel.2 | } \mel.3 | }",
            )
            .replace(r"\mel.3 | \bar", r"\mel.4 | \bar")
            .replace("mel.3 = { e''1 }", "mel.3 = { e''1 }\nmel.4 = { f''1 }"),
        fixture("repeat-shared-close.ly")
            .replace(
                r"\repeat volta 4 { \mel.2 | } }",
                r"\repeat volta 4 { \mel.2 | } \mel.3 | }",
            )
            .replace(r"} \mel.3 | \bar", r"} \mel.4 | \bar")
            .replace("mel.3 = { e''1 }", "mel.3 = { e''1 }\nmel.4 = { f''1 }"),
        fixture("tie-spelling.ly").replace("gf''2 c''2", "fs''2 c''2"),
        fixture("fine-double-bar.ly").replace(r#"\fine \bar "||""#, r"\fine"),
        fixture("mark-and-label.ly").replace(r"\mark \default \sectionLabel", r"\sectionLabel"),
    ];
    for src in fixed {
        let v = ariolos_lyimport::strict::check_source(&src).unwrap();
        assert!(v.errors.is_empty() && v.engravable, "{:?}\n{src}", v.errors);
    }
}
