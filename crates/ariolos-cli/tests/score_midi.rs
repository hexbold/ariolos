//! `ariolos score midi --ly [--json]`: LilyPond source on stdin, a Standard MIDI File (or a JSON
//! envelope with the bar map) on stdout, stable error codes on stderr without echoing input.

mod support;

use support::run;

const SOURCE: &str = "\\version \"2.24.0\"\n\\language \"english\"\n\\score { \\new Staff { \\tempo 4 = 120 c'4 d' e' f' | g'1 } \\layout { } \\midi { } }\n";

#[test]
fn writes_a_standard_midi_file() {
    let (code, stdout, stderr) = run(&["score", "midi", "--ly"], SOURCE.as_bytes());
    assert_eq!(code, 0, "{stderr}");
    assert!(stderr.is_empty());
    assert_eq!(&stdout[..4], b"MThd");
    // Format 1, two tracks, 960 ticks per quarter note.
    assert_eq!(&stdout[8..14], &[0, 1, 0, 2, 0x03, 0xc0]);
}

#[test]
fn json_envelope_carries_the_bar_map() {
    let (code, stdout, stderr) = run(&["score", "midi", "--ly", "--json"], SOURCE.as_bytes());
    assert_eq!(code, 0, "{stderr}");
    let reply: serde_json::Value = serde_json::from_slice(&stdout).unwrap();
    assert_eq!(support::keys(&reply), ["bar_map", "midi"]);
    // Base64 of `MThd`.
    assert!(reply["midi"].as_str().unwrap().starts_with("TVRoZA"));
    let bars = reply["bar_map"]["bars"].as_array().unwrap();
    assert_eq!(bars.len(), 2);
    assert_eq!(bars[1]["tick"], 3840);
    assert_eq!(bars[1]["seconds"], 2.0);
    assert_eq!(reply["bar_map"]["ppq"], 960);
}

#[test]
fn failures_write_no_stdout_and_never_echo_input() {
    let secret = "secret-token";
    let cases: Vec<(Vec<u8>, &str)> = vec![
        (
            format!("\\version \"2.24.0\"\n\\language \"english\"\n\\score {{ \\new Staff {{ s1 }} \\layout {{ }} }}\n% {secret}\n").into_bytes(),
            "unsupported_score: ",
        ),
        (
            format!("\\language \"english\"\n{{ c'4 }}\nfoo.1 = {{ c'1 }}\nfoo.1 = {{ d'1 }}\n% {secret}\n").into_bytes(),
            "unsupported:",
        ),
        (vec![0xff, 0xfe, b'c'], "invalid_source"),
    ];
    for (input, prefix) in cases {
        let (code, stdout, stderr) = run(&["score", "midi", "--ly"], &input);
        assert_eq!(code, 2, "{stderr}");
        assert!(stdout.is_empty());
        assert!(stderr.starts_with(prefix), "{stderr}");
        assert!(!stderr.contains(secret));
        assert_eq!(stderr.lines().count(), 1);
    }
}

#[test]
fn oversized_source_is_refused() {
    let big = vec![b'%'; ariolos_score::parser::MAX_SOURCE_BYTES + 1];
    let (code, stdout, stderr) = run(&["score", "midi", "--ly"], &big);
    assert_eq!(code, 2);
    assert!(stdout.is_empty());
    assert_eq!(stderr, "unsupported:too_large\n");
}

#[test]
fn options_change_the_performance() {
    let source = "\\version \"2.24.0\"\n\\language \"english\"\n\\score { \\new Staff { \\tempo 4 = 120 c'2 d'2\\fermata } \\layout { } \\midi { } }\n";
    let plain = run(&["score", "midi", "--ly", "--json"], source.as_bytes());
    let none = run(
        &[
            "score",
            "midi",
            "--ly",
            "--json",
            "--options",
            "{\"fermatas\": 0}",
        ],
        source.as_bytes(),
    );
    assert_eq!((plain.0, none.0), (0, 0), "{} {}", plain.2, none.2);
    let secs = |out: &[u8]| {
        let v: serde_json::Value = serde_json::from_slice(out).unwrap();
        v["bar_map"]["duration_seconds"].as_f64().unwrap()
    };
    // Without the fermata hold the bar lasts its written 2 seconds.
    assert!((secs(&none.1) - 2.0).abs() < 1e-6);
    assert!(secs(&plain.1) > 2.4);
}

#[test]
fn refused_options_write_no_stdout_and_never_echo_them() {
    for options in [
        "{\"secret-token\": 1}".to_string(),
        "{\"dynamic_range\": 9}".to_string(),
        "secret-token".to_string(),
        format!(
            "{{\"parts\": {{\"P1\": {{\"accents\": \"{}\"}}}}}}",
            "secret-token"
        ),
        "x".repeat(ariolos_midi::MAX_OPTIONS_BYTES + 1),
    ] {
        let (code, stdout, stderr) = run(
            &["score", "midi", "--ly", "--options", &options],
            SOURCE.as_bytes(),
        );
        assert_eq!(code, 2, "{stderr}");
        assert!(stdout.is_empty());
        assert!(stderr.starts_with("invalid_options: "), "{stderr}");
        assert!(!stderr.contains("secret"));
        assert_eq!(stderr.lines().count(), 1);
    }
}

#[test]
fn other_argument_shapes_print_the_usage() {
    for args in [
        &["score", "midi"][..],
        &["score", "midi", "--json"],
        &["score", "midi", "--ly", "--options"],
    ] {
        let (code, stdout, stderr) = run(args, SOURCE.as_bytes());
        assert_eq!((code, stdout.len()), (2, 0), "{args:?}");
        assert!(stderr.starts_with(support::USAGE), "{args:?}: {stderr}");
    }
}
