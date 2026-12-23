//! Musical form in the playback MIDI, as LilyPond's `\unfoldRepeats` plays it: `\repeat segno`
//! (D.C./D.S. al Coda and al Fine), `\volta n` music in a body, percent repeats, repeat ties,
//! silent NullVoice notes; the bar map follows the jumps. Manual repeat bar lines repeat too
//! (LilyPond's MIDI plays them once), and of a `\book` the score with the `\midi` block plays.

mod common;

use ariolos_midi::{render_source_with, Options};

use common::{notes, read};

fn src(music: &str) -> String {
    format!("\\version \"2.24.0\"\n\\language \"english\"\n\\score {{\n{music}\n\\layout {{ }}\n\\midi {{ }}\n}}\n")
}

/// (keys in playing order, engraved measure index of each played bar, unfolded).
fn played(music: &str) -> (Vec<u8>, Vec<u64>, bool) {
    let r = render_source_with(&src(music), &Options::reference()).unwrap();
    let keys = notes(&read(&r.midi).1).iter().map(|n| n.2).collect();
    let bars = r.bar_map["bars"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["measure"].as_u64().unwrap())
        .collect();
    (keys, bars, r.bar_map["unfolded"].as_bool().unwrap())
}

#[test]
fn dal_segno_al_coda_jumps_over_the_to_coda_bar() {
    let (keys, bars, unfolded) = played(
        "\\new Staff { c'1 | \\repeat segno 2 { d'1 | \\alternative { \\volta 1 { e'1 | } \
         \\volta 2 \\volta #'() { \\section \\sectionLabel \"Coda\" } } } f'1 | \\fine }",
    );
    assert_eq!(keys, vec![60, 62, 64, 62, 65]);
    assert_eq!(bars, vec![0, 1, 2, 1, 3]);
    assert!(unfolded);
}

#[test]
fn da_capo_al_fine_stops_at_fine() {
    let (keys, bars, _) = played(
        "\\new Staff { \\repeat segno 2 { c'1 | d'1 | \\volta 2 \\fine \
         \\volta 1 { e'1 | f'1 | } } }",
    );
    assert_eq!(keys, vec![60, 62, 64, 65, 60, 62]);
    assert_eq!(bars, vec![0, 1, 2, 3, 0, 1]);
}

#[test]
fn volta_music_in_a_body_plays_on_its_passes() {
    let (keys, _, _) =
        played("\\new Staff { \\repeat volta 3 { c'1 | \\volta 2,3 d'1 | \\volta #'() e'1 | } }");
    assert_eq!(keys, vec![60, 60, 62, 60, 62]);
}

#[test]
fn alternatives_out_of_order_play_by_their_numbers() {
    // The second ending returns too (its repeat sign is in the MusicXML): c d e d f d e g.
    let (keys, bars, _) = played(
        "\\new Staff { c'1 | \\repeat volta 3 { d'1 | \\alternative { \\volta 1,3 { e'1 | } \\volta 2 { f'1 | } } } g'1 }",
    );
    assert_eq!(keys, vec![60, 62, 64, 62, 65, 62, 64, 67]);
    assert_eq!(bars, vec![0, 1, 2, 1, 3, 1, 2, 4]);
}

#[test]
fn percent_repeats_play_every_pass() {
    let (keys, bars, unfolded) = played("\\new Staff { \\repeat percent 3 { c'2 d' | } }");
    assert_eq!(keys, vec![60, 62, 60, 62, 60, 62]);
    assert_eq!(bars, vec![0, 1, 2]);
    assert!(!unfolded, "percent passes are written measures");
}

#[test]
fn repeat_tie_holds_the_note_from_the_body() {
    let r = render_source_with(
        &src(
            "\\new Staff { \\repeat volta 2 { c'2 d'2~ | } \\alternative { { d'2 r2 | } \
              { d'2\\repeatTie e'2 | } } }",
        ),
        &Options::reference(),
    )
    .unwrap();
    let ns: Vec<(u8, u64, u64)> = notes(&read(&r.midi).1)
        .iter()
        .map(|n| (n.2, n.3, n.4))
        .collect();
    // Pass 2: D from beat 3 of the body held through the first half of ending 2.
    assert_eq!(
        ns,
        vec![
            (60, 0, 1920),
            (62, 1920, 5760),
            (60, 7680, 9600),
            (62, 9600, 13440),
            (64, 13440, 15360)
        ]
    );
}

#[test]
fn null_voice_notes_do_not_sound() {
    let music = "<< \\new Staff { \\new Voice = \"s\" { c''2 d''2 } } \
                 \\new NullVoice = \"aligner\" { c''4 c''4 d''4 e''4 } \
                 \\new Lyrics \\lyricsto \"aligner\" { la la la la } >>";
    let (keys, _, _) = played(music);
    assert_eq!(keys, vec![72, 74]);
}

#[test]
fn unfolded_music_plays_on_every_pass_without_a_printed_measure() {
    let r = render_source_with(
        &src("\\new Staff { \\repeat volta 2 { c'1 | \\volta 2 { d'1 | } \\unfolded { e'1 | } } f'1 | }"),
        &Options::reference(),
    )
    .unwrap();
    let keys: Vec<u8> = notes(&read(&r.midi).1).iter().map(|n| n.2).collect();
    assert_eq!(keys, vec![60, 64, 60, 62, 64, 65]);
    // The printed measures: c, d, f; the unfolded bar keeps the measure played before it.
    assert_eq!(r.bar_map["measures"].as_array().unwrap().len(), 3);
    let bars: Vec<u64> = r.bar_map["bars"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["measure"].as_u64().unwrap())
        .collect();
    assert_eq!(bars, vec![0, 0, 0, 1, 1, 2]);
    assert!(r.bar_map["unfolded"].as_bool().unwrap());
}

#[test]
fn unfold_repeats_right_after_the_context_plays_once_per_written_bar() {
    let (keys, bars, unfolded) =
        played("\\new Staff \\unfoldRepeats { \\repeat volta 2 { c'1 | } d'1 | }");
    assert_eq!(keys, vec![60, 60, 62]);
    assert_eq!(bars, vec![0, 1, 2]);
    assert!(!unfolded, "the score prints every played bar");
}

#[test]
fn manual_repeat_bar_lines_repeat() {
    let music = "\\new Staff { c'1 | \\bar \".|:\" d'1 | \\bar \":..:\" e'1 | \\bar \":|.\" }";
    let (keys, bars, unfolded) = played(music);
    assert_eq!(keys, vec![60, 62, 62, 64, 64]);
    assert_eq!(bars, vec![0, 1, 1, 2, 2]);
    assert!(unfolded);
    let r = render_source_with(&src(music), &Options::reference()).unwrap();
    assert_eq!(r.bar_map["manual_repeats"], true);
    let plain = render_source_with(
        &src("\\new Staff { \\repeat volta 2 { c'1 | } }"),
        &Options::reference(),
    )
    .unwrap();
    assert!(plain.bar_map.get("manual_repeats").is_none());
}

#[test]
fn a_book_plays_its_midi_score() {
    let source = "\\version \"2.24.0\"\n\\language \"english\"\n\\book {\n\\score { \\new Staff { c'1 | d'1 } \\layout { } }\n\\score { \\new Staff { e'1 } \\midi { } }\n}\n";
    let r = render_source_with(source, &Options::reference()).unwrap();
    let keys: Vec<u8> = notes(&read(&r.midi).1).iter().map(|n| n.2).collect();
    assert_eq!(keys, vec![64]);
    assert_eq!(r.bar_map["midi_score"], true);
    let one = render_source_with(&src("\\new Staff { c'1 }"), &Options::reference()).unwrap();
    assert!(one.bar_map.get("midi_score").is_none());
}

#[test]
fn a_key_struck_again_sounds_as_long_as_the_held_note() {
    // The alto holds C5 for three beats; the soprano strikes it again on beat two.
    let r = render_source_with(
        &src("\\new Staff << { e''4 c''8 d''8 e''2 } \\\\ { c''2. b'4 } >>"),
        &Options::reference(),
    )
    .unwrap();
    let c5: Vec<(u64, u64)> = notes(&read(&r.midi).1)
        .iter()
        .filter(|n| n.2 == 72)
        .map(|n| (n.3, n.4))
        .collect();
    assert_eq!(c5, vec![(0, 960), (960, 2880)]);
}

/// A strict piece whose assembly is `asm`, bars `mel.1` to `mel.4` playing c' d' e' f'.
fn strict(asm: &str) -> String {
    format!(
        "\\version \"2.26.0\"\n\\language \"english\"\n\\header {{ title = \"t\" tagline = ##f }}\n\
         mel.1 = {{ c'1 }}\nmel.2 = {{ d'1 }}\nmel.3 = {{ e'1 }}\nmel.4 = {{ f'1 }}\n\
         mel = {{\n  \\clef treble \\key c \\major \\time 4/4\n  {asm}\n}}\n\
         \\score {{\n  \\new Staff \\with {{ midiInstrument = \"violin\" }} \\mel\n  \\layout {{}}\n  \\midi {{}}\n}}\n"
    )
}

/// (keys in playing order, engraved measure index of each played bar, unfolded) of a strict
/// piece.
fn played_strict(asm: &str) -> (Vec<u8>, Vec<u64>, bool) {
    let r = render_source_with(&strict(asm), &Options::reference()).unwrap();
    let keys = notes(&read(&r.midi).1).iter().map(|n| n.2).collect();
    let bars = r.bar_map["bars"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["measure"].as_u64().unwrap())
        .collect();
    (keys, bars, r.bar_map["unfolded"].as_bool().unwrap())
}

#[test]
fn bar_marks_print_only_and_playback_does_not_jump() {
    // `\segnoMark`, `\codaMark`, `\fine`, `\jump`, `\textMark` and `\textEndMark` between bar
    // references play the written bars once, in order.
    let (keys, bars, unfolded) = played_strict(
        "\\mel.1 | \\segnoMark \\default \\textMark \"Solo\" \\mel.2 | \\fine \\mel.3 | \
         \\codaMark \\default \\textEndMark \"to Coda\" \\mel.4 | \\jump \"D.S. al Coda\" \\bar \"|.\"",
    );
    assert_eq!(keys, vec![60, 62, 64, 65]);
    assert_eq!(bars, vec![0, 1, 2, 3]);
    assert!(!unfolded);
}

#[test]
fn text_marks_play_no_words() {
    // Bar marks are printed only: a `\textMark` "rit.", "cresc." or "pizz."
    // changes nothing, as `\textEndMark` and `\jump` with the same words.
    let plain = render_source_with(
        &strict("\\mel.1 | \\mel.2 | \\mel.3 | \\mel.4 | \\bar \"|.\""),
        &Options::reference(),
    )
    .unwrap()
    .midi;
    for words in ["rit.", "cresc.", "accel.", "pizz."] {
        let asm =
            format!("\\mel.1 | \\mel.2 | \\textMark \"{words}\" \\mel.3 | \\mel.4 | \\bar \"|.\"");
        let r = render_source_with(&strict(&asm), &Options::reference()).unwrap();
        assert_eq!(r.midi, plain, "{words}");
    }
}

#[test]
fn bar_marks_in_a_volta_repeat_leave_its_passes_alone() {
    // The repeat plays twice; neither `\fine` at its end nor the `\jump` after it stops or
    // jumps.
    let (keys, bars, unfolded) = played_strict(
        "\\mel.1 | \\repeat volta 2 { \\segnoMark \\default \\mel.2 | \\mel.3 | \\fine } \\mel.4 | \
         \\jump \"D.C. al Fine\" \\bar \"|.\"",
    );
    assert_eq!(keys, vec![60, 62, 64, 62, 64, 65]);
    assert_eq!(bars, vec![0, 1, 2, 1, 2, 3]);
    assert!(unfolded);
}

/// The engraved measure index of each played bar of a strict engraver fixture
/// (`crates/ariolos-engrave/tests/fixtures/m8/<name>.ly`).
fn played_fixture(name: &str) -> Vec<u64> {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../ariolos-engrave/tests/fixtures/m8")
        .join(format!("{name}.ly"));
    let r = render_source_with(
        &std::fs::read_to_string(path).unwrap(),
        &Options::reference(),
    )
    .unwrap_or_else(|e| panic!("{name}: {e}"));
    r.bar_map["bars"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["measure"].as_u64().unwrap())
        .collect()
}

#[test]
fn repeats_play_the_passes_the_page_prints() {
    // The passes the Ariolos engraver prints, measure indices from 0. A lone ending ("1.2.",
    // "1.–3.") on every pass.
    assert_eq!(
        played_fixture("repeat-one-ending"),
        [0, 1, 0, 1, 2, 3, 4, 3, 4, 3, 4, 5]
    );
    // "3×" and "4×" over the closing signs, then a repeat played twice.
    assert_eq!(
        played_fixture("repeat-count-text"),
        [0, 1, 0, 1, 0, 1, 2, 2, 2, 2, 3, 4, 3, 4, 5]
    );
    // Four passes over two endings: "1.–3." three times, then "4.".
    assert_eq!(
        played_fixture("repeat-volta4-two-endings"),
        [0, 1, 2, 0, 1, 2, 0, 1, 2, 0, 1, 3]
    );
    // A repeat played three times inside the first ending of another.
    assert_eq!(
        played_fixture("repeat-count-in-ending"),
        [0, 1, 1, 1, 2, 0, 3, 4]
    );
    // A repeat with endings in the repeated music of another, two and three deep.
    assert_eq!(
        played_fixture("repeat-nested-endings"),
        [0, 1, 2, 3, 2, 4, 5, 1, 2, 3, 2, 4, 6]
    );
    let inner = [1, 2, 3, 2, 4];
    let middle: Vec<u64> = [&inner[..], &[5], &inner[..], &[6]].concat();
    let deep: Vec<u64> = [&[0][..], &middle, &[7, 0], &middle, &[8]].concat();
    assert_eq!(played_fixture("repeat-nested-endings-deep"), deep);
}
