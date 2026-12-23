//! Contract of the serde model: what is accepted, what is refused, and how it is written back.

use ariolos_score::{Score, MAX_MODEL_BYTES};
use serde_json::{json, Value};

fn score_with(measures: Value) -> Value {
    json!({
        "format": "ariolos-score", "version": 1, "lilypond_version": "2.24.0",
        "head": [], "streams": ["up"], "measures": measures, "tail": []
    })
}

fn bar(items: Value) -> Value {
    json!([{"label": "1", "bars": {"up": {"items": items}}}])
}

fn parse(v: &Value) -> Result<Score, String> {
    Score::from_json(&v.to_string()).map_err(|e| format!("{}: {}", e.code(), e.message()))
}

fn refused(v: &Value) -> String {
    match parse(v) {
        Ok(_) => panic!("expected a refusal for {v}"),
        Err(e) => e,
    }
}

fn note(extra: Value) -> Value {
    let mut n = json!({"type": "note", "pitch": {"step": "c", "alter": 0, "octave": 4}, "dur": {"base": 4}});
    for (k, v) in extra.as_object().unwrap() {
        n[k] = v.clone();
    }
    n
}

#[test]
fn minimal_model_round_trips() {
    let v = score_with(bar(json!([note(json!({}))])));
    let score = parse(&v).unwrap();
    assert_eq!(
        score.to_canonical_json().unwrap(),
        v.to_string().replace(' ', "")
    );
    // serde_json's own Value orders keys the same way the canonical form does.
    assert_eq!(
        serde_json::from_str::<Value>(&score.to_canonical_json().unwrap()).unwrap(),
        v
    );
}

#[test]
fn key_order_in_the_input_does_not_matter() {
    let text = r#"{"tail":[],"measures":[{"bars":{"up":{"items":[{"dur":{"base":8},"type":"rest"}]}},"label":"1"}],
        "streams":["up"],"head":[],"lilypond_version":null,"version":1,"format":"ariolos-score"}"#;
    let score = Score::from_json(text).unwrap();
    assert!(score.lilypond_version.is_none());
    assert!(score
        .to_canonical_json()
        .unwrap()
        .contains(r#""lilypond_version":null"#));
}

#[test]
fn unknown_fields_are_refused_everywhere() {
    let mut v = score_with(bar(json!([note(json!({}))])));
    v["extra"] = json!(1);
    assert!(refused(&v).starts_with("invalid_model"));
    for item in [
        note(json!({"colour": "red"})),
        json!({"type": "rest", "dur": {"base": 4}, "pitch": {"step": "c", "alter": 0}}),
        note(json!({"dur": {"base": 4, "dotz": 1}})),
        note(json!({"pitch": {"step": "c", "alter": 0, "octaves": 4}})),
        note(json!({"post": [{"kind": "tie", "value": "x"}]})),
        json!({"type": "voice_sep", "x": 1}),
        json!({"type": "barcheck", "x": 1}),
        json!({"type": "context", "keyword": "new", "context": "Staff",
               "with": [{"type": "assign", "name": "a", "value": "1", "x": 1}],
               "music": {"type": "seq", "items": []}}),
        json!({"type": "lyrics", "items": [{"text": "a", "colour": 1}]}),
    ] {
        refused(&score_with(bar(json!([item]))));
    }
}

#[test]
fn unknown_types_and_kinds_are_refused() {
    refused(&score_with(bar(json!([{"type": "nope"}]))));
    refused(&score_with(bar(json!([note(
        json!({"post": [{"kind": "nope"}]})
    )]))));
    refused(&score_with(bar(json!([{"dur": {"base": 4}}]))));
    let mut v = score_with(json!([]));
    v["head"] = json!([{"type": "nope"}]);
    refused(&v);
}

#[test]
fn null_is_refused_for_optional_fields_but_not_for_the_version() {
    refused(&score_with(bar(json!([note(json!({"post": null}))]))));
    refused(&score_with(bar(json!([note(json!({"tremolo": null}))]))));
    let mut v = score_with(json!([]));
    v["lilypond_version"] = Value::Null;
    parse(&v).unwrap();
    v.as_object_mut().unwrap().remove("lilypond_version");
    refused(&v);
}

#[test]
fn constants_and_header_fields_are_checked() {
    let mut v = score_with(json!([]));
    v["format"] = json!("other");
    refused(&v);
    let mut v = score_with(json!([]));
    v["version"] = json!(2);
    refused(&v);
    let mut v = score_with(json!([]));
    v["streams"] = json!(["ok", "bad1"]);
    refused(&v);
    let mut v = score_with(json!([]));
    v["streams"] = json!([""]);
    refused(&v);
    refused(&score_with(json!([{"label": "a-b", "bars": {}}])));
    refused(&score_with(json!([{"label": "", "bars": {}}])));
    parse(&score_with(json!([{"label": "12a", "bars": {}}]))).unwrap();
}

#[test]
fn pitches_alterations_and_durations_are_bounded() {
    let with_alter = |a: Value| {
        score_with(bar(json!([note(
            json!({"pitch": {"step": "c", "alter": a, "octave": 4}})
        )])))
    };
    for ok in [json!(-2), json!(-1.5), json!(0), json!(0.5), json!(2)] {
        parse(&with_alter(ok)).unwrap();
    }
    for bad in [json!(3), json!(0.3), json!(-2.5), json!("s"), json!(null)] {
        refused(&with_alter(bad));
    }
    // A whole float is accepted and written back as the integer.
    let back = parse(&with_alter(json!(1.0)))
        .unwrap()
        .to_canonical_json()
        .unwrap();
    assert!(
        back.contains(r#""alter":1,"#) && !back.contains("1.0"),
        "{back}"
    );
    assert!(parse(&with_alter(json!(0.5)))
        .unwrap()
        .to_canonical_json()
        .unwrap()
        .contains(r#""alter":0.5"#));

    let with_dur = |d: Value| score_with(bar(json!([note(json!({"dur": d}))])));
    for ok in [
        json!({"base": 1}),
        json!({"base": 128}),
        json!({"base": "breve"}),
        json!({"base": "maxima", "dots": 32}),
        json!({"base": 4, "scale": [3, 2]}),
    ] {
        parse(&with_dur(ok)).unwrap();
    }
    for bad in [
        json!({"base": 3}),
        json!({"base": 256}),
        json!({"base": 0}),
        json!({"base": -4}),
        json!({"base": "quarter"}),
        json!({"base": 4, "dots": 0}),
        json!({"base": 4, "dots": 33}),
        json!({"base": 4, "scale": [0, 1]}),
        json!({"base": 4, "scale": [1]}),
        json!({"base": 4, "scale": [1, 2, 3]}),
        json!({}),
    ] {
        refused(&with_dur(bad));
    }
}

#[test]
fn small_value_rules() {
    let item = |v: Value| score_with(bar(json!([v])));
    parse(&item(json!({"type": "time", "value": "12/8"}))).unwrap();
    for bad in ["4", "4/", "/4", "a/4", "4/4/4", "-4/4", ""] {
        refused(&item(json!({"type": "time", "value": bad})));
    }
    parse(&item(
        json!({"type": "tempo", "unit": {"base": 4}, "bpm": [60, 66]}),
    ))
    .unwrap();
    refused(&item(
        json!({"type": "tempo", "unit": {"base": 4}, "bpm": []}),
    ));
    refused(&item(
        json!({"type": "tempo", "unit": {"base": 4}, "bpm": [1, 2, 3]}),
    ));
    refused(&item(
        json!({"type": "tuplet", "ratio": [0, 2], "items": []}),
    ));
    refused(&item(json!({"type": "tuplet", "ratio": [3], "items": []})));
    refused(&item(json!({"type": "mark", "value": "other"})));
    refused(&item(
        json!({"type": "grace", "kind": "grace", "braced": true, "items": []}),
    ));
    refused(&item(
        json!({"type": "comment", "text": "x", "block": false}),
    ));
    refused(&item(
        json!({"type": "context", "keyword": "other", "context": "Staff", "music": {"type": "seq", "items": []}}),
    ));
    refused(&item(note(
        json!({"post": [{"kind": "slur", "value": "["}]}),
    )));
    refused(&item(note(
        json!({"post": [{"kind": "tie", "dir": "left"}]}),
    )));
    refused(&item(note(json!({"pitch": {"step": "h", "alter": 0}}))));
    refused(&item(note(
        json!({"pitch": {"step": "c", "alter": 0, "octave": 200}}),
    )));
    parse(&item(note(
        json!({"post": [{"kind": "fingering", "value": "x"}, {"kind": "fingering", "value": 3}]}),
    )))
    .unwrap();
    refused(&item(note(
        json!({"post": [{"kind": "fingering", "value": true}]}),
    )));
}

#[test]
fn the_two_bar_shapes_do_not_mix() {
    let text = json!({"text_only": true, "reason": "r", "lily": "x"});
    parse(&score_with(json!([{"label": "1", "bars": {"up": text}}]))).unwrap();
    for bad in [
        json!({"text_only": true, "reason": "r"}),
        json!({"text_only": true, "lily": "x"}),
        json!({"text_only": true, "reason": "r", "lily": "x", "items": []}),
        json!({"text_only": false, "reason": "r", "lily": "x"}),
        json!({"reason": "r", "items": []}),
        json!({"comments": []}),
        json!({"items": [], "mode": "other"}),
    ] {
        refused(&score_with(json!([{"label": "1", "bars": {"up": bad}}])));
    }
    parse(&score_with(json!([{"label": "1", "bars": {"up": {"items": [], "mode": "drum", "comments": ["a"], "trailing_comment": ""}}}]))).unwrap();
}

#[test]
fn syllables_and_score_entries_pick_their_shape() {
    let mut v = score_with(json!([]));
    v["head"] = json!([{"type": "assign", "name": "w", "value": {"type": "lyrics", "items": [
        {"text": "a", "hyphen": true}, {"skip": true}, {"lily": "\\x"}, {"type": "comment", "text": "c"}]}}]);
    parse(&v).unwrap();
    for bad in [
        json!({"skip": false}),
        json!({"text": "a", "hyphen": false}),
        json!({}),
        json!({"text": 1}),
    ] {
        v["head"][0]["value"]["items"] = json!([bad]);
        refused(&v);
    }
    let mut v = score_with(json!([]));
    v["tail"] = json!([{"type": "score", "items": [
        {"type": "seq", "items": []}, {"type": "block", "head": "\\layout", "items": []}, {"type": "comment", "text": "c"}]}]);
    parse(&v).unwrap();
    v["tail"][0]["items"] = json!([{"type": "block", "head": "\\paper", "items": []}]);
    refused(&v);
    v["tail"][0]["items"] = json!([{"type": "block", "head": "\\layout", "items": [], "x": 1}]);
    refused(&v);
    v["tail"][0]["items"] = json!([{"type": "block", "head": "\\layout"}]);
    refused(&v);
}

#[test]
fn oversized_and_malformed_input_is_refused_with_a_code() {
    let big = " ".repeat(MAX_MODEL_BYTES + 1);
    assert_eq!(
        Score::from_json(&big).unwrap_err().code(),
        "model_too_large"
    );
    assert_eq!(Score::from_json("{").unwrap_err().code(), "invalid_model");
    assert_eq!(Score::from_json("[]").unwrap_err().code(), "invalid_model");
    // serde_json's recursion limit bounds nesting.
    let deep = format!("{}1{}", "[".repeat(5000), "]".repeat(5000));
    assert_eq!(Score::from_json(&deep).unwrap_err().code(), "invalid_model");
}

#[test]
fn a_repeated_stream_in_one_measure_is_refused() {
    let text = r#"{"format":"ariolos-score","version":1,"lilypond_version":null,"head":[],"streams":["up"],
        "measures":[{"label":"1","bars":{"up":{"items":[]},"up":{"items":[]}}}],"tail":[]}"#;
    let err = Score::from_json(text).unwrap_err();
    assert_eq!(err.code(), "invalid_model");
    assert!(err.message().contains("duplicate key"), "{}", err.message());
}
