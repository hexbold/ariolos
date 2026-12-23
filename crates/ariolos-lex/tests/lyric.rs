//! Lyric mode: runs of text, the three lyric marks, lengths after a syllable.

mod support;

use ariolos_lex::{tokenize, Kind as K, Mode};
use support::{file, fragment};

fn lyric(source: &str, expected: &[(K, &str)]) {
    fragment(Mode::Lyric, source, expected);
}

#[test]
fn a_run_between_whitespace_is_a_syllable() {
    lyric(
        "la la-la Hal·lo",
        &[
            (K::Syllable, "la"),
            (K::Syllable, "la-la"),
            (K::Syllable, "Hal·lo"),
        ],
    );
    lyric(
        "c r s R q",
        &[
            (K::Syllable, "c"),
            (K::Syllable, "r"),
            (K::Syllable, "s"),
            (K::Syllable, "R"),
            (K::Syllable, "q"),
        ],
    );
}

#[test]
fn a_run_that_is_exactly_a_mark_is_that_mark() {
    lyric(
        "la -- la __ _",
        &[
            (K::Syllable, "la"),
            (K::LyricHyphen, "--"),
            (K::Syllable, "la"),
            (K::LyricExtender, "__"),
            (K::LyricMelisma, "_"),
        ],
    );
}

#[test]
fn an_attached_mark_is_text() {
    for run in [
        "a--b", "a--", "--b", "---", "___", "a_b", "_a", "<<a", ">>>", "a__",
    ] {
        lyric(run, &[(K::Syllable, run)]);
    }
}

#[test]
fn punctuation_is_syllable_text() {
    for run in [
        "(", ")", "[", "]", "~", "<", ">", ":", ",", "'", "!", "?", "-", "^", "+", "/", ";", "&",
        "@", "a~b", "a,", "(a)", "c'", "it's", "a:b",
    ] {
        lyric(run, &[(K::Syllable, run)]);
    }
}

#[test]
fn four_characters_cannot_start_a_run_but_stand_inside_one() {
    lyric("|x", &[(K::BarCheck, "|"), (K::Syllable, "x")]);
    lyric(".x", &[(K::Dot, "."), (K::Syllable, "x")]);
    lyric("=x", &[(K::Equals, "="), (K::Syllable, "x")]);
    lyric("* x", &[(K::Sign, "*"), (K::Syllable, "x")]);
    lyric("*x", &[(K::Sign, "*"), (K::Syllable, "x")]);
    lyric(
        "a|b a.b a=b a*b",
        &[
            (K::Syllable, "a|b"),
            (K::Syllable, "a.b"),
            (K::Syllable, "a=b"),
            (K::Syllable, "a*b"),
        ],
    );
    lyric(
        "a | b",
        &[(K::Syllable, "a"), (K::BarCheck, "|"), (K::Syllable, "b")],
    );
}

#[test]
fn a_percent_sign_starts_a_comment_only_at_the_start_of_a_run() {
    lyric(
        "a % b\nc",
        &[
            (K::Syllable, "a"),
            (K::LineComment, "% b"),
            (K::Syllable, "c"),
        ],
    );
    lyric("a%b c", &[(K::Syllable, "a%b"), (K::Syllable, "c")]);
    lyric(
        "a %{ b %} c",
        &[
            (K::Syllable, "a"),
            (K::BlockComment, "%{ b %}"),
            (K::Syllable, "c"),
        ],
    );
}

#[test]
fn a_digit_ends_a_run_and_is_a_length_after_a_syllable() {
    lyric(
        "la4 la2.",
        &[
            (K::Syllable, "la"),
            (K::Duration, "4"),
            (K::Syllable, "la"),
            (K::Duration, "2"),
            (K::Dot, "."),
        ],
    );
    lyric(
        "x2y",
        &[(K::Syllable, "x"), (K::Duration, "2"), (K::Syllable, "y")],
    );
    lyric(
        "la 4*2",
        &[(K::Syllable, "la"), (K::Duration, "4"), (K::Scale, "*2")],
    );
    lyric(
        "a4--",
        &[
            (K::Syllable, "a"),
            (K::Duration, "4"),
            (K::LyricHyphen, "--"),
        ],
    );
    lyric("--4", &[(K::LyricHyphen, "--"), (K::Number, "4")]);
    lyric(
        "_4 __ 4",
        &[
            (K::LyricMelisma, "_"),
            (K::Duration, "4"),
            (K::LyricExtender, "__"),
            (K::Number, "4"),
        ],
    );
}

#[test]
fn a_real_is_one_number_also_after_a_syllable() {
    lyric("la4.5", &[(K::Syllable, "la"), (K::Number, "4.5")]);
    lyric("= 1.5", &[(K::Equals, "="), (K::Number, "1.5")]);
}

#[test]
fn a_minus_never_negates() {
    // The `-` is a syllable, so the digits after it are read as its length.
    lyric(
        "= -2",
        &[(K::Equals, "="), (K::Syllable, "-"), (K::Duration, "2")],
    );
}

#[test]
fn strings_and_markups_are_syllables_that_own_a_length() {
    lyric("\"a b\"4", &[(K::String, "\"a b\""), (K::Duration, "4")]);
    lyric(
        "\\markup { x } 2",
        &[(K::Markup, "\\markup { x }"), (K::Duration, "2")],
    );
    lyric("#\"x\" a", &[(K::Scheme, "#\"x\""), (K::Syllable, "a")]);
}

#[test]
fn braces_quotes_backslashes_and_scheme_marks_end_a_run() {
    lyric(
        "a{b}",
        &[
            (K::Syllable, "a"),
            (K::BraceOpen, "{"),
            (K::Syllable, "b"),
            (K::BraceClose, "}"),
        ],
    );
    lyric("--{", &[(K::LyricHyphen, "--"), (K::BraceOpen, "{")]);
    lyric("a\"b\"", &[(K::Syllable, "a"), (K::String, "\"b\"")]);
    lyric(
        "a#b c",
        &[(K::Syllable, "a"), (K::Scheme, "#b"), (K::Syllable, "c")],
    );
    lyric(
        "a$b c",
        &[(K::Syllable, "a"), (K::Scheme, "$b"), (K::Syllable, "c")],
    );
}

#[test]
fn the_backslash_rule_holds_after_a_run() {
    lyric(
        "a\\( b\\) c\\f",
        &[
            (K::Syllable, "a"),
            (K::Slur, "\\("),
            (K::Syllable, "b"),
            (K::Slur, "\\)"),
            (K::Syllable, "c"),
            (K::Command, "\\f"),
        ],
    );
    lyric(
        "a \\\\ b",
        &[
            (K::Syllable, "a"),
            (K::VoiceSeparator, "\\\\"),
            (K::Syllable, "b"),
        ],
    );
    lyric(
        "a \\mine b",
        &[
            (K::Syllable, "a"),
            (K::Reference, "\\mine"),
            (K::Syllable, "b"),
        ],
    );
    lyric(
        "a\\1",
        &[(K::Syllable, "a"), (K::Other, "\\"), (K::Number, "1")],
    );
}

#[test]
fn a_property_path_is_one_run() {
    lyric(
        "\\override LyricText.font-shape = #'italic",
        &[
            (K::Command, "\\override"),
            (K::Syllable, "LyricText.font-shape"),
            (K::Equals, "="),
            (K::Scheme, "#'italic"),
        ],
    );
    lyric(
        "LyricText.font-shape=#'italic",
        &[
            (K::Syllable, "LyricText.font-shape="),
            (K::Scheme, "#'italic"),
        ],
    );
    lyric(
        "\\set stanza = \"1.\"",
        &[
            (K::Command, "\\set"),
            (K::Syllable, "stanza"),
            (K::Equals, "="),
            (K::String, "\"1.\""),
        ],
    );
}

#[test]
fn a_repeat_count_follows_a_syllable() {
    lyric(
        "\\repeat unfold 2 { a }",
        &[
            (K::Command, "\\repeat"),
            (K::Syllable, "unfold"),
            (K::Duration, "2"),
            (K::BraceOpen, "{"),
            (K::Syllable, "a"),
            (K::BraceClose, "}"),
        ],
    );
}

#[test]
fn simultaneous_lyrics_are_groups_of_the_mode() {
    let tokens = tokenize("\\lyricmode { << { a } \\\\ { b } >> }");
    let found: Vec<(K, Mode)> = tokens.iter().map(|t| (t.kind, t.mode)).collect();
    assert_eq!(
        found,
        [
            (K::Command, Mode::Block),
            (K::BraceOpen, Mode::Lyric),
            (K::SimOpen, Mode::Lyric),
            (K::BraceOpen, Mode::Lyric),
            (K::Syllable, Mode::Lyric),
            (K::BraceClose, Mode::Lyric),
            (K::VoiceSeparator, Mode::Lyric),
            (K::BraceOpen, Mode::Lyric),
            (K::Syllable, Mode::Lyric),
            (K::BraceClose, Mode::Lyric),
            (K::SimClose, Mode::Lyric),
            (K::BraceClose, Mode::Lyric),
        ]
    );
}

#[test]
fn each_lyric_word_starts_the_mode_in_a_file() {
    for word in ["\\lyricmode", "\\lyrics", "\\addlyrics"] {
        let source = format!("{word} {{ c -- d }}");
        file(
            &source,
            &[
                (K::Command, word),
                (K::BraceOpen, "{"),
                (K::Syllable, "c"),
                (K::LyricHyphen, "--"),
                (K::Syllable, "d"),
                (K::BraceClose, "}"),
            ],
        );
    }
    file(
        "\\lyricsto \"v\" { c }",
        &[
            (K::Command, "\\lyricsto"),
            (K::String, "\"v\""),
            (K::BraceOpen, "{"),
            (K::Syllable, "c"),
            (K::BraceClose, "}"),
        ],
    );
    file(
        "\\new Lyrics { c }",
        &[
            (K::Command, "\\new"),
            (K::Word, "Lyrics"),
            (K::BraceOpen, "{"),
            (K::Note, "c"),
            (K::BraceClose, "}"),
        ],
    );
}
