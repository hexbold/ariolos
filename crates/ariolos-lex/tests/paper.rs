//! Paper mode: the reading inside `\paper`, `\layout` and `\midi`.

mod support;

use ariolos_lex::{tokenize, Kind as K, Mode};
use support::{file, fragment};

fn paper(source: &str, expected: &[(K, &str)]) {
    fragment(Mode::Paper, source, expected);
}

#[test]
fn the_three_block_words_start_paper_mode() {
    for word in ["\\paper", "\\layout", "\\midi"] {
        let source = format!("{word} {{ c = 3 }}");
        let tokens = tokenize(&source);
        let found: Vec<(K, Mode)> = tokens.iter().map(|t| (t.kind, t.mode)).collect();
        assert_eq!(
            found,
            [
                (K::Command, Mode::Block),
                (K::BraceOpen, Mode::Paper),
                (K::Word, Mode::Paper),
                (K::Equals, Mode::Paper),
                (K::Number, Mode::Paper),
                (K::BraceClose, Mode::Paper),
            ],
            "{word}"
        );
    }
}

#[test]
fn every_bare_word_is_a_word() {
    paper(
        "q r s R c cis",
        &[
            (K::Word, "q"),
            (K::Word, "r"),
            (K::Word, "s"),
            (K::Word, "R"),
            (K::Word, "c"),
            (K::Word, "cis"),
        ],
    );
    paper("x = c", &[(K::Word, "x"), (K::Equals, "="), (K::Word, "c")]);
}

#[test]
fn a_sign_and_a_leading_or_trailing_dot_belong_to_the_number() {
    for number in ["2", "1.5", "2.", ".5", "-2", "-1.5", "-.5", "-2."] {
        let source = format!("x = {number}");
        paper(
            &source,
            &[(K::Word, "x"), (K::Equals, "="), (K::Number, number)],
        );
    }
    paper("1-2", &[(K::Number, "1"), (K::Number, "-2")]);
    paper("3 -2", &[(K::Number, "3"), (K::Number, "-2")]);
    paper("1.5.2", &[(K::Number, "1.5"), (K::Number, ".2")]);
}

#[test]
fn a_spaced_minus_is_a_sign() {
    paper(
        "3 - 2",
        &[(K::Number, "3"), (K::Sign, "-"), (K::Number, "2")],
    );
    paper("- x", &[(K::Sign, "-"), (K::Word, "x")]);
    paper("-.", &[(K::Sign, "-"), (K::Dot, ".")]);
}

#[test]
fn no_digit_run_is_a_length() {
    paper("c 4", &[(K::Word, "c"), (K::Number, "4")]);
    paper("r4", &[(K::Word, "r"), (K::Number, "4")]);
    paper(
        "\\tempo 4 = 72",
        &[
            (K::Command, "\\tempo"),
            (K::Number, "4"),
            (K::Equals, "="),
            (K::Number, "72"),
        ],
    );
    paper("\\breve", &[(K::Duration, "\\breve")]);
}

#[test]
fn the_arguments_of_tempo_are_read_as_in_note_mode() {
    use K::{Command as C, Dot as D, Equals as E, Number as N, Sign as S, Word as W};
    paper(
        "\\tempo 4 = 60-70",
        &[
            (C, "\\tempo"),
            (N, "4"),
            (E, "="),
            (N, "60"),
            (S, "-"),
            (N, "70"),
        ],
    );
    paper(
        "\\tempo 4 = 60 -70",
        &[
            (C, "\\tempo"),
            (N, "4"),
            (E, "="),
            (N, "60"),
            (S, "-"),
            (N, "70"),
        ],
    );
    paper(
        "\\tempo 4. = 60",
        &[(C, "\\tempo"), (N, "4"), (D, "."), (E, "="), (N, "60")],
    );
    paper(
        "\\tempo 4 = 60-70.",
        &[
            (C, "\\tempo"),
            (N, "4"),
            (E, "="),
            (N, "60"),
            (S, "-"),
            (N, "70"),
            (D, "."),
        ],
    );
    paper(
        "\\tempo \"Allegro\" 4 = 60 x = .5",
        &[
            (C, "\\tempo"),
            (K::String, "\"Allegro\""),
            (N, "4"),
            (E, "="),
            (N, "60"),
            (W, "x"),
            (E, "="),
            (N, ".5"),
        ],
    );
    // The token after a mark without a range is still read as in note mode, after a range
    // it is read as in paper mode.
    paper(
        "\\tempo 4 = 60 c",
        &[
            (C, "\\tempo"),
            (N, "4"),
            (E, "="),
            (N, "60"),
            (K::Note, "c"),
        ],
    );
    paper(
        "\\tempo 4 = 60-70 c",
        &[
            (C, "\\tempo"),
            (N, "4"),
            (E, "="),
            (N, "60"),
            (S, "-"),
            (N, "70"),
            (W, "c"),
        ],
    );
    paper(
        "\\tempo 4 = 60 } x = -2",
        &[
            (C, "\\tempo"),
            (N, "4"),
            (E, "="),
            (N, "60"),
            (K::BraceClose, "}"),
            (W, "x"),
            (E, "="),
            (N, "-2"),
        ],
    );
    // The tokens read as in note mode carry that mode; the closer carries its group's.
    let found: Vec<(K, Mode)> = tokenize("\\midi { \\tempo 4 = 60 c }")
        .iter()
        .map(|t| (t.kind, t.mode))
        .collect();
    assert_eq!(
        found,
        [
            (K::Command, Mode::Block),
            (K::BraceOpen, Mode::Paper),
            (C, Mode::Paper),
            (N, Mode::Note),
            (E, Mode::Note),
            (N, Mode::Note),
            (K::Note, Mode::Note),
            (K::BraceClose, Mode::Paper),
        ]
    );
    // In music the rule is the one of note mode anyway.
    file(
        "{ \\tempo 4 = 60-70 }",
        &[
            (K::BraceOpen, "{"),
            (C, "\\tempo"),
            (N, "4"),
            (E, "="),
            (N, "60"),
            (S, "-"),
            (N, "70"),
            (K::BraceClose, "}"),
        ],
    );
}

#[test]
fn a_unit_is_a_command_after_its_number() {
    paper(
        "indent = 2\\cm",
        &[
            (K::Word, "indent"),
            (K::Equals, "="),
            (K::Number, "2"),
            (K::Command, "\\cm"),
        ],
    );
    paper(
        "x = -2.\\mm",
        &[
            (K::Word, "x"),
            (K::Equals, "="),
            (K::Number, "-2."),
            (K::Command, "\\mm"),
        ],
    );
    let tokens = support::in_mode("2\\staff-space", Mode::Paper);
    assert!(tokens[1].is(ariolos_lex::Class::Unit));
}

#[test]
fn there_is_no_string_number() {
    paper("\\1", &[(K::Other, "\\"), (K::Number, "1")]);
}

#[test]
fn a_fraction_and_a_path() {
    paper(
        "x = 3/4",
        &[(K::Word, "x"), (K::Equals, "="), (K::Fraction, "3/4")],
    );
    paper(
        "system-system-spacing.padding = 3",
        &[
            (K::Word, "system-system-spacing"),
            (K::Dot, "."),
            (K::Word, "padding"),
            (K::Equals, "="),
            (K::Number, "3"),
        ],
    );
}

#[test]
fn punctuation_is_read_as_at_file_level() {
    paper(
        "~ ( ) [ ] < > : , | ^ x _ \\\\ + / *",
        &[
            (K::Tie, "~"),
            (K::Slur, "("),
            (K::Slur, ")"),
            (K::Bracket, "["),
            (K::Bracket, "]"),
            (K::AngleOpen, "<"),
            (K::AngleClose, ">"),
            (K::Colon, ":"),
            (K::Comma, ","),
            (K::BarCheck, "|"),
            (K::Direction, "^"),
            (K::Word, "x"),
            (K::Direction, "_"),
            (K::VoiceSeparator, "\\\\"),
            (K::Sign, "+"),
            (K::Sign, "/"),
            (K::Sign, "*"),
        ],
    );
    paper("^-", &[(K::Direction, "^"), (K::Script, "-")]);
    paper(
        "c' c! c=",
        &[
            (K::Word, "c"),
            (K::Other, "'"),
            (K::Word, "c"),
            (K::Other, "!"),
            (K::Word, "c"),
            (K::Equals, "="),
        ],
    );
}

#[test]
fn inner_braces_stay_in_paper_mode() {
    let tokens = tokenize("\\paper { { c } << d >> }");
    assert!(tokens[1..].iter().all(|t| t.mode == Mode::Paper));
    assert_eq!(tokens[3].kind, K::Word);
    assert_eq!(tokens[6].kind, K::Word);
}

#[test]
fn a_context_block_inside_is_read_as_a_block_and_a_mode_word_starts_its_mode() {
    let tokens = tokenize("\\layout { \\context { \\Staff c } x = \\lyricmode { c } q }");
    let found: Vec<(K, Mode, &str)> = tokens
        .iter()
        .map(|t| (t.kind, t.mode, t.text.as_str()))
        .collect();
    assert_eq!(
        found[2..],
        [
            (K::Command, Mode::Paper, "\\context"),
            (K::BraceOpen, Mode::Block, "{"),
            (K::Command, Mode::Block, "\\Staff"),
            (K::Note, Mode::Block, "c"),
            (K::BraceClose, Mode::Block, "}"),
            (K::Word, Mode::Paper, "x"),
            (K::Equals, Mode::Paper, "="),
            (K::Command, Mode::Paper, "\\lyricmode"),
            (K::BraceOpen, Mode::Lyric, "{"),
            (K::Syllable, Mode::Lyric, "c"),
            (K::BraceClose, Mode::Lyric, "}"),
            (K::Word, Mode::Paper, "q"),
            (K::BraceClose, Mode::Paper, "}"),
        ]
    );
}

#[test]
fn a_paper_block_in_a_file() {
    file(
        "\\paper { indent = 0\\mm ragged-right = ##t }",
        &[
            (K::Command, "\\paper"),
            (K::BraceOpen, "{"),
            (K::Word, "indent"),
            (K::Equals, "="),
            (K::Number, "0"),
            (K::Command, "\\mm"),
            (K::Word, "ragged-right"),
            (K::Equals, "="),
            (K::Scheme, "##t"),
            (K::BraceClose, "}"),
        ],
    );
}
