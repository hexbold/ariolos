//! The MusicXML reader end to end: MusicXML -> model -> barwise LilyPond, the import report,
//! containers and sniffing, instruments and the note check's helpers. The note check on the
//! imported text is in `note_check.rs`.
//!
//! The reader writes every part at sounding pitch; the expectations marked "sounding pitch"
//! show the written-pitch text beside it.

mod common;

use std::collections::BTreeMap;

use ariolos_import::catalogue;
use ariolos_import::check;
use ariolos_import::container::{load_score_element, unpack_mxl};
use ariolos_import::{FailureCode, ImportResult, Options, SourceNote, Q};
use ariolos_score::{parse, parse_detailed, print_score, Score};

use common::*;

fn constructs() -> ImportResult {
    read(&fixture("constructs.musicxml"))
}

// ---- the reader on a hand-written score covering the constructs --------------------------------

#[test]
fn constructs_text_is_canonical_and_valid() {
    let res = constructs();
    let text = &res.text;
    assert_eq!(parse(text).unwrap(), res.score);
    assert_eq!(&print_score(&res.score).unwrap(), text);
    // schema validity: the canonical JSON reads back through the schema's types
    let json = res.score.to_canonical_json().unwrap();
    assert_eq!(Score::from_json(&json).unwrap(), res.score);
    assert!(text.contains("tagline = ##f") && text.contains("\\language \"english\""));
    assert!(text.contains("COMPOSITION NOTES") && !text.contains("\\relative"));
    // checker.check_source: no level-1 or level-3 findings
    assert_eq!(parse_detailed(text).unwrap().findings, vec![]);
    assert_eq!(bar_length_findings(&res.score), Vec::<String>::new());
    assert_eq!(outside_bar_events(&res.score), 0);
}

#[test]
fn constructs_structure() {
    let res = constructs();
    let t = &res.text;
    let has = |s: &str| assert!(t.contains(s), "{s:?} not in\n{t}");
    // parts: transposing clarinet with lyrics and chord symbols, piano grand staff with two
    // voices on the upper staff, drum set on a DrumStaff
    // sounding pitch, no `\transposition bf`; `\key d \major` is `\key c \major`
    assert!(!t.contains("\\transposition"));
    assert!(!t.contains("\\key d \\major"));
    has("\\key c \\major");
    has("% Key:         C major"); // D4: the notes block names the sounding key
    has("\\new PianoStaff \\with { instrumentName = \"Piano\" }");
    has("\\new Voice = \"pianoUpperVoiceTwo\" { \\voiceTwo \\pianoUpperVoiceTwo }");
    has("\\new DrumStaff = \"drumSet\"");
    has("<bd sn>4");
    has("\\partial 4");
    has("\\time 3/4");
    has("\\tempo \"Allegro\" 4 = 132");
    // notation (sounding pitch: the clarinet a major second lower than written)
    has("c''8[(\\p\\<-. d''8])"); // d''8[(\p\<-. e''8])
    has("e''4~\\trill e''4\\!"); // fs''4~\trill fs''4\!
    has("\\tuplet 3/2 { f''8\\f\\fermata e''8 d''8 }"); // g''8\f\fermata fs''8 e''8
    has("\\slashedGrace { b'8 } c''2-> \\breathe"); // { cs''8 } d''2->
    has("g'2.:32"); // a'2.:32
    has("\\sectionLabel \"A\""); // strict notation writes `\mark` only as `\mark \default`
    has("\\ottava #1 b''2.");
    has("\\ottava #0");
    has("d2.\\sustainOn");
    has("g,4\\sustainOff");
    has("\\clef treble g'2");
    // no layout command for multi-bar rests
    assert!(!t.contains("\\compressEmptyMeasures"));
    has("R2.");
    // repeats and endings live in the assemblies
    has("\\repeat volta 2 { \\clarinetInBb.5 | } \\alternative {");
    // lyrics; no chord symbols (strict notation has no `\new ChordNames`)
    has("\\lyricsto \"clarinetInBb\" \\clarinetInBbVerseOne");
    has("Sing hap -- py days __");
    assert!(!t.contains("\\chordmode") && !t.contains("ChordNames"));
    has("title = \"Import Constructs\"");
    has("composer = \"Test Composer\"");
}

#[test]
fn constructs_report_lists_what_was_not_imported() {
    let res = constructs();
    let codes: Vec<&str> = res.report.iter().map(|r| r.code.as_str()).collect();
    // chord symbols are not imported and reported
    assert_eq!(codes, ["chord_symbols", "figured_bass"]);
    assert_eq!(
        res.report[0].bars,
        vec![
            ariolos_import::BarLabel::Label("1".into()),
            ariolos_import::BarLabel::Label("2".into())
        ]
    );
    assert_eq!(
        res.report[1].bars,
        vec![ariolos_import::BarLabel::Label("5".into())]
    );
}

#[test]
fn parts_and_instruments() {
    let res = constructs();
    let part = |id: &str| res.parts.iter().find(|p| p.id == id).unwrap();
    assert_eq!(part("P1").instrument, "clarinet");
    assert_eq!(part("P1").label, "Clarinet in Bb");
    assert_eq!(part("P2").staves, 2);
    assert_eq!(part("P2").instrument, "acoustic grand");
    assert!(part("P3").percussion);
    assert_eq!(part("P3").instrument, catalogue::DRUMS);
    assert_eq!(
        (res.stats.parts, res.stats.bars, res.stats.notes),
        (3, 8, 30)
    );
}

#[test]
fn instrument_override_and_concert_pitch() {
    let opts = Options {
        instruments: BTreeMap::from([("P1".to_string(), "flute".to_string())]),
        ..Options::default()
    };
    let res = read_with(&fixture("constructs.musicxml"), &opts);
    let t = &res.text;
    assert!(t.contains("instrumentName = \"Flute\"") && t.contains("midiInstrument = \"flute\""));
    assert!(!t.contains("shortInstrumentName = \"Cl.\""));
    // sounding pitch, key signature with it; no \transposition left
    assert!(!t.contains("\\transposition") && t.contains("\\key c \\major"));
    assert!(t.contains("c''8[("));
}

#[test]
fn notes_key_sounds_like_the_key_signature_when_transpose_comes_apart() {
    // Key and clef in one <attributes>, the <transpose> in the next one before any note: the
    // key signature and the COMPOSITION NOTES key both take the transposition.
    let xml = br#"<?xml version="1.0" encoding="UTF-8"?>
<score-partwise version="4.0"><part-list><score-part id="P1"><part-name>Clarinet in Bb</part-name>
</score-part></part-list><part id="P1"><measure number="1"><attributes><divisions>1</divisions>
<key><fifths>2</fifths></key><time><beats>4</beats><beat-type>4</beat-type></time><clef>
<sign>G</sign><line>2</line></clef></attributes><attributes><transpose><diatonic>-1</diatonic>
<chromatic>-2</chromatic></transpose></attributes><note><pitch><step>D</step><octave>5</octave>
</pitch><duration>4</duration><type>whole</type></note></measure></part></score-partwise>"#;
    let t = read(xml).text;
    assert!(t.contains("\\key c \\major") && t.contains("c''1"), "{t}");
    assert!(t.contains("% Key:         C major"), "{t}");
}

// ---- containers and sniffing ---------------------------------------------------------------------

#[test]
fn mxl_is_read_through_its_container() {
    let xml = fixture("musescore_repeat_alternatives.musicxml");
    let data = mxl(&[("score/piece.musicxml", &xml)], true);
    assert_eq!(unpack_mxl(&data).unwrap(), xml);
    assert_eq!(read(&data).stats.notes, 3);
    assert_eq!(ariolos_import::container::sniff(&data), Some("mxl"));
    assert_eq!(ariolos_import::container::sniff(&xml), Some("musicxml"));
}

#[test]
fn mxl_rejects_traversal_bombs_and_entities() {
    let xml = fixture("musescore_repeat_alternatives.musicxml");
    assert!(unpack_mxl(&mxl(&[("../evil.musicxml", &xml)], true)).is_err());
    assert!(unpack_mxl(&mxl(&[("/abs.musicxml", &xml)], true)).is_err());
    let mut bomb = b"<score-partwise>".to_vec();
    bomb.extend(std::iter::repeat_n(b' ', 30 * 1024 * 1024));
    bomb.extend(b"</score-partwise>");
    let e = unpack_mxl(&mxl(&[("big.musicxml", &bomb)], true)).unwrap_err();
    assert_eq!(e.code, FailureCode::TooLarge);
    let lol = b"<?xml version=\"1.0\"?><!DOCTYPE s [<!ENTITY a \"aaaaaaaaaa\">\
                <!ENTITY b \"&a;&a;&a;&a;\">]><score-partwise>&b;</score-partwise>";
    assert!(load_score_element(lol).is_err());
    assert!(load_score_element(b"<html><body>no score</body></html>").is_err());
}

#[test]
fn score_timewise_is_accepted() {
    let xml = br#"<?xml version="1.0"?><score-timewise><part-list><score-part id="P1">
    <part-name>Flute</part-name></score-part></part-list><measure number="1"><part id="P1">
    <attributes><divisions>1</divisions><time><beats>2</beats><beat-type>4</beat-type></time>
    </attributes><note><pitch><step>C</step><octave>5</octave></pitch><duration>2</duration>
    <type>half</type></note></part></measure></score-timewise>"#;
    let res = read(xml);
    assert!(res.text.contains("c''2"));
    assert_eq!(res.parts[0].instrument, "flute");
}

#[test]
fn other_dynamics_and_espressivo_read_back() {
    // the exporter writes \sff and \espressivo this way (no MusicXML 3.0 element)
    let xml = br#"<?xml version="1.0"?><score-partwise><part-list><score-part id="P1">
    <part-name>Flute</part-name></score-part></part-list><part id="P1"><measure number="1">
    <attributes><divisions>1</divisions><time><beats>2</beats><beat-type>4</beat-type></time>
    </attributes><direction placement="below"><direction-type><dynamics>
    <other-dynamics>sff</other-dynamics></dynamics></direction-type></direction>
    <note><pitch><step>C</step><octave>5</octave></pitch><duration>2</duration>
    <type>half</type><notations><articulations><other-articulation>espressivo
    </other-articulation></articulations></notations></note></measure></part></score-partwise>"#;
    assert!(read(xml).text.contains("c''2\\sff\\espressivo"));
}

#[test]
fn user_text_cannot_break_out_of_strings_or_comments() {
    let xml = br#"<?xml version="1.0"?><score-partwise><work><work-title>T" } #(system "x")
% x</work-title></work><part-list><score-part id="P1"><part-name>A\nB" #(x)</part-name>
    </score-part></part-list><part id="P1"><measure number="1"><attributes><divisions>1</divisions>
    </attributes><direction><direction-type><words>#(evil) "q"</words></direction-type></direction>
    <note><pitch><step>C</step><octave>4</octave></pitch><duration>4</duration><type>whole</type>
    <lyric><text>#(a) b</text></lyric></note></measure></part></score-partwise>"#;
    let res = read(xml);
    assert_eq!(guard(&res.text), None, "{}", res.text);
    assert_eq!(parse(&res.text).unwrap(), res.score);
}

#[test]
fn the_guard_port_refuses_scheme_after_a_guile_comment() {
    // `ly_guard.SCHEME_PATTERNS`: Guile skips a comment after `#` and evaluates what follows.
    for src in [
        "{ c'1\\finger #\n; x\n(begin (display \"x\") 3) }",
        "# ;note\n(display \"x\")\n{ c'1 }",
        "# #;x (display \"x\")\n{ c'1 }",
        "#|x|# (display \"x\")",
        "$#!x!# (display \"x\")",
    ] {
        assert_eq!(guard(src), Some("embedded Scheme"), "{src}");
    }
    for src in [
        "{ c'1 }\n% #;x\n",
        "\\override X.y = ##f",
        "{ c'1^\"# ;\" }",
    ] {
        assert_eq!(guard(src), None, "{src}");
    }
}

// ---- instruments ---------------------------------------------------------------------------------

#[test]
fn instrument_suggestions() {
    assert_eq!(
        catalogue::suggest(Some(0), "Violin I", false, true),
        "violin"
    );
    assert_eq!(
        catalogue::suggest(Some(40), "Bass Drum", false, false),
        "violin"
    );
    assert_eq!(
        catalogue::suggest(Some(33), "Electric Bass", false, true),
        "electric bass (finger)"
    );
    assert_eq!(
        catalogue::suggest(None, "Track 1", false, true),
        "acoustic grand"
    );
    assert_eq!(
        catalogue::suggest(Some(5), "", true, true),
        catalogue::DRUMS
    );
    assert_eq!(catalogue::program_name(Some(73)), "flute");
    assert!(!catalogue::names().contains(&"bass drum"));
    assert_eq!(catalogue::names().len(), 128);
}

// ---- note check ------------------------------------------------------------------------------------

fn q(n: i128, d: i128) -> Q {
    Q::new(n, d)
}

/// A timed source note with onset, key and duration (the other fields absent).
fn source_note(on: Q, key: i64, dur: Q) -> SourceNote {
    SourceNote {
        on,
        key,
        dur: Some(dur),
        grace: false,
        short: false,
        graced: None,
        staff: None,
        bar: "1".to_string(),
        tie_start: None,
        tie_stop: None,
    }
}

#[test]
fn merge_ties_joins_chains_only_on_matching_pitch() {
    let tied = |on, key, dur, short, start, stop| SourceNote {
        short,
        tie_start: Some(start),
        tie_stop: Some(stop),
        ..source_note(on, key, dur)
    };
    let notes = [
        tied(Q::ZERO, 60, q(1, 4), false, true, false),
        tied(q(1, 4), 60, q(1, 4), true, true, true),
        tied(q(1, 2), 60, q(1, 2), false, false, true),
        tied(q(1, 4), 64, q(1, 4), false, false, true),
    ];
    let merged: Vec<(i64, Option<Q>)> = check::merge_ties(&notes)
        .iter()
        .map(|n| (n.key, n.dur))
        .collect();
    assert_eq!(merged, [(60, Some(Q::ONE)), (64, Some(q(1, 4)))]);
}

// ---- voices, ties ----------------------------------------------------------------------------------

#[test]
fn many_voice_numbers_share_streams_when_they_never_meet() {
    // Six voice numbers on the upper staff, never more than two in one measure, as when
    // every << { } \\ { } >> block numbers its voices anew. One stream per number would
    // overflow the four voices of a staff and drop the overlapping notes.
    // (The grouping itself is tested in `read::tests`.)
    let whole = vec![("C", 5, 4, "")];
    let two = vec![("E", 4, 4, "")];
    let bass = (2, "5", vec![("C", 3, 4, "")]);
    let measures: Vec<_> = [("1", "2"), ("1", "3"), ("1", "4"), ("6", "7")]
        .into_iter()
        .map(|(v1, v2)| vec![(1, v1, whole.clone()), (1, v2, two.clone()), bass.clone()])
        .collect();
    let res = read(&piano_xml(&measures));
    let codes: Vec<&str> = res.report.iter().map(|r| r.code.as_str()).collect();
    assert!(!codes.contains(&"voices_merged") && !codes.contains(&"voice_overlap"));
    assert!(!res.text.contains("pianoUpperVoiceThree")); // two streams on the upper staff
    assert_eq!(res.text.matches("e'1").count(), 4);
    assert_eq!(res.text.matches("c''1").count(), 4);
}

#[test]
fn tie_into_another_voice_is_not_tied_in_the_stream() {
    // The tie of E4 ends in another voice (no stop on the next E4 of this voice): printing
    // `~` would make LilyPond tie the two E4s of the stream, which the source keeps apart.
    let open = piano_xml(&[vec![
        (
            1,
            "1",
            vec![("E", 4, 2, "<tie type=\"start\"/>"), ("E", 4, 2, "")],
        ),
        (2, "5", vec![("C", 3, 4, "")]),
    ]]);
    let res = read(&open);
    assert!(res.text.contains("e'2 e'2") && !res.text.contains("e'2~"));
    let tied = piano_xml(&[vec![
        (
            1,
            "1",
            vec![
                ("E", 4, 2, "<tie type=\"start\"/>"),
                ("E", 4, 2, "<tie type=\"stop\"/>"),
            ],
        ),
        (2, "5", vec![("C", 3, 4, "")]),
    ]]);
    assert!(read(&tied).text.contains("e'2~ e'2"));
}

#[test]
fn staff_numbers_above_sixteen_are_too_large() {
    // each staff number up to the highest gets its own streams; 16 staves import, a higher
    // staff number (here also one that would take about 75 s without the cap) is refused.
    let one = |staff: i64| {
        let notes: Vec<PianoVoice<'_>> = vec![
            (1, "1", vec![("C", 5, 4, "")]),
            (staff, "2", vec![("C", 3, 4, "")]),
        ];
        piano_xml(&[notes])
    };
    let res = read(&one(16));
    assert_eq!(res.parts[0].staves, 16);
    assert!(res.text.contains("pianoStaffSixteen"));
    for staff in [17, 10_000] {
        let started = std::time::Instant::now();
        let failure = ariolos_import::read_musicxml(&one(staff), &Options::default()).unwrap_err();
        assert_eq!(failure.code, FailureCode::TooLarge, "staff {staff}");
        assert!(started.elapsed() < std::time::Duration::from_secs(5));
    }
}

/// A track named `name` with `(on, key, dur)` notes (deltas below
/// 128 here).
fn trk(name: &str, notes: &[(u8, u8, u8)]) -> Vec<u8> {
    let mut ev: Vec<(u8, Vec<u8>)> = vec![(
        0,
        [&[0xFF, 0x03, name.len() as u8], name.as_bytes()].concat(),
    )];
    for &(on, key, dur) in notes {
        ev.push((on, vec![0x90, key, 90]));
        ev.push((on + dur, vec![0x80, key, 0]));
    }
    ev.sort_by_key(|e| e.0);
    let mut out = Vec::new();
    let mut t = 0;
    for (tick, data) in ev {
        out.push(tick - t);
        out.extend(data);
        t = tick;
    }
    out.extend([0x00, 0xFF, 0x2F, 0x00]);
    [b"MTrk".as_slice(), &(out.len() as u32).to_be_bytes(), &out].concat()
}

/// A format-1 file of two tracks at 24 ticks per quarter (`struct.pack(">IHHH", 6, 1, 2, 24)`).
fn two_tracks(up: Vec<u8>, down: Vec<u8>) -> Vec<u8> {
    [
        b"MThd".as_slice(),
        &[0, 0, 0, 6, 0, 1, 0, 2, 0, 24],
        &up,
        &down,
    ]
    .concat()
}

#[test]
fn note_check_pairs_unisons_of_two_staves_by_length() {
    // The same key starts on both staves (two MIDI tracks) with different lengths: the check
    // must pair each source note with the MIDI note of its own length.
    let midi = two_tracks(
        trk("up:up", &[(0, 64, 96)]),
        trk("down:down", &[(0, 64, 12)]),
    );
    let staffed = |dur, staff| SourceNote {
        staff: Some(staff),
        ..source_note(Q::ZERO, 64, dur)
    };
    let mut notes = vec![(
        "P1".to_string(),
        vec![staffed(Q::ONE, 1), staffed(q(1, 8), 2)],
    )];
    let staff_parts = BTreeMap::from([
        ("up".to_string(), "P1".to_string()),
        ("down".to_string(), "P1".to_string()),
    ]);
    let names = BTreeMap::from([("P1".to_string(), "Piano".to_string())]);
    let bars = [("1".to_string(), Q::ZERO)];
    let chk = check::check(&notes, &midi, &staff_parts, &names, &bars, 20).unwrap();
    assert!(chk.ok, "{chk:?}");
    // a staccato note (LilyPond shortens it) of the same length: the full-length note of the
    // other staff picks its MIDI note first
    let midi = two_tracks(
        trk("up:up", &[(0, 64, 6)]),
        trk("down:down", &[(0, 64, 12)]),
    );
    notes[0].1[0].dur = Some(q(1, 8));
    notes[0].1[0].short = true;
    let chk = check::check(&notes, &midi, &staff_parts, &names, &bars, 20).unwrap();
    assert!(chk.ok, "{chk:?}");
}

#[test]
fn staff_unisons_follow_lilypond_midi() {
    // Two voices of one staff on the same key. LilyPond's MIDI (one channel per
    // staff) sounds a same-onset unison once, as the longest; a later onset cuts the sounding
    // note and lasts at least until that one would have ended.
    let n = |on, dur, staff, key| SourceNote {
        staff: Some(staff),
        ..source_note(on, key, dur)
    };
    let kept = check::staff_unisons(vec![
        // c1~ and a tenor c8
        n(Q::ZERO, Q::int(4), 1, 48),
        n(q(1, 8), q(1, 8), 1, 48),
        // the same onset
        n(Q::ZERO, q(1, 16), 2, 48),
        n(Q::ZERO, q(1, 8), 2, 48),
        // another key
        n(q(1, 8), q(1, 8), 1, 60),
    ]);
    /// (staff, key, on, dur, short)
    type Kept = (Option<i64>, i64, Q, Option<Q>, bool);
    let got: Vec<Kept> = kept
        .iter()
        .map(|x| (x.staff, x.key, x.on, x.dur, x.short))
        .collect();
    assert_eq!(
        got,
        [
            (Some(1), 48, Q::ZERO, Some(Q::int(4)), true),
            (Some(2), 48, Q::ZERO, Some(q(1, 8)), false),
            (Some(1), 48, q(1, 8), Some(q(31, 8)), false),
            (Some(1), 60, q(1, 8), Some(q(1, 8)), false),
        ]
    );
    // after a staccato note (it may have ended already) the restruck note keeps its length
    let mut stacc = n(Q::ZERO, q(3, 8), 1, 48);
    stacc.short = true;
    let kept = check::staff_unisons(vec![stacc, n(q(1, 4), q(1, 16), 1, 48)]);
    let durs: Vec<Option<Q>> = kept.iter().map(|x| x.dur).collect();
    assert_eq!(durs, [Some(q(3, 8)), Some(q(1, 16))]);
}

// ---- MuseScore-produced MusicXML (MIDI imports) ------------------------------------------------

#[test]
fn midi_import_names_and_suggestions() {
    let res = read_with(
        &fixture("trio_meter_change.musescore.musicxml"),
        &midi_options(),
    );
    let parts: Vec<(&str, &str)> = res
        .parts
        .iter()
        .map(|p| (p.name.as_str(), p.instrument.as_str()))
        .collect();
    assert_eq!(
        parts,
        [
            ("Flute", "flute"),
            ("Cello", "cello"),
            ("Drums", catalogue::DRUMS)
        ]
    );
    assert!(res.text.contains("\\tuplet 3/2 { b''8[ c'''8 d'''8] }"));
    assert!(res.text.contains("\\time 3/4 \\tempo 4 = 90"));
    let named = read_with(
        &fixture("named_track.musescore.musicxml"),
        &Options {
            track_names: true,
            ..Options::default()
        },
    );
    assert_eq!(named.parts[0].suggested, "clarinet"); // track name wins over program 0
}

#[test]
fn a_non_standard_sound_id_names_the_instrument() {
    // a part header with a sound id outside the MusicXML sound list and no <midi-program>
    let xml = br#"<?xml version="1.0" encoding="UTF-8"?>
<score-partwise version="3.0"><part-list><score-part id="P1"><part-name>Keys</part-name>
<score-instrument id="P1-I1"><instrument-name>electric grand</instrument-name>
<instrument-sound>keyboard.electric</instrument-sound></score-instrument>
<midi-instrument id="P1-I1"><midi-channel>1</midi-channel><midi-name>electric grand</midi-name>
</midi-instrument></score-part></part-list><part id="P1"><measure number="1"><attributes>
<divisions>1</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes>
<note><pitch><step>E</step><octave>4</octave></pitch><duration>4</duration><type>whole</type>
</note></measure></part></score-partwise>"#;
    assert_eq!(read(xml).parts[0].instrument, "electric grand");
}

// ---- keys of transposing parts -------------------------------------------------------------------

/// The bar line of variable `var` (`name.label = { ... }`), its alignment spaces squashed.
fn bar_line(text: &str, var: &str) -> String {
    let line = text
        .lines()
        .find(|l| {
            l.strip_prefix(var)
                .is_some_and(|rest| rest.trim_start().starts_with('='))
        })
        .unwrap_or_else(|| panic!("no bar {var} in\n{text}"));
    line.split_whitespace().collect::<Vec<_>>().join(" ")
}

const BB: &str = "<diatonic>-1</diatonic><chromatic>-2</chromatic>";

#[test]
fn a_key_beyond_seven_accidentals_takes_the_enharmonic_interval() {
    // a Bb clarinet written in Gb major sounds in E major (not Fb major, which would need bff'
    // for a written Cb and a key signature LilyPond writes as an out-of-range MIDI key)
    let cl = format!(
        "{}{}",
        key_tr(-6, BB),
        quarters(&[("G", -1, 4), ("A", -1, 4), ("B", -1, 4), ("C", -1, 5)])
    );
    let piano = format!(
        "<attributes><key><fifths>4</fifths></key></attributes>{}",
        quarters(&[("E", 0, 4), ("F", 1, 4), ("G", 1, 4), ("A", 0, 4)])
    );
    let res = read(&parts_xml(&[
        ("P1", "Clarinet in Bb", &[cl.as_str()]),
        ("P2", "Piano", &[piano.as_str()]),
    ]));
    let t = &res.text;
    let cl = bar_line(t, "clarinetInBb.1");
    assert!(
        cl.contains("\\key e \\major") && cl.contains("e'4 fs'4 gs'4 a'4"),
        "{cl}"
    );
    assert!(bar_line(t, "piano.1").contains("\\key e \\major"));
    assert!(t.contains("% Key:         E major"), "{t}");
    assert!(res.report.is_empty(), "{:?}", res.report);
}

#[test]
fn a_transpose_without_diatonic_takes_the_nearest_step_count() {
    // only <chromatic> is required; a diatonic of 0 would give Dbb major, a dropped horn key
    // and every note respelled
    let part = |fifths, chromatic, notes: &[(&str, i64, i64)]| {
        let tr = format!("<chromatic>{chromatic}</chromatic>");
        format!("{}{}", key_tr(fifths, &tr), quarters(notes))
    };
    let cl = part(2, -2, &[("D", 0, 5), ("E", 0, 5), ("F", 1, 5), ("G", 0, 5)]);
    let hn = part(1, -7, &[("G", 0, 4), ("A", 0, 4), ("B", 0, 4), ("C", 0, 5)]);
    let gtr = part(
        1,
        -12,
        &[("E", 0, 4), ("F", 1, 4), ("G", 0, 4), ("A", 0, 4)],
    );
    let res = read(&parts_xml(&[
        ("P1", "Clarinet", &[cl.as_str()]),
        ("P2", "Horn", &[hn.as_str()]),
    ]));
    let t = &res.text;
    let cl = bar_line(t, "clarinet.1");
    assert!(
        cl.contains("\\key c \\major") && cl.contains("c''4 d''4 e''4 f''4"),
        "{cl}"
    );
    let hn = bar_line(t, "horn.1");
    assert!(
        hn.contains("\\key c \\major") && hn.contains("c'4 d'4 e'4 f'4"),
        "{hn}"
    );
    assert!(t.contains("% Key:         C major"), "{t}");
    assert!(res.report.is_empty(), "{:?}", res.report);
    // alone, as the score's one key is the key most parts write: an octave keeps the key
    let res = read(&parts_xml(&[("P1", "Guitar", &[gtr.as_str()])]));
    let gtr = bar_line(&res.text, "guitar.1");
    assert!(
        gtr.contains("\\key g \\major") && gtr.contains("e4 fs4 g4 a4"),
        "{gtr}"
    );
    assert!(res.report.is_empty(), "{:?}", res.report);
}

#[test]
fn a_change_of_transposition_restates_the_key() {
    // a clarinet in C major (written) changes from Bb to A at bar 2 without a new <key>;
    // at bar 3 a later <attributes> states the key itself, which is not doubled
    let a = "<diatonic>-2</diatonic><chromatic>-3</chromatic>";
    let m1 = format!("{}{}", key_tr(0, BB), quarters(&[("D", 0, 5); 4]));
    let m2 = format!(
        "<attributes><transpose>{a}</transpose></attributes>{}",
        quarters(&[("C", 0, 5); 4])
    );
    let m3 = format!(
        "<attributes><transpose>{BB}</transpose></attributes>\
         <attributes><key><fifths>2</fifths></key></attributes>{}",
        quarters(&[("D", 0, 5); 4])
    );
    let res = read(&parts_xml(&[(
        "P1",
        "Clarinet",
        &[m1.as_str(), m2.as_str(), m3.as_str()],
    )]));
    let t = &res.text;
    assert!(
        bar_line(t, "clarinet.1").contains("\\key bf \\major"),
        "{t}"
    );
    let b2 = bar_line(t, "clarinet.2");
    assert!(b2.contains("\\key a \\major") && b2.contains("a'4"), "{b2}");
    let b3 = bar_line(t, "clarinet.3");
    assert_eq!(b3.matches("\\key").count(), 1, "{b3}");
    assert!(
        b3.contains("\\key c \\major") && b3.contains("c''4"),
        "{b3}"
    );
}

#[test]
fn midi_imports_take_the_concert_key_for_transposing_parts() {
    // MuseScore's MIDI import writes the concert key (or, without a key in the MIDI, a
    // key transposed twice) as a transposing part's written key; the piano states the MIDI's
    let piano = |fifths| {
        format!(
            "<attributes><key><fifths>{fifths}</fifths></key></attributes>{}",
            quarters(&[("C", 0, 4); 4])
        )
    };
    let tpt = |fifths| format!("{}{}", key_tr(fifths, BB), quarters(&[("D", 0, 5); 4]));
    let key_of = |res: &ImportResult| {
        let line = bar_line(&res.text, "trumpet.1");
        let key = &line[line.find("\\key").expect("a key")..];
        key.split(" \\major").next().unwrap().to_string()
    };
    for written in [0, 4] {
        let (p, t) = (piano(0), tpt(written));
        let xml = parts_xml(&[
            ("P1", "Trumpet", &[t.as_str()]),
            ("P2", "Piano", &[p.as_str()]),
        ]);
        let res = read_with(&xml, &midi_options());
        assert_eq!(key_of(&res), "\\key c", "written {written}");
        assert!(res.text.contains("% Key:         C major"));
        assert!(bar_line(&res.text, "trumpet.1").contains("c''4"));
        // a MusicXML file's written key is taken as written (the part alone: beside the
        // piano the score's one key is the piano's, `one_key`)
        let res = read(&parts_xml(&[("P1", "Trumpet", &[t.as_str()])]));
        assert_ne!(key_of(&res), "\\key c", "written {written}");
    }
    // the concert key in effect where the part's key stands
    let (p1, p2) = (piano(0), piano(2));
    let (t1, t2) = (
        tpt(0),
        format!(
            "<attributes><key><fifths>4</fifths></key></attributes>{}",
            quarters(&[("E", 0, 5); 4])
        ),
    );
    let xml = parts_xml(&[
        ("P1", "Piano", &[p1.as_str(), p2.as_str()]),
        ("P2", "Trumpet", &[t1.as_str(), t2.as_str()]),
    ]);
    let res = read_with(&xml, &midi_options());
    assert!(
        bar_line(&res.text, "trumpet.2").contains("\\key d \\major"),
        "{}",
        res.text
    );
    // only transposing parts: the written key is the concert key
    let t = tpt(0);
    let res = read_with(
        &parts_xml(&[("P1", "Trumpet", &[t.as_str()])]),
        &midi_options(),
    );
    assert_eq!(key_of(&res), "\\key c");
}

// ---- inputs that grow faster than the file (printed size and hashed lookups) ---------------------

/// Fails unless `f` returns within `secs` (debug build; the inputs below take minutes or
/// gigabytes with a quadratic or unbounded implementation).
fn within<T>(secs: u64, f: impl FnOnce() -> T) -> T {
    let started = std::time::Instant::now();
    let out = f();
    let took = started.elapsed();
    assert!(took < std::time::Duration::from_secs(secs), "took {took:?}");
    out
}

#[test]
fn printed_scores_beyond_the_parser_are_too_large() {
    // 16 staves x 4 voices in bar 1, then 4999 empty measures: every stream prints every
    // measure (about 480 MiB per such part if filled); refused before the streams are filled
    let mut m1 = String::new();
    for s in 1..=16 {
        for v in 1..=4 {
            m1.push_str(&format!(
                "<note><pitch><step>C</step><octave>4</octave></pitch><duration>4</duration>\
                 <voice>{}</voice><staff>{s}</staff></note><backup><duration>4</duration></backup>",
                v + 10 * s
            ));
        }
    }
    let mut measures = vec![m1];
    measures.extend((1..5000).map(|_| String::new()));
    let measures: Vec<&str> = measures.iter().map(String::as_str).collect();
    let xml = parts_xml(&[("P1", "Part", &measures)]);
    let failure = within(30, || {
        ariolos_import::read_musicxml(&xml, &Options::default())
    })
    .unwrap_err();
    assert_eq!(failure.code, FailureCode::TooLarge);
}

#[test]
fn a_printed_score_just_beyond_the_parser_is_too_large_not_internal() {
    // 64 one-note parts; 640 bars print about 4.0 MB and import, 650 bars print more than
    // the parser's 4 MiB (`too_large`, not `internal`)
    let note = quarters(&[("C", 0, 5)]);
    let parts = |bars: usize| {
        let measures: Vec<&str> = vec![note.as_str(); bars];
        let ids: Vec<(String, String)> = (0..64)
            .map(|i| (format!("P{i}"), format!("Part {i}")))
            .collect();
        let parts: Vec<(&str, &str, &[&str])> = ids
            .iter()
            .map(|(id, name)| (id.as_str(), name.as_str(), &measures[..]))
            .collect();
        parts_xml(&parts)
    };
    let failure = ariolos_import::read_musicxml(&parts(650), &Options::default()).unwrap_err();
    assert_eq!(failure.code, FailureCode::TooLarge);
    let res = read(&parts(600));
    assert!(res.text.len() > 3_500_000, "{}", res.text.len());
}

#[test]
fn part_lists_with_many_groups_and_parts_stay_linear() {
    // 30,000 open groups (distinct numbers) over 20,000 listed parts: copying every part id
    // into every open group would take 600 million ids
    let mut list = String::new();
    for g in 0..30_000 {
        list.push_str(&format!(
            "<part-group type=\"start\" number=\"{g}\"><group-symbol>bracket</group-symbol>\
             </part-group>"
        ));
    }
    for p in 0..20_000 {
        list.push_str(&format!("<score-part id=\"P{p}\"/>"));
    }
    list.push_str("<part-group type=\"stop\" number=\"7\"/>");
    let xml = format!(
        "<?xml version=\"1.0\"?><score-partwise><part-list>{list}</part-list><part id=\"P1\">\
         <measure number=\"1\">{}</measure></part><part id=\"P2\"><measure number=\"1\">{}\
         </measure></part></score-partwise>",
        quarters(&[("C", 0, 5)]),
        quarters(&[("E", 0, 5)])
    );
    let res = within(30, || read(xml.as_bytes()));
    // the stopped group brackets the two parts with a body
    assert!(res.text.contains("\\new StaffGroup"), "{}", res.text);
}

#[test]
fn group_ranges_follow_starts_restarts_and_stops() {
    // a group holds the parts listed between its start and stop; a restarted number starts
    // over; a stop without a start and a group with one part here change nothing
    let part = |id: &str, name: &str| {
        format!("<score-part id=\"{id}\"><part-name>{name}</part-name></score-part>")
    };
    let list = format!(
        "<part-group type=\"stop\" number=\"9\"/>\
         <part-group type=\"start\" number=\"1\"><group-symbol>brace</group-symbol>\
         </part-group>{}\
         <part-group type=\"start\" number=\"1\"><group-symbol>bracket</group-symbol>\
         </part-group>{}{}<part-group type=\"stop\" number=\"1\"/>{}",
        part("A", "Alpha"),
        part("B", "Beta"),
        part("C", "Gamma"),
        part("D", "Delta")
    );
    let note = quarters(&[("C", 0, 5)]);
    let body: String = ["A", "B", "C", "D"]
        .iter()
        .map(|id| format!("<part id=\"{id}\"><measure number=\"1\">{note}</measure></part>"))
        .collect();
    let xml = format!(
        "<?xml version=\"1.0\"?><score-partwise><part-list>{list}</part-list>{body}\
         </score-partwise>"
    );
    let t = read(xml.as_bytes()).text;
    let at = |what: &str| t.find(what).unwrap_or_else(|| panic!("no {what} in\n{t}"));
    let group = at("\\new StaffGroup");
    let (a, b, c, d) = (
        at("\\new Staff = \"alpha\""),
        at("\\new Staff = \"beta\""),
        at("\\new Staff = \"gamma\""),
        at("\\new Staff = \"delta\""),
    );
    assert!(a < group && group < b && b < c && c < d, "{t}");
    assert_eq!(t.matches("\\new StaffGroup").count(), 1, "{t}");
    assert!(!t.contains("GrandStaff"));
}

#[test]
fn timewise_scores_with_many_parts_stay_linear() {
    // 100,000 <part> of one timewise measure: no list search per part
    let mut parts = String::new();
    for p in 0..100_000 {
        parts.push_str(&format!("<part id=\"X{p}\"/>"));
    }
    let xml = format!(
        "<?xml version=\"1.0\"?><score-timewise><part-list><score-part id=\"P1\"><part-name>\
         Flute</part-name></score-part></part-list><measure number=\"1\">{parts}<part id=\"P1\">\
         {}</part></measure></score-timewise>",
        quarters(&[("C", 0, 5)])
    );
    let res = within(30, || read(xml.as_bytes()));
    assert!(res.text.contains("c''4"));
}

#[test]
fn many_midi_instruments_stay_linear() {
    // 100,000 <midi-instrument> with midi-unpitched in one score-part, the last id twice: no
    // list search per instrument or per note
    let mut insts = String::new();
    for i in 0..100_000 {
        insts.push_str(&format!(
            "<midi-instrument id=\"I{i}\"><midi-unpitched>36</midi-unpitched></midi-instrument>"
        ));
    }
    insts.push_str(
        "<midi-instrument id=\"I99999\"><midi-unpitched>43</midi-unpitched></midi-instrument>",
    );
    let xml = format!(
        "<?xml version=\"1.0\"?><score-partwise><part-list><score-part id=\"P1\"><part-name>\
         Drums</part-name>{insts}</score-part></part-list><part id=\"P1\"><measure number=\"1\">\
         <note><unpitched><display-step>C</display-step><display-octave>5</display-octave>\
         </unpitched><duration>1</duration><instrument id=\"I99999\"/><type>quarter</type></note>\
         <note><unpitched><display-step>C</display-step><display-octave>5</display-octave>\
         </unpitched><duration>1</duration><instrument id=\"I5\"/><type>quarter</type></note>\
         </measure></part></score-partwise>"
    );
    let res = within(30, || read(xml.as_bytes()));
    // key 42 (closed hi-hat: the later entry wins) and key 35 (acoustic bass drum)
    assert!(res.text.contains("hh4 bda4"), "{}", res.text);
}

// ---- finger changes ------------------------------------------------------------------------

fn one_bar(notes: &str) -> Vec<u8> {
    format!(
        r#"<?xml version="1.0"?><score-partwise><part-list><score-part id="P1">
        <part-name>Piano</part-name></score-part></part-list><part id="P1"><measure number="1">
        <attributes><divisions>1</divisions><time><beats>4</beats><beat-type>4</beat-type></time>
        </attributes>{notes}</measure></part></score-partwise>"#
    )
    .into_bytes()
}

fn technical_note(step: &str, octave: u8, chord: bool, technical: &str) -> String {
    format!(
        "<note>{}<pitch><step>{step}</step><octave>{octave}</octave></pitch><duration>4</duration>\
         <type>whole</type><notations><technical>{technical}</technical></notations></note>",
        if chord { "<chord/>" } else { "" }
    )
}

fn has_fingering_text(res: &ImportResult) -> bool {
    res.report.iter().any(|r| r.code == "fingering_text")
}

fn fingering_of(technical: &str) -> ImportResult {
    read(&one_bar(&technical_note("C", 5, false, technical)))
}

#[test]
fn a_substitution_pair_and_a_change_text_read_as_a_finger_change() {
    for technical in [
        r#"<fingering>4</fingering><fingering substitution="yes">5</fingering>"#,
        "<fingering>4-5</fingering>",
        "<fingering> 4-5 </fingering>",
    ] {
        let res = fingering_of(technical);
        assert!(
            res.text.contains(r#"c''1\finger "4-5""#),
            "{technical}: {}",
            res.text
        );
        assert!(!has_fingering_text(&res), "{technical}");
        let back = parse(&res.text).expect("the text parses");
        assert_eq!(print_score(&back).unwrap(), res.text);
    }
}

#[test]
fn longer_substitution_chains_and_single_fingers_read_as_before() {
    let res = fingering_of(
        r#"<fingering>1</fingering><fingering substitution="yes">2</fingering>
        <fingering substitution="yes">3</fingering>"#,
    );
    assert!(res.text.contains(r#"\finger "1-2-3""#), "{}", res.text);
    // a lone substitution fingering and a plain digit are digits
    for technical in [
        r#"<fingering substitution="yes">5</fingering>"#,
        "<fingering>5</fingering>",
    ] {
        let res = fingering_of(technical);
        assert!(res.text.contains("c''1-5"), "{technical}: {}", res.text);
        assert!(!res.text.contains("finger"), "{technical}");
    }
    // two separate fingerings stay stacked digits
    let res = fingering_of("<fingering>3</fingering><fingering>1</fingering>");
    assert!(res.text.contains("-3-1"), "{}", res.text);
    assert!(!res.text.contains("finger"));
}

#[test]
fn a_substitution_joins_the_last_fingering_of_its_note_wherever_it_stands() {
    let sub = r#"<fingering substitution="yes">5</fingering>"#;
    let technical = |inner: String| format!("<technical>{inner}</technical>");
    let notations = |inner: String| format!("<notations>{inner}</notations>");
    for parts in [
        notations(technical(format!(
            "<fingering>4</fingering><string>2</string>{sub}"
        ))),
        notations(technical(format!("<fingering>4</fingering><up-bow/>{sub}"))),
        notations(format!(
            "{}{}",
            technical("<fingering>4</fingering>".to_string()),
            technical(sub.to_string())
        )),
        format!(
            "{}{}",
            notations(technical("<fingering>4</fingering>".to_string())),
            notations(technical(sub.to_string()))
        ),
    ] {
        let xml = one_bar(&format!(
            "<note><pitch><step>C</step><octave>5</octave></pitch><duration>4</duration>\
             <type>whole</type>{parts}</note>"
        ));
        let res = read(&xml);
        assert!(
            res.text.contains(r#"\finger "4-5""#),
            "{parts}: {}",
            res.text
        );
        assert!(!res.text.contains("-4"), "{parts}: {}", res.text);
    }
    // onto a change, up to five fingers; then a new fingering starts
    let res = fingering_of(&format!("<fingering>3-4</fingering>{sub}"));
    assert!(res.text.contains(r#"\finger "3-4-5""#), "{}", res.text);
    let res = fingering_of(&format!("<fingering>1-2-3-4-5</fingering>{sub}"));
    assert!(
        res.text.contains(r#"\finger "1-2-3-4-5" -5"#),
        "{}",
        res.text
    );
    // never onto another note's fingering
    let xml = one_bar(&format!(
        "{}{}",
        technical_note("C", 5, false, "<fingering>4</fingering>"),
        technical_note("E", 5, true, sub),
    ));
    let res = read(&xml);
    assert!(res.text.contains("<c''-4 e''-5>1"), "{}", res.text);
}

fn rest_with(technical: &str) -> ImportResult {
    read(&one_bar(&format!(
        "<note><pitch><step>C</step><octave>5</octave></pitch><duration>2</duration>\
         <type>half</type></note>\
         <note><rest/><duration>2</duration><type>half</type>\
         <notations><technical>{technical}</technical></notations></note>"
    )))
}

#[test]
fn a_fingering_on_a_rest_stays_on_the_rest() {
    for (technical, want) in [
        ("<fingering>3-1</fingering>", r#"r2\finger "3-1""#),
        (
            r#"<fingering>3</fingering><fingering substitution="yes">1</fingering>"#,
            r#"r2\finger "3-1""#,
        ),
        ("<fingering>3</fingering>", "r2-3"),
    ] {
        let res = rest_with(technical);
        assert!(res.text.contains(want), "{technical}: {}", res.text);
        assert!(!has_fingering_text(&res), "{technical}");
    }
    // other text is still reported, on a rest too
    assert!(has_fingering_text(&rest_with("<fingering>a-b</fingering>")));
}

/// `R1-3` and `R1\finger "4-5"` are not drawn: a whole-bar rest's fingering is reported, and the
/// rest stays an engravable `R1`.
#[test]
fn a_fingering_on_a_whole_bar_rest_is_reported_not_written() {
    for (technical, detail) in [
        ("<fingering>3</fingering>", "3"),
        ("<fingering>4-5</fingering>", "4-5"),
        (
            r#"<fingering>4</fingering><fingering substitution="yes">5</fingering>"#,
            "4-5",
        ),
    ] {
        let xml = format!(
            r#"<?xml version="1.0"?><score-partwise><part-list><score-part id="P1">
            <part-name>Piano</part-name></score-part></part-list><part id="P1"><measure number="1">
            <attributes><divisions>1</divisions><time><beats>4</beats><beat-type>4</beat-type></time>
            </attributes>{}</measure><measure number="2"><note><rest measure="yes"/>
            <duration>4</duration><notations><technical>{technical}</technical></notations>
            </note></measure></part></score-partwise>"#,
            technical_note("C", 5, false, "")
        );
        let res = read(xml.as_bytes());
        assert!(res.text.contains("{ R1 }"), "{technical}: {}", res.text);
        assert!(
            !res.text.contains("finger") && !res.text.contains("R1-"),
            "{technical}: {}",
            res.text
        );
        let found = res.report.iter().find(|r| r.code == "fingering_text");
        assert!(
            found.is_some_and(|r| r.details.iter().any(|d| d == detail)),
            "{technical}: {:?}",
            res.report
        );
    }
}

#[test]
fn other_fingering_texts_are_still_reported() {
    for text in ["12", "4-", "-4", "a-b", "4~5", "4--5", "1-2-3-4-5-6"] {
        let res = fingering_of(&format!("<fingering>{text}</fingering>"));
        assert!(!res.text.contains("finger"), "{text}: {}", res.text);
        assert!(has_fingering_text(&res), "{text}");
    }
}

#[test]
fn a_change_on_a_chord_member_stays_on_that_member() {
    let xml = one_bar(&format!(
        "{}{}{}",
        technical_note("C", 5, false, ""),
        technical_note("E", 5, true, "<fingering>3-4</fingering>"),
        technical_note("G", 5, true, "<fingering>5</fingering>"),
    ));
    let res = read(&xml);
    assert!(
        res.text.contains(r#"<c'' e''\finger "3-4" g''-5>1"#),
        "{}",
        res.text
    );
}

#[test]
fn a_strict_finger_change_survives_the_musicxml_round_trip() {
    let src = r#"\version "2.26.0"
\language "english"
\score { \new Staff { \time 4/4 c''8\finger "4-5" ~ c''8 d''4 e''2 } }
"#;
    let xml = export_ly(src).expect("the exporter takes a finger change");
    let res = read(&xml);
    // the printer puts the tie and beam marks before the verbatim post
    assert!(
        res.text.contains(r#"c''8~[\finger "4-5" c''8]"#),
        "{}",
        res.text
    );
    assert!(!has_fingering_text(&res));
}

/// A note's fingerings keep their order through MusicXML, a change among digits too: the
/// engraver stacks them in that order.
#[test]
fn a_notes_fingerings_keep_their_order_through_musicxml() {
    for (bar, back) in [
        (r#"c''2\finger "4-5"-1 r2"#, r#"c''2\finger "4-5" -1 r2"#),
        (r#"c''2-1\finger "4-5" r2"#, r#"c''2-1\finger "4-5" r2"#),
    ] {
        let src = format!(
            "\\version \"2.26.0\"\n\\language \"english\"\n\\score {{ \\new Staff {{ \\time 4/4 {bar} }} }}\n"
        );
        let res = read(&export_ly(&src).expect("the exporter takes it"));
        assert!(res.text.contains(back), "{bar}: {}", res.text);
    }
    let res = fingering_of(
        r#"<fingering>4</fingering><fingering substitution="yes">5</fingering><fingering>2</fingering>"#,
    );
    assert!(res.text.contains(r#"c''1\finger "4-5" -2"#), "{}", res.text);
}

/// A chord's own fingering stands beyond its first member's; through MusicXML both become that
/// member's, in the same order, so the engraver stacks them in the same order.
#[test]
fn a_chords_own_fingering_stays_beyond_its_members_through_musicxml() {
    let src = r#"\version "2.26.0"
\language "english"
\score { \new Staff { \time 4/4 <c''-1 e''>2-3 <c''\finger "1-2" e''>2-3 } }
"#;
    let res = read(&export_ly(src).expect("the exporter takes it"));
    assert!(
        res.text
            .contains(r#"<c''-1-3 e''>2 <c''\finger "1-2" -3 e''>2"#),
        "{}",
        res.text
    );
}

#[test]
fn a_finger_change_on_a_rest_survives_the_musicxml_round_trip() {
    let src = r#"\version "2.26.0"
\language "english"
\score { \new Staff { \time 4/4 c''2 r2\finger "3-1" } }
"#;
    let xml = export_ly(src).expect("the exporter takes a finger change on a rest");
    let res = read(&xml);
    assert!(res.text.contains(r#"r2\finger "3-1""#), "{}", res.text);
    assert!(res.report.is_empty(), "{:?}", res.report);
}
