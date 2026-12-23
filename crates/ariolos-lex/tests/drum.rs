//! Drum mode: percussion names in place of pitches.

mod support;

use ariolos_lex::{tokenize, Kind as K, Mode};
use support::{file, fragment};

fn drum(source: &str, expected: &[(K, &str)]) {
    fragment(Mode::Drum, source, expected);
}

#[test]
fn percussion_names_are_notes_with_lengths() {
    drum(
        "bd4 sn8. hihat16",
        &[
            (K::Note, "bd"),
            (K::Duration, "4"),
            (K::Note, "sn"),
            (K::Duration, "8"),
            (K::Dot, "."),
            (K::Note, "hihat"),
            (K::Duration, "16"),
        ],
    );
}

#[test]
fn a_word_outside_the_percussion_table_is_a_word_and_owns_no_length() {
    drum("toms4", &[(K::Word, "toms"), (K::Number, "4")]);
    drum(
        "c4 cis8",
        &[
            (K::Word, "c"),
            (K::Number, "4"),
            (K::Word, "cis"),
            (K::Number, "8"),
        ],
    );
}

#[test]
fn rests_and_repetitions_are_read_as_in_note_mode() {
    drum(
        "r4 s2 R1 q8",
        &[
            (K::Rest, "r"),
            (K::Duration, "4"),
            (K::Rest, "s"),
            (K::Duration, "2"),
            (K::Rest, "R"),
            (K::Duration, "1"),
            (K::ChordRepeat, "q"),
            (K::Duration, "8"),
        ],
    );
}

#[test]
fn a_drum_note_takes_no_octave_accidental_or_check_marks() {
    drum("bd'", &[(K::Note, "bd"), (K::Other, "'")]);
    drum("bd,", &[(K::Note, "bd"), (K::Comma, ",")]);
    drum("bd!", &[(K::Note, "bd"), (K::Other, "!")]);
    drum("bd?", &[(K::Note, "bd"), (K::Other, "?")]);
    drum("bd=", &[(K::Note, "bd"), (K::Equals, "=")]);
}

#[test]
fn chords_articulations_fingerings_and_tremolos() {
    drum(
        "<bd sn>4-. hh-1 sn:32 bd\\2 hh->",
        &[
            (K::AngleOpen, "<"),
            (K::Note, "bd"),
            (K::Note, "sn"),
            (K::AngleClose, ">"),
            (K::Duration, "4"),
            (K::Direction, "-"),
            (K::Script, "."),
            (K::Note, "hh"),
            (K::Direction, "-"),
            (K::Number, "1"),
            (K::Note, "sn"),
            (K::Colon, ":"),
            (K::Number, "32"),
            (K::Note, "bd"),
            (K::StringNumber, "\\2"),
            (K::Note, "hh"),
            (K::Direction, "-"),
            (K::Script, ">"),
        ],
    );
}

#[test]
fn simultaneous_drum_music_carries_the_mode() {
    let tokens = tokenize("\\drums << { bd4 } \\\\ { sn4 } >>");
    let open = &tokens[1];
    assert_eq!((open.kind, open.mode), (K::SimOpen, Mode::Drum));
    let close = tokens.last().expect("tokens");
    assert_eq!((close.kind, close.mode), (K::SimClose, Mode::Drum));
    assert!(tokens[1..].iter().all(|t| t.mode == Mode::Drum));
    assert_eq!(tokens[6].kind, K::VoiceSeparator);
}

#[test]
fn the_mode_word_starts_drum_mode_in_a_file() {
    file(
        "\\drummode { bd4 c4 }",
        &[
            (K::Command, "\\drummode"),
            (K::BraceOpen, "{"),
            (K::Note, "bd"),
            (K::Duration, "4"),
            (K::Word, "c"),
            (K::Number, "4"),
            (K::BraceClose, "}"),
        ],
    );
}
