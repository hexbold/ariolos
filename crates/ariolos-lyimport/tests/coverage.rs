//! The coverage corpus of the strict gate: every construct strict notation can write is either
//! engraved or refused with a named code.
//!
//! `fixtures/coverage/` holds the refused constructs, one per file. Line 1 is
//! `% expect: <code>`, line 2 `% what: <token>` when the refusal names the refused token; the
//! rest is a strict piece in which that construct is the only fault. The header lines are
//! blanked before the check, so `\version` stays first and the lines keep their numbers.
//!
//! The engraver fixtures (`crates/ariolos-engrave/tests/fixtures/m*/`) are the accepted side:
//! each passes the gate and engraves with no warning outside [`ALLOWED`], or its refusal code is
//! pinned in REFUSED_ENGRAVER_FIXTURES.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use ariolos_engrave::font::MusicFont;
use ariolos_lyimport::{report, strict};

fn here() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// A refused fixture: its expected code and `what`, and its text with the header blanked.
struct Refused {
    name: String,
    code: String,
    what: Option<String>,
    text: String,
}

fn read_refused(path: &Path) -> Refused {
    let src = std::fs::read_to_string(path).unwrap();
    let name = path.file_name().unwrap().to_string_lossy().to_string();
    let mut code = None;
    let mut what = None;
    let mut text = String::with_capacity(src.len());
    let mut in_header = true;
    for line in src.split_inclusive('\n') {
        if in_header && line.starts_with('%') {
            let body = line.trim_end();
            if let Some(c) = body.strip_prefix("% expect: ") {
                code = Some(c.to_string());
            } else if let Some(w) = body.strip_prefix("% what: ") {
                what = Some(w.to_string());
            } else {
                panic!("{name}: unknown header line {body:?}");
            }
            text.push('\n');
            continue;
        }
        in_header = false;
        text.push_str(line);
    }
    let code = code.unwrap_or_else(|| panic!("{name}: no `% expect:` line"));
    Refused {
        name,
        code,
        what,
        text,
    }
}

fn refused_fixtures() -> Vec<Refused> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(here().join("tests/fixtures/coverage"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "ly"))
        .collect();
    paths.sort();
    paths.iter().map(|p| read_refused(p)).collect()
}

fn shown(v: &[ariolos_lyimport::Issue]) -> String {
    let parts: Vec<String> = v
        .iter()
        .map(|i| {
            format!(
                "{}{}{}",
                i.code,
                i.what.as_deref().map_or(String::new(), |w| format!(" {w}")),
                i.at.as_deref().map_or(String::new(), |a| format!(" @{a}"))
            )
        })
        .collect();
    format!("[{}]", parts.join(", "))
}

#[test]
fn refused_fixtures_give_exactly_their_code_and_token() {
    let fixtures = refused_fixtures();
    assert!(fixtures.len() >= 100, "{} fixtures", fixtures.len());
    let mut failures = Vec::new();
    for f in &fixtures {
        assert!(
            report::REFUSAL_CODES.contains(&f.code.as_str()),
            "{}: {}",
            f.name,
            f.code
        );
        let v = match strict::check_source(&f.text) {
            Ok(v) => v,
            Err(e) => {
                failures.push(format!("{}: the parser refuses it ({e:?})", f.name));
                continue;
            }
        };
        let codes_ok = !v.errors.is_empty() && v.errors.iter().all(|e| e.code == f.code);
        let what_ok = v.errors.first().is_some_and(|e| e.what == f.what);
        let strict_bug = v
            .errors
            .iter()
            .chain(&v.warnings)
            .any(|i| i.code == "self_check.strict");
        if !codes_ok || !what_ok || strict_bug {
            failures.push(format!(
                "{}: expected {} {:?}, errors {} warnings {}",
                f.name,
                f.code,
                f.what,
                shown(&v.errors),
                shown(&v.warnings)
            ));
        }
        if v.engravable {
            failures.push(format!("{}: refused but engravable", f.name));
        }
        if let Some(first) = v.errors.first() {
            if report::message(first).is_none() {
                failures.push(format!("{}: {} has no message", f.name, first.code));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} fixtures:\n{}",
        failures.len(),
        fixtures.len(),
        failures.join("\n")
    );
}

#[test]
fn refused_fixtures_have_their_header_and_a_token_as_what() {
    // Each fixture's piece is the shape of an accepted one: a header line in the wrong form
    // would make the check above pass for the wrong reason.
    for f in refused_fixtures() {
        assert!(f.text.starts_with('\n'), "{}", f.name);
        assert!(
            f.text.trim_start().starts_with("\\version \"2.26.0\""),
            "{}",
            f.name
        );
        if let Some(w) = &f.what {
            assert_eq!(report::token(w), Some(w.as_str()), "{}: what {w}", f.name);
        }
    }
}

// ---- the accepted side: the engraver fixtures ----------------------------------------------------

/// Engraver fixtures of `m1` to `m7` the gate refuses, with their codes. Those of `m2` and `m4`
/// are not strict v1 (`tests/checks.rs NOT_STRICT_FIXTURES`); the two of `m7`
/// test the engraver's combining of parts on input the gate does not take (a grace note in a
/// spelling the gate refuses, a clef at a bar's start inside a bar).
const REFUSED_ENGRAVER_FIXTURES: &[(&str, &[&str])] = &[
    ("m2/curves-slur-leap-signs.ly", &["bar.grouping"]),
    ("m2/curves-slur-tie-start.ly", &["bar.grouping"]),
    ("m2/curves-slur-voices.ly", &["bar.grouping"]),
    (
        "m2/curves-tuplets-slurs.ly",
        &["bar.grouping", "inst.gm", "part.with"],
    ),
    ("m2/marks-dynamics-voices.ly", &["inst.gm"]),
    ("m2/marks-rest-fermata-voices.ly", &["inst.gm"]),
    (
        "m2/marks-tempo-after-rest.ly",
        &["L1.syntax", "bar.grouping", "inst.gm"],
    ),
    ("m4/3.7-lyrics-choir.ly", &["file.order"]),
    ("m4/3.7-lyrics-shared-staff.ly", &["file.order"]),
    ("m7/combine-grace.ly", &["L1.syntax"]),
    ("m7/combine-ineligible.ly", &["bar.placement"]),
];

/// The engraver's warnings an accepted text may give: layout outcomes of its size, not of a
/// construct, the verse whose length differs from its voice (the gate's `lyrics.count`), and
/// the reasons a part is not combined (`combine.*`).
const ALLOWED: &[&str] = &[
    "front.lyrics_count",
    "layout.fit",
    "layout.fit_holds",
    "layout.larger_paper",
    "layout.overfull",
    "layout.overfull_width",
    "layout.unterminated",
];

fn engraver_fixtures() -> Vec<(String, PathBuf)> {
    let root = here().join("../ariolos-engrave/tests/fixtures");
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(&root)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| {
            p.is_dir()
                && p.file_name()
                    .is_some_and(|n| n.to_string_lossy().starts_with('m'))
        })
        .collect();
    dirs.sort();
    let mut out = Vec::new();
    for dir in dirs {
        let folder = dir.file_name().unwrap().to_string_lossy().to_string();
        let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e == "ly"))
            .collect();
        files.sort();
        for f in files {
            let name = format!("{folder}/{}", f.file_name().unwrap().to_string_lossy());
            out.push((name, f));
        }
    }
    out
}

#[test]
fn every_engraver_fixture_engraves_or_is_refused_by_name() {
    let fixtures = engraver_fixtures();
    assert!(
        fixtures.iter().any(|(n, _)| n.starts_with("m8/")),
        "no m8 fixtures"
    );
    let mut failures = Vec::new();
    for (name, path) in &fixtures {
        let src = std::fs::read_to_string(path).unwrap();
        let v = match strict::check_source(&src) {
            Ok(v) => v,
            Err(e) => {
                failures.push(format!("{name}: the parser refuses it ({e:?})"));
                continue;
            }
        };
        let all = v.errors.iter().chain(&v.warnings);
        if all.clone().any(|i| i.code == "self_check.strict") {
            failures.push(format!("{name}: self_check.strict {}", shown(&v.errors)));
            continue;
        }
        if let Some((_, codes)) = REFUSED_ENGRAVER_FIXTURES.iter().find(|(n, _)| n == name) {
            let got: BTreeSet<&str> = v.errors.iter().map(|e| e.code.as_str()).collect();
            let want: BTreeSet<&str> = codes.iter().copied().collect();
            if got != want {
                failures.push(format!(
                    "{name}: expected {want:?}, errors {}",
                    shown(&v.errors)
                ));
            }
            continue;
        }
        if !v.errors.is_empty() {
            failures.push(format!("{name}: refused {}", shown(&v.errors)));
            continue;
        }
        for w in &v.warnings {
            if !report::WARNING_CODES.contains(&w.code.as_str()) {
                failures.push(format!("{name}: gate warning {}", w.code));
            }
        }
        if !v.engravable {
            failures.push(format!("{name}: accepted but not engravable"));
        }
        for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
            match ariolos_engrave::engrave_with_font(&src, &Default::default(), font) {
                Ok((score, warnings)) => {
                    if score.pages.is_empty() {
                        failures.push(format!("{name} ({font:?}): no pages"));
                    }
                    for w in warnings {
                        if !(ALLOWED.contains(&w.code) || w.code.starts_with("combine.")) {
                            failures.push(format!("{name} ({font:?}): engraver warning {}", w.code));
                        }
                    }
                }
                Err(e) => failures.push(format!("{name} ({font:?}): the engraver refuses it ({e})")),
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} fixtures:\n{}",
        failures.len(),
        fixtures.len(),
        failures.join("\n")
    );
}

#[test]
fn clef_and_ottava_fixtures_are_strict_and_engravable() {
    for name in ["clefs-pending", "ottava"] {
        let path = here().join(format!("../ariolos-engrave/tests/fixtures/m8/{name}.ly"));
        let v = strict::check_source(&std::fs::read_to_string(path).unwrap()).unwrap();
        assert!(v.errors.is_empty(), "{name}: {}", shown(&v.errors));
        assert!(v.warnings.is_empty(), "{name}: {}", shown(&v.warnings));
        assert!(v.engravable, "{name}");
    }
}

#[test]
fn a_verse_of_another_length_than_its_voice_is_a_warning_only() {
    for name in ["lyrics-count-more", "lyrics-count-less"] {
        let path = here().join(format!("../ariolos-engrave/tests/fixtures/m8/{name}.ly"));
        let v = strict::check_source(&std::fs::read_to_string(path).unwrap()).unwrap();
        assert!(v.errors.is_empty(), "{name}: {}", shown(&v.errors));
        let codes: Vec<&str> = v.warnings.iter().map(|w| w.code.as_str()).collect();
        assert_eq!(codes, ["lyrics.count"], "{name}");
        assert!(v.engravable, "{name}");
    }
}

fn lyric_score(verse: &str) -> String {
    format!(
        r#"\version "2.26.0"
\language "english"
\header {{ tagline = ##f }}
mel.1 = {{ c''4 e''4 g''4 c''4 }}
words = \lyricmode {{ {verse} }}
mel = {{ \clef treble \key c \major \time 4/4 \mel.1 | \bar "|." }}
\score {{ <<
  \new Staff \with {{ midiInstrument = "choir aahs" }} \new Voice = "mel" \mel
  \new Lyrics \lyricsto "mel" \words
>> \layout {{}} \midi {{}} }}
"#
    )
}

#[test]
fn stanza_labels_and_elisions_leave_no_pending_warning() {
    for verse in [
        r#"\set stanza = "1." Sing a long now"#,
        r#"Sing a \set Lyrics.stanza = "10." long now"#,
        r#"\set stanza = "1." \set stanza = "2." Sing a long now"#,
        "\\set stanza = \"1.\" % label across a comment\n_ Sing a now",
        r#"\set stanza = "1." "" " " Sing now"#,
        r#"che~a "che~a" e~a~o "a b~c d""#,
        r#"che~a -- mor "in~a" __ _"#,
        r#""_~a" a_~b che~a now"#,
    ] {
        let source = lyric_score(verse);
        let v = strict::check_source(&source).expect("strict source parses");
        assert!(v.errors.is_empty(), "{verse}: {}", shown(&v.errors));
        assert!(v.engravable, "{verse}: {}", shown(&v.warnings));
        assert!(
            v.warnings.iter().all(|w| w.code != "later"),
            "{verse}: {}",
            shown(&v.warnings)
        );
        ariolos_engrave::engrave(&source, &Default::default())
            .unwrap_or_else(|e| panic!("{verse}: {e}"));
    }
}

#[test]
fn malformed_lyric_text_has_a_named_refusal_and_a_fix() {
    for (verse, what) in [
        (r#"Sing a long now \set stanza = "1.""#, "lyrics:stanza"),
        (r#"Sing a \set Lyrics.stanza = "2." _ _"#, "lyrics:stanza"),
        (r#"Sing a \set stanza = "2." "" " ""#, "lyrics:stanza"),
        (r#"\set stanza = #1 Sing a long now"#, "lyrics:stanza"),
        (r#"~che a long now"#, "lyrics:tilde"),
        (r#"che~ a long now"#, "lyrics:tilde"),
        (r#"che~~a long now end"#, "lyrics:tilde"),
        (r#""~che" a long now"#, "lyrics:tilde"),
        (r#""che~" a long now"#, "lyrics:tilde"),
        (r#""che~~a" long now end"#, "lyrics:tilde"),
        (r#""che~ ~a" long now end"#, "lyrics:tilde"),
        (r#"che~_~a long now end"#, "lyrics:tilde"),
    ] {
        let v = strict::check_source(&lyric_score(verse)).expect("strict source parses");
        assert!(!v.engravable, "{verse}");
        assert_eq!(v.errors.len(), 1, "{verse}: {}", shown(&v.errors));
        let error = &v.errors[0];
        assert_eq!(error.code, "lyrics.form", "{verse}");
        assert_eq!(error.what.as_deref(), Some(what), "{verse}");
        assert!(report::message(error).is_some(), "{verse}");
    }
}

#[test]
fn melisma_settings_accept_only_boolean_values() {
    for verse in [
        r"\set ignoreMelismata = ##t Sing a long now",
        r"\set Lyrics.ignoreMelismata = ##t Sing a \set ignoreMelismata = ##f long now",
        r"\set ignoreMelismata = ##t Sing a \unset Lyrics.ignoreMelismata long now",
        r#"\set stanza = "1." \set ignoreMelismata = ##f _ Sing a now"#,
    ] {
        let verdict = strict::check_source(&lyric_score(verse)).expect("source parses");
        assert!(verdict.errors.is_empty(), "{verse}: {:?}", verdict.errors);
        assert!(verdict.engravable, "{verse}: {:?}", verdict.warnings);
        assert!(verdict
            .warnings
            .iter()
            .all(|warning| warning.code != "later"));
    }
    // In lyric mode `ignoreMelismata=` is one lyric word: LilyPond 2.26 finds no `=` after
    // the property and refuses the setting.
    let glued = r"\set ignoreMelismata=##t Sing a \unset Lyrics.ignoreMelismata long now";
    let verdict = strict::check_source(&lyric_score(glued)).expect("source parses");
    assert!(!verdict.engravable, "{glued}");
    for value in ["1", "#1", "\"##t\"", "\"true\""] {
        let verse = format!("\\set ignoreMelismata = {value} Sing a long now");
        let verdict = strict::check_source(&lyric_score(&verse)).expect("source parses");
        let error = verdict
            .errors
            .iter()
            .find(|error| {
                error.code == "lyrics.form"
                    && error.what.as_deref() == Some("lyrics:ignore-melismata")
            })
            .unwrap_or_else(|| panic!("{verse}: {:?}", verdict.errors));
        assert!(report::message(error).is_some());
        assert!(!verdict.engravable);
    }
}

fn grace_score(bar: &str, assembly: &str) -> String {
    format!(
        r#"\version "2.26.0"
\language "english"
\header {{ tagline = ##f }}
mel.1 = {{ {bar} }}
mel = {{ \clef treble \key c \major \time 4/4 {assembly} \bar "|." }}
\score {{ \new Staff \with {{ midiInstrument = "violin" }} \mel \layout {{}} \midi {{}} }}
"#
    )
}

#[test]
fn slashed_graces_are_engravable_in_their_musical_context() {
    for (case, bar, assembly) in [
        ("single", r"\slashedGrace { d''8 } c''1", r"\mel.1 |"),
        (
            "beamed group",
            r"\slashedGrace { d''16 e''16 fs''16 } g''1",
            r"\mel.1 |",
        ),
        (
            "chord",
            r"\slashedGrace { <d'' fs''>8 } <c'' e''>1",
            r"\mel.1 |",
        ),
        (
            "voice branch",
            r"<< { \slashedGrace { d''8 } c''1 } \\ { c'1 } >>",
            r"\mel.1 |",
        ),
        (
            "tuplet",
            r"\tuplet 3/2 { \slashedGrace { d''16 } c''4 e''4 g''4 } c''2",
            r"\mel.1 |",
        ),
        (
            "explicit slur",
            r"\slashedGrace { d''8( } c''1)",
            r"\mel.1 |",
        ),
    ] {
        let source = grace_score(bar, assembly);
        let verdict = strict::check_source(&source).expect("strict source parses");
        assert!(
            verdict.errors.is_empty(),
            "{case}: {}",
            shown(&verdict.errors)
        );
        assert!(verdict.engravable, "{case}: {}", shown(&verdict.warnings));
        assert!(
            verdict
                .warnings
                .iter()
                .all(|warning| warning.code != "later"),
            "{case}: {}",
            shown(&verdict.warnings)
        );
        ariolos_engrave::engrave(&source, &Default::default())
            .unwrap_or_else(|error| panic!("{case}: {error}"));
    }
}

#[test]
fn slashed_graces_are_engravable_in_repeat_endings() {
    let source = r#"\version "2.26.0"
\language "english"
\header { tagline = ##f }
mel.1 = { c''1 }
mel.2 = { \slashedGrace { d''8 } c''1 }
mel.3 = { \slashedGrace { d''8 } c''1 }
mel = {
  \clef treble \key c \major \time 4/4
  \repeat volta 2 { \mel.1 | }
  \alternative { { \mel.2 | } { \mel.3 | } }
  \bar "|."
}
\score { \new Staff \with { midiInstrument = "violin" } \mel \layout {} \midi {} }
"#;
    let verdict = strict::check_source(source).expect("strict source parses");
    assert!(verdict.errors.is_empty(), "{}", shown(&verdict.errors));
    assert!(verdict.engravable, "{}", shown(&verdict.warnings));
    assert!(
        verdict
            .warnings
            .iter()
            .all(|warning| warning.code != "later"),
        "{}",
        shown(&verdict.warnings)
    );
    ariolos_engrave::engrave(source, &Default::default()).expect("slashed graces in both endings");
}

#[test]
fn slashed_graces_keep_the_existing_grace_guards() {
    for (bar, code, what) in [
        (r"\slashedGrace d''8 c''1", "L1.syntax", "grace:braces"),
        (
            r"\grace { \slashedGrace { d''8 } } c''1",
            "music.unsupported",
            "grace:nested",
        ),
        (
            r"\slashedGrace { \grace { d''8 } } c''1",
            "music.unsupported",
            "grace:nested",
        ),
        (
            r"\slashedGrace { << { d''8 } \\ { fs''8 } >> } c''1",
            "music.unsupported",
            "grace:nested",
        ),
        (r"\slashedGrace { d''8~ } d''1", "music.tie", "tie:grace"),
        (
            r"c''2~ \slashedGrace { c''8 } c''2",
            "music.tie",
            "tie:grace",
        ),
    ] {
        let verdict = strict::check_source(&grace_score(bar, r"\mel.1 |"))
            .expect("source parses before the gate checks it");
        assert!(!verdict.engravable, "{bar}");
        assert!(
            !verdict.errors.is_empty()
                && verdict
                    .errors
                    .iter()
                    .all(|error| { error.code == code && error.what.as_deref() == Some(what) }),
            "{bar}: {}",
            shown(&verdict.errors)
        );
    }
}

#[test]
fn glissando_and_trill_span_fixtures_engrave_without_warnings() {
    for name in ["glissando", "trill-span"] {
        let source = std::fs::read_to_string(
            here().join(format!("../ariolos-engrave/tests/fixtures/m8/{name}.ly")),
        )
        .unwrap();
        let v = strict::check_source(&source).unwrap();
        assert!(v.errors.is_empty(), "{name}: {}", shown(&v.errors));
        assert!(v.warnings.is_empty(), "{name}: {}", shown(&v.warnings));
        assert!(v.engravable);
        let (_, warnings) = ariolos_engrave::engrave(&source, &Default::default()).unwrap();
        assert!(warnings.is_empty(), "{name}: {warnings:?}");
    }
}
