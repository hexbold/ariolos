//! Checks the parser against the recorded parse outcomes of a fixture directory: the model
//! (byte-equal canonical JSON), findings, `\score` end, head-token offsets, the refusal
//! category, and the print fixpoint. It also checks that the exporter's parse
//! (`parse_export`) reads the bars of every parseable source as the editor's parse does.

use ariolos_score::{parse, parse_detailed, parse_export, print_score, Score};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

#[derive(Default, Debug)]
pub struct ParseReport {
    pub sources: usize,
    pub parsed: usize,
    pub models_match: usize,
    pub details_match: usize,
    pub fixpoints_match: usize,
    pub fixpoints: usize,
    pub refused: usize,
    pub refusals_match: usize,
    /// Parseable sources whose `parse_export` bars and bar positions equal `parse_detailed`'s.
    pub exports_match: usize,
    /// Of those, sources where `parse_export` reads more outside bars.
    pub free_extended: usize,
    pub failures: Vec<String>,
}

impl ParseReport {
    pub fn summary(&self) -> String {
        format!(
            "sources {}; parsed {}: models as recorded {}, findings/offsets {}, fixpoint \
             {} (fixpoints {}); refused {}: category as recorded {}; export bars as parsed {} \
             (more read outside bars {})",
            self.sources,
            self.parsed,
            self.models_match,
            self.details_match,
            self.fixpoints_match,
            self.fixpoints,
            self.refused,
            self.refusals_match,
            self.exports_match,
            self.free_extended
        )
    }
}

/// parse(print(model)) == model and printing is stable; `None` if printing fails.
pub fn fixpoint(score: &Score) -> Option<bool> {
    let printed = print_score(score).ok()?;
    Some(match parse(&printed) {
        Ok(again) => &again == score && print_score(&again).ok().as_deref() == Some(&printed),
        Err(_) => false,
    })
}

pub fn check_dir(dir: &Path) -> ParseReport {
    let mut report = ParseReport::default();
    let index: Vec<Value> =
        serde_json::from_str(&fs::read_to_string(dir.join("index.json")).expect("index.json"))
            .expect("index.json is JSON");
    for entry in &index {
        let id = entry["id"].as_str().expect("id");
        let path = entry["path"].as_str().unwrap_or("?");
        if !path.ends_with(".ly") {
            continue; // a hand-written model, no parser input
        }
        let source = fs::read_to_string(dir.join(format!("{id}.source.ly"))).expect("source");
        report.sources += 1;
        let result = parse_detailed(&source);
        match entry["status"].as_str() {
            Some("ok") => {
                report.parsed += 1;
                let parsed = match result {
                    Ok(p) => p,
                    Err(e) => {
                        report.failures.push(format!("{path}: refused ({e})"));
                        continue;
                    }
                };
                let read = |suffix: &str| {
                    fs::read_to_string(dir.join(format!("{id}.{suffix}"))).expect("recorded file")
                };
                let model = read("model.json");
                match parsed.score.to_canonical_json() {
                    Ok(json) if json == model => report.models_match += 1,
                    Ok(json) => {
                        let at = json
                            .bytes()
                            .zip(model.bytes())
                            .position(|(a, b)| a != b)
                            .unwrap_or(json.len().min(model.len()));
                        let from = at.saturating_sub(80);
                        let cut = |s: &str| {
                            String::from_utf8_lossy(
                                &s.as_bytes()[from.min(s.len())..(at + 80).min(s.len())],
                            )
                            .into_owned()
                        };
                        report.failures.push(format!(
                            "{path}: model differs at byte {at}: got {:?} recorded {:?}",
                            cut(&json),
                            cut(&model)
                        ));
                    }
                    Err(e) => report
                        .failures
                        .push(format!("{path}: model not serializable: {e}")),
                }
                let want: Value = serde_json::from_str(&read("parse.json")).expect("parse.json");
                let got = json!({
                    "findings": parsed.findings,
                    "score_end": parsed.score_end,
                    "positions": parsed.positions,
                });
                let mut differs = Vec::new();
                for key in ["findings", "score_end", "positions"] {
                    if got[key] != want[key] {
                        differs.push(key);
                    }
                }
                if differs.is_empty() {
                    report.details_match += 1;
                } else {
                    report
                        .failures
                        .push(format!("{path}: {} differ", differs.join(", ")));
                }
                check_export(&source, path, &parsed, &mut report);
                let mine = fixpoint(&parsed.score);
                if mine == Some(true) {
                    report.fixpoints += 1;
                }
                if want["fixpoint"].as_bool() == mine {
                    report.fixpoints_match += 1;
                } else {
                    report.failures.push(format!(
                        "{path}: fixpoint {mine:?}, recorded {}",
                        want["fixpoint"]
                    ));
                }
            }
            Some(status) => {
                report.refused += 1;
                let want = match status {
                    "unsupported" => entry["category"].as_str().unwrap_or("?"),
                    _ => "malformed",
                };
                match result {
                    Err(e) if e.category().code() == want => report.refusals_match += 1,
                    Err(e) => report
                        .failures
                        .push(format!("{path}: refused as {e}, recorded {want}")),
                    Ok(_) => report
                        .failures
                        .push(format!("{path}: parsed, recorded refusal ({want})")),
                }
            }
            None => report
                .failures
                .push(format!("{path}: entry without status")),
        }
    }
    report
}

/// `parse_export` on an english source: the same bars (structured and text-only alike) with the
/// same positions, plus the music of text-only bars (`/text/...`). Outside bars the export
/// parse may read more (`\relative`, post-event variables, `\book` blocks); sources where
/// it does are counted in `free_extended`.
fn check_export(
    source: &str,
    path: &str,
    parsed: &ariolos_score::parser::Parsed,
    report: &mut ParseReport,
) {
    match parse_export(source) {
        Ok(e) => {
            let bars = |positions: &[(String, usize)]| -> Vec<(String, usize)> {
                positions
                    .iter()
                    .filter(|(p, _)| p.starts_with("/measures/"))
                    .cloned()
                    .collect()
            };
            let (a, b) = (&e.parsed.score, &parsed.score);
            if a.measures == b.measures
                && a.streams == b.streams
                && bars(&e.parsed.positions) == bars(&parsed.positions)
            {
                report.exports_match += 1;
            } else {
                report
                    .failures
                    .push(format!("{path}: export parse reads bars differently"));
            }
            if a.head != b.head || a.tail != b.tail {
                report.free_extended += 1;
            }
        }
        Err(err) => report
            .failures
            .push(format!("{path}: export parse refused ({err})")),
    }
}
