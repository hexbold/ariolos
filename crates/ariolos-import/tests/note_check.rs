//! The note check on imported scores: the import's text plays the notes of its source.
//!
//! The check reads LilyPond's MIDI of the text (tracks named `<staff>:<voice>`, repeats played
//! once). The fixtures `tests/fixtures/imported/*.midi` are such files, stored with the text
//! they were made from. Everywhere else the current text is played by the MIDI writer in its
//! reference reading, which names a track after its part and plays a repeat twice.

mod common;

use ariolos_import::check;
use ariolos_import::{ImportResult, Options};
use ariolos_score::parse;

use common::*;

/// `text` without its comments and its spacing.
fn music(text: &str) -> String {
    let lines: Vec<&str> = text
        .lines()
        .map(|line| line.split('%').next().unwrap_or(""))
        .collect();
    lines
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// LilyPond's MIDI of the stored text `imported/<name>.ly`, which has to be the music the
/// importer writes for the file: else the MIDI is of another text.
fn imported_midi(name: &str, res: &ImportResult) -> Vec<u8> {
    let stored = String::from_utf8(fixture(&format!("imported/{name}.ly"))).unwrap();
    assert_eq!(
        music(&res.text),
        music(&stored),
        "the import of {name} changed: store its text and LilyPond's MIDI of it again \
         (tests/fixtures/README.md)"
    );
    fixture(&format!("imported/{name}.midi"))
}

#[test]
fn constructs_notes_match_lilypond_midi() {
    let res = read(&fixture("constructs.musicxml"));
    let chk = check::check_import(&res, &imported_midi("constructs", &res)).unwrap();
    assert!(chk.ok, "{chk:?}");
    assert_eq!(chk.notes, 29); // 30 written notes, the tied pair sounds once
}

#[test]
fn note_check_reports_a_wrong_pitch() {
    // the stored MIDI is LilyPond's of the text with `<fs' a'>2.` replaced by `<fs' as'>2.`
    let res = read(&fixture("constructs.musicxml"));
    assert_eq!(res.text.matches("<fs' a'>2.").count(), 1);
    imported_midi("constructs", &res);
    let midi = fixture("imported/constructs_wrong_pitch.midi");
    let chk = check::check_import(&res, &midi).unwrap();
    assert!(!chk.ok && chk.mismatches == 2, "{chk:?}");
    let mut kinds: Vec<(&str, &str, &str)> = chk
        .details
        .iter()
        .map(|d| (d.kind, d.pitch.as_str(), d.bar.as_str()))
        .collect();
    kinds.sort_unstable();
    assert_eq!(kinds, [("extra", "A#4", "1"), ("missing", "A4", "1")]);
}

#[test]
fn musescore_exports_import_and_match() {
    let mut names: Vec<String> = std::fs::read_dir(fixture_dir())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.contains("musescore") && n.ends_with(".musicxml"))
        .collect();
    names.sort();
    assert_eq!(names.len(), 7, "{names:?}");
    for name in names {
        // MuseScore's export of a MIDI file it imported carries the track names
        let midi = name.ends_with(".musescore.musicxml");
        let opts = Options {
            track_names: midi,
            ..Options::default()
        };
        let res = read_with(&fixture(&name), &opts);
        assert_eq!(parse(&res.text).unwrap(), res.score, "{name}");
        let chk = if name == "musescore_repeat_alternatives.musicxml" {
            // a repeat: checked against LilyPond's MIDI, which plays it once
            let midi = imported_midi("musescore_repeat_alternatives", &res);
            check::check_import(&res, &midi).unwrap()
        } else {
            verify(&res)
        };
        assert!(chk.ok, "{name}: {:?}", chk.details);
    }
}

/// The signed accidental count of every `\key` of `text` (sharps positive).
fn key_signatures(text: &str) -> Vec<i32> {
    const MAJOR: [(&str, i32); 15] = [
        ("cf", -7),
        ("gf", -6),
        ("df", -5),
        ("af", -4),
        ("ef", -3),
        ("bf", -2),
        ("f", -1),
        ("c", 0),
        ("g", 1),
        ("d", 2),
        ("a", 3),
        ("e", 4),
        ("b", 5),
        ("fs", 6),
        ("cs", 7),
    ];
    let words: Vec<&str> = text.split_whitespace().collect();
    words
        .windows(3)
        .filter(|w| w[0] == "\\key")
        .map(|w| {
            assert_eq!(w[2], "\\major", "{w:?}");
            MAJOR
                .iter()
                .find(|(tonic, _)| *tonic == w[1])
                .unwrap_or_else(|| panic!("{} major has more than seven accidentals", w[1]))
                .1
        })
        .collect()
}

#[test]
fn transposed_keys_stay_within_seven_accidentals() {
    // A Bb clarinet written in Gb major sounds in Fb major, and one with a chromatic-only
    // <transpose> in D major would be spelled in Dbb major: both get the enharmonic key of at
    // most seven accidentals.
    let gb = format!(
        "{}{}",
        key_tr(-6, "<diatonic>-1</diatonic><chromatic>-2</chromatic>"),
        quarters(&[("G", -1, 4), ("A", -1, 4), ("B", -1, 4), ("C", -1, 5)])
    );
    let d = format!(
        "{}{}",
        key_tr(2, "<chromatic>-2</chromatic>"),
        quarters(&[("D", 0, 5), ("E", 0, 5), ("F", 1, 5), ("G", 0, 5)])
    );
    let piano = format!(
        "<attributes><key><fifths>4</fifths></key></attributes>{}",
        quarters(&[("E", 0, 4), ("F", 1, 4), ("G", 1, 4), ("A", 0, 4)])
    );
    let res = read(&parts_xml(&[
        ("P1", "Clarinet in Bb", &[gb.as_str()]),
        ("P2", "Clarinet", &[d.as_str()]),
        ("P3", "Piano", &[piano.as_str()]),
    ]));
    let keys = key_signatures(&res.text);
    assert_eq!(keys.len(), 3, "{}", res.text);
    let chk = verify(&res);
    assert!(chk.ok && chk.notes == 12, "{chk:?}");
}

#[test]
fn the_reference_check_reports_a_wrong_pitch() {
    let bar = quarters(&[("E", 0, 4), ("F", 1, 4), ("G", 1, 4), ("A", 0, 4)]);
    let res = read(&parts_xml(&[("P1", "Piano", &[bar.as_str()])]));
    assert!(verify(&res).ok);
    let mut wrong = res.clone();
    assert_eq!(res.text.matches("gs'4").count(), 1, "{}", res.text);
    wrong.text = res.text.replace("gs'4", "g'4");
    let chk = verify(&wrong);
    assert!(!chk.ok && chk.mismatches == 2, "{chk:?}");
    let mut kinds: Vec<(&str, &str)> = chk
        .details
        .iter()
        .map(|d| (d.kind, d.pitch.as_str()))
        .collect();
    kinds.sort_unstable();
    assert_eq!(kinds, [("extra", "G4"), ("missing", "G#4")]);
}

// ---- round trip: the exporter's MusicXML of a source -> import -> the same notes ---------------

#[test]
fn exported_sources_come_back_with_their_notes() {
    for name in sources::names() {
        let source = sources::source(&name);
        let xml = export_ly(&source).unwrap_or_else(|e| panic!("{name}: export refused: {e}"));
        let res = read(&xml);
        assert_eq!(parse(&res.text).unwrap(), res.score, "{name}");
        let imported = reference_midi(&res.text);
        // the note check reads a repeat once, the MIDI writer plays it twice
        if name != "repeat_alternatives" {
            let chk = verify(&res);
            assert!(chk.ok && chk.notes > 0, "{name}: {chk:?}");
        }
        assert_eq!(
            all_notes(&reference_midi(&source)),
            all_notes(&imported),
            "{name}"
        );
    }
}
