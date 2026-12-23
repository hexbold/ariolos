//! Figure mode: figure groups, alterations, and the marks that are read the same inside
//! and outside a group.

mod support;

use ariolos_lex::{tokenize, Kind as K, Mode};
use support::{file, fragment};

fn figure(source: &str, expected: &[(K, &str)]) {
    fragment(Mode::Figure, source, expected);
}

#[test]
fn a_group_holds_numbers_and_its_length_follows() {
    figure(
        "<6 4>4",
        &[
            (K::AngleOpen, "<"),
            (K::Number, "6"),
            (K::Number, "4"),
            (K::AngleClose, ">"),
            (K::Duration, "4"),
        ],
    );
    figure(
        "<10>2.",
        &[
            (K::AngleOpen, "<"),
            (K::Number, "10"),
            (K::AngleClose, ">"),
            (K::Duration, "2"),
            (K::Dot, "."),
        ],
    );
}

#[test]
fn alterations_are_one_sign_per_character() {
    figure(
        "<6+ 4- 5! 7+->",
        &[
            (K::AngleOpen, "<"),
            (K::Number, "6"),
            (K::Sign, "+"),
            (K::Number, "4"),
            (K::Sign, "-"),
            (K::Number, "5"),
            (K::Sign, "!"),
            (K::Number, "7"),
            (K::Sign, "+"),
            (K::Sign, "-"),
            (K::AngleClose, ">"),
        ],
    );
    figure(
        "<_ _!>",
        &[
            (K::AngleOpen, "<"),
            (K::Sign, "_"),
            (K::Sign, "_"),
            (K::Sign, "!"),
            (K::AngleClose, ">"),
        ],
    );
}

#[test]
fn the_backslash_marks_of_a_figure() {
    figure(
        "<6\\+ 5/ 7\\\\ 4\\!>",
        &[
            (K::AngleOpen, "<"),
            (K::Number, "6"),
            (K::Sign, "\\+"),
            (K::Number, "5"),
            (K::Sign, "/"),
            (K::Number, "7"),
            (K::Sign, "\\\\"),
            (K::Number, "4"),
            (K::Sign, "\\!"),
            (K::AngleClose, ">"),
        ],
    );
}

#[test]
fn the_marks_are_read_the_same_outside_a_group() {
    figure(
        "_ ! + - / \\+ \\! \\\\",
        &[
            (K::Sign, "_"),
            (K::Sign, "!"),
            (K::Sign, "+"),
            (K::Sign, "-"),
            (K::Sign, "/"),
            (K::Sign, "\\+"),
            (K::Sign, "\\!"),
            (K::Sign, "\\\\"),
        ],
    );
}

#[test]
fn brackets_may_span_groups() {
    figure(
        "<[6 4]> <[5> <3]>",
        &[
            (K::AngleOpen, "<"),
            (K::Bracket, "["),
            (K::Number, "6"),
            (K::Number, "4"),
            (K::Bracket, "]"),
            (K::AngleClose, ">"),
            (K::AngleOpen, "<"),
            (K::Bracket, "["),
            (K::Number, "5"),
            (K::AngleClose, ">"),
            (K::AngleOpen, "<"),
            (K::Number, "3"),
            (K::Bracket, "]"),
            (K::AngleClose, ">"),
        ],
    );
}

#[test]
fn a_double_bracket_is_two_angle_tokens() {
    figure(
        "<<6>>",
        &[
            (K::AngleOpen, "<"),
            (K::AngleOpen, "<"),
            (K::Number, "6"),
            (K::AngleClose, ">"),
            (K::AngleClose, ">"),
        ],
    );
}

#[test]
fn a_double_bracket_directly_after_the_mode_word_is_two_figure_brackets() {
    let tokens = tokenize("\\figuremode << { <6>4 } >>");
    let found: Vec<(K, Mode, &str)> = tokens
        .iter()
        .map(|t| (t.kind, t.mode, t.text.as_str()))
        .collect();
    assert_eq!(
        found[..4],
        [
            (K::Command, Mode::Block, "\\figuremode"),
            (K::AngleOpen, Mode::Figure, "<"),
            (K::AngleOpen, Mode::Figure, "<"),
            (K::BraceOpen, Mode::Note, "{"),
        ]
    );
}

#[test]
fn rests_and_the_repetition_own_a_length_inside_a_group_as_outside() {
    figure(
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
    figure(
        "<q8 r4>",
        &[
            (K::AngleOpen, "<"),
            (K::ChordRepeat, "q"),
            (K::Duration, "8"),
            (K::Rest, "r"),
            (K::Duration, "4"),
            (K::AngleClose, ">"),
        ],
    );
}

#[test]
fn any_other_word_is_text_and_no_pitch() {
    figure(
        "<6 foo c> c4",
        &[
            (K::AngleOpen, "<"),
            (K::Number, "6"),
            (K::Word, "foo"),
            (K::Word, "c"),
            (K::AngleClose, ">"),
            (K::Word, "c"),
            (K::Number, "4"),
        ],
    );
}

#[test]
fn reals_are_read() {
    figure(
        "<6.5>",
        &[
            (K::AngleOpen, "<"),
            (K::Number, "6.5"),
            (K::AngleClose, ">"),
        ],
    );
    figure(
        "<6>4.5",
        &[
            (K::AngleOpen, "<"),
            (K::Number, "6"),
            (K::AngleClose, ">"),
            (K::Number, "4.5"),
        ],
    );
}

#[test]
fn a_caret_is_the_only_direction() {
    figure(
        "<6>4^\\markup x",
        &[
            (K::AngleOpen, "<"),
            (K::Number, "6"),
            (K::AngleClose, ">"),
            (K::Duration, "4"),
            (K::Direction, "^"),
            (K::Markup, "\\markup x"),
        ],
    );
    figure(
        "<6>-1",
        &[
            (K::AngleOpen, "<"),
            (K::Number, "6"),
            (K::AngleClose, ">"),
            (K::Sign, "-"),
            (K::Number, "1"),
        ],
    );
    figure(
        "<6>_",
        &[
            (K::AngleOpen, "<"),
            (K::Number, "6"),
            (K::AngleClose, ">"),
            (K::Sign, "_"),
        ],
    );
}

#[test]
fn after_a_direction_only_dot_and_caret_are_scripts() {
    figure(
        "r4^.",
        &[
            (K::Rest, "r"),
            (K::Duration, "4"),
            (K::Direction, "^"),
            (K::Script, "."),
        ],
    );
    figure(
        "r4^^",
        &[
            (K::Rest, "r"),
            (K::Duration, "4"),
            (K::Direction, "^"),
            (K::Script, "^"),
        ],
    );
    figure(
        "r4^>",
        &[
            (K::Rest, "r"),
            (K::Duration, "4"),
            (K::Direction, "^"),
            (K::AngleClose, ">"),
        ],
    );
    for sign in ["-", "+", "!", "_"] {
        let source = format!("r4^{sign}");
        figure(
            &source,
            &[
                (K::Rest, "r"),
                (K::Duration, "4"),
                (K::Direction, "^"),
                (K::Sign, sign),
            ],
        );
    }
}

#[test]
fn tremolo_comma_and_string_number_exist() {
    figure(
        "<6>4:16",
        &[
            (K::AngleOpen, "<"),
            (K::Number, "6"),
            (K::AngleClose, ">"),
            (K::Duration, "4"),
            (K::Colon, ":"),
            (K::Number, "16"),
        ],
    );
    figure(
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
    figure("r\\1", &[(K::Rest, "r"), (K::StringNumber, "\\1")]);
}

#[test]
fn a_quote_and_a_question_mark_have_no_reading() {
    figure(
        "<6'>",
        &[
            (K::AngleOpen, "<"),
            (K::Number, "6"),
            (K::Other, "'"),
            (K::AngleClose, ">"),
        ],
    );
    figure(
        "<6?>",
        &[
            (K::AngleOpen, "<"),
            (K::Number, "6"),
            (K::Other, "?"),
            (K::AngleClose, ">"),
        ],
    );
}

#[test]
fn ties_slurs_bar_checks_and_dynamics() {
    figure(
        "<6>4~ <6>( <5>) | \\f",
        &[
            (K::AngleOpen, "<"),
            (K::Number, "6"),
            (K::AngleClose, ">"),
            (K::Duration, "4"),
            (K::Tie, "~"),
            (K::AngleOpen, "<"),
            (K::Number, "6"),
            (K::AngleClose, ">"),
            (K::Slur, "("),
            (K::AngleOpen, "<"),
            (K::Number, "5"),
            (K::AngleClose, ">"),
            (K::Slur, ")"),
            (K::BarCheck, "|"),
            (K::Command, "\\f"),
        ],
    );
}

#[test]
fn the_mode_words_start_figure_mode_in_a_file() {
    file(
        "\\figures { <6>4 } \\figuremode \\simultaneous { { r4 } }",
        &[
            (K::Command, "\\figures"),
            (K::BraceOpen, "{"),
            (K::AngleOpen, "<"),
            (K::Number, "6"),
            (K::AngleClose, ">"),
            (K::Duration, "4"),
            (K::BraceClose, "}"),
            (K::Command, "\\figuremode"),
            (K::Command, "\\simultaneous"),
            (K::BraceOpen, "{"),
            (K::BraceOpen, "{"),
            (K::Rest, "r"),
            (K::Duration, "4"),
            (K::BraceClose, "}"),
            (K::BraceClose, "}"),
        ],
    );
    assert!(tokenize("\\figuremode \\simultaneous { { r4 } }")[2..]
        .iter()
        .all(|t| t.mode == Mode::Figure));
}
