//! Rewrites for LilyPond files from outside (`guard::rewrite`, the transform `ties`, the strict
//! check's lyrics, keyless timpani and undefined references), through the whole import.
//!
//! - `tests/fixtures/{guard,scores,ties,strict}/<case>/in.ly` imports to `out.ly` with the
//!   report in `report.json`; `out.ly` imports to itself; every comment line is kept once.
//!   `guard::rewrite` keeps the input's lines and its comments in order, and a second pass
//!   finds nothing.
//! - `tests/fixtures/<area>/refuse/<code>[--case].ly` is refused with `<code>` first.
//! - With LilyPond on the path (skipped without it), LilyPond's output of `in.ly` and `out.ly`
//!   agrees as the case's `lilypond` file says: `same` (pages and notes, the default),
//!   `notes` (MIDI notes: a page-size setting or a part book went), `onsets` (note-ons only:
//!   `\articulate` shortened the original's notes), `pages` (`\unfoldRepeats` went).
//!
//! `LYIMPORT_BLESS=1` rewrites `out.ly` and `report.json` (with `LYIMPORT_CASE=<area>/<case>`
//! only that case; review the diff). `LYIMPORT_LIST=<file>` (one path per line) with
//! `-- --ignored corpus_outcomes` prints one JSON line per file.

mod support;

use std::path::{Path, PathBuf};
use std::process::Command;

use ariolos_import::{BarLabel, ReportEntry};
use ariolos_lyimport::{guard, import_ly, strict, LyError, LyImport, Options};
use serde_json::{json, Value};

const AREAS: &[&str] = &["guard", "scores", "ties", "strict"];

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn read_text(p: &Path) -> String {
    std::fs::read_to_string(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

/// The import, which runs `guard::rewrite` first (`lib.rs`).
fn import(src: &str) -> Result<LyImport, LyError> {
    import_ly(src, &Options::default())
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

fn cases() -> Vec<PathBuf> {
    let mut out = Vec::new();
    for area in AREAS {
        let dir = root().join(area);
        let rd = std::fs::read_dir(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
        out.extend(
            rd.map(|e| e.unwrap().path())
                .filter(|p| p.is_dir() && p.join("in.ly").is_file()),
        );
    }
    out.sort();
    out
}

/// `area/case`.
fn label(dir: &Path) -> String {
    let case = dir.file_name().unwrap().to_string_lossy();
    let area = dir.parent().unwrap().file_name().unwrap().to_string_lossy();
    format!("{area}/{case}")
}

/// Blessing is on, for this case (`LYIMPORT_CASE` narrows it to one).
fn bless(case: &str) -> bool {
    std::env::var_os("LYIMPORT_BLESS").is_some()
        && std::env::var("LYIMPORT_CASE").map_or(true, |c| c == case)
}

/// Every comment of a text, trimmed, in order.
fn comments(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    ariolos_lex::tokenize(text)
        .into_iter()
        .filter(|t| {
            matches!(
                t.kind,
                ariolos_lex::Kind::LineComment | ariolos_lex::Kind::BlockComment
            )
        })
        .map(|t| {
            chars[t.start..t.end]
                .iter()
                .collect::<String>()
                .trim()
                .to_string()
        })
        .collect()
}

/// The comment lines of a text, trimmed and sorted.
fn comment_lines(text: &str) -> Vec<String> {
    let mut out: Vec<String> = comments(text)
        .iter()
        .flat_map(|c| c.lines().map(|l| l.trim().to_string()).collect::<Vec<_>>())
        .filter(|l| !l.is_empty())
        .collect();
    out.sort();
    out
}

#[test]
fn fixtures_convert() {
    let mut failures = Vec::new();
    let all = cases();
    for dir in &all {
        let case = label(dir);
        let src = read_text(&dir.join("in.ly"));
        let r = match import(&src) {
            Ok(r) => r,
            Err(e) => {
                failures.push(format!("{case}: {e}"));
                continue;
            }
        };
        let report = serde_json::to_string_pretty(&report_json(&r.report)).unwrap() + "\n";
        if bless(&case) {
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
        match import_ly(&r.text, &Options::default()) {
            Ok(again) if again.text == r.text && again.report.is_empty() => {}
            Ok(_) => failures.push(format!("{case}: out.ly does not import to itself")),
            Err(e) => failures.push(format!("{case}: out.ly: {e}")),
        }
        if comment_lines(&src) != comment_lines(&r.text) {
            failures.push(format!("{case}: comment lines changed"));
        }
        if let Some(rw) = guard::rewrite(&src) {
            if rw.text.lines().count() != src.lines().count()
                || comments(&rw.text) != comments(&src)
            {
                failures.push(format!("{case}: the rewrite moved lines or comments"));
            }
            if guard::rewrite(&rw.text).is_some() {
                failures.push(format!("{case}: a second rewrite finds more"));
            }
        }
    }
    assert!(all.len() >= 12, "fixtures are missing: {}", all.len());
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn refusals_name_their_code() {
    let mut failures = Vec::new();
    let mut files: Vec<PathBuf> = Vec::new();
    for area in AREAS {
        let dir = root().join(area).join("refuse");
        let rd = std::fs::read_dir(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
        files.extend(
            rd.map(|e| e.unwrap().path())
                .filter(|p| p.extension().is_some_and(|e| e == "ly")),
        );
    }
    files.sort();
    for path in &files {
        let stem = path.file_stem().unwrap().to_string_lossy().to_string();
        let code = stem.split("--").next().unwrap().to_string();
        match import(&read_text(path)) {
            Err(LyError::Refused(v)) if v[0].code == code => {}
            Err(e) => failures.push(format!("{stem}: {e}")),
            Ok(_) => failures.push(format!("{stem}: converted")),
        }
    }
    assert!(
        files.len() >= 20,
        "refusal cases are missing: {}",
        files.len()
    );
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The rewrite keeps every refusal's line: a refused rewritten file names the input's lines.
#[test]
fn a_refused_rewrite_keeps_its_lines() {
    let src = "\\version \"2.26.0\"\n\\include \"english.ly\"\n#(set-global-staff-size 16)\n\\header { tagline = ##f }\nx = #(display 1)\n";
    let Err(LyError::Refused(v)) = import(src) else {
        panic!("not refused");
    };
    assert_eq!((v[0].code.as_str(), v[0].line), ("scheme", Some(5)));
}

/// Strict on its own: these rules and their negative controls.
#[test]
fn strict_reads_later_lyrics_keyless_timpani_and_undefined_references() {
    let base = |verse: &str, timpani_head: &str, horn_change: &str| {
        format!(
            "\\version \"2.26.0\"\n\\language \"english\"\n\\header {{ tagline = ##f }}\nhn.1 = {{ c''1 }}\ntp.1 = {{ c1 }}\nhn.2 = {{ d''1 }}\ntp.2 = {{ d1 }}\nverse = \\lyricmode {{ {verse} }}\nhorn = {{ \\clef treble \\key c \\major \\time 4/4 \\hn.1 | {horn_change}\\hn.2 | }}\ntimpani = {{ \\clef bass {timpani_head}\\time 4/4 \\tp.1 | \\tp.2 | }}\n\\score {{ << \\new Staff \\with {{ instrumentName = \"Horn\" shortInstrumentName = \"Hn.\" midiInstrument = \"french horn\" }} \\new Voice = \"horn\" \\horn \\new Lyrics \\lyricsto \"horn\" \\verse \\new Staff \\with {{ instrumentName = \"Timpani\" shortInstrumentName = \"Timp.\" midiInstrument = \"timpani\" }} \\timpani >> \\layout {{}} \\midi {{}} }}\n"
        )
    };
    let verdict = |src: &str| strict::check_source(src).expect("parses");
    let codes = |v: &[ariolos_lyimport::Issue]| -> Vec<String> {
        v.iter().map(|i| i.code.clone()).collect()
    };
    // plain verse, keyless timpani, a key change in the horn: strict and engravable
    let plain = verdict(&base("la la", "", "\\key d \\major "));
    assert!(plain.errors.is_empty(), "{:?}", plain.errors);
    // Verse numbers and both elision spellings are drawn, with no warning.
    for verse in [
        "\\set stanza = \"1.\" la la",
        "\\set Lyrics.stanza = \"10.\" la la",
        "la~la la",
        "\"la~la\" la",
    ] {
        let v = verdict(&base(verse, "", ""));
        assert!(v.errors.is_empty(), "{verse}: {:?}", v.errors);
        assert!(
            !codes(&v.warnings).contains(&"later".to_string()),
            "{verse}"
        );
        assert!(v.engravable, "{verse}");
    }
    // Boolean melisma settings are strict and engravable.
    let pending = verdict(&base(
        "la \\set ignoreMelismata = ##t la \\unset ignoreMelismata",
        "",
        "",
    ));
    assert!(pending.errors.is_empty(), "{:?}", pending.errors);
    assert!(!codes(&pending.warnings).contains(&"later".to_string()));
    assert!(pending.engravable, "{:?}", pending.warnings);
    // other commands in a verse: lyrics.form, naming the command or the property
    for (verse, what) in [
        ("\\skip 4 la", "\\skip"),
        ("la \\set fontSize = 2 la", "fontSize"),
        ("\\set stanzas = \"x\" la la", "stanzas"),
        ("\\set stanza = \\markup { \"1.\" } la la", "lyrics:stanza"),
    ] {
        let v = verdict(&base(verse, "", ""));
        assert_eq!(codes(&v.errors), ["lyrics.form"], "{verse}");
        assert_eq!(v.errors[0].what.as_deref(), Some(what), "{verse}");
    }
    // a timpani staff that writes a key shares the key changes: missing one is an error
    let keyed = verdict(&base("la la", "\\key c \\major ", "\\key d \\major "));
    assert_eq!(codes(&keyed.errors), ["bar.placement"]);
    let both = base("la la", "\\key c \\major ", "\\key d \\major ")
        .replace("\\tp.1 | \\tp.2", "\\tp.1 | \\key d \\major \\tp.2");
    assert!(verdict(&both).errors.is_empty());
    // a pitched staff is never exempt: without a key it is `asm.shape`, without the change
    // `bar.placement`
    let cello =
        |head: &str| base("la la", head, "\\key d \\major ").replace("\"timpani\"", "\"cello\"");
    assert!(codes(&verdict(&cello("")).errors).contains(&"asm.shape".to_string()));
    assert_eq!(
        codes(&verdict(&cello("\\key c \\major ")).errors),
        ["bar.placement"]
    );
    // a reference to no variable in `\score`
    let undefined = base("la la", "", "").replace("\\timpani >>", "\\gong >>");
    let v = verdict(&undefined);
    let at = v
        .errors
        .iter()
        .find(|i| i.code == "asm.undefined")
        .expect("asm.undefined");
    assert_eq!((at.at.as_deref(), at.line), (Some("gong"), Some(11)));
}

// ---- LilyPond ----------------------------------------------------------------------------------

/// What LilyPond makes of a file: its MIDI (the one MIDI file it writes) and its SVG pages,
/// each as its drawn groups sorted.
struct Engraved {
    midi: Option<Vec<u8>>,
    pages: Vec<Vec<String>>,
}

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
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .collect();
    files.sort();
    let has = |p: &PathBuf, ext: &str| p.extension().is_some_and(|e| e == ext);
    let pages = files
        .iter()
        .filter(|p| has(p, "svg"))
        .map(|p| {
            let mut groups: Vec<String> = read_text(p)
                .split_inclusive("</g>\n")
                .map(str::to_string)
                .collect();
            groups.sort();
            groups
        })
        .collect();
    let midis: Vec<&PathBuf> = files
        .iter()
        .filter(|p| has(p, "midi") || has(p, "mid"))
        .collect();
    let midi = match midis.as_slice() {
        [one] => std::fs::read(one).ok(),
        _ => None,
    };
    Some(Engraved { midi, pages })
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

#[test]
fn lilypond_engraves_and_plays_in_and_out_alike() {
    if !support::has_lilypond() {
        eprintln!("LilyPond 2.26 or later not found: skipped");
        return;
    }
    let scratch = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("lyimport-corpus");
    let mut failures = Vec::new();
    for dir in cases() {
        let case = label(&dir);
        let check = std::fs::read_to_string(dir.join("lilypond"))
            .map_or_else(|_| "same".to_string(), |s| s.trim().to_string());
        let tag = case.replace('/', "-");
        let a = lilypond(&dir.join("in.ly"), &scratch.join(format!("{tag}-in")));
        let b = lilypond(&dir.join("out.ly"), &scratch.join(format!("{tag}-out")));
        let (Some(a), Some(b)) = (a, b) else {
            failures.push(format!("{case}: LilyPond failed"));
            continue;
        };
        if matches!(check.as_str(), "same" | "pages") && a.pages != b.pages {
            failures.push(format!("{case}: the pages differ"));
        }
        if check == "pages" {
            continue;
        }
        let (Some(x), Some(y)) = (a.midi, b.midi) else {
            failures.push(format!("{case}: LilyPond made no MIDI"));
            continue;
        };
        let (x, y) = (notes(&x), notes(&y));
        let onsets = |v: &[(usize, u64, bool, u8, u8)]| -> Vec<(usize, u64, u8)> {
            v.iter().filter(|n| n.2).map(|n| (n.0, n.1, n.3)).collect()
        };
        let differ = if check == "onsets" {
            onsets(&x) != onsets(&y)
        } else {
            x != y
        };
        if differ {
            failures.push(format!("{case}: notes differ"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Development aid: one JSON line per file of `LYIMPORT_LIST` (or `LYIMPORT_FILE`):
/// `{"file", "exit": 0 | 2 | 3, "check", "report", "warnings" | "refusals"}`. With
/// `LYIMPORT_OUT=<dir>` (an absolute path) a converted text goes to `<dir>/<file stem>.out.ly`.
#[test]
#[ignore = "development aid: LYIMPORT_FILE=<path> or LYIMPORT_LIST=<file>"]
fn corpus_outcomes() {
    let paths: Vec<String> = match (
        std::env::var("LYIMPORT_FILE"),
        std::env::var("LYIMPORT_LIST"),
    ) {
        (Ok(p), _) => vec![p],
        (_, Ok(list)) => read_text(Path::new(&list))
            .lines()
            .filter(|l| !l.is_empty())
            .map(str::to_string)
            .collect(),
        _ => return,
    };
    let issue = |i: &ariolos_lyimport::Issue| json!({"code": i.code, "at": i.at, "line": i.line});
    for path in paths {
        let Ok(src) = std::fs::read_to_string(&path) else {
            println!("{}", json!({"file": path, "exit": 2}));
            continue;
        };
        let line = match import_ly(&src, &Options::default()) {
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
                json!({
                    "file": path,
                    "exit": 0,
                    "check": {"engravable": r.engravable, "notation": "same", "sound": "same"},
                    "report": report_json(&r.report),
                    "warnings": r.warnings.iter().map(issue).collect::<Vec<_>>(),
                })
            }
            Err(LyError::Refused(v)) => json!({
                "file": path,
                "exit": 3,
                "refusals": v.iter().map(issue).collect::<Vec<_>>(),
            }),
            Err(LyError::Failed(f)) => {
                json!({"file": path, "exit": 2, "stderr": format!("{:?}", f.code)})
            }
        };
        println!("{line}");
    }
}
