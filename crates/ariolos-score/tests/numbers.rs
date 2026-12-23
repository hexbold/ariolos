//! Numbers read the same with and without serde_json's `arbitrary_precision`, which the root
//! workspace turns on. Run the whole suite both ways:
//!
//!     cargo test -p ariolos-score
//!     cargo test -p ariolos-score --features test-arbitrary-precision
//!
//! Each number field is tried in every position where serde buffers it: a bar item (the
//! internally tagged `Item`), a head assignment (`Top`) and a `\score` entry (read through
//! `serde_json::Value`).

use ariolos_score::Score;
use serde_json::{json, Value};

/// Where the number under test goes.
const SLOT: &str = "\"@N@\"";

/// One canonical model per position, each holding `item` once.
fn models(item: &Value) -> [String; 3] {
    let score = |head: Value, bar: Value, tail: Value| {
        json!({
            "format": "ariolos-score", "version": 1, "lilypond_version": null,
            "head": head, "streams": ["up"],
            "measures": [{"label": "1", "bars": {"up": {"items": bar}}}],
            "tail": tail
        })
        .to_string()
    };
    [
        score(json!([]), json!([item]), json!([])),
        score(
            json!([{"type": "assign", "name": "x", "value": {"type": "seq", "items": [item]}}]),
            json!([]),
            json!([]),
        ),
        score(
            json!([]),
            json!([]),
            json!([{"type": "score", "items": [item]}]),
        ),
    ]
}

fn note(pitch: Value, dur: Value) -> Value {
    json!({"type": "note", "pitch": pitch, "dur": dur})
}

fn c4() -> Value {
    json!({"step": "c", "alter": 0, "octave": 4})
}

fn quarter() -> Value {
    json!({"base": 4})
}

/// `(raw number, canonical number written back)`; `None`: the model is refused.
type Cases = &'static [(&'static str, Option<&'static str>)];

fn case(field: &'static str, item: Value, cases: Cases) -> (&'static str, Value, Cases) {
    (field, item, cases)
}

fn cases() -> Vec<(&'static str, Value, Cases)> {
    let n = "@N@";
    vec![
        case(
            "alter",
            note(json!({"step": "c", "alter": n, "octave": 4}), quarter()),
            &[
                ("0.5", Some("0.5")),
                ("-1.5", Some("-1.5")),
                ("2", Some("2")),
                ("-2", Some("-2")),
                ("1.0", Some("1")),
                ("5e-1", Some("0.5")),
                ("1E0", Some("1")),
                ("-0", Some("0")),
                ("-0.0", Some("0")),
                ("0.3", None),
                ("2.5", None),
                ("3", None),
                ("-2.5", None),
                ("1e400", None),
                ("18446744073709551616", None),
            ],
        ),
        case(
            "octave",
            note(json!({"step": "c", "alter": 0, "octave": n}), quarter()),
            &[
                ("4", Some("4")),
                ("-1", Some("-1")),
                ("-0", Some("0")),
                ("4.0", None),
                ("4.5", None),
                ("128", None),
                ("1e1", None),
            ],
        ),
        case(
            "base",
            note(c4(), json!({"base": n})),
            &[
                ("4", Some("4")),
                ("128", Some("128")),
                ("4.0", None),
                ("3", None),
                ("256", None),
                ("-4", None),
                ("-0", None),
                ("1e400", None),
            ],
        ),
        case(
            "dots",
            note(c4(), json!({"base": 4, "dots": n})),
            &[
                ("1", Some("1")),
                ("32", Some("32")),
                ("1.0", None),
                ("0", None),
                ("-0", None),
                ("33", None),
            ],
        ),
        case(
            "scale",
            note(c4(), json!({"base": 4, "scale": [n, 2]})),
            &[
                ("3", Some("3")),
                ("3.0", None),
                ("0", None),
                ("-0", None),
                ("4294967296", None),
            ],
        ),
        case(
            "tremolo",
            json!({"type": "note", "pitch": c4(), "dur": quarter(), "tremolo": n}),
            &[
                ("16", Some("16")),
                ("0", Some("0")),
                ("-0", Some("0")),
                ("16.0", None),
                ("-1", None),
                ("4294967296", None),
            ],
        ),
        case(
            "chord",
            json!({"type": "chord", "notes": [{"pitch": {"step": "e", "alter": n, "octave": 4}}],
                   "dur": {"base": 2, "dots": 1}, "tremolo": 8}),
            &[("-0.5", Some("-0.5")), ("0.25", None)],
        ),
        case(
            "rest position",
            json!({"type": "rest", "dur": quarter(), "position": {"step": "a", "alter": 0, "octave": n}}),
            &[("4", Some("4")), ("4.0", None)],
        ),
        case(
            "key",
            json!({"type": "key", "tonic": {"step": "b", "alter": n}, "mode": "\\major"}),
            &[("-0.5", Some("-0.5")), ("1.5", Some("1.5")), ("0.75", None)],
        ),
        case(
            "transposition",
            json!({"type": "transposition", "pitch": {"step": "b", "alter": n, "octave": 3}}),
            &[("-1.5", Some("-1.5")), ("-1.25", None)],
        ),
        case(
            "tuplet",
            json!({"type": "tuplet", "ratio": [n, 2], "span": {"base": 8, "scale": [1, 2]}, "items": []}),
            &[("3", Some("3")), ("3.0", None), ("0", None)],
        ),
        case(
            "after grace",
            json!({"type": "after_grace", "fraction": [n, 16], "main": note(c4(), quarter()), "items": []}),
            &[("15", Some("15")), ("-15", Some("-15")), ("1.5", None)],
        ),
        case(
            "tempo",
            json!({"type": "tempo", "unit": {"base": 4, "dots": 1}, "bpm": [60, n]}),
            &[("66", Some("66")), ("60.5", None), ("6e1", None)],
        ),
        case(
            "partial",
            json!({"type": "partial", "dur": {"base": n}}),
            &[("8", Some("8")), ("8.0", None)],
        ),
        case(
            "ottava",
            json!({"type": "ottava", "value": n}),
            &[
                ("-1", Some("-1")),
                ("9223372036854775807", Some("9223372036854775807")),
                ("-9223372036854775808", Some("-9223372036854775808")),
                ("-0.0", Some("0")),
                ("-9223372036854775809", None),
                ("1.0", None),
            ],
        ),
        case(
            "repeat",
            json!({"type": "repeat", "kind": "volta", "count": n, "music": {"type": "seq", "items": []}}),
            &[("2", Some("2")), ("2.0", None)],
        ),
        case(
            "fingering",
            json!({"type": "note", "pitch": c4(), "dur": quarter(),
                   "post": [{"kind": "fingering", "value": n}, {"kind": "fingering", "value": "x"}]}),
            &[
                ("3", Some("3")),
                ("-0", Some("0")),
                ("3.5", None),
                ("3.0", None),
            ],
        ),
        case(
            "string number",
            json!({"type": "note", "pitch": c4(), "dur": quarter(),
                   "post": [{"kind": "string_number", "value": n}]}),
            &[("2", Some("2")), ("2.0", None)],
        ),
        case(
            "lyrics",
            json!({"type": "lyrics", "items": [{"text": "a", "dur": {"base": 4, "dots": n}}]}),
            &[("1", Some("1")), ("1.0", None)],
        ),
    ]
}

#[test]
fn every_number_field_reads_alike_in_every_buffered_position() {
    for (field, item, cases) in cases() {
        for (position, template) in models(&item).iter().enumerate() {
            assert!(template.contains(SLOT), "{field}: no slot in {template}");
            for (raw, want) in cases {
                let text = template.replace(SLOT, raw);
                let read = Score::from_json(&text);
                match want {
                    Some(back) => {
                        let score = read.unwrap_or_else(|e| {
                            panic!("{field} {raw} in position {position} refused: {e}")
                        });
                        assert_eq!(
                            score.to_canonical_json().unwrap(),
                            template.replace(SLOT, back),
                            "{field} {raw} in position {position}"
                        );
                    }
                    None => {
                        let err = read.err().unwrap_or_else(|| {
                            panic!("{field} {raw} in position {position} accepted")
                        });
                        assert_eq!(err.code(), "invalid_model", "{field} {raw}: {err}");
                    }
                }
            }
        }
    }
}

#[test]
fn the_version_is_read_alike() {
    let [template, ..] = models(&note(c4(), quarter()));
    let with_version =
        |raw: &str| template.replacen("\"version\":1", &format!("\"version\":{raw}"), 1);
    assert!(Score::from_json(&with_version("1")).is_ok());
    for bad in ["1.0", "1e0", "-0", "2", "18446744073709551617"] {
        assert!(
            Score::from_json(&with_version(bad)).is_err(),
            "version {bad}"
        );
    }
}

#[test]
fn the_test_feature_turns_on_arbitrary_precision() {
    let digits = "0.10000000000000000000001";
    let kept = serde_json::from_str::<Value>(digits).unwrap().to_string() == digits;
    println!("serde_json arbitrary_precision: {kept}");
    if cfg!(feature = "test-arbitrary-precision") {
        assert!(
            kept,
            "the feature must build serde_json with arbitrary_precision"
        );
    }
}
