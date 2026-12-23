//! Note mode: the parts of a note, chords, marks after a note, directions and scripts.

mod support;

use ariolos_lex::{Kind as K, Mode};
use support::{file, fragment, kinds};

fn note(source: &str, expected: &[(K, &str)]) {
    fragment(Mode::Note, source, expected);
}

#[test]
fn a_note_is_name_octave_marks_length_and_dots() {
    note(
        "c'4.",
        &[
            (K::Note, "c"),
            (K::Octave, "'"),
            (K::Duration, "4"),
            (K::Dot, "."),
        ],
    );
    note(
        "cis,,2..",
        &[
            (K::Note, "cis"),
            (K::Octave, ",,"),
            (K::Duration, "2"),
            (K::Dot, "."),
            (K::Dot, "."),
        ],
    );
    note("c d", &[(K::Note, "c"), (K::Note, "d")]);
}

#[test]
fn the_parts_of_a_note_may_be_spaced() {
    note(
        "c ' 4 .",
        &[
            (K::Note, "c"),
            (K::Octave, "'"),
            (K::Duration, "4"),
            (K::Dot, "."),
        ],
    );
    note("c 4", &[(K::Note, "c"), (K::Duration, "4")]);
}

#[test]
fn runs_of_octave_marks_follow_each_other() {
    note(
        "c' '",
        &[(K::Note, "c"), (K::Octave, "'"), (K::Octave, "'")],
    );
    note("c',", &[(K::Note, "c"), (K::Octave, "'"), (K::Octave, ",")]);
    note("a,b", &[(K::Note, "a"), (K::Octave, ","), (K::Note, "b")]);
}

#[test]
fn a_quote_away_from_a_pitch_is_no_octave_mark() {
    note("r'", &[(K::Rest, "r"), (K::Other, "'")]);
    note(
        "c4'",
        &[(K::Note, "c"), (K::Duration, "4"), (K::Other, "'")],
    );
    note("''", &[(K::Other, "'"), (K::Other, "'")]);
    note(
        "c!'",
        &[(K::Note, "c"), (K::Accidental, "!"), (K::Other, "'")],
    );
}

#[test]
fn accidental_marks_follow_the_pitch() {
    note(
        "c!?",
        &[(K::Note, "c"), (K::Accidental, "!"), (K::Accidental, "?")],
    );
    note(
        "cis'!4",
        &[
            (K::Note, "cis"),
            (K::Octave, "'"),
            (K::Accidental, "!"),
            (K::Duration, "4"),
        ],
    );
    note("c ?", &[(K::Note, "c"), (K::Accidental, "?")]);
    note("r!", &[(K::Rest, "r"), (K::Other, "!")]);
    note(
        "c4?",
        &[(K::Note, "c"), (K::Duration, "4"), (K::Other, "?")],
    );
    note("! ?", &[(K::Other, "!"), (K::Other, "?")]);
}

#[test]
fn an_octave_check_is_the_equals_sign_and_its_marks_are_octave_tokens() {
    note(
        "c='4",
        &[
            (K::Note, "c"),
            (K::OctaveCheck, "="),
            (K::Octave, "'"),
            (K::Duration, "4"),
        ],
    );
    note(
        "d=' '",
        &[
            (K::Note, "d"),
            (K::OctaveCheck, "="),
            (K::Octave, "'"),
            (K::Octave, "'"),
        ],
    );
    note(
        "f = ,,",
        &[(K::Note, "f"), (K::OctaveCheck, "="), (K::Octave, ",,")],
    );
    note(
        "c=4",
        &[(K::Note, "c"), (K::OctaveCheck, "="), (K::Duration, "4")],
    );
    note(
        "c'!?=''",
        &[
            (K::Note, "c"),
            (K::Octave, "'"),
            (K::Accidental, "!"),
            (K::Accidental, "?"),
            (K::OctaveCheck, "="),
            (K::Octave, "''"),
        ],
    );
}

#[test]
fn any_other_equals_sign_is_no_octave_check() {
    note(
        "\\tempo 4 = 72",
        &[
            (K::Command, "\\tempo"),
            (K::Number, "4"),
            (K::Equals, "="),
            (K::Number, "72"),
        ],
    );
    note(
        "\\new Staff = \"up\"",
        &[
            (K::Command, "\\new"),
            (K::Word, "Staff"),
            (K::Equals, "="),
            (K::String, "\"up\""),
        ],
    );
    note(
        "r = c4 =",
        &[
            (K::Rest, "r"),
            (K::Equals, "="),
            (K::Note, "c"),
            (K::Duration, "4"),
            (K::Equals, "="),
        ],
    );
}

#[test]
fn rests_and_the_chord_repetition_are_words_of_their_own() {
    note(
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
    note("rr S Q", &[(K::Word, "rr"), (K::Word, "S"), (K::Word, "Q")]);
}

#[test]
fn a_length_follows_its_owner_and_no_other_token() {
    note(
        "<c e>4",
        &[
            (K::AngleOpen, "<"),
            (K::Note, "c"),
            (K::Note, "e"),
            (K::AngleClose, ">"),
            (K::Duration, "4"),
        ],
    );
    note("4", &[(K::Number, "4")]);
    note(
        "c4 8",
        &[(K::Note, "c"), (K::Duration, "4"), (K::Number, "8")],
    );
    note("\\skip 4", &[(K::Command, "\\skip"), (K::Number, "4")]);
    note(
        "\\repeat volta 2",
        &[
            (K::Command, "\\repeat"),
            (K::Word, "volta"),
            (K::Number, "2"),
        ],
    );
    note(
        "c:32",
        &[(K::Note, "c"), (K::Colon, ":"), (K::Number, "32")],
    );
    note(
        "c-3",
        &[(K::Note, "c"), (K::Direction, "-"), (K::Number, "3")],
    );
    note(
        "{ c } 4",
        &[
            (K::BraceOpen, "{"),
            (K::Note, "c"),
            (K::BraceClose, "}"),
            (K::Number, "4"),
        ],
    );
}

#[test]
fn a_comment_stands_between_an_owner_and_its_length() {
    note(
        "c %{x%} 4",
        &[
            (K::Note, "c"),
            (K::BlockComment, "%{x%}"),
            (K::Duration, "4"),
        ],
    );
    note(
        "c1%{x%}6",
        &[
            (K::Note, "c"),
            (K::Duration, "1"),
            (K::BlockComment, "%{x%}"),
            (K::Number, "6"),
        ],
    );
}

#[test]
fn the_three_long_lengths_are_durations_wherever_they_stand() {
    note("c\\breve", &[(K::Note, "c"), (K::Duration, "\\breve")]);
    note(
        "\\longa \\maxima",
        &[(K::Duration, "\\longa"), (K::Duration, "\\maxima")],
    );
    note(
        "c\\breve.",
        &[(K::Note, "c"), (K::Duration, "\\breve"), (K::Dot, ".")],
    );
}

#[test]
fn a_glued_factor_is_one_scale_token() {
    note(
        "c4*2*3",
        &[
            (K::Note, "c"),
            (K::Duration, "4"),
            (K::Scale, "*2"),
            (K::Scale, "*3"),
        ],
    );
    note(
        "s1*2/3",
        &[(K::Rest, "s"), (K::Duration, "1"), (K::Scale, "*2/3")],
    );
    note(
        "c4*2 /3",
        &[
            (K::Note, "c"),
            (K::Duration, "4"),
            (K::Scale, "*2"),
            (K::Sign, "/"),
            (K::Number, "3"),
        ],
    );
    note(
        "c4*2/",
        &[
            (K::Note, "c"),
            (K::Duration, "4"),
            (K::Scale, "*2"),
            (K::Sign, "/"),
        ],
    );
}

#[test]
fn a_spaced_or_scheme_factor_is_a_sign_and_a_value() {
    note(
        "c4 * 2",
        &[
            (K::Note, "c"),
            (K::Duration, "4"),
            (K::Sign, "*"),
            (K::Number, "2"),
        ],
    );
    note(
        "c4* 2/3",
        &[
            (K::Note, "c"),
            (K::Duration, "4"),
            (K::Sign, "*"),
            (K::Fraction, "2/3"),
        ],
    );
    note(
        "c4*#3",
        &[
            (K::Note, "c"),
            (K::Duration, "4"),
            (K::Sign, "*"),
            (K::Scheme, "#3"),
        ],
    );
}

#[test]
fn chords_and_simultaneous_music_take_the_longest_bracket() {
    kinds(
        Mode::Note,
        "<< { c } \\\\ { d } >>",
        &[
            K::SimOpen,
            K::BraceOpen,
            K::Note,
            K::BraceClose,
            K::VoiceSeparator,
            K::BraceOpen,
            K::Note,
            K::BraceClose,
            K::SimClose,
        ],
    );
    note(
        "<< <c e> >>",
        &[
            (K::SimOpen, "<<"),
            (K::AngleOpen, "<"),
            (K::Note, "c"),
            (K::Note, "e"),
            (K::AngleClose, ">"),
            (K::SimClose, ">>"),
        ],
    );
    note(
        "<<<c e>>>",
        &[
            (K::SimOpen, "<<"),
            (K::AngleOpen, "<"),
            (K::Note, "c"),
            (K::Note, "e"),
            (K::SimClose, ">>"),
            (K::AngleClose, ">"),
        ],
    );
}

#[test]
fn ties_slurs_beams_and_bar_checks_are_single_marks() {
    note(
        "c~ d( e) f\\( g\\) a[ b] |",
        &[
            (K::Note, "c"),
            (K::Tie, "~"),
            (K::Note, "d"),
            (K::Slur, "("),
            (K::Note, "e"),
            (K::Slur, ")"),
            (K::Note, "f"),
            (K::Slur, "\\("),
            (K::Note, "g"),
            (K::Slur, "\\)"),
            (K::Note, "a"),
            (K::Bracket, "["),
            (K::Note, "b"),
            (K::Bracket, "]"),
            (K::BarCheck, "|"),
        ],
    );
    note("||", &[(K::BarCheck, "|"), (K::BarCheck, "|")]);
}

#[test]
fn a_tremolo_is_a_colon_and_a_number() {
    note(
        "c4:32",
        &[
            (K::Note, "c"),
            (K::Duration, "4"),
            (K::Colon, ":"),
            (K::Number, "32"),
        ],
    );
    note("c: d", &[(K::Note, "c"), (K::Colon, ":"), (K::Note, "d")]);
}

#[test]
fn the_three_direction_marks() {
    note(
        "c-\"x\"",
        &[(K::Note, "c"), (K::Direction, "-"), (K::String, "\"x\"")],
    );
    note(
        "c^\\markup x",
        &[
            (K::Note, "c"),
            (K::Direction, "^"),
            (K::Markup, "\\markup x"),
        ],
    );
    note(
        "c_\\tweak",
        &[(K::Note, "c"), (K::Direction, "_"), (K::Command, "\\tweak")],
    );
    note(
        "c-12",
        &[(K::Note, "c"), (K::Direction, "-"), (K::Number, "12")],
    );
    note(
        "c^( d_[",
        &[
            (K::Note, "c"),
            (K::Direction, "^"),
            (K::Slur, "("),
            (K::Note, "d"),
            (K::Direction, "_"),
            (K::Bracket, "["),
        ],
    );
}

#[test]
fn each_script_character_after_each_direction() {
    for direction in ["-", "^", "_"] {
        for script in [".", ">", "-", "^", "+", "!", "_"] {
            let source = format!("c4{direction}{script}");
            note(
                &source,
                &[
                    (K::Note, "c"),
                    (K::Duration, "4"),
                    (K::Direction, direction),
                    (K::Script, script),
                ],
            );
        }
    }
    note(
        "c- .",
        &[(K::Note, "c"), (K::Direction, "-"), (K::Script, ".")],
    );
}

#[test]
fn a_script_character_without_a_direction_keeps_its_own_reading() {
    note(
        "c4. >",
        &[
            (K::Note, "c"),
            (K::Duration, "4"),
            (K::Dot, "."),
            (K::AngleClose, ">"),
        ],
    );
    note("c + d", &[(K::Note, "c"), (K::Sign, "+"), (K::Note, "d")]);
}

#[test]
fn a_bar_check_after_a_direction_is_no_script() {
    note(
        "c4-|",
        &[
            (K::Note, "c"),
            (K::Duration, "4"),
            (K::Direction, "-"),
            (K::BarCheck, "|"),
        ],
    );
}

#[test]
fn a_closing_double_bracket_is_read_before_a_script() {
    note(
        "c->>",
        &[(K::Note, "c"), (K::Direction, "-"), (K::SimClose, ">>")],
    );
    note(
        "c-> >>",
        &[
            (K::Note, "c"),
            (K::Direction, "-"),
            (K::Script, ">"),
            (K::SimClose, ">>"),
        ],
    );
}

#[test]
fn a_minus_in_a_value_is_a_sign() {
    note(
        "\\tempo 4 = 60-70",
        &[
            (K::Command, "\\tempo"),
            (K::Number, "4"),
            (K::Equals, "="),
            (K::Number, "60"),
            (K::Sign, "-"),
            (K::Number, "70"),
        ],
    );
    note(
        "x = -1",
        &[
            (K::Word, "x"),
            (K::Equals, "="),
            (K::Sign, "-"),
            (K::Number, "1"),
        ],
    );
    note(
        "x = 3 - 4 - 5",
        &[
            (K::Word, "x"),
            (K::Equals, "="),
            (K::Number, "3"),
            (K::Sign, "-"),
            (K::Number, "4"),
            (K::Sign, "-"),
            (K::Number, "5"),
        ],
    );
    note(
        "x = - -1",
        &[
            (K::Word, "x"),
            (K::Equals, "="),
            (K::Sign, "-"),
            (K::Sign, "-"),
            (K::Number, "1"),
        ],
    );
}

#[test]
fn a_minus_after_a_bare_length_starts_an_articulation() {
    note(
        "8-.",
        &[(K::Number, "8"), (K::Direction, "-"), (K::Script, ".")],
    );
    note(
        "c4 8-1",
        &[
            (K::Note, "c"),
            (K::Duration, "4"),
            (K::Number, "8"),
            (K::Direction, "-"),
            (K::Number, "1"),
        ],
    );
    note(
        "x = 3 c-.",
        &[
            (K::Word, "x"),
            (K::Equals, "="),
            (K::Number, "3"),
            (K::Note, "c"),
            (K::Direction, "-"),
            (K::Script, "."),
        ],
    );
}

#[test]
fn a_comma_that_follows_no_pitch_separates_list_items() {
    note(
        "\\time 2,2,3 7/8",
        &[
            (K::Command, "\\time"),
            (K::Number, "2"),
            (K::Comma, ","),
            (K::Number, "2"),
            (K::Comma, ","),
            (K::Number, "3"),
            (K::Fraction, "7/8"),
        ],
    );
    note(
        "\\volta 1,2",
        &[
            (K::Command, "\\volta"),
            (K::Number, "1"),
            (K::Comma, ","),
            (K::Number, "2"),
        ],
    );
    note("r,", &[(K::Rest, "r"), (K::Comma, ",")]);
}

#[test]
fn a_string_number_is_a_backslash_and_digits() {
    note("c\\2", &[(K::Note, "c"), (K::StringNumber, "\\2")]);
    note(
        "c\\12-3",
        &[
            (K::Note, "c"),
            (K::StringNumber, "\\12"),
            (K::Direction, "-"),
            (K::Number, "3"),
        ],
    );
}

#[test]
fn bare_words_end_before_digits_and_join_letters_by_single_marks() {
    note(
        "c4d4",
        &[
            (K::Note, "c"),
            (K::Duration, "4"),
            (K::Note, "d"),
            (K::Duration, "4"),
        ],
    );
    note("c-d c_foo", &[(K::Word, "c-d"), (K::Word, "c_foo")]);
    note(
        "treble_8",
        &[(K::Word, "treble"), (K::Direction, "_"), (K::Number, "8")],
    );
    note(
        "system-system-spacing",
        &[(K::Word, "system-system-spacing")],
    );
    note(
        "a--b",
        &[
            (K::Note, "a"),
            (K::Direction, "-"),
            (K::Script, "-"),
            (K::Note, "b"),
        ],
    );
}

#[test]
fn every_character_outside_ascii_is_a_letter() {
    note("ré", &[(K::Word, "ré")]);
    note("c\u{a0}d", &[(K::Word, "c\u{a0}d")]);
    note(
        "c \u{2028} 𝄞x",
        &[(K::Note, "c"), (K::Word, "\u{2028}"), (K::Word, "𝄞x")],
    );
    note("e\u{301}", &[(K::Word, "e\u{301}")]);
}

#[test]
fn characters_without_a_reading_are_single_other_tokens() {
    for character in [";", "&", "`", "@", "\u{b}", "\u{0}", "\u{7f}"] {
        let source = format!("c {character} d");
        note(
            &source,
            &[(K::Note, "c"), (K::Other, character), (K::Note, "d")],
        );
    }
    note(";;", &[(K::Other, ";"), (K::Other, ";")]);
}

#[test]
fn music_at_file_level_is_read_as_in_a_group() {
    file(
        "{ c'4 }",
        &[
            (K::BraceOpen, "{"),
            (K::Note, "c"),
            (K::Octave, "'"),
            (K::Duration, "4"),
            (K::BraceClose, "}"),
        ],
    );
}
