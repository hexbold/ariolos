//! The extent of the markup expression after `\markup` or `\markuplist`.

use crate::cursor::{is_space, Cursor};
use crate::scheme::scheme_end;
use crate::units::{comment_end, string_end};
use crate::words;

/// A markup word ends at whitespace or one of these.
pub(crate) fn ends_word(b: u8) -> bool {
    is_space(b) || matches!(b, b'{' | b'}' | b'"' | b'\\' | b'#' | b'$')
}

/// The end of the markup command whose `\` is at `i`: the word of letters after it, so a
/// `%` right after the word starts a comment, as in LilyPond. Without a letter, the run of
/// word characters.
pub(crate) fn command_end(cur: &mut Cursor, i: usize) -> usize {
    let word = cur.word(i + 1);
    if word > i + 1 {
        word
    } else {
        cur.run(i + 1, |b| !ends_word(b))
    }
}

/// The offset after whitespace and comments from `i` on.
fn skip(cur: &mut Cursor, mut i: usize) -> usize {
    loop {
        i = cur.run(i, is_space);
        if !cur.is(i, b'%') {
            return i;
        }
        i = comment_end(cur, i).1;
    }
}

/// The end of the markup that starts after the word ending at `i`. One expression is a
/// braced list, a string, a Scheme datum, a word, or a command with as many further
/// expressions as it takes arguments. The open arguments are counted, so a chain of
/// commands needs no nesting here. The markup stops before a `}` that closes a group
/// around it; without an expression it ends at `i`.
pub(crate) fn markup_end(cur: &mut Cursor, i: usize) -> usize {
    let mut end = i;
    let mut open: u64 = 1;
    while open > 0 {
        let at = skip(cur, end);
        let after = match cur.get(at) {
            None | Some(b'}') => break,
            Some(b'{') => list_end(cur, at),
            Some(b'"') => string_end(cur, at),
            Some(b'#' | b'$') => scheme_end(cur, at),
            Some(b'\\') => {
                let word = cur.word(at + 1);
                if word > at + 1 {
                    open +=
                        u64::from(words::markup_arguments(cur.slice(at + 1, word)).unwrap_or(0));
                    word
                } else {
                    cur.run(at + 1, |b| !ends_word(b))
                }
            }
            Some(_) => cur.run(at, |b| !ends_word(b)),
        };
        open -= 1;
        end = after;
    }
    end
}

/// The end of the braced list whose `{` is at `i`. Braces are counted; strings, comments
/// and Scheme are passed over whole. A `%` starts a comment at the start of a word or right
/// after a command word.
fn list_end(cur: &mut Cursor, i: usize) -> usize {
    let mut depth = 0usize;
    let mut k = i;
    loop {
        match cur.get(k) {
            None => return cur.len(),
            Some(b'{') => {
                depth += 1;
                k += 1;
            }
            Some(b'}') => {
                depth -= 1;
                k += 1;
                if depth == 0 {
                    return k;
                }
            }
            Some(b'"') => k = string_end(cur, k),
            Some(b'#' | b'$') => k = scheme_end(cur, k),
            Some(b'%') => k = comment_end(cur, k).1,
            Some(b'\\') => k = command_end(cur, k),
            Some(b) if is_space(b) => k += 1,
            Some(_) => k = cur.run(k, |b| !ends_word(b)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The markup expression after `\markup` in `text`.
    fn markup(text: &str) -> &str {
        let from = "\\markup".len();
        let end = markup_end(&mut Cursor::new(text), from);
        &text[from..end]
    }

    #[test]
    fn one_word_string_datum_or_list_is_an_expression() {
        for (text, expected) in [
            ("\\markup foo bar", " foo"),
            ("\\markup 3/4 x", " 3/4"),
            ("\\markup \"a b\" c", " \"a b\""),
            ("\\markup #\"a\" c", " #\"a\""),
            ("\\markup { a { b } c } d", " { a { b } c }"),
            ("\\markup{a}b", "{a}"),
            ("\\markup foo{", " foo"),
        ] {
            assert_eq!(markup(text), expected, "{text:?}");
        }
    }

    #[test]
    fn a_command_takes_its_arguments() {
        for (text, expected) in [
            ("\\markup \\bold a b", " \\bold a"),
            (
                "\\markup \\bold \\italic \"a\" \"b\"",
                " \\bold \\italic \"a\"",
            ),
            ("\\markup \\fontsize #2 a b", " \\fontsize #2 a"),
            ("\\markup \\null a", " \\null"),
            (
                "\\markup \\center-column { a b } c",
                " \\center-column { a b }",
            ),
            ("\\markup \\combine a b c", " \\combine a b"),
            ("\\markup \\mine a", " \\mine"),
            ("\\markup \\bold \\mine a", " \\bold \\mine"),
            ("\\markup \\score { c'4 % }\n } x", " \\score { c'4 % }\n }"),
        ] {
            assert_eq!(markup(text), expected, "{text:?}");
        }
    }

    #[test]
    fn lists_pass_over_strings_comments_and_scheme() {
        for (text, expected) in [
            ("\\markup { \"}\" } x", " { \"}\" }"),
            ("\\markup { a % }\n b } x", " { a % }\n b }"),
            ("\\markup { a %{ } %} b } x", " { a %{ } %} b }"),
            ("\\markup { 100% } x", " { 100% }"),
            (
                "\\markup { #\"}\" #'(a \"}\") } x",
                " { #\"}\" #'(a \"}\") }",
            ),
            ("\\markup { \\bold a } x", " { \\bold a }"),
        ] {
            assert_eq!(markup(text), expected, "{text:?}");
        }
    }

    #[test]
    fn a_comment_right_after_a_command_word_runs_to_the_line_end() {
        for (text, expected) in [
            (
                "\\markup { \\bold%x }\n \"a\" } y",
                " { \\bold%x }\n \"a\" }",
            ),
            ("\\markup { \\bold%x\n \"a\" } y", " { \\bold%x\n \"a\" }"),
            (
                "\\markup { \\bold%{ } %} \"a\" } y",
                " { \\bold%{ } %} \"a\" }",
            ),
            // After other text a `%` belongs to the word.
            ("\\markup { \\bold1%x } y", " { \\bold1%x }"),
            ("\\markup { \\bold-%x } y", " { \\bold-%x }"),
            ("\\markup { a%x } y", " { a%x }"),
        ] {
            assert_eq!(markup(text), expected, "{text:?}");
        }
    }

    #[test]
    fn the_markup_stops_before_an_outer_brace_and_at_the_end() {
        for (text, expected) in [
            ("\\markup }", ""),
            ("\\markup \\bold }", " \\bold"),
            ("\\markup \\bold % x\n }", " \\bold"),
            ("\\markup", ""),
            ("\\markup   ", ""),
            ("\\markup { a", " { a"),
            ("\\markup \\combine a", " \\combine a"),
        ] {
            assert_eq!(markup(text), expected, "{text:?}");
        }
    }
}
