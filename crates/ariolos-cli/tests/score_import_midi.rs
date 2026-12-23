//! `ariolos score import --midi`: a MIDI file on stdin (SMF, RIFF RMID, MacBinary-wrapped SMF),
//! the same sorted compact JSON as `--musicxml` plus the `midi` object; `--explain` on stderr;
//! the MusicXML-only options refused; `--sniff` for every MIDI container the import opens.

mod support;

use std::path::PathBuf;

use serde_json::{json, Value};
use support::{keys, macbinary, reply, rmid, smf, Track};

fn run(args: &[&str], input: &[u8]) -> (i32, String, String) {
    let args: Vec<&str> = ["score", "import"].iter().chain(args).copied().collect();
    support::run_text(&args, input)
}

fn temp_file(name: &str, data: &[u8]) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("score-import-midi");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, data).unwrap();
    path
}

/// The flute's notes on `track`: four quarters and a whole note.
fn flute_notes(mut track: Track) -> Track {
    for (i, key) in [67u8, 71, 74, 71].into_iter().enumerate() {
        track = track.note(i as u64 * 480, 480, 0, key, 80);
    }
    track.note(1920, 1920, 0, 67, 80)
}

/// A flute in 4/4 at 90 quarters per minute, G major, as a format-0 file.
fn flute() -> Vec<u8> {
    let track = Track::new()
        .name("Flute")
        .program(0, 0, 73)
        .tempo(0, 90)
        .time_signature(0, 4, 4)
        .key_signature(0, 1, false);
    smf(0, 480, &[flute_notes(track)])
}

/// One flute part: a whole note C4 in 4/4.
const FLUTE_XML: &[u8] = br#"<?xml version="1.0"?><score-partwise><part-list><score-part id="P1">
<part-name>Flute</part-name></score-part></part-list><part id="P1"><measure number="1">
<attributes><divisions>1</divisions><time><beats>4</beats><beat-type>4</beat-type></time>
</attributes><note><pitch><step>C</step><octave>4</octave></pitch><duration>4</duration>
<type>whole</type></note></measure></part></score-partwise>"#;

#[test]
fn imports_midi_with_the_midi_object() {
    let (code, stdout, stderr) = run(&["--midi", "--title", "Fallback"], &flute());
    assert_eq!(code, 0, "{stderr}");
    assert!(stderr.is_empty(), "{stderr}");
    let r = reply(&stdout);
    assert_eq!(
        keys(&r),
        [
            "bar_starts",
            "midi",
            "parts",
            "report",
            "staff_parts",
            "stats",
            "text",
            "title"
        ]
    );
    assert_eq!(
        r["midi"],
        json!({"ariolos_marker": false, "format": 0, "key": {"fifths": 1, "mode": "major"},
               "meter": "4/4", "parts": [{"exact": true, "id": "P1", "situation": "grid"}],
               "ppq": 480, "situation": "grid", "tempo_bpm": 90})
    );
    assert_eq!(r["stats"], json!({"bars": 2, "notes": 5, "parts": 1}));
    assert_eq!(r["parts"][0]["instrument"], "flute");
    assert_eq!(r["title"], "Fallback");
    let text = r["text"].as_str().unwrap();
    assert!(text.contains("Imported from MIDI"), "{text}");
    assert!(text.contains("\\key g \\major"), "{text}");
}

#[test]
fn rmid_and_macbinary_import_as_the_plain_file() {
    let plain = reply(&run(&["--midi"], &flute()).1);
    for wrapped in [rmid(&flute()), macbinary(&flute())] {
        let (code, stdout, stderr) = run(&["--midi"], &wrapped);
        assert_eq!(code, 0, "{stderr}");
        assert_eq!(reply(&stdout), plain);
    }
}

#[test]
fn options_reach_the_midi_import() {
    let (code, stdout, stderr) = run(
        &[
            "--midi",
            "--instruments",
            "{\"P1\": \"oboe\", \"P9\": \"kazoo\"}",
            "--source-notes",
        ],
        &flute(),
    );
    assert_eq!(code, 0, "{stderr}");
    let r = reply(&stdout);
    assert_eq!(r["parts"][0]["instrument"], "oboe");
    assert_eq!(r["parts"][0]["suggested"], "flute");
    assert!(r["text"]
        .as_str()
        .unwrap()
        .contains("midiInstrument = \"oboe\""));
    assert_eq!(r["source_notes"]["P1"].as_array().unwrap().len(), 5);
    // an empty title is none
    let (_, stdout, _) = run(&["--midi", "--title", ""], &flute());
    assert_eq!(reply(&stdout)["title"], Value::Null);
}

#[test]
fn the_note_check_runs_against_a_midi_file() {
    let (_, stdout, _) = run(&["--midi"], &flute());
    let r = reply(&stdout);
    let staff = keys(&r["staff_parts"])[0].to_string();
    // The file to check against names its track after the staff, as LilyPond's MIDI does.
    let notes = flute_notes(Track::new().name(&format!("{staff}:{staff}")));
    let lily = temp_file(
        "flute-lily.mid",
        &smf(1, 480, &[Track::new().tempo(0, 90), notes]),
    );
    let (code, stdout, stderr) = run(
        &["--midi", "--check-midi", lily.to_str().unwrap()],
        &flute(),
    );
    assert_eq!(code, 0, "{stderr}");
    let r = reply(&stdout);
    assert!(r.get("midi").is_some());
    assert_eq!(
        r["check"],
        json!({"details": [], "matched": 5, "mismatches": 0, "notes": 5, "ok": true})
    );
}

#[test]
fn explain_writes_the_decisions_on_stderr_only() {
    let (code, stdout, stderr) = run(&["--midi", "--explain"], &flute());
    assert_eq!(code, 0, "{stderr}");
    assert!(stderr.contains("situation: grid"), "{stderr}");
    assert!(stderr.contains("notes: kept=5"), "{stderr}");
    // the reply is the one without --explain
    let plain = run(&["--midi"], &flute()).1;
    assert_eq!(stdout, plain);
}

#[test]
fn a_format_1_file_imports_one_part_per_instrument_track() {
    let conductor = Track::new().tempo(0, 120).time_signature(0, 3, 4);
    let violin = (Track::new().name("Violin").program(0, 0, 40))
        .note(0, 960, 0, 67, 80)
        .note(960, 480, 0, 69, 80)
        .note(1440, 1440, 0, 71, 80);
    let cello = (Track::new().name("Cello").program(0, 1, 42))
        .note(0, 1440, 1, 43, 80)
        .note(1440, 1440, 1, 47, 80);
    let (code, stdout, stderr) = run(&["--midi"], &smf(1, 480, &[conductor, violin, cello]));
    assert_eq!(code, 0, "{stderr}");
    let r = reply(&stdout);
    assert_eq!(r["stats"], json!({"bars": 2, "notes": 5, "parts": 2}));
    assert_eq!(r["midi"]["format"], 1);
    assert_eq!(r["midi"]["meter"], "3/4");
    assert_eq!(r["parts"][0]["instrument"], "violin");
    assert_eq!(r["parts"][1]["instrument"], "cello");
}

#[test]
fn sniff_names_every_midi_container() {
    let mut clip = b"SMF2CLIP".to_vec();
    clip.extend([0; 16]);
    for input in [flute(), rmid(&flute()), macbinary(&flute()), clip] {
        let (code, stdout, stderr) = run(&["--sniff"], &input);
        assert_eq!(code, 0, "{stderr}");
        assert_eq!(reply(&stdout), json!({"kind": "midi"}));
    }
    // a RIFF file that is no RMID is not MIDI
    let (_, stdout, _) = run(&["--sniff"], b"RIFF\x04\x00\x00\x00WAVE");
    assert_eq!(reply(&stdout), json!({"kind": null}));
}

#[test]
fn failures_write_no_stdout_and_never_echo_input() {
    let mut clip = b"SMF2CLIP".to_vec();
    clip.extend(b"secret-token");
    let no_notes = smf(1, 480, &[Track::new().name("secret-token")]);
    let big = vec![b' '; ariolos_import::MAX_MIDI_BYTES + 1];
    let cases: Vec<(Vec<&str>, Vec<u8>, &str)> = vec![
        (vec!["--midi"], FLUTE_XML.to_vec(), "bad_file: "),
        (vec!["--midi"], b"secret-token".to_vec(), "bad_file: "),
        (vec!["--midi"], b"MThd\x00\x00".to_vec(), "bad_file: "),
        (vec!["--midi"], clip, "bad_file: "),
        (vec!["--midi"], no_notes, "empty: "),
        (vec!["--midi"], big, "too_large: "),
        (vec!["--midi", "--musicxml"], flute(), "invalid_options: "),
        (
            vec!["--musicxml", "--midi"],
            FLUTE_XML.to_vec(),
            "invalid_options: ",
        ),
        (
            vec!["--midi", "--source-label", "MIDI"],
            flute(),
            "invalid_options: ",
        ),
        (
            vec!["--midi", "--track-names"],
            flute(),
            "invalid_options: ",
        ),
        (
            vec!["--midi", "--instruments", "[\"secret-token\"]"],
            flute(),
            "invalid_options: ",
        ),
        (
            vec!["--midi", "--check-midi", "secret-token.mid"],
            flute(),
            "invalid_options: ",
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
        &["--midi", "--explain", "--explain"][..],
        &["--midi", "--title"],
        &["--midi", "--unknown"],
        &["--musicxml", "--explain"],
    ] {
        let (exit, stdout, stderr) = run(args, &flute());
        assert_eq!((exit, stdout.as_str()), (2, ""), "{args:?}");
        assert!(stderr.starts_with(support::USAGE), "{args:?}: {stderr}");
    }
}
