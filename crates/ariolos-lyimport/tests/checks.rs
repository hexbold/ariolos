//! The self-checks on their own: the strict check (`strict`) and the notation and sound
//! comparison (`meaning`, `smf`).
//!
//! The pairs start from `fixtures/checks/base.ly`, a strict file, and change one thing each
//! (`edit` fails when its text is not in the file exactly once), so every test names the one
//! difference it is about.

mod support;

use std::path::{Path, PathBuf};

use ariolos_lyimport::meaning;
use ariolos_lyimport::report::{CrescText, DrumPart, Removed, Report, SlurBar, Sounding};
use ariolos_lyimport::{strict, Issue};

fn here() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn base() -> String {
    std::fs::read_to_string(here().join("tests/fixtures/checks/base.ly")).unwrap()
}

/// `text` with `old` (which occurs exactly once) replaced by `new`.
fn edit(text: &str, old: &str, new: &str) -> String {
    assert_eq!(
        text.matches(old).count(),
        1,
        "{old:?} is not in the text once"
    );
    text.replacen(old, new, 1)
}

fn edits(text: &str, pairs: &[(&str, &str)]) -> String {
    pairs
        .iter()
        .fold(text.to_string(), |t, (o, n)| edit(&t, o, n))
}

fn engraver_fixtures() -> Vec<PathBuf> {
    let root = here().join("../ariolos-engrave/tests/fixtures");
    let mut out = Vec::new();
    for dir in ["m1", "m2", "m3", "m4"] {
        for entry in std::fs::read_dir(root.join(dir)).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|e| e == "ly") {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

fn name(path: &Path) -> String {
    path.file_name().unwrap().to_string_lossy().to_string()
}

/// The refusal of comparing `original` with `result` under `report`.
fn refusal(original: &str, result: &str, report: &Report) -> Option<Issue> {
    meaning::compare(original, result, report).err()
}

fn codes(v: &[Issue]) -> Vec<&str> {
    let mut c: Vec<&str> = v.iter().map(|i| i.code.as_str()).collect();
    c.sort_unstable();
    c.dedup();
    c
}

// ---- meaning -----------------------------------------------------------------------------------

#[test]
fn the_base_means_and_sounds_like_itself_and_like_its_reprint() {
    let src = base();
    assert_eq!(refusal(&src, &src, &Report::new()), None);
    let printed = ariolos_score::print_score(&ariolos_score::parse(&src).unwrap()).unwrap();
    assert_ne!(printed, src, "the printer reformats the base");
    assert_eq!(refusal(&src, &printed, &Report::new()), None);
}

#[test]
fn broken_pairs_are_refused_at_the_first_difference() {
    let src = base();
    // (what, old, new, code, at, line in the original)
    type Broken<'a> = (&'a str, &'a str, &'a str, &'a str, &'a str, Option<u32>);
    let cases: &[Broken] = &[
        (
            "wrong pitch",
            "d''4 e''4",
            "d''4 ef''4",
            "meaning.notation",
            "voice.1:b3",
            Some(9),
        ),
        (
            "moved dynamic",
            "c''4\\p d''4",
            "c''4 d''4\\p",
            "meaning.notation",
            "voice.1:b1",
            Some(9),
        ),
        (
            "swapped voices",
            "<< { e''2 d''2 } \\\\ { c''4 b'4 g'2 } >>",
            "<< { c''4 b'4 g'2 } \\\\ { e''2 d''2 } >>",
            "meaning.notation",
            "upper.1:b1",
            Some(10),
        ),
        (
            "changed tempo",
            "4 = 72",
            "4 = 76",
            "meaning.notation",
            "m1:b1",
            None,
        ),
        (
            "lost tie",
            "c2~ c2",
            "c2 c2",
            "meaning.notation",
            "lower.1:b1",
            Some(11),
        ),
        (
            "lost slur",
            "g''2( e''2)",
            "g''2 e''2",
            "meaning.notation",
            "voice.2:b1",
            Some(13),
        ),
        (
            "lost lyric",
            "now ah",
            "now",
            "meaning.notation",
            "voice.2:b1",
            Some(13),
        ),
        (
            "other instrument",
            "\"choir aahs\"",
            "\"voice oohs\"",
            "meaning.notation",
            "m1:b1",
            None,
        ),
        (
            "swapped staves",
            "\\new Staff \\upper\n      \\new Staff \\lower",
            "\\new Staff \\lower\n      \\new Staff \\upper",
            "meaning.notation",
            "upper.1:b1",
            None,
        ),
    ];
    let mut failures = Vec::new();
    for (what, old, new, code, at, line) in cases {
        let broken = edit(&src, old, new);
        let Some(issue) = refusal(&src, &broken, &Report::new()) else {
            failures.push(format!("{what}: not refused"));
            continue;
        };
        let place = (issue.code.as_str(), issue.at.as_deref());
        if place != (*code, Some(*at)) || (line.is_some() && issue.line != *line) {
            failures.push(format!("{what}: {issue:?}"));
        }
        // Either way round.
        if refusal(&broken, &src, &Report::new()).is_none() {
            failures.push(format!("{what}: not refused when reversed"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_finger_before_its_note_is_the_notes_finger() {
    // LilyPond engraves a `\finger` written before a note, at a bar's start, on that note.
    let before = edit(
        &base(),
        "voice.2 = { g''2(",
        "voice.2 = { \\finger \"3\" g''2(",
    );
    let on = edit(
        &base(),
        "voice.2 = { g''2(",
        "voice.2 = { g''2\\finger \"3\"(",
    );
    assert_eq!(refusal(&before, &on, &Report::new()), None);
    let earlier = edit(&base(), "f''4 }", "f''4\\finger \"3\" }");
    assert_eq!(
        refusal(&before, &earlier, &Report::new()).map(|i| i.code),
        Some("meaning.notation".to_string())
    );
}

#[test]
fn a_difference_only_the_midi_hears_is_a_sound_refusal() {
    // Without a metronome mark the `\midi` block's tempo is where the MIDI starts.
    let src = edit(&base(), " \\tempo 4 = 72", "");
    let broken = edit(&src, "\\midi {}", "\\midi { \\tempo 4 = 90 }");
    let issue = refusal(&src, &broken, &Report::new()).expect("refused");
    assert_eq!(issue.code, "meaning.sound");
    assert_eq!(issue.at.as_deref(), Some("m1:b1"));
}

#[test]
fn section_labels_stand_for_rehearsal_text_only_with_their_report_entry() {
    let src = edit(
        &base(),
        "\\voice.1 | \\voice.2 |",
        "\\voice.1 | \\mark \"B\" \\voice.2 |",
    );
    let result = edit(&src, "\\mark \"B\"", "\\sectionLabel \"B\"");
    let issue = refusal(&src, &result, &Report::new()).expect("refused without the entry");
    assert_eq!(issue.code, "meaning.notation");
    let mut report = Report::new();
    report.add("ly.section_label", Some("2"), None);
    assert_eq!(refusal(&src, &result, &report), None);
    // Another text is still a difference.
    let other = edit(&src, "\\mark \"B\"", "\\sectionLabel \"C\"");
    assert!(refusal(&src, &other, &report).is_some());
}

#[test]
fn a_label_may_lose_its_bold_only_with_its_report_entry() {
    let src = edit(
        &base(),
        "\\voice.1 | \\voice.2 |",
        "\\voice.1 | \\mark \\markup { \\bold \"B\" } \\voice.2 |",
    );
    let result = edit(
        &src,
        "\\mark \\markup { \\bold \"B\" }",
        "\\sectionLabel \"B\"",
    );
    let mut label = Report::new();
    label.add("ly.section_label", None, Some("voice"));
    let refused = refusal(&src, &result, &label).expect("bold is a difference");
    assert_eq!(refused.code, "meaning.notation");
    let mut bold = label.clone();
    bold.add_details("ly.mark_markup", &[], &["\\bold"]);
    bold.label_unbolded("B");
    assert_eq!(refusal(&src, &result, &bold), None);
    // Only for the text recorded, and not without the entry.
    let mut other = label.clone();
    other.add_details("ly.mark_markup", &[], &["\\bold"]);
    other.label_unbolded("C");
    assert!(refusal(&src, &result, &other).is_some());
    let mut no_entry = label.clone();
    no_entry.label_unbolded("B");
    assert!(refusal(&src, &result, &no_entry).is_some());
    // Another text is still a difference.
    let changed = edit(&result, "\\sectionLabel \"B\"", "\\sectionLabel \"C\"");
    assert!(refusal(&src, &changed, &bold).is_some());
}

/// The report of a crescendo text in `stream.label` ended in `until`.
fn cresc(stream: &str, label: &str, until: &str, italic: bool) -> Report {
    let mut report = Report::new();
    report.add_details("ly.text_cresc", &[label, until], &["\\cresc"]);
    report.cresc_written(CrescText {
        stream: stream.to_string(),
        label: label.to_string(),
        until: until.to_string(),
        italic,
    });
    report
}

#[test]
fn a_crescendo_text_may_gain_only_its_dashes_with_its_report_entry() {
    const TEXT: &str = "c''4\\p_\\markup { \\italic \"cresc.\" } d''4";
    let src = edits(
        &base(),
        &[("c''4\\p d''4", TEXT), ("g''2( e''2)", "g''2\\f( e''2)")],
    );
    let result = edit(&src, TEXT, "c''4\\p\\cresc d''4");
    assert!(refusal(&src, &result, &Report::new()).is_some());
    let entry = cresc("voice", "1", "2", false);
    assert_eq!(refusal(&src, &result, &entry), None);
    // Not in another staff, not from another bar, not to another ending bar.
    for other in [
        cresc("upper", "1", "2", false),
        cresc("voice", "2", "2", false),
        cresc("voice", "1", "1", false),
        // The word was italic already.
        cresc("voice", "1", "2", true),
    ] {
        let issue = refusal(&src, &result, &other).map(|i| i.code);
        assert_eq!(
            issue,
            Some("meaning.notation".to_string()),
            "{:?}",
            other.cresc_texts()
        );
    }
    // A dash end that moved off the ending is refused.
    let early = edit(&result, "c''4\\p\\cresc d''4", "c''4\\p\\cresc d''4\\!");
    assert!(refusal(&src, &early, &entry).is_some());
    // The entry does not excuse a lost dynamic.
    let lost = edit(&result, "g''2\\f(", "g''2(");
    assert!(refusal(&src, &lost, &entry).is_some());
    // An upright word becomes italic only with `italic`.
    let upright = edit(&src, "_\\markup { \\italic \"cresc.\" }", "_\"cresc.\"");
    assert!(refusal(&upright, &result, &entry).is_some());
    assert_eq!(
        refusal(&upright, &result, &cresc("voice", "1", "2", true)),
        None
    );
}

/// Whether comparing `original` with `result` under `report` is refused as a difference
/// (not as `unverifiable`).
fn differs(original: &str, result: &str, report: &Report) -> bool {
    refusal(original, result, report).is_some_and(|i| i.code.starts_with("meaning."))
}

/// The report of slur post-events removed (or, with `ly.slur_order`, reordered) in
/// `stream.label`.
fn slurs(code: &str, bars: &[(&str, &str)]) -> Report {
    let mut report = Report::new();
    for (stream, label) in bars {
        report.add(code, Some(label), Some(&format!("{stream}.{label}")));
        report.slur_bar(SlurBar {
            stream: stream.to_string(),
            label: label.to_string(),
        });
    }
    report
}

#[test]
fn slurs_compare_as_engraved_only_in_their_reported_bars() {
    // The left hand opens a slur while its slur is open: LilyPond draws one, from c to e.
    let src = edits(
        &base(),
        &[
            ("lower.1 = { c2~ c2 }", "lower.1 = { c2( d2( }"),
            ("lower.2 = { c1 }", "lower.2 = { e1) }"),
        ],
    );
    let result = edit(&src, "lower.1 = { c2( d2( }", "lower.1 = { c2( d2 }");
    let removed = slurs("ly.slur_removed", &[("lower", "1")]);
    assert_eq!(
        refusal(&src, &result, &Report::new()).map(|i| (i.code, i.at)),
        Some((
            "meaning.notation".to_string(),
            Some("lower.1:b3".to_string())
        ))
    );
    assert_eq!(refusal(&src, &result, &removed), None);
    // Only in the bar and the staff the report names.
    assert!(differs(
        &src,
        &result,
        &slurs("ly.slur_removed", &[("lower", "2")])
    ));
    assert!(differs(
        &src,
        &result,
        &slurs("ly.slur_removed", &[("upper", "1")])
    ));
    // An engraved slur lost there, or a slur end lost in another bar, is still found.
    for (what, old, new) in [
        (
            "engraved start",
            "lower.1 = { c2( d2 }",
            "lower.1 = { c2 d2 }",
        ),
        ("end elsewhere", "lower.2 = { e1) }", "lower.2 = { e1 }"),
    ] {
        let broken = edit(&result, old, new);
        assert_eq!(
            refusal(&src, &broken, &removed).map(|i| i.code),
            Some("meaning.notation".to_string()),
            "{what}"
        );
    }
}

#[test]
fn a_slur_end_may_move_before_a_start_only_with_its_report_entry() {
    let src = edit(
        &base(),
        "lower.1 = { c2~ c2 }",
        "lower.1 = { c4( d4() e2) }",
    );
    let result = edit(&src, "d4()", "d4)(");
    assert!(differs(&src, &result, &Report::new()));
    assert_eq!(
        refusal(&src, &result, &slurs("ly.slur_order", &[("lower", "1")])),
        None
    );
    // Two slurs are not one.
    let one = edit(&src, "d4()", "d4");
    assert!(differs(
        &src,
        &one,
        &slurs("ly.slur_order", &[("lower", "1")])
    ));
}

/// A staff of bass drum notes on one pitch, and the same written as a drum staff; the left
/// hand of the base becomes it, the right hand a staff of its own.
fn drum_pair() -> (String, String) {
    let pitched = edits(
        &base(),
        &[
            ("lower.1 = { c2~ c2 }", "lower.1 = { d4\\pp r4 d4 d4 }"),
            ("lower.2 = { c1 }", "lower.2 = { d2-> r2 }"),
            (
                "    \\new PianoStaff \\with { instrumentName = \"Piano\" shortInstrumentName = \"Pno.\" midiInstrument = \"acoustic grand\" } <<\n      \\new Staff \\upper\n      \\new Staff \\lower\n    >>",
                "    \\new Staff \\with { instrumentName = \"Piano\" midiInstrument = \"acoustic grand\" } \\upper\n    \\new Staff \\with { instrumentName = \"Bass Drum\" midiInstrument = \"bass drum\" } \\lower",
            ),
        ],
    );
    let drums = edits(
        &pitched,
        &[
            (
                "lower.1 = { d4\\pp r4 d4 d4 }",
                "lower.1 = \\drummode { bassdrum4\\pp r4 bassdrum4 bassdrum4 }",
            ),
            (
                "lower.2 = { d2-> r2 }",
                "lower.2 = \\drummode { bassdrum2-> r2 }",
            ),
            (
                "  \\clef bass \\key c \\major \\time 4/4\n  \\lower.1",
                "  \\time 4/4\n  \\lower.1",
            ),
            (
                "\\new Staff \\with { instrumentName = \"Bass Drum\" midiInstrument = \"bass drum\" }",
                "\\new DrumStaff \\with { instrumentName = \"Bass Drum\" }",
            ),
        ],
    );
    (pitched, drums)
}

fn drum_part(streams: &[&str], pitch: u8, drum: &str) -> Report {
    let mut report = Report::new();
    report.add_details("ly.drum_part", &["1", "2"], &[streams[0], drum]);
    report.drum_part(DrumPart {
        streams: streams.iter().map(|s| s.to_string()).collect(),
        pitch,
        drum: drum.to_string(),
    });
    report
}

#[test]
fn a_staff_may_become_drums_only_with_its_report_entry() {
    let (pitched, drums) = drum_pair();
    assert_eq!(refusal(&pitched, &pitched, &Report::new()), None);
    let entry = drum_part(&["lower"], 50, "bassdrum");
    assert!(differs(&pitched, &drums, &Report::new()));
    assert_eq!(refusal(&pitched, &drums, &entry), None);
    // Only for the pitch, the drum and the staff it names.
    assert!(differs(
        &pitched,
        &drums,
        &drum_part(&["lower"], 52, "bassdrum")
    ));
    assert!(differs(
        &pitched,
        &drums,
        &drum_part(&["lower"], 50, "snare")
    ));
    assert!(differs(
        &pitched,
        &drums,
        &drum_part(&["upper"], 50, "bassdrum")
    ));
    // Another drum, a lost beat, an added accent, another dynamic are still found.
    for (what, old, new) in [
        (
            "other drum",
            "r4 bassdrum4 bassdrum4",
            "r4 snare4 bassdrum4",
        ),
        ("lost beat", "r4 bassdrum4 bassdrum4", "r4 bassdrum4 r4"),
        (
            "accent",
            "r4 bassdrum4 bassdrum4",
            "r4 bassdrum4-> bassdrum4",
        ),
        ("dynamic", "bassdrum4\\pp r4", "bassdrum4\\ff r4"),
    ] {
        let broken = edit(&drums, old, new);
        assert!(differs(&pitched, &broken, &entry), "{what}");
    }
}

#[test]
fn a_drum_staff_may_lose_its_instrument_only_with_its_report_entry() {
    let (_, drums) = drum_pair();
    let named = edit(
        &drums,
        "\\new DrumStaff \\with { instrumentName = \"Bass Drum\" }",
        "\\new DrumStaff \\with { instrumentName = \"Bass Drum\" midiInstrument = \"timpani\" }",
    );
    assert!(differs(&named, &drums, &Report::new()));
    let mut entry = Report::new();
    entry.add_details("ly.drums_midi", &[], &["lower"]);
    entry.drum_program_removed("lower");
    assert_eq!(refusal(&named, &drums, &entry), None);
    let mut other = Report::new();
    other.add_details("ly.drums_midi", &[], &["upper"]);
    other.drum_program_removed("upper");
    assert!(differs(&named, &drums, &other));
}

/// The report of streams written at sounding pitch.
fn sounding(streams: &[&str]) -> Report {
    let mut report = Report::new();
    report.add("ly.sounding", Some("1"), Some("c3"));
    report.sounding(Sounding {
        streams: streams.iter().map(|s| s.to_string()).collect(),
    });
    report
}

#[test]
fn a_transposing_staff_reads_at_sounding_pitch_only_with_its_report_entry() {
    // The piano's left hand as a contrabass would be written: an octave above sounding.
    let src = edit(
        &base(),
        "\\new Staff \\lower",
        "\\new Staff { \\transposition c \\lower }",
    );
    let result = edits(
        &base(),
        &[
            ("lower.1 = { c2~ c2 }", "lower.1 = { c,2~ c,2 }"),
            ("lower.2 = { c1 }", "lower.2 = { c,1 }"),
            ("\\clef bass \\key c", "\\clef \"bass_8\" \\key c"),
        ],
    );
    assert!(refusal(&src, &result, &Report::new()).is_some());
    assert_eq!(refusal(&src, &result, &sounding(&["lower"])), None);
    // Only the staff it names.
    assert!(refusal(&src, &result, &sounding(&["upper"])).is_some());
    // A wrong pitch, a bar left as written, a clef without its octave are still found.
    for (what, old, new) in [
        ("wrong pitch", "lower.2 = { c,1 }", "lower.2 = { d,1 }"),
        ("bar left written", "lower.2 = { c,1 }", "lower.2 = { c1 }"),
        ("plain clef", "\\clef \"bass_8\"", "\\clef bass"),
    ] {
        let broken = edit(&result, old, new);
        let issue = refusal(&src, &broken, &sounding(&["lower"]));
        assert_eq!(
            issue.map(|i| i.code),
            Some("meaning.notation".to_string()),
            "{what}"
        );
    }
}

#[test]
fn a_b_flat_staff_reads_at_concert_pitch_with_its_key() {
    // The sung line in F major, and as a B-flat clarinet would write it: a major second
    // higher, in G major. Our MIDI writes the sounding key for both, as LilyPond does.
    let head = "\\clef treble \\key c \\major \\time 4/4 \\tempo";
    let concert = edit(
        &base(),
        head,
        "\\clef treble \\key f \\major \\time 4/4 \\tempo",
    );
    let written = edits(
        &base(),
        &[
            (
                "voice.1 = { c''4\\p d''4 e''4 f''4 }",
                "voice.1 = { d''4\\p e''4 fs''4 g''4 }",
            ),
            ("voice.2 = { g''2( e''2) }", "voice.2 = { a''2( fs''2) }"),
            (head, "\\clef treble \\key g \\major \\time 4/4 \\tempo"),
            (
                "\\new Voice = \"voice\" \\voice",
                "\\new Voice = \"voice\" { \\transposition bf \\voice }",
            ),
        ],
    );
    assert!(refusal(&written, &concert, &Report::new()).is_some());
    assert_eq!(refusal(&written, &concert, &sounding(&["voice"])), None);
    // The key is part of it: a concert part left in G major is refused.
    let key = edit(
        &base(),
        head,
        "\\clef treble \\key g \\major \\time 4/4 \\tempo",
    );
    assert!(refusal(&written, &key, &sounding(&["voice"])).is_some());
}

/// What the transform `layout` records for a removed direction command.
fn removed(command: &str, streams: &[&str], from: Option<&str>) -> Removed {
    Removed {
        command: command.to_string(),
        streams: streams.iter().map(|s| s.to_string()).collect(),
        from: from.map(str::to_string),
    }
}

fn with_removed(list: &[Removed]) -> Report {
    let mut report = Report::new();
    for r in list {
        report.add("ly.layout_removed", None, Some(&r.command));
        report.direction_removed(r.clone());
    }
    report
}

#[test]
fn stems_may_differ_only_where_a_direction_command_was_removed() {
    let src = edit(
        &base(),
        "voice.1 = { c''4\\p",
        "voice.1 = { \\stemDown c''4\\p",
    );
    let result = base();
    assert!(refusal(&src, &result, &Report::new()).is_some());
    let here = with_removed(&[removed("\\stemDown", &["voice"], Some("1"))]);
    assert_eq!(refusal(&src, &result, &here), None);
    // The entry does not excuse a pitch.
    let pitch = edit(&result, "d''4 e''4", "d''4 ef''4");
    assert!(refusal(&src, &pitch, &here).is_some());
    // Nor stems in another staff, before the bar it acted from, or after a placement command.
    for other in [
        removed("\\stemDown", &["upper"], Some("1")),
        removed("\\stemDown", &["voice"], Some("2")),
        removed("\\dynamicDown", &["voice"], Some("1")),
    ] {
        let issue = refusal(&src, &result, &with_removed(std::slice::from_ref(&other)));
        assert_eq!(
            issue.map(|i| i.code),
            Some("meaning.notation".to_string()),
            "{other:?}"
        );
    }
    // A report entry alone (no place) excuses nothing.
    let mut entry_only = Report::new();
    entry_only.add("ly.layout_removed", Some("1"), Some("\\stemDown"));
    assert!(refusal(&src, &result, &entry_only).is_some());
}

#[test]
fn a_removed_dynamic_command_does_not_hide_swapped_voices_elsewhere() {
    // The original has a `\dynamicDown` in the voice's assembly; the "result" lost it and
    // also swapped the piano's two voices, whose stems are all that tells them apart.
    let src = edit(
        &base(),
        "\\clef treble \\key c \\major \\time 4/4 \\tempo 4 = 72\n",
        "\\clef treble \\key c \\major \\time 4/4 \\tempo 4 = 72 \\dynamicDown\n",
    );
    let swapped = edit(
        &base(),
        "<< { e''2 d''2 } \\\\ { c''4 b'4 g'2 } >>",
        "<< { c''4 b'4 g'2 } \\\\ { e''2 d''2 } >>",
    );
    let report = with_removed(&[removed("\\dynamicDown", &["voice"], None)]);
    assert_eq!(refusal(&src, &base(), &report), None);
    let issue = refusal(&src, &swapped, &report).expect("the swap is found");
    assert_eq!(issue.code, "meaning.notation");
    assert_eq!(issue.at.as_deref(), Some("upper.1:b1"));
}

#[test]
fn whole_bar_rests_compare_bar_by_bar() {
    let three = edits(
        &base(),
        &[
            ("upper.2 = { c''1 }", "upper.2 = { R1 }\nupper.3 = { R1 }"),
            ("\\upper.2 | \\bar", "\\upper.2 | \\upper.3 | \\bar"),
            (
                "voice.2 = { g''2( e''2) }",
                "voice.2 = { g''2( e''2) }\nvoice.3 = { c''1 }",
            ),
            ("\\voice.2 | \\bar", "\\voice.2 | \\voice.3 | \\bar"),
            ("lower.2 = { c1 }", "lower.2 = { c1 }\nlower.3 = { c1 }"),
            ("\\lower.2 | \\bar", "\\lower.2 | \\lower.3 | \\bar"),
        ],
    );
    let joined = edits(
        &three,
        &[
            ("upper.2 = { R1 }\nupper.3 = { R1 }", "upper.2 = { R1*2 }"),
            ("\\upper.2 | \\upper.3 |", "\\upper.2 |"),
        ],
    );
    assert_eq!(refusal(&joined, &three, &Report::new()), None);
}

#[test]
fn unreadable_sides_are_unverifiable() {
    let klingon = "\\version \"2.26.0\"\n\\language \"klingon\"\n";
    let issue = refusal(&base(), klingon, &Report::new()).expect("refused");
    assert_eq!(issue.code, "unverifiable");
}

/// Each file means and sounds like itself and like its own parse and print.
fn same_as_itself_and_reprint(files: &[PathBuf]) {
    let one = |path: &PathBuf| {
        let mut failures = Vec::new();
        let src = std::fs::read_to_string(path).unwrap();
        if let Err(e) = meaning::compare(&src, &src, &Report::new()) {
            failures.push(format!("{}: itself: {e:?}", name(path)));
        }
        if let Ok(parsed) = ariolos_score::parse(&src) {
            let printed = ariolos_score::print_score(&parsed).unwrap();
            if let Err(e) = meaning::compare(&src, &printed, &Report::new()) {
                failures.push(format!("{}: reprint: {e:?}", name(path)));
            }
        }
        failures
    };
    let failures = in_parallel(files, one);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// `f` over `files` on all cores, results in file order.
fn in_parallel(files: &[PathBuf], f: impl Fn(&PathBuf) -> Vec<String> + Sync) -> Vec<String> {
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
    let chunk = files.len().div_ceil(cores).max(1);
    std::thread::scope(|s| {
        let handles: Vec<_> = files
            .chunks(chunk)
            .map(|c| s.spawn(|| c.iter().flat_map(&f).collect::<Vec<_>>()))
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().unwrap())
            .collect()
    })
}

#[test]
fn engraver_fixtures_mean_what_they_mean() {
    same_as_itself_and_reprint(&engraver_fixtures());
}

// ---- strict ------------------------------------------------------------------------------------

/// Engraver fixtures that are not strict v1: bars grouped by stream instead of by measure,
/// `midiInstrument` on a piano's inner staves or missing, lyric variables after the assemblies.
const NOT_STRICT_FIXTURES: &[(&str, &[&str])] = &[
    ("3.7-lyrics-choir.ly", &["file.order"]),
    ("3.7-lyrics-shared-staff.ly", &["file.order"]),
    ("curves-slur-leap-signs.ly", &["bar.grouping"]),
    ("curves-slur-tie-start.ly", &["bar.grouping"]),
    ("curves-slur-voices.ly", &["bar.grouping"]),
    (
        "curves-tuplets-slurs.ly",
        &["bar.grouping", "inst.gm", "part.with"],
    ),
    ("marks-dynamics-voices.ly", &["inst.gm"]),
    ("marks-rest-fermata-voices.ly", &["inst.gm"]),
    (
        "marks-tempo-after-rest.ly",
        &["L1.syntax", "bar.grouping", "inst.gm"],
    ),
];

#[test]
fn strict_accepts_the_strict_engraver_fixtures() {
    let files = engraver_fixtures();
    assert_eq!(files.len(), 198);
    let mut failures = Vec::new();
    for path in &files {
        let src = std::fs::read_to_string(path).unwrap();
        let v = strict::check_source(&src).unwrap();
        let expected = NOT_STRICT_FIXTURES
            .iter()
            .find(|(n, _)| *n == name(path))
            .map_or(&[][..], |(_, c)| *c);
        if codes(&v.errors) != expected {
            failures.push(format!("{}: {:?}", name(path), v.errors));
        }
        if expected.is_empty() && !v.engravable {
            failures.push(format!("{}: not engravable {:?}", name(path), v.warnings));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_base_is_strict() {
    let v = strict::check_source(&base()).unwrap();
    assert_eq!(v.errors, []);
    assert_eq!(v.warnings, []);
    assert!(v.engravable);
}

/// The codes `strict` reports for the base with `pairs` applied: (errors, warnings).
fn strict_codes(pairs: &[(&str, &str)]) -> (Vec<String>, Vec<String>) {
    let text = edits(&base(), pairs);
    let v = strict::check_source(&text).unwrap();
    let own = |v: &[Issue]| codes(v).into_iter().map(str::to_string).collect();
    (own(&v.errors), own(&v.warnings))
}

type Case<'a> = (&'a str, &'a [(&'a str, &'a str)], &'a [&'a str]);

#[test]
fn common_issues_of_written_files_are_errors_with_their_codes() {
    const STAFF_LOWER: &str = "\\new Staff \\lower";
    const LOWER_HEAD: &str = "  \\clef bass \\key c \\major \\time 4/4\n  \\lower.1";
    const UPPER_1: &str = "upper.1 = { << { e''2 d''2 } \\\\ { c''4 b'4 g'2 } >> }\n";
    const WORDS: &str = "words = \\lyricmode { Sing a -- long now ah }\n";
    let cases: &[Case] = &[
        ("2.24.0", &[("2.26.0", "2.24.0")], &["file.version"]),
        ("no tagline", &[(" tagline = ##f", "")], &["file.header"]),
        (
            "header markup",
            &[(
                "title = \"Checks\"",
                "title = \\markup { \\bold \"Checks\" }",
            )],
            &["file.header"],
        ),
        (
            "\\paper",
            &[("\\header", "\\paper { indent = 0 }\n\\header")],
            &["file.blocks"],
        ),
        (
            "\\layout content",
            &[("\\layout {}", "\\layout { indent = 0 }")],
            &["file.blocks"],
        ),
        (
            "midiInstrument on the inner staves",
            &[
                (" midiInstrument = \"acoustic grand\" } <<", " } <<"),
                (
                    "\\new Staff \\upper",
                    "\\new Staff \\with { midiInstrument = \"acoustic grand\" } \\upper",
                ),
            ],
            &["inst.gm", "part.with"],
        ),
        (
            "a reference without |",
            &[("\\upper.2 | \\bar", "\\upper.2 \\bar")],
            &["asm.shape"],
        ),
        (
            "heads in \\score",
            &[
                (LOWER_HEAD, "  \\lower.1"),
                (
                    STAFF_LOWER,
                    "\\new Staff { \\clef bass \\key c \\major \\time 4/4 \\lower }",
                ),
            ],
            &["asm.shape", "bar.placement"],
        ),
        (
            "a helper variable",
            &[
                ("words = ", "global = { \\time 4/4 }\nwords = "),
                (
                    LOWER_HEAD,
                    "  \\clef bass \\key c \\major \\global\n  \\lower.1",
                ),
            ],
            &["asm.shape", "file.forbidden"],
        ),
        (
            "| inside a bar",
            &[("lower.2 = { c1 }", "lower.2 = { c1 | }")],
            &["L1.syntax"],
        ),
        (
            "\\key at a bar start",
            &[("upper.2 = { c''1 }", "upper.2 = { \\key g \\major c''1 }")],
            &["bar.placement"],
        ),
        (
            "unbraced grace",
            &[(
                "upper.2 = { c''1 }",
                "upper.2 = { \\acciaccatura d''8 c''1 }",
            )],
            &["L1.syntax"],
        ),
        (
            "missing duration",
            &[("d''4 e''4 f''4", "d''4 e'' f''")],
            &["L1.duration"],
        ),
        (
            "non-GM name",
            &[("\"choir aahs\"", "\"Choir\"")],
            &["inst.gm"],
        ),
        (
            "\\transposition",
            &[(
                "upper.2 = { c''1 }",
                "upper.2 = { \\transposition c' c''1 }",
            )],
            &["L1.absolute"],
        ),
        (
            "cresc. as markup",
            &[(
                "upper.2 = { c''1 }",
                "upper.2 = { c''1_\\markup { \\italic \"cresc.\" } }",
            )],
            &["L1.syntax"],
        ),
        (
            "\\mark text",
            &[(
                "\\voice.1 | \\voice.2 |",
                "\\voice.1 | \\mark \"B\" \\voice.2 |",
            )],
            &["L1.syntax"],
        ),
        (
            "a hairpin alias",
            &[("c''4\\p d''4", "c''4\\p\\cr d''4\\!")],
            &["L1.syntax"],
        ),
        (
            "an open slur",
            &[("g''2( e''2)", "g''2( e''2")],
            &["music.spanner"],
        ),
        (
            "a tie to another pitch",
            &[("c2~ c2", "c2~ d2")],
            &["music.tie"],
        ),
        (
            "a short bar",
            &[("lower.2 = { c1 }", "lower.2 = { c2 }")],
            &["L1.bar_length"],
        ),
        (
            "bars grouped by stream",
            &[
                (UPPER_1, ""),
                (
                    "upper.2 = { c''1 }",
                    &format!("upper.2 = {{ c''1 }}\n{UPPER_1}"),
                ),
            ],
            &["bar.grouping"],
        ),
        (
            "lyrics after the assemblies",
            &[(WORDS, ""), ("\\score {", &format!("{WORDS}\\score {{"))],
            &["file.order"],
        ),
        (
            "a missing bar",
            &[("\\lower.2 | \\bar", "\\lower.2 | \\lower.3 | \\bar")],
            &["asm.coverage", "asm.undefined"],
        ),
        (
            "an unreferenced bar",
            &[("lower.2 = { c1 }", "lower.2 = { c1 }\nlower.3 = { c1 }")],
            &["asm.coverage", "asm.unreferenced"],
        ),
        (
            "five voices",
            &[(
                "{ c''4 b'4 g'2 } >>",
                "{ c''4 b'4 g'2 } \\\\ { c'1 } \\\\ { c'1 } \\\\ { c'1 } >>",
            )],
            &["poly.count"],
        ),
        (
            "\\override",
            &[(
                "upper.2 = { c''1 }",
                "upper.2 = { \\override NoteHead.color = \"red\" c''1 }",
            )],
            &["L2.verbatim"],
        ),
        (
            "a \\tweak post-event",
            &[(
                "upper.2 = { c''1 }",
                "upper.2 = { c''1-\\tweak color #red -> }",
            )],
            &["L2.verbatim"],
        ),
        (
            "a slur end written after a start at one note",
            &[("lower.1 = { c2~ c2 }", "lower.1 = { c4( d4() e2) }")],
            &["music.spanner"],
        ),
    ];
    check_cases(cases, true);
}

/// Runs `cases` (errors when `errors`, else warnings with no errors).
fn check_cases(cases: &[Case], errors: bool) {
    let mut failures = Vec::new();
    for (what, pairs, expected) in cases {
        let (e, w) = strict_codes(pairs);
        let w: Vec<String> = w
            .into_iter()
            .filter(|c| !c.starts_with("engrave."))
            .collect();
        let ok = if errors {
            e == *expected
        } else {
            e.is_empty() && w == *expected
        };
        if !ok {
            failures.push(format!(
                "{what}: errors {e:?} warnings {w:?}, expected {expected:?}"
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn layout_commands_block_writes_but_ordinary_warnings_do_not() {
    let cases: &[Case] = &[
        (
            "\\dynamicDown",
            &[(
                "upper.2 = { c''1 }",
                "upper.2 = { c''2 \\dynamicDown c''2 }",
            )],
            &["layout.lilypond"],
        ),
        (
            "\\break",
            &[("\\upper.1 | \\upper.2", "\\upper.1 | \\break \\upper.2")],
            &["layout.lilypond"],
        ),
        (
            "a silent bar of rests",
            &[("lower.2 = { c1 }", "lower.2 = { r2 r2 }")],
            &["bar.rest"],
        ),
        (
            "one part without a short name",
            &[(" shortInstrumentName = \"V.\"", "")],
            &["label.missing"],
        ),
    ];
    check_cases(&cases[..2], true);
    check_cases(&cases[2..], false);
}

#[test]
fn phrasing_slurs_accept_lyrics_without_melismas() {
    let phrasing = edit(&base(), "g''2( e''2)", r"g''2\( e''2\)");
    let verdict = strict::check_source(&phrasing).unwrap();
    assert!(verdict.errors.is_empty(), "{:?}", verdict.errors);
    assert!(verdict.engravable);
    assert_eq!(
        verdict
            .warnings
            .iter()
            .map(|w| w.code.as_str())
            .collect::<Vec<_>>(),
        ["lyrics.count"],
        "replacing the ordinary slur exposes a sixth sung onset"
    );

    let corrected = edit(
        &phrasing,
        "Sing a -- long now ah",
        "Sing a -- long now ah oh",
    );
    let verdict = strict::check_source(&corrected).unwrap();
    assert!(verdict.errors.is_empty(), "{:?}", verdict.errors);
    assert!(verdict.warnings.is_empty(), "{:?}", verdict.warnings);
    assert!(verdict.engravable);
    let (piece, warnings) = ariolos_engrave::front::build(&corrected).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    let syllables = &piece.lyrics[0].syllables;
    assert_eq!(
        syllables
            .iter()
            .map(|s| (s.at.measure, s.at.event))
            .collect::<Vec<_>>(),
        [(0, 0), (0, 1), (0, 2), (0, 3), (1, 0), (1, 1)]
    );
    assert!(syllables.iter().all(|s| s.last == s.at));
}

/// The base with its second upper bar replaced by `bar`: (`later` warned, engravable, errors).
fn finger_tier(bar: &str) -> (bool, bool, Vec<String>) {
    let text = edit(
        &base(),
        "upper.2 = { c''1 }",
        &format!("upper.2 = {{ {bar} }}"),
    );
    let v = strict::check_source(&text).unwrap();
    let later = v.warnings.iter().any(|w| w.code == "later");
    let errors = v.errors.iter().map(|e| e.code.clone()).collect();
    (later, v.engravable, errors)
}

#[test]
fn finger_changes_of_v1_are_clean_and_engravable() {
    for bar in [
        "c''2\\finger \"4-5\" c''2",
        "c''2\\finger \"4-5\" ~ c''2",
        "c''2^\\finger \"1-2\" c''2_\\finger \"5-4\"",
        "c''2^ \\finger \"1-2\" c''2",
        "c''2\\finger\"4-5\" c''2",
        "<c'' e''\\finger \"3-4\" g''>2 <c'' e''>2\\finger \"1-2\"",
        "\\tuplet 3/2 { c''4 d''4 e''4 }\\finger \"1-2\" c''2",
        "r2-3 c''2",
    ] {
        let text = edit(
            &base(),
            "upper.2 = { c''1 }",
            &format!("upper.2 = {{ {bar} }}"),
        );
        let v = strict::check_source(&text).unwrap();
        assert_eq!((v.errors, v.warnings), (vec![], vec![]), "{bar}");
        assert!(v.engravable, "{bar}");
    }
}

#[test]
fn other_finger_spellings_are_drawn_and_clean() {
    for bar in [
        "c''2-\\finger \"4-5\" c''2",
        "c''2\\finger 3 c''2",
        "c''2\\finger3 c''2",
        "c''2^\\finger3 c''2",
        "c''2\\finger3~ c''2",
        "c''2\\finger \"3\" c''2",
        "c''2\\finger \"1-2-3\" c''2",
        "c''2\\finger \"1-2-3-4-5\" c''2",
        "c''2\\finger \"4-4\" c''2",
        "c''2\\finger \"0-1\" c''2\\finger \"6-9\"",
        "c''2\\finger \"2 - 3\" c''2",
        "<c'' e''\\finger 2 g''>2 c''2",
        "<c'' e''^\\finger 4 g''>2 c''2",
        "<c''\\finger 1 e''\\finger 3 g''\\finger 5>2 c''2",
        "c''2-6 c''2",
        "r2\\finger \"4-5\" c''2",
        "\\tuplet 3/2 { c''4 d''4 r4 }\\finger \"1-2\" c''2",
    ] {
        assert_eq!(finger_tier(bar), (false, true, vec![]), "{bar}");
    }
}

/// A short-form articulation inside the brackets follows one note of the chord, in a grace
/// group as well, next to a fingering or a tie on that note. An accent on the last note
/// needs a space before `>`.
#[test]
fn marks_on_chord_members_are_clean_and_engravable() {
    for bar in [
        "<c''-. e''>2 <c''-> e''>2",
        "<c''-- e''>2 <c''-^ e''>2",
        "<c''-! e''>2 <c''-_ e''>2",
        "<c''-+ e''>2 <c''^. e''>2",
        "\\grace { <c''-. e''>8 } c''1",
        "<c''-.~ e''>2 <c'' e''>2",
        "<c''-1-. e''>2 c''2",
        "<c''-1-.~ e''>2 <c'' e''>2",
        "<c'' e''-> >2 <c'' e''-.>2",
    ] {
        let text = edit(
            &base(),
            "upper.2 = { c''1 }",
            &format!("upper.2 = {{ {bar} }}"),
        );
        let v = strict::check_source(&text).unwrap();
        assert_eq!((v.errors, v.warnings), (vec![], vec![]), "{bar}");
        assert!(v.engravable, "{bar}");
    }
}

#[test]
fn fingerings_the_engraver_does_not_draw_are_refused() {
    // A fingering the front cannot draw is refused by its word; one on a spacer or a whole-bar
    // rest, where nothing is drawn, is unattached.
    let cases: &[(&str, &str, Option<&str>)] = &[
        (
            "c''2\\finger \\markup { 4 } c''2",
            "music.unsupported",
            Some("finger:form"),
        ),
        (
            "c''2\\finger \"a-b\" c''2",
            "music.unsupported",
            Some("finger:form"),
        ),
        (
            "c''2\\finger \"4~5\" c''2",
            "music.unsupported",
            Some("finger:form"),
        ),
        (
            "c''2\\finger 16 c''2",
            "music.unsupported",
            Some("finger:form"),
        ),
        (
            "<c'' e''\\finger 16 g''>2 c''2",
            "music.unsupported",
            Some("finger:form"),
        ),
        (
            "<c'' e''\\rightHandFinger 2 g''>2 c''2",
            "music.unsupported",
            Some("\\rightHandFinger"),
        ),
        ("c''2-16 c''2", "music.unsupported", Some("-16")),
        (
            "c''2^\\rightHandFinger #2 c''2",
            "music.unsupported",
            Some("\\rightHandFinger"),
        ),
        ("s2\\finger \"4-5\" c''2", "music.unattached", None),
        ("s2\\finger 3 c''2", "music.unattached", None),
        ("s2\\finger3 c''2", "music.unattached", None),
        ("s2-3 c''2", "music.unattached", None),
        ("R1\\finger \"4-5\"", "music.unattached", None),
        ("R1-4", "music.unattached", None),
        (
            "\\tuplet 3/2 { c''4 d''4 s4 }\\finger \"1-2\" c''2",
            "music.unattached",
            None,
        ),
        (
            "\\tuplet 3/2 { c''4 d''4 s4 }-3 c''2",
            "music.unattached",
            None,
        ),
    ];
    let mut failures = Vec::new();
    for (bar, code, what) in cases {
        let (errors, warnings) = issues_of(bar);
        if errors != one(code, *what) || !warnings.is_empty() {
            failures.push(format!("{bar}: {errors:?} {warnings:?}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn glissando_is_accepted_and_engravable() {
    let text = edit(
        &base(),
        "upper.2 = { c''1 }",
        "upper.2 = { c''2\\glissando d''2 }",
    );
    let v = strict::check_source(&text).unwrap();
    assert_eq!(v.errors, []);
    assert!(v.engravable);
    assert!(v.warnings.is_empty(), "{:?}", v.warnings);
}

type Found = Vec<(String, Option<String>)>;

/// The base with its second upper bar replaced by `bar`: its errors and its warnings other
/// than the front's, as (code, what).
fn issues_of(bar: &str) -> (Found, Found) {
    let text = edit(
        &base(),
        "upper.2 = { c''1 }",
        &format!("upper.2 = {{ {bar} }}"),
    );
    let v = strict::check_source(&text).unwrap();
    let pairs = |v: &[Issue]| {
        v.iter()
            .filter(|i| !i.code.starts_with("engrave."))
            .map(|i| (i.code.clone(), i.what.clone()))
            .collect()
    };
    (pairs(&v.errors), pairs(&v.warnings))
}

fn one(code: &str, what: Option<&str>) -> Found {
    vec![(code.to_string(), what.map(str::to_string))]
}

/// `\breathe` and `\caesura` follow the note, chord or rest written last before them in their
/// voice of the bar, one sign on each (`front.rs breath`); anywhere else `music.unattached`, or
/// `bar.placement` outside a bar, with `breath:place`.
#[test]
fn breath_marks_follow_a_note_or_rest_of_their_voice() {
    for bar in [
        "c''2 \\breathe c''2",
        "r2 \\caesura c''2",
        "\\tuplet 3/2 { c''4 d''4 e''4 } \\breathe c''2",
        "<< { c''2 \\breathe d''2 } \\\\ { a'2 \\caesura b'2 } >>",
        "\\repeat tremolo 4 { c''16 e''16 } \\breathe <c'' e''>2 \\caesura",
    ] {
        assert_eq!(issues_of(bar), (vec![], vec![]), "{bar}");
    }
    for bar in [
        "\\breathe c''1",
        "c''2 << { \\breathe d''2 } \\\\ { b'2 } >>",
        "c''2 << { d''2 } \\\\ { b'2 } >> \\breathe",
        "c''2 s2 \\caesura",
        "c''2 \\grace { d''16 } \\breathe c''2",
        "c''2 \\grace { d''16 \\breathe } c''2",
        "c''2 \\breathe \\caesura c''2",
        "R1 \\breathe",
    ] {
        assert_eq!(
            issues_of(bar),
            (one("music.unattached", Some("breath:place")), vec![]),
            "{bar}"
        );
    }
    let text = edit(
        &base(),
        "\\upper.1 | \\upper.2",
        "\\upper.1 | \\breathe \\upper.2",
    );
    let v = strict::check_source(&text).unwrap();
    let errors: Vec<_> = v
        .errors
        .iter()
        .map(|i| (i.code.as_str(), i.what.as_deref()))
        .collect();
    assert_eq!(errors, [("bar.placement", Some("breath:place"))]);
}

#[test]
fn words_outside_the_closed_lists_are_refused_with_the_word() {
    let cases: &[(&str, &str, Option<&str>)] = &[
        // A `\finger` before its note: the front would drop it.
        (
            "\\finger \"4-5\" c''1",
            "music.unsupported",
            Some("finger:place"),
        ),
        (
            "c''2 \\cadenzaOff c''2",
            "music.unsupported",
            Some("\\cadenzaOff"),
        ),
        (
            "c''2 \\arpeggioArrowUp c''2",
            "music.unsupported",
            Some("\\arpeggioArrowUp"),
        ),
        (
            "c''2 \\melisma c''2",
            "music.unsupported",
            Some("\\melisma"),
        ),
        (
            "c''2 \\hideNotes c''2",
            "music.unsupported",
            Some("\\hideNotes"),
        ),
        ("c''1\\harmonic", "music.unsupported", Some("\\harmonic")),
        ("c''1\\unaCorda", "music.unsupported", Some("\\unaCorda")),
        (
            "c''1\\startTextSpan",
            "music.unsupported",
            Some("\\startTextSpan"),
        ),
        ("c''1\\heel", "music.unsupported", Some("\\heel")),
        (
            "c''1\\signumcongruentiae",
            "music.unsupported",
            Some("\\signumcongruentiae"),
        ),
        (
            "c''2 \\set Staff.instrumentName = \"Flute\" c''2",
            "set.midpiece",
            Some("instrumentName"),
        ),
        (
            "c''2 \\set Staff.midiInstrument = \"flute\" c''2",
            "set.midpiece",
            Some("midiInstrument"),
        ),
        (
            "c''1_\\markup { \\bold \\small \"x\" }",
            "L1.syntax",
            Some("\\small"),
        ),
        (
            "c''1_\\markup { \\column { \"a\" \"b\" } }",
            "L1.syntax",
            Some("\\column"),
        ),
        (
            "c''1_\\markup { \\italic \\fontsize #2 \"x\" }",
            "L1.syntax",
            Some("\\fontsize"),
        ),
        (
            "c''1_\\markup { \\bold \"cresc.\" }",
            "L1.syntax",
            Some("text:cresc"),
        ),
    ];
    let mut failures = Vec::new();
    for (bar, code, what) in cases {
        let (errors, _) = issues_of(bar);
        if errors != one(code, *what) {
            failures.push(format!("{bar}: {errors:?}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    // `\volta` in strict text: the endings are numbered from `\alternative`.
    let text = edit(
        &base(),
        "\\voice.1 | \\voice.2 |",
        "\\voice.1 | \\volta 1 \\voice.2 |",
    );
    let v = strict::check_source(&text).unwrap();
    let found: Vec<_> = v
        .errors
        .iter()
        .map(|i| (i.code.as_str(), i.what.as_deref()))
        .collect();
    assert_eq!(found, [("repeat.volta", Some("\\volta"))]);
}

#[test]
fn listed_names_pass_and_pending_constructs_name_themselves() {
    let clean = [
        "c''1\\espressivo",
        "c''1^\\snappizzicato",
        "c''1\\verylongfermata",
        "c''1\\pppp",
        "c''1\\fz",
        "c''1\\n",
        "c''2 \\clef percussion c''2",
        "c''2-0 c''2-9",
        "c''2\\decresc c''2\\!",
        "c''1-\"pizz.\"",
        "c''1-\\markup { \"arco\" }",
        "c''1^\\markup { \"plain\" }",
        "c''1^\\markup \"plain\"",
        "c''1_\\markup { poco a poco }",
        "c''1_\\markup { \"poco\" \"a\" \"poco\" }",
        "c''1^\\markup \\italic \"dolce\"",
        "c''1^\\markup \\italic { molto espressivo }",
        // Styled runs: a style on the next item, groups, `\line`, nesting.
        "c''1^\\markup { \\italic \"a\" \"b\" }",
        "c''1^\\markup { \\italic poco a poco }",
        "c''1^\\markup { \\italic { molto espressivo } }",
        "c''1_\\markup { \\bold \"x\" }",
        "c''1^\\markup \\bold { \\italic \"a\" \"b\" }",
        "c''1^\\markup { \\bold \\italic \"Lento\" \\line { con { moto } } }",
        "c''1^\\markup \\line { \\bold \"Solo\" \\italic dolce }",
        // An empty string is no item.
        "c''1^\\markup { \\italic \"\" \"dolce\" }",
        "c''1^\\markup { \\bold \"\" \"Solo\" }",
    ];
    for bar in clean {
        assert_eq!(issues_of(bar), (vec![], vec![]), "{bar}");
    }
    // Another form, Scheme in a word and "cresc." as text are refused.
    for (bar, what) in [
        ("c''1^\\markup { }", "markup:runs"),
        ("c''1^\\markup { \\italic }", "markup:runs"),
        ("c''1^\\markup { \\italic \"\" }", "markup:runs"),
        ("c''1^\\markup { \\italic \"\" \" \" }", "markup:runs"),
        ("c''1^\\markup { \\line \\bold { a } }", "markup:runs"),
        (
            "c''1^\\markup { \\italic \"cresc.\" \"molto\" }",
            "text:cresc",
        ),
        ("c''1^\\markup { \\bold { dim. } }", "text:cresc"),
        ("c''1^\\markup { \"cresc.\" }", "text:cresc"),
        ("c''1^\\markup { #\"x\" }", "markup:scheme"),
        ("c''1^\\markup { No. #1 }", "markup:scheme"),
        ("c''1^\\markup { F# major }", "markup:scheme"),
        ("c''1^\\markup { a$b }", "markup:scheme"),
        ("c''1^\\markup \\italic { a #b }", "markup:scheme"),
        ("c''1^\\markup { \\bold #\"x\" }", "markup:scheme"),
    ] {
        assert_eq!(
            issues_of(bar),
            (one("L1.syntax", Some(what)), vec![]),
            "{bar}"
        );
    }
    assert_eq!(
        issues_of("c''1^\\markup { \"F# major\" }"),
        (vec![], vec![])
    );
    for bar in [
        "c''1\\sp",
        "c''1\\spp",
        "c''1\\sff",
        "c''1\\open",
        "c''1\\halfopen",
        "c''1\\varcoda",
        "c''1\\prallmordent",
        "c''1\\prallprall",
        "c''1\\haydnturn",
        "c''1_\\henzelongfermata",
        "R1\\veryshortfermata",
    ] {
        assert_eq!(issues_of(bar), (vec![], vec![]), "{bar}");
    }
    for bar in ["c''2\\laissezVibrer c''2", "c''2^( d''2)"] {
        assert_eq!(issues_of(bar), (vec![], vec![]), "{bar}");
    }
    for bar in [
        "c''2\\glissando c''2",
        "c''2\\startTrillSpan d''2\\stopTrillSpan",
    ] {
        assert_eq!(issues_of(bar), (vec![], vec![]), "{bar}");
    }
    assert_eq!(
        issues_of("c''2 \\oneVoice c''2"),
        (one("layout.lilypond", Some("\\oneVoice")), vec![])
    );
}

#[test]
fn issues_carry_places_and_lines_but_no_text() {
    let text = edit(&base(), "lower.2 = { c1 }", "lower.2 = { c1 | }");
    let v = strict::check_source(&text).unwrap();
    let issue = &v.errors[0];
    assert_eq!(
        (issue.code.as_str(), issue.at.as_deref(), issue.line),
        ("L1.syntax", Some("lower.2"), Some(15))
    );
}

// ---- LilyPond cross-check -------------------------------------------------------------------------

/// LilyPond's MIDI of `text`, or `None` without LilyPond.
fn lilypond_midi(text: &str, name: &str) -> Option<Vec<u8>> {
    if !support::has_lilypond() {
        return None;
    }
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("lyimport-checks")
        .join(name);
    std::fs::create_dir_all(&dir).unwrap();
    let ly = dir.join("s.ly");
    std::fs::write(&ly, text).unwrap();
    let out = std::process::Command::new("lilypond")
        .args([
            "-dno-print-pages",
            "-dno-point-and-click",
            "--loglevel=ERROR",
            "-o",
        ])
        .arg(dir.join("s"))
        .arg(&ly)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{name}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    Some(std::fs::read(dir.join("s.midi")).unwrap())
}

#[test]
fn lilypond_agrees_on_the_allowed_and_a_broken_pair() {
    let src = base();
    let Some(base_midi) = lilypond_midi(&src, "base") else {
        eprintln!("no lilypond: skipped");
        return;
    };
    let mark = edit(
        &src,
        "\\voice.1 | \\voice.2 |",
        "\\voice.1 | \\mark \"B\" \\voice.2 |",
    );
    let label = edit(&mark, "\\mark \"B\"", "\\sectionLabel \"B\"");
    let stems = edit(
        &src,
        "voice.1 = { c''4\\p",
        "voice.1 = { \\stemDown c''4\\p",
    );
    let printed = ariolos_score::print_score(&ariolos_score::parse(&src).unwrap()).unwrap();
    let pitch = edit(&src, "d''4 e''4", "d''4 ef''4");
    let midi = |t: &str, n: &str| lilypond_midi(t, n).unwrap();
    use ariolos_lyimport::smf::compare;
    assert_eq!(compare(&midi(&mark, "mark"), &midi(&label, "label")), None);
    assert_eq!(compare(&base_midi, &midi(&stems, "stems")), None);
    assert_eq!(compare(&base_midi, &midi(&printed, "printed")), None);
    assert!(compare(&base_midi, &midi(&pitch, "pitch")).is_some());
}

#[test]
fn hairpin_ends_spelled_as_words_are_refused() {
    // LilyPond 2.26 ends a hairpin at each of them as at `\!`.
    for (bar, code, what) in [
        ("c''2\\< c''2\\endcr", "L1.syntax", "\\endcr"),
        ("c''2\\< c''2\\endcresc", "music.unsupported", "\\endcresc"),
        ("c''2\\< c''2\\enddim", "music.unsupported", "\\enddim"),
        (
            "c''2\\> c''2\\enddecresc",
            "music.unsupported",
            "\\enddecresc",
        ),
    ] {
        assert_eq!(issues_of(bar), (one(code, Some(what)), vec![]), "{bar}");
    }
}
