//! Checks the recorded models and prints of a fixture directory against the model and printer.

use ariolos_score::model::{Bar, Measure, Score};
use ariolos_score::{print_measure, print_score};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

#[derive(Default, Debug)]
pub struct Report {
    pub files: usize,
    pub ok: usize,
    pub unsupported: usize,
    /// Files recorded as not UTF-8 text (an import fixture in Latin-1, say): no parser input.
    pub unreadable: usize,
    pub errors: usize,
    pub schema_invalid: usize,
    pub models_match: usize,
    pub prints_match: usize,
    pub measures: usize,
    pub measures_match: usize,
    pub bars: usize,
    pub bars_match: usize,
    pub failures: Vec<String>,
}

impl Report {
    pub fn summary(&self) -> String {
        format!(
            "files {} (ok {}, unsupported {}, unreadable {}, error {}, schema-invalid {}); \
             models as recorded {}/{}; prints {}/{}; measure blocks {}/{}; single bars {}/{}",
            self.files,
            self.ok,
            self.unsupported,
            self.unreadable,
            self.errors,
            self.schema_invalid,
            self.models_match,
            self.ok,
            self.prints_match,
            self.ok,
            self.measures_match,
            self.measures,
            self.bars_match,
            self.bars
        )
    }
}

fn first_diff(a: &str, b: &str) -> String {
    let at = a
        .bytes()
        .zip(b.bytes())
        .position(|(x, y)| x != y)
        .unwrap_or(a.len().min(b.len()));
    let from = at.saturating_sub(40);
    let snippet = |s: &str| {
        let end = (at + 60).min(s.len());
        let start = from.min(end);
        String::from_utf8_lossy(&s.as_bytes()[start..end]).into_owned()
    };
    format!(
        "first difference at byte {at}: got {:?} vs recorded {:?}",
        snippet(a),
        snippet(b)
    )
}

/// A recorded result: text, or an error that the code under test must also report.
fn expected(v: &Value) -> Result<&str, &str> {
    match (
        v.get("text").and_then(Value::as_str),
        v.get("error").and_then(Value::as_str),
    ) {
        (Some(t), _) => Ok(t),
        (_, Some(e)) => Err(e),
        _ => panic!("malformed recorded entry {v}"),
    }
}

fn same<E>(got: Result<String, E>, want: Result<&str, &str>) -> Result<(), String> {
    match (got, want) {
        (Ok(r), Ok(p)) if r == p => Ok(()),
        (Ok(r), Ok(p)) => Err(first_diff(&r, p)),
        (Err(_), Err(_)) => Ok(()),
        (Ok(_), Err(e)) => Err(format!("an error is recorded ({e}) but it printed")),
        (Err(_), Ok(_)) => Err("it failed but a print is recorded".to_string()),
    }
}

pub fn check_dir(dir: &Path) -> Report {
    let mut report = Report::default();
    let index: Vec<Value> =
        serde_json::from_str(&fs::read_to_string(dir.join("index.json")).expect("index.json"))
            .expect("index.json is JSON");
    for entry in &index {
        report.files += 1;
        let id = entry["id"].as_str().expect("id");
        let path = entry["path"].as_str().unwrap_or("?");
        match entry["status"].as_str() {
            Some("ok") => {
                report.ok += 1;
                if entry["schema_errors"]
                    .as_array()
                    .is_some_and(|e| !e.is_empty())
                {
                    report.schema_invalid += 1;
                }
            }
            Some("unsupported") => {
                report.unsupported += 1;
                continue;
            }
            Some("error")
                if entry["detail"]
                    .as_str()
                    .is_some_and(|d| d.starts_with("unreadable:")) =>
            {
                report.unreadable += 1;
                continue;
            }
            _ => {
                report.errors += 1;
                continue;
            }
        }
        let read = |suffix: &str| fs::read_to_string(dir.join(format!("{id}.{suffix}"))).unwrap();
        let model_text = read("model.json");
        let score = match Score::from_json(&model_text) {
            Ok(s) => s,
            Err(e) => {
                report.failures.push(format!("{path}: model rejected: {e}"));
                continue;
            }
        };
        match score.to_canonical_json() {
            Ok(back) if back == model_text => report.models_match += 1,
            Ok(back) => report.failures.push(format!(
                "{path}: model differs: {}",
                first_diff(&back, &model_text)
            )),
            Err(e) => report
                .failures
                .push(format!("{path}: model not serializable: {e}")),
        }
        // Whole-file print.
        let want_print = match entry.get("print_error").and_then(Value::as_str) {
            Some(e) => Err(e.to_string()),
            None => Ok(read("print.txt")),
        };
        let want_print = want_print
            .as_ref()
            .map(String::as_str)
            .map_err(String::as_str);
        match same(print_score(&score).map_err(|e| e.to_string()), want_print) {
            Ok(()) => report.prints_match += 1,
            Err(why) => report
                .failures
                .push(format!("{path}: print differs: {why}")),
        }
        // Bar-local prints.
        let recorded: Vec<Value> = serde_json::from_str(&read("measures.json")).unwrap();
        if recorded.len() != score.measures.len() {
            report.failures.push(format!(
                "{path}: measure count {} vs {}",
                score.measures.len(),
                recorded.len()
            ));
            continue;
        }
        for (meas, want) in score.measures.iter().zip(&recorded) {
            report.measures += 1;
            let block = print_measure(meas, &score.streams).map_err(|e| e.to_string());
            match same(block, expected(&want["block"])) {
                Ok(()) => report.measures_match += 1,
                Err(why) => report
                    .failures
                    .push(format!("{path}: measure {}: {why}", meas.label)),
            }
            let wanted_bars = want["bars"].as_object().expect("bars");
            let mut seen: BTreeMap<&str, ()> = BTreeMap::new();
            for (stream, bar) in &meas.bars {
                report.bars += 1;
                seen.insert(stream, ());
                let one = Measure {
                    label: meas.label.clone(),
                    bars: BTreeMap::from([(stream.clone(), bar.clone() as Bar)]),
                };
                let printed =
                    print_measure(&one, std::slice::from_ref(stream)).map_err(|e| e.to_string());
                let want_bar = wanted_bars.get(stream).map(expected);
                match want_bar {
                    Some(w) => match same(printed, w) {
                        Ok(()) => report.bars_match += 1,
                        Err(why) => report
                            .failures
                            .push(format!("{path}: bar {stream}.{}: {why}", meas.label)),
                    },
                    None => report.failures.push(format!(
                        "{path}: bar {stream}.{} missing in the recorded prints",
                        meas.label
                    )),
                }
            }
            if wanted_bars.len() != seen.len() {
                report
                    .failures
                    .push(format!("{path}: measure {} bar count differs", meas.label));
            }
        }
    }
    report
}
