//! The JSON `ariolos score import --ly` writes: compact, object keys sorted at every level,
//! fractions as `str(Fraction)` (`"3/4"`), `null` for absent values. The shapes of `parts`,
//! `staff_parts`, `bar_starts`, `stats` and `report` are the MusicXML import's
//! (`ariolos_import::output`).

use serde_json::{json, Map, Value};

use crate::report::Issue;
use crate::{LyImport, MAX_REFUSALS};

/// Sorts the keys of every object and writes compactly (also when some crate enables
/// serde_json's `preserve_order`).
fn canonical(mut v: Value) -> String {
    fn sort(v: &mut Value) {
        match v {
            Value::Object(m) => {
                m.sort_keys();
                m.values_mut().for_each(sort);
            }
            Value::Array(a) => a.iter_mut().for_each(sort),
            _ => {}
        }
    }
    sort(&mut v);
    serde_json::to_string(&v).expect("JSON values always serialize")
}

/// `{"at", "code", "line"}`, the shape the import's readers take (`ariolos-cli`): `what` is
/// left out.
fn issue(i: &Issue) -> Value {
    json!({"at": i.at, "code": i.code, "line": i.line})
}

fn issues(v: &[Issue]) -> Value {
    Value::Array(v.iter().map(issue).collect())
}

/// An issue of the strict check alone: `what` only when it has one.
fn strict_issue(i: &Issue) -> Value {
    let mut v = issue(i);
    if let (Some(what), Value::Object(map)) = (&i.what, &mut v) {
        map.insert("what".into(), json!(what));
    }
    v
}

/// Exit 0: `bar_starts`, `check` (`{"engravable", "notation": "same", "sound": "same"}`),
/// `parts`, `report`, `staff_parts`, `stats`, `text`, `title`, `warnings`.
pub fn reply(r: &LyImport) -> String {
    let bar_starts: Vec<Value> = r
        .bar_starts
        .iter()
        .map(|(label, start)| json!([label, start.to_string()]))
        .collect();
    let parts: Vec<Value> = r
        .parts
        .iter()
        .map(|p| {
            json!({
                "id": p.id,
                "instrument": p.instrument,
                "label": p.label,
                "name": p.name,
                "notes": p.notes,
                "percussion": p.percussion,
                "program": p.program,
                "staves": p.staves,
                "suggested": p.suggested,
            })
        })
        .collect();
    let report: Vec<Value> = r
        .report
        .iter()
        .map(|e| {
            let bars: Vec<Value> = e
                .bars
                .iter()
                .map(|b| match b {
                    ariolos_import::BarLabel::Index(i) => json!(i),
                    ariolos_import::BarLabel::Label(s) => json!(s),
                })
                .collect();
            json!({"bars": bars, "code": e.code, "count": e.count, "details": e.details})
        })
        .collect();
    let mut out = Map::new();
    out.insert("bar_starts".into(), Value::Array(bar_starts));
    out.insert(
        "check".into(),
        json!({"engravable": r.engravable, "notation": "same", "sound": "same"}),
    );
    out.insert("parts".into(), Value::Array(parts));
    out.insert("report".into(), Value::Array(report));
    out.insert("staff_parts".into(), json!(r.staff_parts));
    out.insert(
        "stats".into(),
        json!({"bars": r.stats.bars, "notes": r.stats.notes, "parts": r.stats.parts}),
    );
    out.insert("text".into(), json!(r.text));
    out.insert("title".into(), json!(r.title));
    out.insert("warnings".into(), issues(&r.warnings));
    canonical(Value::Object(out))
}

/// Exit 3: `{"refusals": [{"at", "code", "line"}, ...]}`, at most [`MAX_REFUSALS`].
pub fn refusals(v: &[Issue]) -> String {
    canonical(json!({"refusals": issues(&v[..v.len().min(MAX_REFUSALS)])}))
}

/// The strict check alone: `{"errors": [...], "warnings": [...]}`, each issue `{"at", "code",
/// "line"}` with `"what"` when it has one.
pub fn strict(v: &crate::strict::Verdict) -> String {
    let all = |v: &[Issue]| Value::Array(v.iter().map(strict_issue).collect());
    canonical(json!({"errors": all(&v.errors), "warnings": all(&v.warnings)}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refusals_are_sorted_and_capped() {
        let many: Vec<Issue> = (0..30).map(|k| Issue::new("scheme").line(k + 1)).collect();
        let text = refusals(&many);
        let v: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["refusals"].as_array().unwrap().len(), MAX_REFUSALS);
        assert!(text.starts_with("{\"refusals\":[{\"at\":null,\"code\":\"scheme\",\"line\":1}"));
    }

    #[test]
    fn what_is_written_by_the_strict_check_alone() {
        let issue = Issue::new("music.unsupported").at("mel.1").what("\\longa");
        assert_eq!(
            refusals(std::slice::from_ref(&issue)),
            r#"{"refusals":[{"at":"mel.1","code":"music.unsupported","line":null}]}"#
        );
        let verdict = crate::strict::Verdict {
            errors: vec![issue],
            warnings: vec![Issue::new("bar.rest")],
            engravable: false,
        };
        assert_eq!(
            strict(&verdict),
            r#"{"errors":[{"at":"mel.1","code":"music.unsupported","line":null,"what":"\\longa"}],"warnings":[{"at":null,"code":"bar.rest","line":null}]}"#
        );
    }
}
