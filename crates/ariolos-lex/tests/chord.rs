//! Chord mode: root, modifiers, steps, bass notes.

mod support;

use ariolos_lex::{Kind as K, Mode};
use support::{file, fragment};

fn chord(source: &str, expected: &[(K, &str)]) {
    fragment(Mode::Chord, source, expected);
}

#[test]
fn the_root_is_a_note_with_octave_marks_and_a_length() {
    chord("c4.", &[(K::Note, "c"), (K::Duration, "4"), (K::Dot, ".")]);
    chord(
        "es,2",
        &[(K::Note, "es"), (K::Octave, ","), (K::Duration, "2")],
    );
    chord(
        "c' '1",
        &[
            (K::Note, "c"),
            (K::Octave, "'"),
            (K::Octave, "'"),
            (K::Duration, "1"),
        ],
    );
}

#[test]
fn modifiers_are_words_and_numbers_after_a_colon() {
    chord(
        "c:m7",
        &[
            (K::Note, "c"),
            (K::Colon, ":"),
            (K::Word, "m"),
            (K::Number, "7"),
        ],
    );
    chord(
        "c1:maj7",
        &[
            (K::Note, "c"),
            (K::Duration, "1"),
            (K::Colon, ":"),
            (K::Word, "maj"),
            (K::Number, "7"),
        ],
    );
    chord(
        "c:7sus4",
        &[
            (K::Note, "c"),
            (K::Colon, ":"),
            (K::Number, "7"),
            (K::Word, "sus"),
            (K::Number, "4"),
        ],
    );
    for word in ["aug", "dim", "m", "maj", "min", "sus"] {
        let source = format!("c:{word}");
        chord(&source, &[(K::Note, "c"), (K::Colon, ":"), (K::Word, word)]);
    }
}

#[test]
fn a_dot_separates_steps_and_there_are_no_reals() {
    chord(
        "c:7.9",
        &[
            (K::Note, "c"),
            (K::Colon, ":"),
            (K::Number, "7"),
            (K::Dot, "."),
            (K::Number, "9"),
        ],
    );
    chord(
        "c4.5",
        &[
            (K::Note, "c"),
            (K::Duration, "4"),
            (K::Dot, "."),
            (K::Number, "5"),
        ],
    );
    chord("1.5", &[(K::Number, "1"), (K::Dot, "."), (K::Number, "5")]);
}

#[test]
fn steps_are_altered_and_removed_by_signs() {
    chord(
        "c:3-.5+",
        &[
            (K::Note, "c"),
            (K::Colon, ":"),
            (K::Number, "3"),
            (K::Sign, "-"),
            (K::Dot, "."),
            (K::Number, "5"),
            (K::Sign, "+"),
        ],
    );
    chord(
        "c:7^5",
        &[
            (K::Note, "c"),
            (K::Colon, ":"),
            (K::Number, "7"),
            (K::Sign, "^"),
            (K::Number, "5"),
        ],
    );
    chord("c^3", &[(K::Note, "c"), (K::Sign, "^"), (K::Number, "3")]);
    chord(
        "c : 3 -",
        &[
            (K::Note, "c"),
            (K::Colon, ":"),
            (K::Number, "3"),
            (K::Sign, "-"),
        ],
    );
}

#[test]
fn a_minus_or_caret_is_never_a_direction() {
    chord("c-.", &[(K::Note, "c"), (K::Sign, "-"), (K::Dot, ".")]);
    chord("c-1", &[(K::Note, "c"), (K::Sign, "-"), (K::Number, "1")]);
    chord(
        "c^\"x\"",
        &[(K::Note, "c"), (K::Sign, "^"), (K::String, "\"x\"")],
    );
    chord(
        "x = -1",
        &[
            (K::Word, "x"),
            (K::Equals, "="),
            (K::Sign, "-"),
            (K::Number, "1"),
        ],
    );
}

#[test]
fn an_underscore_is_a_direction_and_takes_scripts() {
    chord(
        "c_\"x\"",
        &[(K::Note, "c"), (K::Direction, "_"), (K::String, "\"x\"")],
    );
    chord(
        "c4_+",
        &[
            (K::Note, "c"),
            (K::Duration, "4"),
            (K::Direction, "_"),
            (K::Script, "+"),
        ],
    );
    chord(
        "c4__",
        &[
            (K::Note, "c"),
            (K::Duration, "4"),
            (K::Direction, "_"),
            (K::Script, "_"),
        ],
    );
    chord(
        "c4_.",
        &[
            (K::Note, "c"),
            (K::Duration, "4"),
            (K::Direction, "_"),
            (K::Script, "."),
        ],
    );
    chord(
        "c4_>",
        &[
            (K::Note, "c"),
            (K::Duration, "4"),
            (K::Direction, "_"),
            (K::Script, ">"),
        ],
    );
    chord(
        "c4_!",
        &[
            (K::Note, "c"),
            (K::Duration, "4"),
            (K::Direction, "_"),
            (K::Script, "!"),
        ],
    );
}

#[test]
fn after_a_direction_minus_and_caret_keep_their_chord_reading() {
    chord(
        "c4_-",
        &[
            (K::Note, "c"),
            (K::Duration, "4"),
            (K::Direction, "_"),
            (K::Sign, "-"),
        ],
    );
    chord(
        "c4_^",
        &[
            (K::Note, "c"),
            (K::Duration, "4"),
            (K::Direction, "_"),
            (K::Sign, "^"),
        ],
    );
}

#[test]
fn a_slash_starts_the_bass_note() {
    chord("c/g", &[(K::Note, "c"), (K::Sign, "/"), (K::Note, "g")]);
    chord("c/+g", &[(K::Note, "c"), (K::Sign, "/+"), (K::Note, "g")]);
    chord(
        "c:m/ g",
        &[
            (K::Note, "c"),
            (K::Colon, ":"),
            (K::Word, "m"),
            (K::Sign, "/"),
            (K::Note, "g"),
        ],
    );
}

#[test]
fn digits_after_a_bass_note_are_no_length() {
    chord(
        "c/g2",
        &[
            (K::Note, "c"),
            (K::Sign, "/"),
            (K::Note, "g"),
            (K::Number, "2"),
        ],
    );
    chord(
        "c/g,2",
        &[
            (K::Note, "c"),
            (K::Sign, "/"),
            (K::Note, "g"),
            (K::Octave, ","),
            (K::Number, "2"),
        ],
    );
    chord(
        "c/+g, ,2",
        &[
            (K::Note, "c"),
            (K::Sign, "/+"),
            (K::Note, "g"),
            (K::Octave, ","),
            (K::Octave, ","),
            (K::Number, "2"),
        ],
    );
    chord(
        "c/ %{x%} g 2",
        &[
            (K::Note, "c"),
            (K::Sign, "/"),
            (K::BlockComment, "%{x%}"),
            (K::Note, "g"),
            (K::Number, "2"),
        ],
    );
}

#[test]
fn the_note_after_a_bass_note_owns_its_length_again() {
    chord(
        "c/g d2",
        &[
            (K::Note, "c"),
            (K::Sign, "/"),
            (K::Note, "g"),
            (K::Note, "d"),
            (K::Duration, "2"),
        ],
    );
    chord(
        "c/g | g2",
        &[
            (K::Note, "c"),
            (K::Sign, "/"),
            (K::Note, "g"),
            (K::BarCheck, "|"),
            (K::Note, "g"),
            (K::Duration, "2"),
        ],
    );
}

#[test]
fn a_slash_outside_chord_mode_starts_no_bass_note() {
    fragment(
        Mode::Note,
        "c / g2",
        &[
            (K::Note, "c"),
            (K::Sign, "/"),
            (K::Note, "g"),
            (K::Duration, "2"),
        ],
    );
    fragment(
        Mode::Note,
        "c/+g",
        &[
            (K::Note, "c"),
            (K::Sign, "/"),
            (K::Sign, "+"),
            (K::Note, "g"),
        ],
    );
}

#[test]
fn rests_chords_repetitions_and_marks_are_read_as_in_note_mode() {
    chord(
        "r4 s2 q <c e>4 c~ c( c) | \\f",
        &[
            (K::Rest, "r"),
            (K::Duration, "4"),
            (K::Rest, "s"),
            (K::Duration, "2"),
            (K::ChordRepeat, "q"),
            (K::AngleOpen, "<"),
            (K::Note, "c"),
            (K::Note, "e"),
            (K::AngleClose, ">"),
            (K::Duration, "4"),
            (K::Note, "c"),
            (K::Tie, "~"),
            (K::Note, "c"),
            (K::Slur, "("),
            (K::Note, "c"),
            (K::Slur, ")"),
            (K::BarCheck, "|"),
            (K::Command, "\\f"),
        ],
    );
}

#[test]
fn the_mode_word_starts_chord_mode_in_a_file() {
    file(
        "\\chordmode { c:m } \\chords { c/g2 }",
        &[
            (K::Command, "\\chordmode"),
            (K::BraceOpen, "{"),
            (K::Note, "c"),
            (K::Colon, ":"),
            (K::Word, "m"),
            (K::BraceClose, "}"),
            (K::Command, "\\chords"),
            (K::BraceOpen, "{"),
            (K::Note, "c"),
            (K::Sign, "/"),
            (K::Note, "g"),
            (K::Number, "2"),
            (K::BraceClose, "}"),
        ],
    );
}
