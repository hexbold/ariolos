//! The detail transforms (`pitch`, `parts`, `spelling`, `slurs`, `voices`, `layout`, `file`,
//! `comments`) on their fixtures, through the whole import.
//!
//! - `tests/fixtures/{pitch,parts,spelling,slurs,voices,layout,file,comments}/<case>/in.ly` imports to
//!   `out.ly` with the report in `report.json`. Every `out.ly` is strict, means and sounds the
//!   same as `in.ly` (the import checks both), and imports to itself.
//! - `tests/fixtures/<transform>/refuse/<code>[--case].ly` is refused with `<code>` first.
//! - With LilyPond on the path, the LilyPond MIDI of every `in.ly` and `out.ly` is the same
//!   (a staff written as drums, `ly.drum_part`, plays its drum's key instead of its one pitch;
//!   with a lowercased `midiInstrument`, `ly.midi_name`, LilyPond's instrument equalizer may
//!   move that staff's velocities), and the slur fixtures engrave alike (skipped without it).
//!
//! `LYIMPORT_BLESS=1` rewrites `out.ly` and `report.json` from the current output (review the
//! diff; `LYIMPORT_CASE=<transform/case>` limits a run to one case). `LYIMPORT_FILE=<path>` with
//! `-- --ignored transforms_of_a_file` prints the model after all transforms, before the checks
//! (a development aid for real pieces).

mod support;

use std::path::{Path, PathBuf};
use std::process::Command;

use ariolos_import::{BarLabel, ReportEntry};
use ariolos_lyimport::{guard, import_ly, read, transforms, LyError, Options};
use ariolos_score::print_score;
use serde_json::{json, Value};

const TRANSFORMS: &[&str] = &[
    "pitch", "parts", "spelling", "slurs", "voices", "layout", "file", "comments",
];

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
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

/// The cases of a fixture group; `LYIMPORT_CASE=<transform/case>` keeps only that one (to
/// bless one case without touching the others).
fn cases(transform: &str) -> Vec<PathBuf> {
    let dir = root().join(transform);
    let rd = std::fs::read_dir(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    let only = std::env::var("LYIMPORT_CASE").ok();
    let mut out: Vec<PathBuf> = rd
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_dir() && p.join("in.ly").exists())
        .filter(|p| {
            only.as_deref().is_none_or(|o| {
                o == format!("{transform}/{}", p.file_name().unwrap().to_string_lossy())
            })
        })
        .collect();
    out.sort();
    out
}

fn refusals(transform: &str) -> Vec<PathBuf> {
    let dir = root().join(transform).join("refuse");
    let rd = std::fs::read_dir(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    let mut out: Vec<PathBuf> = rd
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "ly"))
        .collect();
    out.sort();
    out
}

fn bless() -> bool {
    std::env::var_os("LYIMPORT_BLESS").is_some()
}

fn name(case: &Path) -> String {
    let t = case
        .parent()
        .unwrap()
        .file_name()
        .unwrap()
        .to_string_lossy();
    format!("{t}/{}", case.file_name().unwrap().to_string_lossy())
}

#[test]
fn detail_fixtures_convert() {
    let mut failures = Vec::new();
    let mut seen = 0;
    for t in TRANSFORMS {
        for case in cases(t) {
            seen += 1;
            let label = name(&case);
            let src = std::fs::read_to_string(case.join("in.ly")).unwrap();
            let got = match import_ly(&src, &Options::default()) {
                Ok(r) => r,
                Err(e) => {
                    failures.push(format!("{label}: {e:?}"));
                    continue;
                }
            };
            let report = report_json(&got.report);
            if bless() {
                std::fs::write(case.join("out.ly"), &got.text).unwrap();
                let pretty = serde_json::to_string_pretty(&report).unwrap() + "\n";
                std::fs::write(case.join("report.json"), pretty).unwrap();
                continue;
            }
            let want = std::fs::read_to_string(case.join("out.ly")).unwrap_or_default();
            if got.text != want {
                failures.push(format!("{label}: text differs\n{}", got.text));
            }
            let want_report: Value = std::fs::read_to_string(case.join("report.json"))
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or(Value::Null);
            if report != want_report {
                failures.push(format!("{label}: report {report}"));
            }
            // A converted file is final: it imports to itself.
            match import_ly(&got.text, &Options::default()) {
                Ok(again) if again.text == got.text && again.report.is_empty() => {}
                Ok(again) => failures.push(format!(
                    "{label}: out.ly does not import to itself: {:?}",
                    again.report.iter().map(|e| &e.code).collect::<Vec<_>>()
                )),
                Err(e) => failures.push(format!("{label}: out.ly refused: {e:?}")),
            }
        }
    }
    assert!(
        seen > 0 || std::env::var_os("LYIMPORT_CASE").is_some(),
        "no detail fixtures found"
    );
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

#[test]
fn detail_refusals_have_their_code() {
    let mut failures = Vec::new();
    let mut seen = 0;
    // `voices` refuses nothing.
    for t in TRANSFORMS.iter().filter(|t| **t != "voices") {
        for path in refusals(t) {
            seen += 1;
            let stem = path.file_stem().unwrap().to_string_lossy().to_string();
            let code = stem.split("--").next().unwrap().to_string();
            let src = std::fs::read_to_string(&path).unwrap();
            match import_ly(&src, &Options::default()) {
                Err(LyError::Refused(v)) if v.first().is_some_and(|i| i.code == code) => {}
                other => failures.push(format!("{t}/refuse/{stem}.ly: {other:?}")),
            }
        }
    }
    assert!(seen > 0, "no refusal fixtures found");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// LilyPond's MIDI of `path`, compiled into `dir`: `Err` when it does not compile, `Ok(None)`
/// for a file without `\midi`.
fn lilypond_midi(path: &Path, dir: &Path) -> Result<Option<Vec<u8>>, ()> {
    std::fs::create_dir_all(dir).map_err(|_| ())?;
    let out = dir.join("x");
    let status = Command::new("lilypond")
        .arg("-s")
        .arg("-o")
        .arg(&out)
        .arg(path)
        .current_dir(dir)
        .status()
        .map_err(|_| ())?;
    if !status.success() {
        return Err(());
    }
    Ok(std::fs::read(dir.join("x.midi"))
        .or_else(|_| std::fs::read(dir.join("x.mid")))
        .ok())
}

/// Note events of an SMF as (track, tick, status, key, velocity), sorted per tick.
fn notes(smf: &[u8]) -> Vec<NoteEv> {
    let mut out = Vec::new();
    let mut i = 14usize;
    let mut track = 0usize;
    while i + 8 <= smf.len() {
        let len = u32::from_be_bytes([smf[i + 4], smf[i + 5], smf[i + 6], smf[i + 7]]) as usize;
        let body = &smf[i + 8..(i + 8 + len).min(smf.len())];
        let (mut k, mut tick, mut running) = (0usize, 0u64, 0u8);
        while k < body.len() {
            let mut delta = 0u64;
            while k < body.len() {
                let b = body[k];
                k += 1;
                delta = (delta << 7) | u64::from(b & 0x7f);
                if b & 0x80 == 0 {
                    break;
                }
            }
            tick += delta;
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
                    let mut l = 0usize;
                    while k < body.len() {
                        let b = body[k];
                        k += 1;
                        l = (l << 7) | usize::from(b & 0x7f);
                        if b & 0x80 == 0 {
                            break;
                        }
                    }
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
                        let (key, vel) = (data[0], data[1]);
                        let on = s & 0xf0 == 0x90 && vel > 0;
                        out.push((
                            track,
                            tick,
                            if on { 0x90 } else { 0x80 },
                            key,
                            if on { vel } else { 0 },
                        ));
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

/// `ly.drum_part` (as many times as `report.json` lists): LilyPond's notes with each track
/// that plays one key throughout in `a` and one other key in `b`, on the drum channel there,
/// read as the same key. Other tracks stay as they are.
fn drums_as_played(case: &Path, a: &[u8], b: &[u8]) -> Option<(Vec<NoteEv>, Vec<NoteEv>)> {
    let report = std::fs::read_to_string(case.join("report.json")).ok()?;
    let report: Value = serde_json::from_str(&report).ok()?;
    let parts = report
        .as_array()?
        .iter()
        .find(|e| e["code"] == "ly.drum_part")?["count"]
        .as_u64()?;
    let (mut na, mut nb) = (notes(a), notes(b));
    let keys = |v: &[NoteEv], t: usize| -> Vec<u8> {
        let mut k: Vec<u8> = v.iter().filter(|n| n.0 == t).map(|n| n.3).collect();
        k.sort_unstable();
        k.dedup();
        k
    };
    let tracks = na.iter().map(|n| n.0).max()? + 1;
    let drums_b = channels(b);
    let mut moved = 0;
    for t in 0..tracks {
        if let ([x], [y]) = (keys(&na, t).as_slice(), keys(&nb, t).as_slice()) {
            if x != y && drums_b.get(t).is_some_and(|c| c == &[9]) {
                let (x, y) = (*x, *y);
                for n in nb.iter_mut().filter(|n| n.0 == t && n.3 == y) {
                    n.3 = x;
                }
                moved += 1;
            }
        }
    }
    (moved as u64 <= parts).then(|| {
        na.sort();
        nb.sort();
        (na, nb)
    })
}

/// A note event of [`notes`]: (track, tick, status, key, velocity).
type NoteEv = (usize, u64, u8, u8, u8);

/// The General MIDI programs (zero-based) whose names LilyPond's default instrument equalizer
/// knows: the strings (violin to contrabass), timpani, trumpet, french horn, oboe, bassoon,
/// clarinet and flute. LilyPond scales the velocities of a staff whose `midiInstrument` is
/// one of these names in lowercase.
const EQUALIZED: &[u8] = &[40, 41, 42, 43, 47, 56, 60, 68, 70, 71, 73];

/// The first program change of each track (`None` without one).
fn first_programs(smf: &[u8]) -> Vec<Option<u8>> {
    let mut out = Vec::new();
    let mut i = 14usize;
    while i + 8 <= smf.len() {
        let len = u32::from_be_bytes([smf[i + 4], smf[i + 5], smf[i + 6], smf[i + 7]]) as usize;
        let body = &smf[i + 8..(i + 8 + len).min(smf.len())];
        out.push(
            body.windows(2)
                .find(|w| w[0] & 0xf0 == 0xc0 && w[1] < 0x80)
                .map(|w| w[1]),
        );
        i += 8 + len;
    }
    out
}

/// `ly.midi_name`: LilyPond's notes are the same but for velocities of tracks whose program
/// its instrument equalizer knows (it reads the lowercased name only). `ly.midi_equalizer`:
/// the same for piano tracks (program 0), where the source's equalizer read the staff's
/// `instrumentName`.
fn velocities_equalized(case: &Path, a: &[u8], b: &[u8]) -> bool {
    let report = std::fs::read_to_string(case.join("report.json")).unwrap_or_default();
    let named = report.contains("\"ly.midi_name\"");
    let by_name = report.contains("\"ly.midi_equalizer\"");
    let (na, nb) = (notes(a), notes(b));
    let programs = first_programs(b);
    (named || by_name)
        && na.len() == nb.len()
        && na.iter().zip(&nb).all(|(x, y)| {
            let program = programs.get(x.0).copied().flatten();
            (x.0, x.1, x.2, x.3) == (y.0, y.1, y.2, y.3)
                && (x.4 == y.4
                    || (named && program.is_some_and(|p| EQUALIZED.contains(&p)))
                    || (by_name && program.is_none_or(|p| p == 0)))
        })
}

#[test]
fn lilypond_plays_in_and_out_the_same() {
    if !support::has_lilypond() {
        eprintln!("LilyPond 2.26 or later not found: skipped");
        return;
    }
    let scratch = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("lyimport-details");
    let mut failures = Vec::new();
    for t in TRANSFORMS {
        for case in cases(t) {
            let label = name(&case).replace('/', "-");
            let a = lilypond_midi(&case.join("in.ly"), &scratch.join(format!("{label}-in")));
            let b = lilypond_midi(&case.join("out.ly"), &scratch.join(format!("{label}-out")));
            match (a, b) {
                (Ok(Some(a)), Ok(Some(b))) if notes(&a) == notes(&b) => {}
                (Ok(Some(a)), Ok(Some(b)))
                    if drums_as_played(&case, &a, &b).is_some_and(|(x, y)| x == y)
                        || velocities_equalized(&case, &a, &b) => {}
                (Ok(Some(_)), Ok(Some(_))) => failures.push(format!("{label}: notes differ")),
                // The input had no `\midi` (the transform `file` adds it).
                (Ok(None), Ok(Some(_))) => {}
                _ => failures.push(format!("{label}: LilyPond made no MIDI")),
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The comment lines of a text (from `%` to the end of the line, trimmed).
fn comment_lines(text: &str) -> Vec<String> {
    let mut out: Vec<String> = text
        .lines()
        .filter_map(|l| l.find('%').map(|k| l[k..].trim().to_string()))
        .collect();
    out.sort();
    out
}

#[test]
fn rewrites_keep_every_comment_once() {
    // The rewrites of `spelling`, `pitch`, `slurs`, `parts` and `layout` move no comment of
    // their own; a `\midi` block's `\context` that goes leaves its comments in the block, a
    // lyric alias that goes leaves its comments in its place.
    let mut failures = Vec::new();
    for t in ["spelling", "pitch", "slurs", "parts", "layout"] {
        for case in cases(t) {
            let src = std::fs::read_to_string(case.join("in.ly")).unwrap();
            let Ok(got) = import_ly(&src, &Options::default()) else {
                continue;
            };
            if comment_lines(&src) != comment_lines(&got.text) {
                failures.push(name(&case));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}

/// The ticks per quarter of an SMF.
fn ppq(smf: &[u8]) -> u64 {
    u64::from(u16::from_be_bytes([smf[12], smf[13]]))
}

#[test]
fn lilypond_plays_a_written_crescendo_only_inside_its_bars() {
    if !support::has_lilypond() {
        eprintln!("lilypond not found: skipped");
        return;
    }
    // A note inside the crescendo: LilyPond plays the text as nothing and `\cresc` as a
    // crescendo, as our player plays both.
    let src = "\\version \"2.26.0\"\n\\language \"english\"\n\\header { title = \"C\" tagline = ##f }\n\
               mel.1 = { c''2\\p_\\markup { \\italic \"cresc.\" } d''2 }\nmel.2 = { g''1\\f }\n\
               melody = { \\clef treble \\key c \\major \\time 4/4 \\mel.1 | \\mel.2 | \\bar \"|.\" }\n\
               \\score {\n  \\new Staff \\with { midiInstrument = \"flute\" } \\melody\n  \\layout {}\n  \\midi {}\n}\n";
    let got = import_ly(src, &Options::default()).expect("converts");
    assert!(got.text.contains("c''2\\p\\cresc"), "{}", got.text);
    let scratch = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("lyimport-details-cresc");
    std::fs::create_dir_all(&scratch).unwrap();
    std::fs::write(scratch.join("in.ly"), src).unwrap();
    std::fs::write(scratch.join("out.ly"), &got.text).unwrap();
    let a = lilypond_midi(&scratch.join("in.ly"), &scratch.join("in"))
        .unwrap()
        .unwrap();
    let b = lilypond_midi(&scratch.join("out.ly"), &scratch.join("out"))
        .unwrap()
        .unwrap();
    let (na, nb) = (notes(&a), notes(&b));
    assert_eq!(na.len(), nb.len());
    let bar = 4 * ppq(&a);
    let mut rose = 0;
    for (x, y) in na.iter().zip(&nb) {
        // Same notes; only velocities may differ.
        assert_eq!((x.0, x.1, x.2, x.3), (y.0, y.1, y.2, y.3));
        if x.4 != y.4 {
            // Inside the crescendo (bar 1, after its first note) and louder.
            assert!(x.1 > 0 && x.1 < bar && y.4 > x.4, "{x:?} -> {y:?}");
            rose += 1;
        }
    }
    assert_eq!(rose, 1, "the d'' rises");
}

/// LilyPond's SVG pages of `path`, compiled into `dir`, each without point-and-click links and
/// with its lines sorted (LilyPond may write a page's groups in another order), and its
/// warnings without file and place; `None` when it does not compile.
fn lilypond_svg(path: &Path, dir: &Path) -> Option<(Vec<Vec<String>>, Vec<String>)> {
    std::fs::create_dir_all(dir).ok()?;
    let out = Command::new("lilypond")
        .args([
            "-dbackend=svg",
            "-dno-point-and-click",
            "--formats=svg",
            "-o",
        ])
        .arg(dir.join("x"))
        .arg(path)
        .current_dir(dir)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let mut warnings: Vec<String> = String::from_utf8_lossy(&out.stderr)
        .lines()
        .filter_map(|l| l.split_once("warning: ").map(|(_, w)| w.to_string()))
        .collect();
    warnings.sort();
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "svg"))
        .collect();
    files.sort();
    let mut pages = Vec::new();
    for f in files {
        let text = std::fs::read_to_string(&f).ok()?;
        let _ = std::fs::remove_file(&f);
        let mut lines: Vec<String> = text
            .lines()
            .map(|l| {
                let mut l = l.trim().to_string();
                while let Some(a) = l.find("<a ") {
                    let Some(end) = l[a..].find('>') else { break };
                    l.replace_range(a..a + end + 1, "");
                }
                l.replace("</a>", "")
            })
            .filter(|l| !l.is_empty())
            .collect();
        lines.sort();
        pages.push(lines);
    }
    Some((pages, warnings))
}

#[test]
fn lilypond_engraves_the_slur_fixtures_alike() {
    // LilyPond's MIDI has no slurs, so the slur rewrites are checked on the page: the same
    // pages, and only the input has LilyPond's slur warnings, one per removed post-event.
    if !support::has_lilypond() {
        eprintln!("lilypond not found: skipped");
        return;
    }
    let scratch = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("lyimport-details-slurs");
    let mut failures = Vec::new();
    for case in cases("slurs") {
        let label = name(&case).replace('/', "-");
        let a = lilypond_svg(&case.join("in.ly"), &scratch.join(format!("{label}-in")));
        let b = lilypond_svg(&case.join("out.ly"), &scratch.join(format!("{label}-out")));
        let (Some((pa, wa)), Some((pb, wb))) = (a, b) else {
            failures.push(format!("{label}: LilyPond made no SVG"));
            continue;
        };
        if pa != pb {
            failures.push(format!("{label}: the pages differ"));
        }
        let slur = |w: &String| w.contains("slur");
        let removed = std::fs::read_to_string(case.join("report.json"))
            .ok()
            .and_then(|r| serde_json::from_str::<Value>(&r).ok())
            .and_then(|r| {
                r.as_array()?
                    .iter()
                    .find(|e| e["code"] == "ly.slur_removed")
                    .and_then(|e| e["count"].as_u64())
            })
            .unwrap_or(0);
        if wa.iter().filter(|w| slur(w)).count() as u64 != removed || wb.iter().any(slur) {
            failures.push(format!("{label}: warnings {wa:?} -> {wb:?}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The channels each track's notes play on.
fn channels(smf: &[u8]) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let mut i = 14usize;
    while i + 8 <= smf.len() {
        let len = u32::from_be_bytes([smf[i + 4], smf[i + 5], smf[i + 6], smf[i + 7]]) as usize;
        let body = &smf[i + 8..(i + 8 + len).min(smf.len())];
        let mut seen: Vec<u8> = body
            .windows(3)
            .filter(|w| w[0] & 0xf0 == 0x90 && w[0] != 0xff && w[1] < 0x80 && w[2] < 0x80)
            .map(|w| w[0] & 0x0f)
            .collect();
        seen.sort_unstable();
        seen.dedup();
        out.push(seen);
        i += 8 + len;
    }
    out
}

#[test]
fn lilypond_gives_each_staff_its_channel_once_the_mapping_goes() {
    if !support::has_lilypond() {
        eprintln!("lilypond not found: skipped");
        return;
    }
    let case = root().join("layout/midi-channels");
    let scratch = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("lyimport-details-channels");
    let a = lilypond_midi(&case.join("in.ly"), &scratch.join("in"))
        .unwrap()
        .unwrap();
    let b = lilypond_midi(&case.join("out.ly"), &scratch.join("out"))
        .unwrap()
        .unwrap();
    let shared = |c: &[Vec<u8>]| {
        let used: Vec<&Vec<u8>> = c.iter().filter(|x| !x.is_empty()).collect();
        (0..used.len())
            .any(|i| (i + 1..used.len()).any(|j| used[i].iter().any(|ch| used[j].contains(ch))))
    };
    assert!(
        shared(&channels(&a)),
        "the violins share a channel: {:?}",
        channels(&a)
    );
    assert!(!shared(&channels(&b)), "{:?}", channels(&b));
}

/// Development aid: the model of `LYIMPORT_FILE` after every transform, before the checks.
#[test]
#[ignore = "development aid: LYIMPORT_FILE=<path>"]
fn transforms_of_a_file() {
    let Some(path) = std::env::var_os("LYIMPORT_FILE") else {
        return;
    };
    let src = std::fs::read_to_string(path).unwrap();
    guard::check(&src).unwrap();
    let mut doc = read::read(&src, &Options::default()).unwrap();
    for (name, transform) in transforms::ORDER {
        if let Err(e) = transform(&mut doc) {
            println!("refused in {name}: {e:?}");
            return;
        }
    }
    println!("{}", print_score(&doc.score).unwrap());
    for e in doc.report.entries() {
        eprintln!("{} {} {:?}", e.code, e.count, e.details);
    }
}

/// Development aid: the first sound difference between `LYIMPORT_FILE` and its import (or
/// `LYIMPORT_OTHER`), per MIDI reading; with `LYIMPORT_MIDI=<dir>` both files of each reading
/// are written there (`a-0.mid`, `b-0.mid` for the reference reading, `-1` the expressive).
#[test]
#[ignore = "development aid: LYIMPORT_FILE=<path>"]
fn sound_of_a_file() {
    let Some(path) = std::env::var_os("LYIMPORT_FILE") else {
        return;
    };
    let src = std::fs::read_to_string(path).unwrap();
    let other = match std::env::var_os("LYIMPORT_OTHER") {
        Some(p) => std::fs::read_to_string(p).unwrap(),
        None => {
            guard::check(&src).unwrap();
            let mut doc = read::read(&src, &Options::default()).unwrap();
            transforms::run(&mut doc).unwrap();
            print_score(&doc.score).unwrap()
        }
    };
    let out = std::env::var_os("LYIMPORT_MIDI").map(PathBuf::from);
    for (k, opts) in [
        ariolos_midi::Options::reference(),
        ariolos_midi::Options::default(),
    ]
    .into_iter()
    .enumerate()
    {
        let a = ariolos_midi::render_source_with(&src, &opts).unwrap();
        let b = ariolos_midi::render_source_with(&other, &opts).unwrap();
        println!("{:?}", ariolos_lyimport::smf::compare(&a.midi, &b.midi));
        if let Some(dir) = &out {
            std::fs::create_dir_all(dir).unwrap();
            std::fs::write(dir.join(format!("a-{k}.mid")), &a.midi).unwrap();
            std::fs::write(dir.join(format!("b-{k}.mid")), &b.midi).unwrap();
        }
    }
}
