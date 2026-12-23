//! `ariolos score import`: MusicXML bytes on stdin, one line of sorted compact JSON on stdout
//! (the import at sounding pitch, its report, parts, source notes and the note check);
//! `--catalogue` and `--sniff`; stable failure codes on stderr without echoing the input.

mod support;

use std::path::PathBuf;

use serde_json::{json, Value};
use support::{keys, reply, smf, Track, TRIO_XML};

fn run(args: &[&str], input: &[u8]) -> (i32, String, String) {
    let args: Vec<&str> = ["score", "import"].iter().chain(args).copied().collect();
    support::run_text(&args, input)
}

/// One flute part: a whole note C4 in 4/4.
const FLUTE: &[u8] = br#"<?xml version="1.0"?><score-partwise><part-list><score-part id="P1">
<part-name>Flute</part-name></score-part></part-list><part id="P1"><measure number="1">
<attributes><divisions>1</divisions><time><beats>4</beats><beat-type>4</beat-type></time>
</attributes><note><pitch><step>C</step><octave>4</octave></pitch><duration>4</duration>
<type>whole</type></note></measure></part></score-partwise>"#;

/// A format-1 file (96 ticks per quarter) with one named track of `(on, key, length)` notes.
fn one_track(name: &str, notes: &[(u64, u8, u64)]) -> Vec<u8> {
    let mut track = Track::new().name(name);
    for &(on, key, length) in notes {
        track = track.note(on, length, 0, key, 90);
    }
    smf(1, 96, &[track])
}

fn temp_file(name: &str, data: &[u8]) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("score-import");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, data).unwrap();
    path
}

#[test]
fn imports_musicxml_as_one_sorted_json_line() {
    let (code, stdout, stderr) = run(&["--musicxml", "--title", "Fallback"], TRIO_XML);
    assert_eq!(code, 0, "{stderr}");
    assert!(stderr.is_empty());
    let r = reply(&stdout);
    assert_eq!(
        keys(&r),
        [
            "bar_starts",
            "parts",
            "report",
            "staff_parts",
            "stats",
            "text",
            "title"
        ]
    );
    assert_eq!(r["bar_starts"], json!([["1", "0"], ["2", "1"]]));
    assert_eq!(r["stats"], json!({"bars": 2, "notes": 12, "parts": 3}));
    // the work title wins over the default title
    assert_eq!(r["title"], "Fixture");
    assert_eq!(
        r["parts"][0],
        json!({"id": "P1", "instrument": "clarinet", "label": "Clarinet in Bb",
               "name": "Clarinet in Bb", "notes": 6, "percussion": false, "program": 71,
               "staves": 1, "suggested": "clarinet"})
    );
    assert_eq!(r["parts"][1]["staves"], 2);
    assert_eq!(r["parts"][2]["percussion"], true);
    assert_eq!(r["parts"][2]["program"], Value::Null);
    assert_eq!(
        r["report"],
        json!([{"bars": ["1"], "code": "chord_symbols", "count": 1, "details": []},
               {"bars": ["2"], "code": "figured_bass", "count": 1, "details": []}])
    );
    assert_eq!(r["staff_parts"]["clarinetInBb"], "P1");
    assert_eq!(r["staff_parts"]["pianoLower"], "P2");
    // sounding pitch: the B flat clarinet's written D major is C major, no \transposition
    let text = r["text"].as_str().unwrap();
    assert!(text.contains("\\key c \\major") && !text.contains("\\transposition"));
    assert!(text.contains("{ g'2 c''2 }"), "{text}");
}

#[test]
fn options_reach_the_import() {
    let (code, stdout, stderr) = run(
        &[
            "--musicxml",
            "--source-label",
            "MIDI",
            "--title",
            "My piece",
            "--instruments",
            "{\"P1\": \"oboe\", \"P9\": \"kazoo\"}",
        ],
        FLUTE,
    );
    assert_eq!(code, 0, "{stderr}");
    let r = reply(&stdout);
    assert_eq!(r["title"], "My piece");
    let text = r["text"].as_str().unwrap();
    assert!(text.contains("Imported from MIDI"));
    assert!(text.contains("title = \"My piece\""));
    assert!(text.contains("midiInstrument = \"oboe\""));
    assert_eq!(r["parts"][0]["instrument"], "oboe");
    assert_eq!(r["parts"][0]["suggested"], "flute");
    // an empty default title is none
    let (_, stdout, _) = run(&["--musicxml", "--title", ""], FLUTE);
    assert_eq!(reply(&stdout)["title"], Value::Null);
}

#[test]
fn source_notes_and_the_note_check() {
    let ok = temp_file("flute-ok.mid", &one_track("flute:flute", &[(0, 60, 384)]));
    let (code, stdout, stderr) = run(
        &[
            "--musicxml",
            "--source-notes",
            "--check-midi",
            ok.to_str().unwrap(),
        ],
        FLUTE,
    );
    assert_eq!(code, 0, "{stderr}");
    let r = reply(&stdout);
    assert_eq!(
        keys(&r),
        [
            "bar_starts",
            "check",
            "parts",
            "report",
            "source_notes",
            "staff_parts",
            "stats",
            "text",
            "title"
        ]
    );
    assert_eq!(
        r["source_notes"],
        json!({"P1": [{"bar": "1", "dur": "1", "grace": false, "graced": false, "key": 60,
                       "on": "0", "short": false, "staff": 1, "tie_start": false,
                       "tie_stop": false}]})
    );
    assert_eq!(
        r["check"],
        json!({"details": [], "matched": 1, "mismatches": 0, "notes": 1, "ok": true})
    );
    let wrong = temp_file(
        "flute-wrong.mid",
        &one_track("flute:flute", &[(0, 60, 192), (192, 62, 96)]),
    );
    let (code, stdout, stderr) = run(
        &["--musicxml", "--check-midi", wrong.to_str().unwrap()],
        FLUTE,
    );
    assert_eq!(code, 0, "{stderr}");
    let r = reply(&stdout);
    assert!(r.get("source_notes").is_none());
    assert_eq!(
        r["check"],
        json!({"details": [
                  {"bar": "1", "expected": "1", "found": "1/2", "kind": "duration",
                   "part": "Flute", "pitch": "C4"},
                  {"bar": "1", "kind": "extra", "part": "Flute", "pitch": "D4"}],
               "matched": 0, "mismatches": 2, "notes": 1, "ok": false})
    );
}

#[test]
fn catalogue_lists_programs_and_drum_keys() {
    let (code, stdout, stderr) = run(&["--catalogue"], b"");
    assert_eq!(code, 0, "{stderr}");
    let r = reply(&stdout);
    assert_eq!(keys(&r), ["drum_keys", "drums", "instruments"]);
    assert_eq!(r["drums"], "drums");
    // One entry per General MIDI program, in program order.
    let instruments = r["instruments"].as_array().unwrap();
    assert_eq!(instruments.len(), 128);
    for (i, it) in instruments.iter().enumerate() {
        assert_eq!(keys(it), ["label", "name", "program", "sound"]);
        assert_eq!(it["program"], i);
        assert!(it["name"].as_str().is_some_and(|name| !name.is_empty()));
    }
    assert_eq!(instruments[0]["name"], "acoustic grand");
    assert_eq!(instruments[73]["name"], "flute");
    // The General MIDI percussion keys, ascending, each with the names it is written by.
    let drums = r["drum_keys"].as_array().unwrap();
    let numbers: Vec<i64> = drums.iter().map(|d| d["key"].as_i64().unwrap()).collect();
    assert!(numbers.windows(2).all(|w| w[0] < w[1]));
    assert!(numbers.iter().all(|key| (0..128).contains(key)));
    for drum in drums {
        assert_eq!(keys(drum), ["key", "names"]);
        assert!(!drum["names"].as_array().unwrap().is_empty());
    }
}

#[test]
fn sniff_names_the_kind_from_the_content() {
    for (input, kind) in [
        (b"MThd\x00\x00\x00\x06".to_vec(), json!("midi")),
        (b"PK\x03\x04rest".to_vec(), json!("mxl")),
        (TRIO_XML.to_vec(), json!("musicxml")),
        (b"hello".to_vec(), Value::Null),
    ] {
        let (code, stdout, stderr) = run(&["--sniff"], &input);
        assert_eq!(code, 0, "{stderr}");
        assert_eq!(reply(&stdout), json!({ "kind": kind }));
    }
}

#[test]
fn failures_write_no_stdout_and_never_echo_input() {
    let no_notes = br#"<?xml version="1.0"?><score-partwise><part-list><score-part id="P1">
<part-name>secret-token</part-name></score-part></part-list><part id="P1"><measure number="1">
</measure></part></score-partwise>"#;
    let missing = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("score-import/secret-token.mid");
    let not_midi = temp_file("not-midi.mid", b"secret-token");
    let big = vec![b' '; ariolos_import::MAX_INPUT_BYTES + 1];
    let cases: Vec<(Vec<&str>, Vec<u8>, &str)> = vec![
        (
            vec!["--musicxml"],
            b"<html>secret-token</html>".to_vec(),
            "bad_file: ",
        ),
        (vec!["--musicxml"], b"secret-token".to_vec(), "bad_file: "),
        (vec!["--musicxml"], no_notes.to_vec(), "empty: "),
        (vec!["--musicxml"], big.clone(), "too_large: "),
        (vec!["--sniff"], big, "too_large: "),
        (
            vec!["--musicxml", "--instruments", "[\"secret-token\"]"],
            FLUTE.to_vec(),
            "invalid_options: ",
        ),
        (
            vec!["--musicxml", "--instruments", "{\"P1\": 3}"],
            FLUTE.to_vec(),
            "invalid_options: ",
        ),
        (
            vec!["--musicxml", "--source-label", "secret-token"],
            FLUTE.to_vec(),
            "invalid_options: ",
        ),
        (
            vec!["--musicxml", "--check-midi", "secret-token.mid"],
            FLUTE.to_vec(),
            "invalid_options: ",
        ),
        (
            vec!["--musicxml", "--check-midi", missing.to_str().unwrap()],
            FLUTE.to_vec(),
            "midi_unreadable: ",
        ),
        (
            vec!["--musicxml", "--check-midi", not_midi.to_str().unwrap()],
            FLUTE.to_vec(),
            "midi_unreadable: ",
        ),
    ];
    for (args, input, prefix) in cases {
        let (exit, stdout, stderr) = run(&args, &input);
        assert_eq!(exit, 2, "{args:?}: {stderr}");
        assert!(stdout.is_empty(), "{args:?}");
        assert!(stderr.starts_with(prefix), "{args:?}: {stderr}");
        assert_eq!(stderr.lines().count(), 1, "{args:?}: {stderr}");
        assert!(!stderr.contains("secret-token"), "{args:?}: {stderr}");
    }
}

#[test]
fn other_argument_shapes_print_the_usage() {
    for args in [
        &["--musicxml", "--track-names", "--track-names"][..],
        &["--musicxml", "--title"],
        &["--musicxml", "--unknown"],
        &["--catalogue", "--sniff"],
        &[],
    ] {
        let (exit, stdout, stderr) = run(args, FLUTE);
        assert_eq!((exit, stdout.as_str()), (2, ""), "{args:?}");
        assert!(stderr.starts_with(support::USAGE), "{args:?}: {stderr}");
    }
}
