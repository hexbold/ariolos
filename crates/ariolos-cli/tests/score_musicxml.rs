//! `ariolos score musicxml [--ly]`: request (or LilyPond source) on stdin, `{musicxml, srcmap}`
//! on stdout, stable error codes on stderr without echoing the input. And `score parse`, whose
//! `--full` output the request is made of.

mod support;

use serde_json::{json, Value};
use support::run_text;

/// A pickup of two beamed eighths and one bar, in D major.
const SOURCE: &str = "\\version \"2.26.0\"\n\\language \"english\"\n\
    mel.0 = { d'8 e'8 }\n\
    mel.1 = { fs'4 g'4 a'2 }\n\
    melody = { \\clef treble \\key d \\major \\time 4/4 \\partial 4 \\mel.0 | \\mel.1 | \\bar \"|.\" }\n\
    \\score { \\new Staff \\melody }\n";

fn run(input: &[u8]) -> (i32, String, String) {
    run_text(&["score", "musicxml"], input)
}

/// The request for [`SOURCE`]: its model and positions as `score parse --full` reports them.
fn request() -> Value {
    let (code, stdout, stderr) = run_text(&["score", "parse", "--full"], SOURCE.as_bytes());
    assert_eq!(code, 0, "{stderr}");
    let parsed: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(
        support::keys(&parsed),
        ["findings", "model", "positions", "score_end"]
    );
    json!({"model": parsed["model"], "source": SOURCE, "positions": parsed["positions"]})
}

#[test]
fn parse_writes_the_model_alone_or_with_its_positions() {
    let (code, plain, stderr) = run_text(&["score", "parse"], SOURCE.as_bytes());
    assert_eq!(code, 0, "{stderr}");
    let model: Value = serde_json::from_str(&plain).unwrap();
    assert_eq!(model["streams"], json!(["mel"]));
    assert_eq!(model["measures"].as_array().unwrap().len(), 2);
    assert_eq!(request()["model"], model);
    let (code, stdout, stderr) = run_text(&["score", "parse"], b"\\language \"deutsch\" { c'4 }");
    assert_eq!((code, stdout.as_str(), stderr.as_str()), (2, "", "unsupported:language\n"));
}

#[test]
fn exports_musicxml_and_source_map() {
    let (code, stdout, stderr) = run(request().to_string().as_bytes());
    assert_eq!(code, 0, "{stderr}");
    let reply: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(support::keys(&reply), ["musicxml", "srcmap"]);
    let xml = reply["musicxml"].as_str().unwrap();
    assert!(xml.contains("<score-partwise version=\"4.0\">"));
    assert!(xml.contains("<fifths>2</fifths>"));
    assert!(xml.contains("<beam number=\"1\">begin</beam>"));
    assert_eq!(reply["srcmap"]["positions_valid"], true);
    assert_eq!(reply["srcmap"]["events"].as_array().unwrap().len(), 5);
}

#[test]
fn failures_write_no_stdout_and_never_echo_input() {
    let secret = "\\\\markup { secret-token }";
    let mut bad = request();
    bad["unexpected"] = json!(secret);
    for (input, code) in [
        (bad.to_string(), "invalid_request"),
        (format!("{{\"model\": \"{secret}\"}}"), "invalid_model"),
        (secret.to_string(), "invalid_request"),
    ] {
        let (exit, stdout, stderr) = run(input.as_bytes());
        assert_eq!(exit, 2);
        assert!(stdout.is_empty());
        assert!(stderr.starts_with(code), "{stderr}");
        assert!(!stderr.contains("secret-token"));
    }
}

#[test]
fn ly_source_exports_like_the_model_request() {
    let (code, from_source, stderr) = run_text(&["score", "musicxml", "--ly"], SOURCE.as_bytes());
    assert_eq!(code, 0, "{stderr}");
    assert!(stderr.is_empty());
    let (code, from_model, _) = run(request().to_string().as_bytes());
    assert_eq!(code, 0);
    assert_eq!(from_source, from_model);
}

#[test]
fn ly_refusals_name_the_category_and_never_echo_source() {
    let head = "\\version \"2.24.0\"\n\\language \"english\"\n";
    // An exporter refusal: a clef the exporter does not know.
    let unknown_clef =
        format!("{head}\\score {{ \\new Staff {{ \\clef \"secret-token\" c'1 }} }}\n");
    let mut not_utf8 = b"rh.1 = { c'4 secret-token ".to_vec();
    not_utf8.push(0xff);
    let too_large = "% secret-token\n".repeat(300_000);
    for (input, line) in [
        (
            b"\\language \"italiano\"\nrh.1 = { do'4 secret-token }\n".to_vec(),
            "unsupported:language\n",
        ),
        (
            format!("{head}x = {{ c'4 <c secret-token\n").into_bytes(),
            "unsupported:unterminated\n",
        ),
        (too_large.into_bytes(), "unsupported:too_large\n"),
        (not_utf8, "invalid_source: the source is not UTF-8\n"),
        (unknown_clef.into_bytes(), "unsupported_score: "),
    ] {
        let (exit, stdout, stderr) = run_text(&["score", "musicxml", "--ly"], &input);
        assert_eq!(exit, 2, "{stderr}");
        assert!(stdout.is_empty());
        assert!(stderr.starts_with(line), "{stderr}");
        assert_eq!(stderr.lines().count(), 1);
        assert!(!stderr.contains("secret-token"));
    }
}
