//! Backslash words: commands, references, the backslash pairs, and the word classes.

mod support;

use ariolos_lex::{tokenize, words, Class, Kind as K, Mode};
use support::{file, fragment, in_mode};

#[test]
fn a_defined_backslash_word_is_a_command_and_any_other_a_reference() {
    fragment(
        Mode::Note,
        "\\relative \\clef \\mine \\Staff \\version",
        &[
            (K::Command, "\\relative"),
            (K::Command, "\\clef"),
            (K::Reference, "\\mine"),
            (K::Command, "\\Staff"),
            (K::Command, "\\version"),
        ],
    );
}

#[test]
fn a_backslash_word_has_the_shape_of_a_bare_word() {
    fragment(Mode::Note, "\\foo-bar", &[(K::Reference, "\\foo-bar")]);
    fragment(Mode::Note, "\\fooé", &[(K::Reference, "\\fooé")]);
    fragment(
        Mode::Note,
        "\\foo1",
        &[(K::Reference, "\\foo"), (K::Number, "1")],
    );
    fragment(
        Mode::Note,
        "\\foo--bar",
        &[
            (K::Reference, "\\foo"),
            (K::Direction, "-"),
            (K::Script, "-"),
            (K::Word, "bar"),
        ],
    );
    fragment(
        Mode::Note,
        "\\time3/4",
        &[(K::Command, "\\time"), (K::Fraction, "3/4")],
    );
    fragment(
        Mode::Note,
        "\\staff-space",
        &[(K::Command, "\\staff-space")],
    );
}

#[test]
fn a_reference_takes_one_glued_label() {
    fragment(
        Mode::Note,
        "\\rh.1 c",
        &[(K::Reference, "\\rh.1"), (K::Note, "c")],
    );
    fragment(
        Mode::Note,
        "\\rh.12a c",
        &[(K::Reference, "\\rh.12a"), (K::Note, "c")],
    );
    fragment(
        Mode::Note,
        "\\rh.a.x",
        &[(K::Reference, "\\rh.a"), (K::Dot, "."), (K::Word, "x")],
    );
    fragment(
        Mode::Note,
        "\\rh. c",
        &[(K::Reference, "\\rh"), (K::Dot, "."), (K::Note, "c")],
    );
    fragment(
        Mode::Note,
        "\\rh .1",
        &[(K::Reference, "\\rh"), (K::Dot, "."), (K::Number, "1")],
    );
    fragment(
        Mode::Note,
        "\\rh.é",
        &[(K::Reference, "\\rh"), (K::Dot, "."), (K::Word, "é")],
    );
}

#[test]
fn a_command_takes_no_label() {
    fragment(
        Mode::Note,
        "\\time.x",
        &[(K::Command, "\\time"), (K::Dot, "."), (K::Word, "x")],
    );
}

#[test]
fn a_backslash_before_a_string_is_a_reference() {
    fragment(
        Mode::Note,
        "\\\"my name\" c",
        &[(K::Reference, "\\\"my name\""), (K::Note, "c")],
    );
    assert_eq!(
        in_mode("\\\"my name\"", Mode::Note)[0].name(),
        "\"my name\""
    );
}

#[test]
fn the_backslash_pairs_are_the_same_in_every_mode_but_figure() {
    for mode in [
        Mode::Block,
        Mode::Paper,
        Mode::Note,
        Mode::Chord,
        Mode::Drum,
        Mode::Lyric,
    ] {
        for pair in [
            "\\<", "\\>", "\\!", "\\=", "\\[", "\\]", "\\-", "\\^", "\\~", "\\*", "\\%",
        ] {
            fragment(mode, pair, &[(K::Command, pair)]);
        }
        fragment(mode, "\\\\", &[(K::VoiceSeparator, "\\\\")]);
        fragment(mode, "\\( \\)", &[(K::Slur, "\\("), (K::Slur, "\\)")]);
    }
    for pair in [
        "\\<", "\\>", "\\=", "\\[", "\\]", "\\-", "\\^", "\\~", "\\*", "\\%",
    ] {
        fragment(Mode::Figure, pair, &[(K::Command, pair)]);
    }
    fragment(
        Mode::Figure,
        "\\( \\)",
        &[(K::Slur, "\\("), (K::Slur, "\\)")],
    );
}

#[test]
fn a_percent_pair_starts_no_comment() {
    fragment(Mode::Note, "\\% c", &[(K::Command, "\\%"), (K::Note, "c")]);
}

#[test]
fn a_backslash_before_anything_else_stands_alone() {
    fragment(Mode::Note, "\\", &[(K::Other, "\\")]);
    fragment(
        Mode::Note,
        "c \\ d",
        &[(K::Note, "c"), (K::Other, "\\"), (K::Note, "d")],
    );
    fragment(Mode::Note, "\\|", &[(K::Other, "\\"), (K::BarCheck, "|")]);
    fragment(Mode::Note, "\\;", &[(K::Other, "\\"), (K::Other, ";")]);
    fragment(Mode::Note, "\\+", &[(K::Other, "\\"), (K::Sign, "+")]);
    fragment(Mode::Note, "\\{", &[(K::Other, "\\"), (K::BraceOpen, "{")]);
    fragment(Mode::Note, "\\'", &[(K::Other, "\\"), (K::Other, "'")]);
}

#[test]
fn a_slur_label_is_a_command_a_number_and_the_slur() {
    fragment(
        Mode::Note,
        "c\\=1( d\\=1)",
        &[
            (K::Note, "c"),
            (K::Command, "\\="),
            (K::Number, "1"),
            (K::Slur, "("),
            (K::Note, "d"),
            (K::Command, "\\="),
            (K::Number, "1"),
            (K::Slur, ")"),
        ],
    );
}

#[test]
fn name_is_the_text_without_the_backslash() {
    let tokens = in_mode("\\mf \\rh.1 c \\<", Mode::Note);
    let names: Vec<&str> = tokens.iter().map(|t| t.name()).collect();
    assert_eq!(names, ["mf", "rh.1", "c", "<"]);
}

#[test]
fn dynamics_and_hairpins_have_the_dynamic_class() {
    for text in [
        "\\mf",
        "\\ppp",
        "\\sfz",
        "\\<",
        "\\>",
        "\\!",
        "\\cr",
        "\\decr",
        "\\cresc",
        "\\dim",
        "\\endcr",
        "\\enddecr",
        "\\endcresc",
        "\\enddim",
        "\\enddecresc",
    ] {
        let tokens = in_mode(text, Mode::Note);
        assert_eq!(tokens.len(), 1, "{text}");
        assert_eq!(tokens[0].kind, K::Command, "{text}");
        assert!(tokens[0].is(Class::Dynamic), "{text}");
        assert!(!tokens[0].is(Class::Articulation), "{text}");
    }
    let other = in_mode("\\startTrillSpan \\fermata \\= \\mine", Mode::Note);
    assert!(other.iter().all(|t| !t.is(Class::Dynamic)));
}

#[test]
fn articulations_key_modes_and_units_are_commands_with_a_class() {
    for (text, class) in [
        ("\\fermata", Class::Articulation),
        ("\\staccato", Class::Articulation),
        ("\\coda", Class::Articulation),
        ("\\segno", Class::Articulation),
        ("\\major", Class::KeyMode),
        ("\\dorian", Class::KeyMode),
        ("\\cm", Class::Unit),
        ("\\staff-space", Class::Unit),
    ] {
        let tokens = in_mode(text, Mode::Note);
        assert_eq!(tokens[0].kind, K::Command, "{text}");
        for other in Class::ALL {
            assert_eq!(tokens[0].is(other), other == class, "{text} {other:?}");
        }
    }
}

#[test]
fn a_key_mode_that_lilypond_does_not_define_is_a_reference() {
    let tokens = in_mode("\\key c \\major \\key c \\freygish", Mode::Note);
    assert_eq!(
        support::pairs(&tokens),
        [
            (K::Command, "\\key"),
            (K::Note, "c"),
            (K::Command, "\\major"),
            (K::Command, "\\key"),
            (K::Note, "c"),
            (K::Reference, "\\freygish"),
        ]
    );
    assert!(tokens[2].is(Class::KeyMode) && !tokens[5].is(Class::KeyMode));
}

#[test]
fn a_context_name_is_a_bare_word_with_the_class() {
    let tokens = in_mode(
        "\\change Staff = \"up\" \\new Voice \\new Mine \\Staff",
        Mode::Note,
    );
    assert_eq!(tokens[1].kind, K::Word);
    assert!(tokens[1].is(Class::ContextName));
    assert!(tokens[5].is(Class::ContextName));
    assert_eq!(tokens[7].kind, K::Word);
    assert!(!tokens[7].is(Class::ContextName));
    // The command spelling of a context is a command, not a context name.
    assert_eq!(tokens[8].kind, K::Command);
    assert!(!tokens[8].is(Class::ContextName));
}

#[test]
fn a_class_is_false_for_a_token_of_another_kind() {
    // `f` and `Staff` spell a dynamic and a context name; here they are a note and a string.
    let tokens = in_mode("f \"Staff\" \\Timing", Mode::Note);
    assert_eq!(tokens[0].kind, K::Note);
    assert!(!tokens[0].is(Class::Dynamic));
    assert!(!tokens[1].is(Class::ContextName));
    assert!(words::is("Timing", Class::ContextName));
    assert!(!tokens[2].is(Class::ContextName));
}

#[test]
fn an_assigned_name_does_not_change_what_the_backslash_word_is() {
    let tokens = tokenize("coda = { c } { d\\coda \\cresc }");
    let coda = tokens.iter().find(|t| t.text == "\\coda").expect("coda");
    assert_eq!(coda.kind, K::Command);
    assert!(coda.is(Class::Articulation));
    let cresc = tokens.iter().find(|t| t.text == "\\cresc").expect("cresc");
    assert!(cresc.is(Class::Dynamic) && words::defined("cresc"));
}

#[test]
fn single_command_words_are_told_by_their_text() {
    file(
        "\\version \"2.26.0\" { \\once \\alternative \\rest }",
        &[
            (K::Command, "\\version"),
            (K::String, "\"2.26.0\""),
            (K::BraceOpen, "{"),
            (K::Command, "\\once"),
            (K::Command, "\\alternative"),
            (K::Command, "\\rest"),
            (K::BraceClose, "}"),
        ],
    );
}

#[test]
fn a_command_lilypond_2_26_does_not_define_is_a_reference() {
    fragment(
        Mode::Note,
        "\\fermataMarkup",
        &[(K::Reference, "\\fermataMarkup")],
    );
}
