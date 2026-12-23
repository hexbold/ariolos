//! The structure transforms (`tree`, `unfold`, `heads`) on their fixtures.
//!
//! The structure stage is guard, read and the transforms of `transforms::ORDER` up to and
//! including `heads`, then the printed model (print, parse, print: a fixpoint).
//!
//! - `tests/fixtures/{tree,unfold,heads}/<case>/in.ly` converts to `out.ly` with the report in
//!   `report.json`; the whole import of `in.ly` gives `out.ly` as well (the inputs are strict
//!   in everything but what the case is about, so no later transform touches them).
//! - `tests/fixtures/{tree,unfold,heads,bars}/refuse/<code>.ly` is refused with `<code>` first.
//! - `tests/fixtures/bars/<case>/in.ly` (music outside bar variables, cut into bars by `tree`)
//!   converts through the whole import to `out.ly` with its report in `report.json`, and
//!   `out.ly` imports to itself. Such a file is never strict otherwise, so the later
//!   transforms always have work too. No comment line is lost or doubled. A case of
//!   `WHOLE_REFUSED` has no `out.ly`: the strict check refuses it at a named place.
//! - The 198 engraver fixtures, already strict, pass the structure stage unchanged.
//!
//! `LYIMPORT_BLESS=1` rewrites `out.ly` and `report.json` from the current output (review the
//! diff; `LYIMPORT_CASE=<group/case>` limits a run to one case). `LYIMPORT_FILE=<path>` with `-- --ignored structure_stage_of_a_file` prints the stage's
//! output for any file, `model_of_a_file` the model as read (development aids for real pieces).

use std::path::{Path, PathBuf};

use ariolos_import::{BarLabel, ReportEntry};
use ariolos_lyimport::{guard, import_ly, read, transforms, LyError, Options};
use ariolos_score::{parse_detailed, print_score};
use serde_json::{json, Value};

const TRANSFORMS: &[&str] = &["tree", "unfold", "heads"];

/// Fixture groups converted through the whole import.
const WHOLE: &[&str] = &["bars"];

/// Cases the whole import refuses for a reason outside the structure transforms, with the
/// code. The test fails once such a case converts, so the entry goes then.
const WHOLE_IMPORT_GAPS: &[(&str, &str)] = &[
    // Strict notation has no `\tuplet` span, and no transform splits it into its groups.
    ("unfold/multibar-tuplet", "L1.syntax"),
];

/// Cases of a [`WHOLE`] group the strict check refuses, with the code and the place: the place
/// shows where the structure stage put the refused construct. They have no `out.ly`.
const WHOLE_REFUSED: &[(&str, &str, &str)] = &[
    // `\xNote` is not part of strict notation; refused in the bar, so it stayed with its music
    // and did not become part of the assembly head.
    ("bars/xnote-start", "music.unsupported", "staffA.1"),
];

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

/// The structure stage: the printed model and the report, or the refusal.
fn structure(src: &str) -> Result<(String, Vec<ReportEntry>), LyError> {
    guard::check(src)?;
    let mut doc = read::read(src, &Options::default())?;
    for (name, transform) in transforms::ORDER {
        transform(&mut doc)?;
        if *name == "heads" {
            break;
        }
    }
    let text = print_score(&doc.score).expect("the model prints");
    let again = print_score(
        &parse_detailed(&text)
            .expect("the printed model parses")
            .score,
    )
    .expect("the parsed model prints");
    assert_eq!(text, again, "print, parse, print is a fixpoint");
    Ok((text, doc.report.entries()))
}

fn report_json(entries: &[ReportEntry]) -> Value {
    Value::Array(
        entries
            .iter()
            .map(|e| {
                let bars: Vec<String> = e
                    .bars
                    .iter()
                    .map(|b| match b {
                        BarLabel::Label(s) => s.clone(),
                        other => format!("{other:?}"),
                    })
                    .collect();
                json!({"code": e.code, "count": e.count, "bars": bars, "details": e.details})
            })
            .collect(),
    )
}

/// The cases of a fixture group; `LYIMPORT_CASE=<group/case>` keeps only that one (to bless
/// one case without touching the others).
fn cases(transform: &str) -> Vec<PathBuf> {
    let only = std::env::var("LYIMPORT_CASE").ok();
    let mut out: Vec<PathBuf> = std::fs::read_dir(root().join(transform))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.join("in.ly").is_file())
        .filter(|p| {
            only.as_deref().is_none_or(|o| {
                o == format!("{transform}/{}", p.file_name().unwrap().to_string_lossy())
            })
        })
        .collect();
    out.sort();
    out
}

fn one_case() -> bool {
    std::env::var_os("LYIMPORT_CASE").is_some()
}

fn bless() -> bool {
    std::env::var_os("LYIMPORT_BLESS").is_some()
}

fn read_text(p: &Path) -> String {
    std::fs::read_to_string(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

#[test]
fn fixtures_convert() {
    let mut failures = Vec::new();
    let mut count = 0;
    for transform in TRANSFORMS {
        for dir in cases(transform) {
            count += 1;
            let case = format!("{transform}/{}", dir.file_name().unwrap().to_string_lossy());
            let src = read_text(&dir.join("in.ly"));
            let (text, report) = match structure(&src) {
                Ok(r) => r,
                Err(e) => {
                    failures.push(format!("{case}: {e}"));
                    continue;
                }
            };
            let report = serde_json::to_string_pretty(&report_json(&report)).unwrap() + "\n";
            if bless() {
                std::fs::write(dir.join("out.ly"), &text).unwrap();
                std::fs::write(dir.join("report.json"), &report).unwrap();
                continue;
            }
            if text != read_text(&dir.join("out.ly")) {
                failures.push(format!("{case}: text differs from out.ly"));
            }
            if report != read_text(&dir.join("report.json")) {
                failures.push(format!(
                    "{case}: report differs from report.json:\n{report}"
                ));
            }
        }
    }
    assert!(
        count >= 3 * 3 || one_case(),
        "fixtures are missing: {count}"
    );
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The whole import keeps the stage's result: the later transforms find nothing to change and
/// the checks pass.
#[test]
fn fixtures_pass_the_whole_import() {
    let mut failures = Vec::new();
    for transform in TRANSFORMS {
        for dir in cases(transform) {
            let case = format!("{transform}/{}", dir.file_name().unwrap().to_string_lossy());
            let src = read_text(&dir.join("in.ly"));
            let gap = WHOLE_IMPORT_GAPS
                .iter()
                .find(|(c, _)| *c == case)
                .map(|(_, code)| *code);
            match (import_ly(&src, &Options::default()), gap) {
                (Err(LyError::Refused(v)), Some(code)) if v[0].code == code => {}
                (_, Some(code)) => failures.push(format!("{case}: no longer refused as {code}")),
                (Err(e), None) => failures.push(format!("{case}: {e}")),
                (Ok(r), None) => {
                    if r.text != read_text(&dir.join("out.ly")) {
                        failures.push(format!("{case}: the whole import differs from out.ly"));
                    }
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn refusals_name_their_code() {
    let mut failures = Vec::new();
    let mut count = 0;
    for transform in TRANSFORMS.iter().chain(WHOLE) {
        let dir = root().join(transform).join("refuse");
        let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e == "ly"))
            .collect();
        files.sort();
        for path in files {
            count += 1;
            let stem = path.file_stem().unwrap().to_string_lossy().to_string();
            let code = stem.split("--").next().unwrap().to_string();
            match structure(&read_text(&path)) {
                Err(LyError::Refused(v)) if v[0].code == code => {}
                Err(e) => failures.push(format!("{transform}/{stem}: {e}")),
                Ok(_) => failures.push(format!("{transform}/{stem}: converted")),
            }
        }
    }
    assert!(count >= 12, "refusal cases are missing: {count}");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn whole_fixtures_convert() {
    let mut failures = Vec::new();
    let mut count = 0;
    for group in WHOLE {
        for dir in cases(group) {
            count += 1;
            let case = format!("{group}/{}", dir.file_name().unwrap().to_string_lossy());
            let src = read_text(&dir.join("in.ly"));
            if let Some(&(_, code, at)) = WHOLE_REFUSED.iter().find(|(c, ..)| *c == case) {
                match import_ly(&src, &Options::default()) {
                    Err(LyError::Refused(v))
                        if v[0].code == code && v[0].at.as_deref() == Some(at) => {}
                    other => {
                        failures.push(format!("{case}: not refused as {code} at {at}: {other:?}"))
                    }
                }
                continue;
            }
            let got = match import_ly(&src, &Options::default()) {
                Ok(r) => r,
                Err(e) => {
                    failures.push(format!("{case}: {e:?}"));
                    continue;
                }
            };
            let report = serde_json::to_string_pretty(&report_json(&got.report)).unwrap() + "\n";
            if bless() {
                std::fs::write(dir.join("out.ly"), &got.text).unwrap();
                std::fs::write(dir.join("report.json"), &report).unwrap();
                continue;
            }
            if got.text != read_text(&dir.join("out.ly")) {
                failures.push(format!("{case}: text differs from out.ly"));
            }
            if report != read_text(&dir.join("report.json")) {
                failures.push(format!(
                    "{case}: report differs from report.json:\n{report}"
                ));
            }
            match import_ly(&got.text, &Options::default()) {
                Ok(again) if again.text == got.text && again.report.is_empty() => {}
                Ok(again) => failures.push(format!(
                    "{case}: out.ly does not import to itself: {:?}",
                    again.report.iter().map(|e| &e.code).collect::<Vec<_>>()
                )),
                Err(e) => failures.push(format!("{case}: out.ly refused: {e:?}")),
            }
        }
    }
    assert!(count >= 8 || one_case(), "fixtures are missing: {count}");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A comment line without the stream names `comments` puts in front (`[alt] the third`).
fn untagged(line: &str) -> &str {
    match line.strip_prefix('[').and_then(|r| r.split_once("] ")) {
        Some((names, rest))
            if names
                .split(", ")
                .all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_alphanumeric())) =>
        {
            rest
        }
        _ => line,
    }
}

/// The comment lines of a text, each trimmed, sorted: `%{ %}` gives one per line; stream
/// names in front of a line are left out.
fn comment_lines(src: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for t in ariolos_lex::tokenize(src) {
        match t.kind {
            ariolos_lex::Kind::LineComment => {
                out.push(untagged(t.text.trim_start_matches('%').trim()).to_string());
            }
            ariolos_lex::Kind::BlockComment => {
                let inner = t.text.trim_start_matches("%{").trim_end_matches("%}");
                out.extend(
                    inner
                        .lines()
                        .map(str::trim)
                        .filter(|l| !l.is_empty())
                        .map(str::to_string),
                );
            }
            _ => {}
        }
    }
    out.sort();
    out
}

/// Cutting music into bars (and multi-bar variables) moves comments, but every comment line
/// stays, once.
#[test]
fn fixtures_keep_every_comment() {
    let mut failures = Vec::new();
    for group in WHOLE.iter().chain(&["tree", "unfold"]) {
        for dir in cases(group) {
            let case = format!("{group}/{}", dir.file_name().unwrap().to_string_lossy());
            if WHOLE_REFUSED.iter().any(|(c, ..)| *c == case) {
                continue;
            }
            let before = comment_lines(&read_text(&dir.join("in.ly")));
            let after = comment_lines(&read_text(&dir.join("out.ly")));
            if before != after {
                failures.push(format!("{case}: {before:?} became {after:?}"));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Strict files pass the structure stage as they are: same model, empty report.
#[test]
fn strict_files_pass_unchanged() {
    let fixtures =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../ariolos-engrave/tests/fixtures");
    let mut failures = Vec::new();
    let mut count = 0;
    for dir in ["m1", "m2", "m3", "m4"] {
        for entry in std::fs::read_dir(fixtures.join(dir)).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|e| e != "ly") {
                continue;
            }
            count += 1;
            let name = path.file_name().unwrap().to_string_lossy().to_string();
            let src = read_text(&path);
            let mut doc = read::read(&src, &Options::default()).unwrap();
            let as_read = doc.score.clone();
            for (t, transform) in transforms::ORDER {
                if let Err(e) = transform(&mut doc) {
                    failures.push(format!("{name}: {t}: {e}"));
                    break;
                }
                if *t == "heads" {
                    break;
                }
            }
            if !doc.report.is_empty() {
                let codes: Vec<String> = doc.report.entries().into_iter().map(|e| e.code).collect();
                failures.push(format!("{name}: report {codes:?}"));
            } else if doc.score != as_read {
                failures.push(format!("{name}: model changed without a report"));
            }
        }
    }
    assert_eq!(count, 198, "the engraver fixtures changed in number");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
#[ignore = "development aid: LYIMPORT_FILE=<path>"]
fn model_of_a_file() {
    let Some(path) = std::env::var_os("LYIMPORT_FILE") else {
        return;
    };
    let src = std::fs::read_to_string(&path).unwrap();
    match read::read(&src, &Options::default()) {
        Ok(doc) => println!("{}", doc.score.to_canonical_json().unwrap()),
        Err(e) => eprintln!("{e}"),
    }
}

#[test]
#[ignore = "development aid: LYIMPORT_FILE=<path>"]
fn structure_stage_of_a_file() {
    let Some(path) = std::env::var_os("LYIMPORT_FILE") else {
        return;
    };
    let src = std::fs::read_to_string(&path).unwrap();
    match structure(&src) {
        Ok((text, report)) => {
            println!("{text}");
            eprintln!("{}", serde_json::to_string(&report_json(&report)).unwrap());
        }
        Err(e) => {
            if let LyError::Refused(v) = &e {
                for i in v {
                    eprintln!("refused {} line {:?} at {:?}", i.code, i.line, i.at);
                }
            }
            eprintln!("{e}");
        }
    }
}
