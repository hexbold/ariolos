//! Block mode: file level and the blocks whose braces hold assignments and settings.

mod support;

use ariolos_lex::{tokenize, Kind as K, Mode};
use support::file;

fn modes(source: &str) -> Vec<(K, Mode)> {
    tokenize(source).iter().map(|t| (t.kind, t.mode)).collect()
}

#[test]
fn an_assignment_is_a_name_an_equals_sign_and_a_value() {
    file(
        "melody = { c }",
        &[
            (K::Word, "melody"),
            (K::Equals, "="),
            (K::BraceOpen, "{"),
            (K::Note, "c"),
            (K::BraceClose, "}"),
        ],
    );
    file(
        "\"my name\" = 3",
        &[
            (K::String, "\"my name\""),
            (K::Equals, "="),
            (K::Number, "3"),
        ],
    );
    file(
        "a.b.c = 2",
        &[
            (K::Word, "a"),
            (K::Dot, "."),
            (K::Word, "b"),
            (K::Dot, "."),
            (K::Word, "c"),
            (K::Equals, "="),
            (K::Number, "2"),
        ],
    );
}

#[test]
fn a_word_before_a_dot_or_an_equals_sign_is_a_name_whatever_it_spells() {
    file(
        "b.1 = { c }",
        &[
            (K::Word, "b"),
            (K::Dot, "."),
            (K::Number, "1"),
            (K::Equals, "="),
            (K::BraceOpen, "{"),
            (K::Note, "c"),
            (K::BraceClose, "}"),
        ],
    );
    file(
        "es = 3",
        &[(K::Word, "es"), (K::Equals, "="), (K::Number, "3")],
    );
    file(
        "c \t= 3",
        &[(K::Word, "c"), (K::Equals, "="), (K::Number, "3")],
    );
    file(
        "r= q",
        &[(K::Word, "r"), (K::Equals, "="), (K::ChordRepeat, "q")],
    );
    file(
        "rh.12a = 1",
        &[
            (K::Word, "rh"),
            (K::Dot, "."),
            (K::Number, "12"),
            (K::Word, "a"),
            (K::Equals, "="),
            (K::Number, "1"),
        ],
    );
}

#[test]
fn the_name_rule_reads_one_line_and_holds_at_block_level_only() {
    file(
        "c\n= 3",
        &[(K::Note, "c"), (K::OctaveCheck, "="), (K::Duration, "3")],
    );
    file(
        "{ c = 3 c.1 }",
        &[
            (K::BraceOpen, "{"),
            (K::Note, "c"),
            (K::OctaveCheck, "="),
            (K::Duration, "3"),
            (K::Note, "c"),
            (K::Dot, "."),
            (K::Number, "1"),
            (K::BraceClose, "}"),
        ],
    );
}

#[test]
fn a_value_at_file_level_is_read_as_music() {
    file("x = c", &[(K::Word, "x"), (K::Equals, "="), (K::Note, "c")]);
    file("x = r", &[(K::Word, "x"), (K::Equals, "="), (K::Rest, "r")]);
    file(
        "x = q",
        &[(K::Word, "x"), (K::Equals, "="), (K::ChordRepeat, "q")],
    );
    file(
        "x = c'4-.",
        &[
            (K::Word, "x"),
            (K::Equals, "="),
            (K::Note, "c"),
            (K::Octave, "'"),
            (K::Duration, "4"),
            (K::Direction, "-"),
            (K::Script, "."),
        ],
    );
    file(
        "x = -1",
        &[
            (K::Word, "x"),
            (K::Equals, "="),
            (K::Sign, "-"),
            (K::Number, "1"),
        ],
    );
    file(
        "x = 1,2",
        &[
            (K::Word, "x"),
            (K::Equals, "="),
            (K::Number, "1"),
            (K::Comma, ","),
            (K::Number, "2"),
        ],
    );
}

#[test]
fn braces_at_file_level_start_note_mode() {
    assert_eq!(
        modes("{ c } << d >>"),
        [
            (K::BraceOpen, Mode::Note),
            (K::Note, Mode::Note),
            (K::BraceClose, Mode::Note),
            (K::SimOpen, Mode::Note),
            (K::Note, Mode::Note),
            (K::SimClose, Mode::Note),
        ]
    );
}

#[test]
fn the_braces_of_a_block_word_are_block_braces() {
    for word in [
        "\\header",
        "\\score",
        "\\book",
        "\\bookpart",
        "\\with",
        "\\context",
    ] {
        let source = format!("{word} {{ title = \"x\" }}");
        assert_eq!(
            modes(&source),
            [
                (K::Command, Mode::Block),
                (K::BraceOpen, Mode::Block),
                (K::Word, Mode::Block),
                (K::Equals, Mode::Block),
                (K::String, Mode::Block),
                (K::BraceClose, Mode::Block),
            ],
            "{word}"
        );
    }
}

#[test]
fn a_comment_may_stand_between_a_block_word_and_its_brace() {
    assert_eq!(
        modes("\\header % x\n %{ y %} { }"),
        [
            (K::Command, Mode::Block),
            (K::LineComment, Mode::Block),
            (K::BlockComment, Mode::Block),
            (K::BraceOpen, Mode::Block),
            (K::BraceClose, Mode::Block),
        ]
    );
}

#[test]
fn context_opens_a_block_only_directly_before_its_brace() {
    assert_eq!(
        modes("\\context Staff = \"a\" { c }")[4..],
        [
            (K::BraceOpen, Mode::Note),
            (K::Note, Mode::Note),
            (K::BraceClose, Mode::Note)
        ]
    );
    assert_eq!(
        modes("\\context { \\Staff }"),
        [
            (K::Command, Mode::Block),
            (K::BraceOpen, Mode::Block),
            (K::Command, Mode::Block),
            (K::BraceClose, Mode::Block),
        ]
    );
}

#[test]
fn music_inside_a_score_block_is_note_mode_and_the_block_returns() {
    assert_eq!(
        modes("\\score { \\new Staff \\with { x = 1 } { c } \\layout { } }"),
        [
            (K::Command, Mode::Block),
            (K::BraceOpen, Mode::Block),
            (K::Command, Mode::Block),
            (K::Word, Mode::Block),
            (K::Command, Mode::Block),
            (K::BraceOpen, Mode::Block),
            (K::Word, Mode::Block),
            (K::Equals, Mode::Block),
            (K::Number, Mode::Block),
            (K::BraceClose, Mode::Block),
            (K::BraceOpen, Mode::Note),
            (K::Note, Mode::Note),
            (K::BraceClose, Mode::Note),
            (K::Command, Mode::Block),
            (K::BraceOpen, Mode::Paper),
            (K::BraceClose, Mode::Paper),
            (K::BraceClose, Mode::Block),
        ]
    );
}

#[test]
fn a_note_in_a_score_block_is_read_as_a_pitch() {
    file(
        "\\score { c'4 }",
        &[
            (K::Command, "\\score"),
            (K::BraceOpen, "{"),
            (K::Note, "c"),
            (K::Octave, "'"),
            (K::Duration, "4"),
            (K::BraceClose, "}"),
        ],
    );
}

#[test]
fn a_comment_after_an_argument_keeps_the_next_brace_in_note_mode() {
    let tokens = tokenize("m = \\relative c'' % up\n{ c }");
    let found: Vec<(K, Mode, &str)> = tokens
        .iter()
        .map(|t| (t.kind, t.mode, t.text.as_str()))
        .collect();
    assert_eq!(
        found,
        [
            (K::Word, Mode::Block, "m"),
            (K::Equals, Mode::Block, "="),
            (K::Command, Mode::Block, "\\relative"),
            (K::Note, Mode::Block, "c"),
            (K::Octave, Mode::Block, "''"),
            (K::LineComment, Mode::Block, "% up"),
            (K::BraceOpen, Mode::Note, "{"),
            (K::Note, Mode::Note, "c"),
            (K::BraceClose, Mode::Note, "}"),
        ]
    );
}

#[test]
fn tempo_in_a_midi_block_is_no_assignment() {
    file(
        "\\midi { \\tempo 4 = 72 }",
        &[
            (K::Command, "\\midi"),
            (K::BraceOpen, "{"),
            (K::Command, "\\tempo"),
            (K::Number, "4"),
            (K::Equals, "="),
            (K::Number, "72"),
            (K::BraceClose, "}"),
        ],
    );
}
