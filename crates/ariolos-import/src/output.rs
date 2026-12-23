//! JSON written by `ariolos score import`: compact, object keys sorted at every level
//! (`Map::sort_keys` on every object, so it holds also when some crate enables serde_json's
//! `preserve_order`), fractions as `n/d`, `null` for `None`, no floats. Strings escape only
//! `"`, `\` and control characters below U+0020; other characters stay as they are.

use serde_json::{json, Map, Value};

use crate::catalogue;
use crate::check::CheckResult;
use crate::midi::MidiInfo;
use crate::report::BarLabel;
use crate::result::{ImportResult, SourceNote};

/// Sorts the keys of every object in `v` and writes it compactly.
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

fn bar(b: &BarLabel) -> Value {
    match b {
        BarLabel::Index(i) => json!(i),
        BarLabel::Label(s) => json!(s),
    }
}

fn source_note(n: &SourceNote) -> Value {
    let mut m = Map::new();
    m.insert("bar".into(), json!(n.bar));
    m.insert("dur".into(), json!(n.dur.map(|d| d.to_string())));
    m.insert("grace".into(), json!(n.grace));
    m.insert("key".into(), json!(n.key));
    m.insert("on".into(), json!(n.on.to_string()));
    m.insert("short".into(), json!(n.short));
    for (name, v) in [
        ("graced", n.graced.map(Value::from)),
        ("staff", n.staff.map(Value::from)),
        ("tie_start", n.tie_start.map(Value::from)),
        ("tie_stop", n.tie_stop.map(Value::from)),
    ] {
        if let Some(v) = v {
            m.insert(name.into(), v);
        }
    }
    Value::Object(m)
}

fn check_value(c: &CheckResult) -> Value {
    let details: Vec<Value> = c
        .details
        .iter()
        .map(|d| {
            let mut m = Map::new();
            m.insert("bar".into(), json!(d.bar));
            m.insert("kind".into(), json!(d.kind));
            m.insert("part".into(), json!(d.part));
            m.insert("pitch".into(), json!(d.pitch));
            if let Some(e) = &d.expected {
                m.insert("expected".into(), json!(e));
            }
            if let Some(f) = &d.found {
                m.insert("found".into(), json!(f));
            }
            Value::Object(m)
        })
        .collect();
    json!({
        "details": details,
        "matched": c.matched,
        "mismatches": c.mismatches,
        "notes": c.notes,
        "ok": c.ok,
    })
}

/// The import result: `bar_starts`, `parts`, `report`, `staff_parts`, `stats`, `text`,
/// `title`, plus `source_notes` and `check` when asked for.
pub fn result_json(
    res: &ImportResult,
    with_source_notes: bool,
    check: Option<&CheckResult>,
) -> String {
    canonical(Value::Object(result_map(res, with_source_notes, check)))
}

/// A MIDI import's result: [`result_json`] plus the `midi` object ([`crate::midi::midi_json`]).
pub fn midi_result_json(
    res: &ImportResult,
    midi: &MidiInfo,
    with_source_notes: bool,
    check: Option<&CheckResult>,
) -> String {
    let mut out = result_map(res, with_source_notes, check);
    out.insert("midi".into(), crate::midi::midi_json(midi));
    canonical(Value::Object(out))
}

fn result_map(
    res: &ImportResult,
    with_source_notes: bool,
    check: Option<&CheckResult>,
) -> Map<String, Value> {
    let bar_starts: Vec<Value> = res
        .bar_starts
        .iter()
        .map(|(label, start)| json!([label, start.to_string()]))
        .collect();
    let parts: Vec<Value> = res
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
    let report: Vec<Value> = res
        .report
        .iter()
        .map(|r| {
            json!({
                "bars": r.bars.iter().map(bar).collect::<Vec<_>>(),
                "code": r.code,
                "count": r.count,
                "details": r.details,
            })
        })
        .collect();
    let mut out = Map::new();
    out.insert("bar_starts".into(), Value::Array(bar_starts));
    out.insert("parts".into(), Value::Array(parts));
    out.insert("report".into(), Value::Array(report));
    out.insert("staff_parts".into(), json!(res.staff_parts));
    out.insert(
        "stats".into(),
        json!({"bars": res.stats.bars, "notes": res.stats.notes, "parts": res.stats.parts}),
    );
    out.insert("text".into(), json!(res.text));
    out.insert("title".into(), json!(res.title));
    if with_source_notes {
        let mut notes = Map::new();
        for (pid, ns) in &res.source_notes {
            notes.insert(
                pid.clone(),
                Value::Array(ns.iter().map(source_note).collect()),
            );
        }
        out.insert("source_notes".into(), Value::Object(notes));
    }
    if let Some(c) = check {
        out.insert("check".into(), check_value(c));
    }
    out
}

/// The catalogue: `{"drum_keys": [{"key", "names"}, ...], "drums": "drums", "instruments":
/// [{"label", "name", "program", "sound"}, ...]}`, instruments in program order (`program`
/// zero-based, `sound` a string or `null`), drum keys ascending with `gm.drum_names` order.
pub fn catalogue_json() -> String {
    let mut keys: Vec<i64> = catalogue::GM_DRUMS.iter().map(|(k, _)| *k).collect();
    keys.sort_unstable();
    keys.dedup();
    let drum_keys: Vec<Value> = keys
        .into_iter()
        .map(|key| json!({"key": key, "names": catalogue::drum_names(key)}))
        .collect();
    let instruments: Vec<Value> = catalogue::PROGRAMS
        .iter()
        .enumerate()
        .map(|(program, (name, sound))| {
            json!({
                "label": catalogue::label(name),
                "name": name,
                "program": program,
                "sound": sound,
            })
        })
        .collect();
    canonical(json!({
        "drum_keys": drum_keys,
        "drums": catalogue::DRUMS,
        "instruments": instruments,
    }))
}

/// `{"kind": "midi" | "mxl" | "musicxml" | null}`.
pub fn sniff_json(kind: Option<&str>) -> String {
    canonical(json!({ "kind": kind }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_json_sorts_keys_and_escapes_strings() {
        let mut inner = Map::new();
        inner.insert("zeta".into(), json!(1));
        inner.insert("alpha".into(), json!(null));
        inner.insert("é".into(), json!(true));
        inner.insert("Z".into(), json!(-3));
        let v = json!({"b": [Value::Object(inner)], "a": "q\"\\\u{8}\u{c}\n\r\t\u{1}\u{1f}\u{7f}\u{2028}ü"});
        // sorted keys, no spaces, non-ASCII characters kept
        assert_eq!(
            canonical(v),
            "{\"a\":\"q\\\"\\\\\\b\\f\\n\\r\\t\\u0001\\u001f\u{7f}\u{2028}ü\",\
             \"b\":[{\"Z\":-3,\"alpha\":null,\"zeta\":1,\"é\":true}]}"
        );
    }

    #[test]
    fn sniff_kinds() {
        assert_eq!(sniff_json(Some("mxl")), "{\"kind\":\"mxl\"}");
        assert_eq!(sniff_json(None), "{\"kind\":null}");
    }

    #[test]
    fn source_notes_carry_their_json_keys() {
        use crate::num::Q;
        let grace = SourceNote {
            on: Q::new(3, 4),
            key: 61,
            dur: None,
            grace: true,
            short: true,
            graced: None,
            staff: None,
            bar: "2".into(),
            tie_start: None,
            tie_stop: None,
        };
        assert_eq!(
            canonical(source_note(&grace)),
            "{\"bar\":\"2\",\"dur\":null,\"grace\":true,\"key\":61,\"on\":\"3/4\",\"short\":true}"
        );
        let timed = SourceNote {
            on: Q::int(2),
            key: -1,
            dur: Some(Q::new(1, 8)),
            grace: false,
            short: false,
            graced: Some(false),
            staff: Some(2),
            bar: "3".into(),
            tie_start: Some(true),
            tie_stop: Some(false),
        };
        assert_eq!(
            canonical(source_note(&timed)),
            "{\"bar\":\"3\",\"dur\":\"1/8\",\"grace\":false,\"graced\":false,\"key\":-1,\
             \"on\":\"2\",\"short\":false,\"staff\":2,\"tie_start\":true,\"tie_stop\":false}"
        );
    }
}
