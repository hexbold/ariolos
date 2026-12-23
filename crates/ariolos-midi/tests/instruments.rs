//! Instrument changes in the music (`\set Staff.midiInstrument`): a program change on the
//! part's channel where the new instrument starts, also on each pass of a repeat.

mod common;

use ariolos_midi::render_source;

use common::{read, Ev};

fn src(music: &str) -> String {
    format!("\\version \"2.24.0\"\n\\language \"english\"\n\\score {{\n{music}\n\\layout {{ }}\n\\midi {{ }}\n}}\n")
}

fn programs(music: &str) -> Vec<(u64, u8, u8)> {
    let r = render_source(&src(music)).unwrap();
    let (_, tracks) = read(&r.midi);
    tracks
        .iter()
        .flatten()
        .filter_map(|(t, e)| match e {
            Ev::Program(c, p) => Some((*t, *c, *p)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_doubling_changes_the_program_where_it_starts() {
    let got = programs(
        "\\new Staff \\with { instrumentName = \"Flute\" midiInstrument = \"flute\" } { \
         c''1 | r1 | \\set Staff.instrumentName = \"Piccolo\" \\set Staff.midiInstrument = \"piccolo\" \
         c''1 | c''1 }",
    );
    // Flute (GM 74, program 73) from the start, piccolo (GM 73) from bar 3.
    assert_eq!(got, vec![(0, 0, 73), (7680, 0, 72)]);
}

#[test]
fn a_new_name_with_the_same_sound_changes_nothing() {
    let got = programs(
        "\\new Staff \\with { midiInstrument = \"clarinet\" } { \
         c''1 | \\set Staff.instrumentName = \"Clarinet in A\" \\set Staff.midiInstrument = \"clarinet\" c''1 }",
    );
    assert_eq!(got, vec![(0, 0, 71)]);
}

#[test]
fn a_repeat_returns_to_the_instrument_of_its_start() {
    let got = programs(
        "\\new Staff \\with { midiInstrument = \"flute\" } { \\repeat volta 2 { c''1 | \
         \\set Staff.midiInstrument = \"piccolo\" c''1 | } \\set Staff.midiInstrument = \"flute\" c''1 }",
    );
    // Flute, piccolo in bar 2, flute again for the second pass, piccolo, then flute.
    assert_eq!(
        got,
        vec![
            (0, 0, 73),
            (3840, 0, 72),
            (7680, 0, 73),
            (11520, 0, 72),
            (15360, 0, 73)
        ]
    );
}

#[test]
fn an_instrument_set_in_a_voice_changes_nothing() {
    // LilyPond reads midiInstrument in the staff: without a context the setting is ignored.
    let got = programs(
        "\\new Staff \\with { midiInstrument = \"flute\" } { c''1 | \
         \\set midiInstrument = \"piccolo\" c''1 }",
    );
    assert_eq!(got, vec![(0, 0, 73)]);
}
