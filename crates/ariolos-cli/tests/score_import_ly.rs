//! `ariolos score import --ly`: a LilyPond file on stdin; exit 0 with one line of sorted
//! compact JSON, exit 3 with the refusals on stdout, exit 2 with one stderr line; never the
//! file's text in a refusal or failure. And `--sniff` naming a LilyPond file `ly`.

mod support;

use serde_json::{json, Value};
use support::{keys, reply, DUO};

fn run(args: &[&str], input: &[u8]) -> (i32, String, String) {
    let args: Vec<&str> = (["score", "import", "--ly"].iter())
        .chain(args)
        .copied()
        .collect();
    support::run_text(&args, input)
}

#[test]
fn a_strict_file_comes_back_unchanged() {
    let (code, stdout, stderr) = run(&["--title", "Fallback"], DUO.as_bytes());
    assert_eq!(code, 0, "{stderr}");
    assert!(stderr.is_empty());
    let r = reply(&stdout);
    assert_eq!(
        keys(&r),
        [
            "bar_starts",
            "check",
            "parts",
            "report",
            "staff_parts",
            "stats",
            "text",
            "title",
            "warnings"
        ]
    );
    assert_eq!(r["text"], DUO);
    assert_eq!(r["report"], json!([]));
    assert_eq!(r["warnings"], json!([]));
    assert_eq!(
        r["check"],
        json!({"engravable": true, "notation": "same", "sound": "same"})
    );
    assert_eq!(r["bar_starts"], json!([["1", "0"], ["2", "3/4"], ["3", "3/2"], ["4", "9/4"]]));
    let part = &r["parts"][0];
    assert_eq!(
        keys(part),
        [
            "id",
            "instrument",
            "label",
            "name",
            "notes",
            "percussion",
            "program",
            "staves",
            "suggested"
        ]
    );
    assert_eq!(part["id"], "P1");
    // the violin, then the piano on two staves
    assert_eq!(part["staves"], 1);
    assert_eq!(r["parts"][1]["staves"], 2);
    assert_eq!(r["stats"], json!({"bars": 4, "notes": 27, "parts": 2}));
    // the header's title wins over --title
    assert_eq!(r["title"], "Fixture");
}

#[test]
fn the_title_option_is_the_fallback() {
    let src = "\\version \"2.26.0\"\n\\language \"english\"\n\\header { tagline = ##f }\nmel.1 = { c'1 }\nmel = { \\clef treble \\key c \\major \\time 4/4 \\mel.1 | }\n\\score { \\new Staff \\with { midiInstrument = \"flute\" } \\mel \\layout {} \\midi {} }\n";
    let (code, stdout, stderr) = run(&["--title", "From the file name"], src.as_bytes());
    assert_eq!(code, 0, "{stderr}");
    let r = reply(&stdout);
    assert_eq!(r["title"], "From the file name");
    assert_eq!(r["parts"][0]["instrument"], "flute");
    assert_eq!(r["parts"][0]["program"], 73);
    assert_eq!(r["stats"], json!({"bars": 1, "notes": 1, "parts": 1}));
}

#[test]
fn scheme_is_refused_with_exit_3_and_no_echo() {
    let src = "\\version \"2.26.0\"\n\\language \"english\"\nsecret = #(display \"leak-me\")\n\\score { { c'1 } }\n";
    let (code, stdout, stderr) = run(&[], src.as_bytes());
    assert_eq!(code, 3);
    assert!(stderr.is_empty());
    assert_eq!(
        reply(&stdout),
        json!({"refusals": [{"at": null, "code": "scheme", "line": 3}]})
    );
    assert!(!stdout.contains("leak-me") && !stdout.contains("secret"));
}

#[test]
fn a_file_without_score_is_refused() {
    let src = "\\version \"2.26.0\"\n\\language \"english\"\nmel = { c'1 }\n";
    let (code, stdout, _) = run(&[], src.as_bytes());
    assert_eq!(code, 3);
    assert_eq!(
        reply(&stdout),
        json!({"refusals": [{"at": null, "code": "no_score", "line": null}]})
    );
}

#[test]
fn unreadable_input_fails_on_stderr() {
    for (input, line) in [
        (&b"\\score { \xff }"[..], "bad_file: the file is not UTF-8"),
        (b"\n  \n", "empty: the file is empty"),
    ] {
        let (code, stdout, stderr) = run(&[], input);
        assert_eq!(code, 2);
        assert!(stdout.is_empty());
        assert_eq!(stderr, format!("{line}\n"));
    }
    let big = vec![b' '; ariolos_lyimport::MAX_INPUT_BYTES + 1];
    let (code, stdout, stderr) = run(&[], &big);
    assert_eq!((code, stdout.as_str()), (2, ""));
    assert_eq!(stderr, "too_large: the file is too large\n");
    let (code, _, stderr) = run(&["--title", "\u{1F3B5}"], b"\\score { c'1 }");
    assert_ne!(code, 2, "{stderr}");
}

#[test]
fn sniff_says_ly_for_lilypond_text() {
    let words = br#"<?xml version="1.0"?><score-partwise><part-list><score-part id="P1"><part-name>x</part-name></score-part></part-list><part id="P1"><measure number="1"><note><pitch><step>C</step><octave>4</octave></pitch><duration>4</duration><lyric><text>\version \score</text></lyric></note></measure></part></score-partwise>"#;
    for (input, kind) in [
        (DUO.as_bytes().to_vec(), json!("ly")),
        (
            "\u{feff}% from Windows\r\n\\version \"2.24.0\"\r\n{ c'4 }\r\n"
                .as_bytes()
                .to_vec(),
            json!("ly"),
        ),
        // MusicXML that mentions LilyPond commands stays MusicXML
        (words.to_vec(), json!("musicxml")),
        // LilyPond that mentions MusicXML in a comment is LilyPond
        (
            "% exported from <score-partwise> by a tool\n\\version \"2.24.0\"\n{ c'4 }\n"
                .as_bytes()
                .to_vec(),
            json!("ly"),
        ),
        (
            "\u{feff}\n  <?xml version=\"1.0\"?><score-partwise version=\"4.0\"> \\score"
                .as_bytes()
                .to_vec(),
            json!("musicxml"),
        ),
        (b"MThd\x00\x00\x00\x06\\version".to_vec(), json!("midi")),
        (b"hello".to_vec(), Value::Null),
        (b"# Notes\n\\score { c'1 }\n".to_vec(), Value::Null),
    ] {
        let (code, stdout, stderr) = support::run_text(&["score", "import", "--sniff"], &input);
        assert_eq!(code, 0, "{stderr}");
        assert_eq!(reply(&stdout), json!({ "kind": kind }));
    }
}
