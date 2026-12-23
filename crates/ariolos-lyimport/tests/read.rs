//! The read stage (`read.rs`) on its fixtures.
//!
//! - `tests/fixtures/read/<case>/in.ly` imports to `out.ly` with the report in `report.json`.
//! - `tests/fixtures/read/read-<case>/in.ly`, references in octave entry written out
//!   (`expand_references`, as the import does) and read, prints as `read.ly` with the read
//!   stage's report in `report.json`; the written-out text keeps every line and comment.
//! - `tests/fixtures/read/refuse/<code>.ly` is refused with `<code>` first.
//! - With LilyPond on the path (skipped without it), LilyPond engraves `in.ly` and `out.ly` (or
//!   `read.ly`) to the same pages and plays the same notes: the read stage reads pitches as
//!   LilyPond does. The same holds for the `tests/fixtures/heads` cases, whose commands and
//!   repeats the transform `heads` moves.
//!
//! `LYIMPORT_BLESS=1` rewrites `out.ly`, `read.ly` and `report.json` from the current output
//! (review the diff). `LYIMPORT_FILE=<path>` with `-- --ignored model_of_a_file`
//! prints the export parse's model as JSON (a development aid).

mod support;

use std::path::{Path, PathBuf};
use std::process::Command;

use ariolos_import::{BarLabel, ReportEntry};
use ariolos_lyimport::read::expand_references;
use ariolos_lyimport::{import_ly, read, LyError, Options};
use serde_json::{json, Value};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/read")
}

fn bless() -> bool {
    std::env::var_os("LYIMPORT_BLESS").is_some()
}

fn read_text(p: &Path) -> String {
    std::fs::read_to_string(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

fn label(dir: &Path) -> String {
    dir.file_name().unwrap().to_string_lossy().to_string()
}

/// A read-stage case (`read-…`): `read.ly` instead of `out.ly`.
fn read_case(dir: &Path) -> bool {
    label(dir).starts_with("read-")
}

/// The case directories, read-stage cases or the others.
fn cases(expand: bool) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(root())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.join("in.ly").is_file() && read_case(p) == expand)
        .collect();
    out.sort();
    out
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

/// Every comment of a text, in order.
fn comments(text: &str) -> Vec<&str> {
    ariolos_lex::tokenize(text)
        .into_iter()
        .filter(|t| {
            matches!(
                t.kind,
                ariolos_lex::Kind::LineComment | ariolos_lex::Kind::BlockComment
            )
        })
        .map(|t| {
            let start = text
                .char_indices()
                .nth(t.start)
                .map_or(text.len(), |(b, _)| b);
            let end = text
                .char_indices()
                .nth(t.end)
                .map_or(text.len(), |(b, _)| b);
            text[start..end].trim()
        })
        .collect()
}

#[test]
fn fixtures_convert() {
    let mut failures = Vec::new();
    let all = cases(false);
    for dir in &all {
        let case = label(dir);
        let src = read_text(&dir.join("in.ly"));
        let r = match import_ly(&src, &Options::default()) {
            Ok(r) => r,
            Err(e) => {
                failures.push(format!("{case}: {e}"));
                continue;
            }
        };
        let report = serde_json::to_string_pretty(&report_json(&r.report)).unwrap() + "\n";
        if bless() {
            std::fs::write(dir.join("out.ly"), &r.text).unwrap();
            std::fs::write(dir.join("report.json"), &report).unwrap();
            continue;
        }
        if r.text != read_text(&dir.join("out.ly")) {
            failures.push(format!("{case}: text differs from out.ly"));
        }
        if report != read_text(&dir.join("report.json")) {
            failures.push(format!("{case}: report differs:\n{report}"));
        }
        // A converted file converts to itself.
        match import_ly(&r.text, &Options::default()) {
            Ok(again) if again.text == r.text && again.report.is_empty() => {}
            Ok(_) => failures.push(format!("{case}: out.ly does not import to itself")),
            Err(e) => failures.push(format!("{case}: out.ly: {e}")),
        }
    }
    assert!(all.len() >= 2, "fixtures are missing: {}", all.len());
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The read stage of `src` as the import runs it: references written out, then read.
fn read_stage(src: &str) -> Result<(String, Vec<ReportEntry>, Option<String>), LyError> {
    let expanded = expand_references(src);
    let text = expanded.as_ref().map_or(src, |e| e.text.as_str());
    let mut doc = read::read(text, &Options::default())?;
    if let Some(e) = &expanded {
        e.report(&mut doc.report);
    }
    let printed = ariolos_score::print_score(&doc.score).expect("the model prints");
    Ok((printed, doc.report.entries(), expanded.map(|e| e.text)))
}

#[test]
fn the_read_stage_reads_references() {
    let mut failures = Vec::new();
    let all = cases(true);
    for dir in &all {
        let case = label(dir);
        let src = read_text(&dir.join("in.ly"));
        let (printed, report, expanded) = match read_stage(&src) {
            Ok(r) => r,
            Err(e) => {
                failures.push(format!("{case}: {e}"));
                continue;
            }
        };
        let report = serde_json::to_string_pretty(&report_json(&report)).unwrap() + "\n";
        if bless() {
            std::fs::write(dir.join("read.ly"), &printed).unwrap();
            std::fs::write(dir.join("report.json"), &report).unwrap();
            continue;
        }
        if printed != read_text(&dir.join("read.ly")) {
            failures.push(format!("{case}: text differs from read.ly"));
        }
        if report != read_text(&dir.join("report.json")) {
            failures.push(format!("{case}: report differs:\n{report}"));
        }
        if let Some(text) = expanded {
            // Same lines, every comment once and in its order.
            if text.lines().count() != src.lines().count() || comments(&text) != comments(&src) {
                failures.push(format!("{case}: lines or comments changed"));
            }
            if expand_references(&text).is_some() {
                failures.push(format!("{case}: a second pass writes out more"));
            }
        }
    }
    assert!(all.len() >= 2, "fixtures are missing: {}", all.len());
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn refusals_name_their_code() {
    let mut failures = Vec::new();
    let mut files: Vec<PathBuf> = std::fs::read_dir(root().join("refuse"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "ly"))
        .collect();
    files.sort();
    for path in &files {
        let stem = path.file_stem().unwrap().to_string_lossy().to_string();
        let code = stem.split("--").next().unwrap().to_string();
        let src = read_text(path);
        let src = expand_references(&src).map_or(src, |e| e.text);
        match import_ly(&src, &Options::default()) {
            Err(LyError::Refused(v)) if v[0].code == code => {}
            Err(e) => failures.push(format!("{stem}: {e}")),
            Ok(_) => failures.push(format!("{stem}: converted")),
        }
    }
    assert!(files.len() >= 2, "refusal cases are missing");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// What LilyPond makes of a file: its MIDI, when it writes one, and its SVG pages, each as
/// its drawn groups sorted (LilyPond may write the groups of the same page in another order).
struct Engraved {
    midi: Option<Vec<u8>>,
    pages: Vec<Vec<String>>,
}

/// LilyPond on `path`, its output in `dir` (point and click off: the pages name no files).
fn lilypond(path: &Path, dir: &Path) -> Option<Engraved> {
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir).ok()?;
    let status = Command::new("lilypond")
        .args(["-s", "-dno-point-and-click", "-dbackend=svg", "-o"])
        .arg(dir.join("x"))
        .arg(path)
        .current_dir(dir)
        .status()
        .ok()?;
    if !status.success() {
        return None;
    }
    let mut svgs: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "svg"))
        .collect();
    svgs.sort();
    let pages = svgs
        .iter()
        .map(|p| {
            let text = read_text(p);
            let mut groups: Vec<String> =
                text.split_inclusive("</g>\n").map(str::to_string).collect();
            groups.sort();
            groups
        })
        .collect();
    Some(Engraved {
        midi: std::fs::read(dir.join("x.midi")).ok(),
        pages,
    })
}

/// Note events of an SMF as (track, tick, on, key, velocity), sorted.
fn notes(smf: &[u8]) -> Vec<(usize, u64, bool, u8, u8)> {
    fn var(body: &[u8], k: &mut usize) -> u64 {
        let mut v = 0u64;
        while *k < body.len() {
            let b = body[*k];
            *k += 1;
            v = (v << 7) | u64::from(b & 0x7f);
            if b & 0x80 == 0 {
                break;
            }
        }
        v
    }
    let mut out = Vec::new();
    let mut i = 14usize;
    let mut track = 0usize;
    while i + 8 <= smf.len() {
        let len = u32::from_be_bytes([smf[i + 4], smf[i + 5], smf[i + 6], smf[i + 7]]) as usize;
        let body = &smf[i + 8..(i + 8 + len).min(smf.len())];
        let (mut k, mut tick, mut running) = (0usize, 0u64, 0u8);
        while k < body.len() {
            tick += var(body, &mut k);
            let Some(&first) = body.get(k) else { break };
            let status = if first & 0x80 != 0 {
                k += 1;
                first
            } else {
                running
            };
            match status {
                0xff => {
                    k += 1;
                    let l = var(body, &mut k) as usize;
                    k += l;
                }
                0xf0 | 0xf7 => break,
                s => {
                    running = s;
                    let n = if matches!(s & 0xf0, 0xc0 | 0xd0) {
                        1
                    } else {
                        2
                    };
                    let data = body.get(k..k + n).unwrap_or(&[]);
                    k += n;
                    if matches!(s & 0xf0, 0x80 | 0x90) && data.len() == 2 {
                        let on = s & 0xf0 == 0x90 && data[1] > 0;
                        out.push((track, tick, on, data[0], if on { data[1] } else { 0 }));
                    }
                }
            }
        }
        track += 1;
        i += 8 + len;
    }
    out.sort();
    out
}

/// The `heads` fixtures (`tests/structure.rs` converts them), `in.ly` and `out.ly`.
fn heads_cases() -> Vec<PathBuf> {
    let dir = root().parent().unwrap().join("heads");
    let mut out: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.join("in.ly").is_file())
        .collect();
    out.sort();
    out
}

/// The comment lines of a text, trimmed and sorted.
fn comment_lines(text: &str) -> Vec<String> {
    let mut out: Vec<String> = comments(text)
        .into_iter()
        .flat_map(|c| c.lines().map(|l| l.trim().to_string()).collect::<Vec<_>>())
        .filter(|l| !l.is_empty())
        .collect();
    out.sort();
    out
}

/// Moving commands, repeats, voice roles and the music of an implicit score keeps every
/// comment line, once.
#[test]
fn fixtures_keep_every_comment_line() {
    let mut failures = Vec::new();
    let all = cases(false)
        .into_iter()
        .chain(cases(true))
        .chain(heads_cases());
    for dir in all {
        let other = if read_case(&dir) { "read.ly" } else { "out.ly" };
        let before = comment_lines(&read_text(&dir.join("in.ly")));
        let after = comment_lines(&read_text(&dir.join(other)));
        if before != after {
            failures.push(format!("{}: {before:?} became {after:?}", dir.display()));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn lilypond_engraves_and_plays_in_and_out_the_same() {
    if !support::has_lilypond() {
        eprintln!("LilyPond 2.26 or later not found: skipped");
        return;
    }
    let scratch = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("lyimport-read");
    let mut failures = Vec::new();
    let read_cases = cases(false).into_iter().chain(cases(true));
    let heads = heads_cases();
    assert!(
        heads.len() >= 8,
        "heads fixtures are missing: {}",
        heads.len()
    );
    let all = read_cases.map(|d| (label(&d), d)).chain(
        heads
            .into_iter()
            .map(|d| (format!("heads-{}", label(&d)), d)),
    );
    for (case, dir) in all {
        let other = if read_case(&dir) { "read.ly" } else { "out.ly" };
        let a = lilypond(&dir.join("in.ly"), &scratch.join(format!("{case}-in")));
        let b = lilypond(&dir.join(other), &scratch.join(format!("{case}-out")));
        let (Some(a), Some(b)) = (a, b) else {
            failures.push(format!("{case}: LilyPond failed"));
            continue;
        };
        if a.pages != b.pages {
            failures.push(format!("{case}: the pages differ"));
        }
        match (a.midi, b.midi) {
            (Some(x), Some(y)) if notes(&x) != notes(&y) => {
                failures.push(format!("{case}: notes differ"));
            }
            (Some(_), Some(_)) => {}
            // The input had no `\midi` (an implicit score; the transform `file` adds it).
            (None, Some(_)) if !read_case(&dir) => {}
            _ => failures.push(format!("{case}: LilyPond made no MIDI")),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
#[ignore = "development aid: LYIMPORT_FILE=<path>"]
fn model_of_a_file() {
    let Some(path) = std::env::var_os("LYIMPORT_FILE") else {
        return;
    };
    let src = std::fs::read_to_string(&path).unwrap();
    match ariolos_score::parse_export(&src) {
        Ok(ex) => println!(
            "{}",
            serde_json::to_string_pretty(&ex.parsed.score).unwrap()
        ),
        Err(e) => eprintln!("{e:?}"),
    }
}

/// Development aid: the import of `LYIMPORT_FILE` (one path per line in `LYIMPORT_LIST`):
/// `converted`, `refused <code>` or `failed`, and whether references were written out. With `LYIMPORT_OUT=<dir>` (an
/// absolute path) a converted text goes to `<dir>/<file stem>.out.ly`.
#[test]
#[ignore = "development aid: LYIMPORT_FILE=<path> or LYIMPORT_LIST=<file>"]
fn import_with_references_written_out() {
    let paths: Vec<String> = match (
        std::env::var("LYIMPORT_FILE"),
        std::env::var("LYIMPORT_LIST"),
    ) {
        (Ok(p), _) => vec![p],
        (_, Ok(list)) => read_text(Path::new(&list))
            .lines()
            .map(str::to_string)
            .collect(),
        _ => return,
    };
    for path in paths {
        let Ok(src) = std::fs::read_to_string(&path) else {
            continue;
        };
        let expanded = ariolos_lyimport::guard::check(&src)
            .ok()
            .and_then(|()| expand_references(&src));
        let outcome = match import_ly(&src, &Options::default()) {
            Ok(r) => {
                if let Some(dir) = std::env::var_os("LYIMPORT_OUT").filter(|d| !d.is_empty()) {
                    // cargo runs tests in the crate directory: a relative path would fill it.
                    assert!(
                        Path::new(&dir).is_absolute(),
                        "LYIMPORT_OUT must be absolute"
                    );
                    let stem = Path::new(&path).file_stem().unwrap().to_string_lossy();
                    std::fs::write(Path::new(&dir).join(format!("{stem}.out.ly")), &r.text)
                        .unwrap();
                }
                "converted".to_string()
            }
            Err(LyError::Refused(v)) => format!("refused {}", v[0].code),
            Err(LyError::Failed(f)) => format!("failed {:?}", f.code),
        };
        println!("{path}\t{}\t{outcome}", expanded.is_some());
    }
}
