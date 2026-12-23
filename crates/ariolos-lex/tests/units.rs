//! Strings, comments, Scheme and markup: each is one token in every mode.

mod support;

use ariolos_lex::{Kind as K, Mode};
use support::{file, fragment};

#[test]
fn a_string_is_one_token_with_its_escapes() {
    file("\"a b\" c", &[(K::String, "\"a b\""), (K::Note, "c")]);
    file(
        "\"a \\\" b\" c",
        &[(K::String, "\"a \\\" b\""), (K::Note, "c")],
    );
    file("\"a \\\\\" c", &[(K::String, "\"a \\\\\""), (K::Note, "c")]);
    file("\"a\nb\" c", &[(K::String, "\"a\nb\""), (K::Note, "c")]);
    file(
        "\"% no comment\" c",
        &[(K::String, "\"% no comment\""), (K::Note, "c")],
    );
    file("\"a\"\"b\"", &[(K::String, "\"a\""), (K::String, "\"b\"")]);
}

#[test]
fn an_unterminated_string_reaches_the_end() {
    file("c \"a b\n d", &[(K::Note, "c"), (K::String, "\"a b\n d")]);
    file("\"", &[(K::String, "\"")]);
    file("\"a\\", &[(K::String, "\"a\\")]);
}

#[test]
fn a_line_comment_ends_before_the_line_break() {
    file(
        "c % d\ne",
        &[(K::Note, "c"), (K::LineComment, "% d"), (K::Note, "e")],
    );
    file(
        "c % d\re",
        &[(K::Note, "c"), (K::LineComment, "% d"), (K::Note, "e")],
    );
    file(
        "c % d\r\ne",
        &[(K::Note, "c"), (K::LineComment, "% d"), (K::Note, "e")],
    );
    file(
        "% \"no string\nc",
        &[(K::LineComment, "% \"no string"), (K::Note, "c")],
    );
    file("%", &[(K::LineComment, "%")]);
}

#[test]
fn a_block_comment_does_not_nest() {
    file(
        "c %{ d %} e",
        &[(K::Note, "c"), (K::BlockComment, "%{ d %}"), (K::Note, "e")],
    );
    file(
        "%{ a %{ b %} c %}",
        &[
            (K::BlockComment, "%{ a %{ b %}"),
            (K::Note, "c"),
            (K::LineComment, "%}"),
        ],
    );
    file(
        "%{ a\nb\n%} c",
        &[(K::BlockComment, "%{ a\nb\n%}"), (K::Note, "c")],
    );
    file("%%{ a\nc", &[(K::LineComment, "%%{ a"), (K::Note, "c")]);
    file("%{ open\nc", &[(K::BlockComment, "%{ open\nc")]);
}

#[test]
fn a_comment_separates_like_whitespace() {
    file(
        "{ c%{x%}d }",
        &[
            (K::BraceOpen, "{"),
            (K::Note, "c"),
            (K::BlockComment, "%{x%}"),
            (K::Note, "d"),
            (K::BraceClose, "}"),
        ],
    );
}

#[test]
fn a_scheme_token_is_the_mark_and_one_datum() {
    file("#red c", &[(K::Scheme, "#red"), (K::Note, "c")]);
    file(
        "#(a (b) \")\") c",
        &[(K::Scheme, "#(a (b) \")\")"), (K::Note, "c")],
    );
    file("#'(1 . 2) c", &[(K::Scheme, "#'(1 . 2)"), (K::Note, "c")]);
    file("$var c", &[(K::Scheme, "$var"), (K::Note, "c")]);
    file("# 4 c", &[(K::Scheme, "# 4"), (K::Note, "c")]);
    file("#\"a b\" c", &[(K::Scheme, "#\"a b\""), (K::Note, "c")]);
    file(
        "##{ c4 d #} e",
        &[(K::Scheme, "##{ c4 d #}"), (K::Note, "e")],
    );
}

#[test]
fn a_scheme_atom_ends_at_a_closing_parenthesis_and_not_at_a_brace() {
    file(
        "{ c#red} d",
        &[
            (K::BraceOpen, "{"),
            (K::Note, "c"),
            (K::Scheme, "#red}"),
            (K::Note, "d"),
        ],
    );
    file(
        "( #'a)",
        &[(K::Slur, "("), (K::Scheme, "#'a"), (K::Slur, ")")],
    );
}

#[test]
fn the_short_booleans_end_after_their_letter() {
    file(
        "##t} ##fc ##true}",
        &[
            (K::Scheme, "##t"),
            (K::BraceClose, "}"),
            (K::Scheme, "##f"),
            (K::Note, "c"),
            (K::Scheme, "##true"),
            (K::BraceClose, "}"),
        ],
    );
}

/// Scheme comments inside a list: `#;` comments out the next datum and `#! … !#` is a
/// comment, so neither ends the list or hides the music after it. LilyPond 2.26 reads
/// `x = #(list 1 #;2 3)` and `x = #(list 1 #!x ( !# 3)` as `(1 3)` and the music after them.
#[test]
fn scheme_comments_in_a_list_leave_the_music_after_it() {
    for list in [
        "#(list 1 #;2 3)",
        "#(list 1 #;(2 \")\") 3)",
        "#(list 1 #!x ( !# 3)",
    ] {
        file(
            &format!("x = {list}\n{{ c4 }}"),
            &[
                (K::Word, "x"),
                (K::Equals, "="),
                (K::Scheme, list),
                (K::BraceOpen, "{"),
                (K::Note, "c"),
                (K::Duration, "4"),
                (K::BraceClose, "}"),
            ],
        );
    }
}

/// Scheme comments between the mark and the datum are skipped: LilyPond reads `x = # ; c` + line
/// feed + `3`, `x = ##!c!# 3`, `x = # #|c|# 3`, `x = ##;4 3` and `x = ##;#;2 4 3` as `x = 3`,
/// and `x = ##;' a b` as `x = b`.
#[test]
fn scheme_comments_before_the_datum_belong_to_the_token() {
    for value in [
        "# ; c\n 3",
        "##!c!# 3",
        "# #|c|# 3",
        "##;4 3",
        "##;#;2 4 3",
        "##;' a b",
    ] {
        file(
            &format!("x = {value} c"),
            &[
                (K::Word, "x"),
                (K::Equals, "="),
                (K::Scheme, value),
                (K::Note, "c"),
            ],
        );
    }
}

#[test]
fn unterminated_scheme_reaches_the_end() {
    file("#(a (b c", &[(K::Scheme, "#(a (b c")]);
    file("#\"a b", &[(K::Scheme, "#\"a b")]);
    file("##{ c d", &[(K::Scheme, "##{ c d")]);
    file("c #", &[(K::Note, "c"), (K::Scheme, "#")]);
}

#[test]
fn a_markup_is_the_word_and_one_expression() {
    file(
        "\\markup foo c",
        &[(K::Markup, "\\markup foo"), (K::Note, "c")],
    );
    file(
        "\\markup \"a b\" c",
        &[(K::Markup, "\\markup \"a b\""), (K::Note, "c")],
    );
    file(
        "\\markup { a { b } } c",
        &[(K::Markup, "\\markup { a { b } }"), (K::Note, "c")],
    );
    file(
        "\\markup \\bold \\italic x c",
        &[(K::Markup, "\\markup \\bold \\italic x"), (K::Note, "c")],
    );
    file(
        "\\markup \\fontsize #2 x c",
        &[(K::Markup, "\\markup \\fontsize #2 x"), (K::Note, "c")],
    );
    file(
        "\\markuplist { a b } c",
        &[(K::Markup, "\\markuplist { a b }"), (K::Note, "c")],
    );
    file(
        "\\markup c4-- d",
        &[(K::Markup, "\\markup c4--"), (K::Note, "d")],
    );
}

#[test]
fn a_markup_stops_before_the_brace_of_a_group_around_it() {
    file(
        "{ c^\\markup \\bold } d",
        &[
            (K::BraceOpen, "{"),
            (K::Note, "c"),
            (K::Direction, "^"),
            (K::Markup, "\\markup \\bold"),
            (K::BraceClose, "}"),
            (K::Note, "d"),
        ],
    );
    file(
        "{ \\markup }",
        &[
            (K::BraceOpen, "{"),
            (K::Markup, "\\markup"),
            (K::BraceClose, "}"),
        ],
    );
}

#[test]
fn unterminated_markup_reaches_the_end() {
    file("\\markup { a { b }", &[(K::Markup, "\\markup { a { b }")]);
    file("\\markup \"a", &[(K::Markup, "\\markup \"a")]);
    file("\\markup", &[(K::Markup, "\\markup")]);
}

#[test]
fn the_units_are_the_same_in_every_mode() {
    for mode in Mode::ALL {
        fragment(
            mode,
            "\"s\" % c\n %{ b %} #'(a) $x \\markup { m }",
            &[
                (K::String, "\"s\""),
                (K::LineComment, "% c"),
                (K::BlockComment, "%{ b %}"),
                (K::Scheme, "#'(a)"),
                (K::Scheme, "$x"),
                (K::Markup, "\\markup { m }"),
            ],
        );
    }
}
