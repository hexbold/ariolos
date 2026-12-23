//! The text of a Scheme or markup token on one line, with its whitespace folded.
//!
//! LilyPond reads the whitespace between the parts of a markup or a Scheme datum as one
//! separator, so a model can compare such values by text. Strings, block comments and
//! character literals are kept as written.

use std::borrow::Cow;

use crate::cursor::{is_space, Cursor};
use crate::markup::{command_end, ends_word};
use crate::scheme::{
    bang_comment_end, block_comment_end, embedded_end, is_space as is_scheme_space,
    line_comment_end, scheme_end,
};
use crate::token::{Kind, Token};
use crate::units::{comment_end, string_end};

/// The text of `token` with every gap inside it written as one space, a `%` line comment
/// written as `%{ body %}` and a `;` line comment as `#| body |#`, so that the text holds
/// no line break outside strings and block comments. Other kinds keep their text.
pub fn folded(token: &Token) -> Cow<'_, str> {
    let text = token.text.as_str();
    let ctx = match token.kind {
        Kind::Markup => Ctx::Markup,
        Kind::Scheme => Ctx::Scheme,
        _ => return Cow::Borrowed(text),
    };
    let mut fold = Fold {
        cur: Cursor::new(text),
        out: String::with_capacity(text.len()),
        gap: false,
    };
    fold.range(0, text.len(), ctx);
    if fold.out == text {
        Cow::Borrowed(text)
    } else {
        Cow::Owned(fold.out)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Ctx {
    Markup,
    /// LilyPond inside `#{ … #}`.
    Music,
    Scheme,
}

struct Fold<'a> {
    cur: Cursor<'a>,
    out: String,
    /// Whitespace or a line break was passed since the last text.
    gap: bool,
}

impl Fold<'_> {
    fn push(&mut self, from: usize, to: usize) {
        if self.gap && !self.out.is_empty() {
            self.out.push(' ');
        }
        self.gap = false;
        let text = self.cur.slice(from, to);
        self.out.push_str(text);
    }

    fn push_str(&mut self, text: &str) {
        if self.gap && !self.out.is_empty() {
            self.out.push(' ');
        }
        self.gap = false;
        self.out.push_str(text);
    }

    /// A line comment from `from` (after its mark) to `to` as a block comment.
    /// An empty `%` comment is `%{ %}`; an empty `;` comment keeps both spaces.
    fn comment(&mut self, from: usize, to: usize, open: &str, close: &str) {
        let body = self.cur.slice(from, to).trim();
        let text = if body.is_empty() && open == "%{" {
            "%{ %}".to_owned()
        } else {
            format!("{open} {body} {close}")
        };
        self.push_str(&text);
    }

    fn range(&mut self, mut k: usize, to: usize, ctx: Ctx) {
        while k < to {
            k = match ctx {
                Ctx::Scheme => self.scheme(k, to),
                _ => self.lily(k, to, ctx),
            }
            .min(to);
        }
    }

    /// One part of markup or music at `k`; the offset after it.
    fn lily(&mut self, k: usize, to: usize, ctx: Ctx) -> usize {
        let Some(b) = self.cur.get(k) else {
            return to;
        };
        let end = match b {
            _ if is_space(b) => {
                self.gap = true;
                return k + 1;
            }
            b'"' => string_end(&mut self.cur, k),
            b'%' => {
                let (block, end) = comment_end(&mut self.cur, k);
                let end = end.min(to);
                if !block {
                    self.comment(k + 1, end, "%{", "%}");
                    return end;
                }
                end
            }
            b'#' | b'$' => {
                let end = scheme_end(&mut self.cur, k).min(to);
                self.range(k, end, Ctx::Scheme);
                return end;
            }
            b'{' | b'}' => k + 1,
            // A markup word takes a later `%`, a command word does not; in music it starts a
            // comment.
            b'\\' if ctx == Ctx::Markup => command_end(&mut self.cur, k),
            _ if ctx == Ctx::Markup => self.cur.run(k, |b| !ends_word(b)),
            b'\\' => self.cur.char_end(k + 1),
            _ => self.cur.run(k, |b| {
                !is_space(b) && !matches!(b, b'{' | b'}' | b'"' | b'\\' | b'#' | b'$' | b'%')
            }),
        };
        let end = end.max(k + 1).min(to);
        self.push(k, end);
        end
    }

    /// One part of a Scheme datum at `k`; the offset after it.
    fn scheme(&mut self, k: usize, to: usize) -> usize {
        let Some(b) = self.cur.get(k) else {
            return to;
        };
        let next = self.cur.get(k + 1);
        let end = match (b, next) {
            _ if is_scheme_space(b) => {
                self.gap = true;
                return k + 1;
            }
            (b'"', _) => string_end(&mut self.cur, k),
            (b';', _) => {
                let end = line_comment_end(&mut self.cur, k).min(to);
                self.comment(k + 1, end, "#|", "|#");
                return end;
            }
            (b'#', Some(b'|')) => block_comment_end(&mut self.cur, k),
            (b'#', Some(b'!')) => bang_comment_end(&mut self.cur, k),
            // `#;` comments out the next datum; its `;` starts no line comment.
            (b'#', Some(b';')) => k + 2,
            (b'#', Some(b'\\')) => self.cur.char_end((k + 2).min(to)),
            (b'#', Some(b'{')) => {
                let end = embedded_end(&mut self.cur, k).min(to);
                let closed = end >= k + 4 && self.cur.slice(end - 2, end) == "#}";
                self.push(k, k + 2);
                self.range(k + 2, if closed { end - 2 } else { end }, Ctx::Music);
                if closed {
                    self.push(end - 2, end);
                }
                return end;
            }
            (b'#', _) => k + 1,
            _ => self.cur.run(k, |b| {
                !is_scheme_space(b) && !matches!(b, b'"' | b';' | b'#')
            }),
        };
        let end = end.max(k + 1).min(to);
        self.push(k, end);
        end
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tokenize_in;
    use crate::{Language, Mode, Start};

    /// The folded text of the one Markup or Scheme token in `text`, read as music.
    fn fold(text: &str) -> String {
        let start = Start {
            mode: Mode::Note,
            language: Language::DEFAULT,
        };
        let toks = tokenize_in(text, start);
        let unit: Vec<_> = toks
            .iter()
            .filter(|t| matches!(t.kind, Kind::Markup | Kind::Scheme))
            .collect();
        assert_eq!(unit.len(), 1, "{text:?}: {toks:?}");
        folded(unit[0]).into_owned()
    }

    #[test]
    fn gaps_in_markup_become_one_space() {
        for (text, expected) in [
            (
                "\\markup {  \\bold \"C7\"   }",
                "\\markup { \\bold \"C7\" }",
            ),
            (
                "\\markup\t{\r\n\\bold\n\"C7\" }",
                "\\markup { \\bold \"C7\" }",
            ),
            ("\\markup { \"a  b\" }", "\\markup { \"a  b\" }"),
            ("\\markup { a\u{a0} b }", "\\markup { a\u{a0} b }"),
            ("\\markup { 100%  }", "\\markup { 100% }"),
        ] {
            assert_eq!(fold(text), expected, "{text:?}");
        }
    }

    #[test]
    fn comments_in_markup_stay_on_the_line() {
        for (text, expected) in [
            ("\\markup { a % note \n b }", "\\markup { a %{ note %} b }"),
            ("\\markup { a %\r\n b }", "\\markup { a %{ %} b }"),
            (
                "\\markup { a %{ x\n y %} b }",
                "\\markup { a %{ x\n y %} b }",
            ),
        ] {
            assert_eq!(fold(text), expected, "{text:?}");
        }
    }

    #[test]
    fn a_comment_right_after_a_command_word_stays_a_comment() {
        for (text, expected) in [
            (
                "\\markup { \\bold%x\n \"a\" }",
                "\\markup { \\bold%{ x %} \"a\" }",
            ),
            ("\\markup \\bold%x\n \"a\"", "\\markup \\bold%{ x %} \"a\""),
            (
                "\\markup { \\bold%{ x %} \"a\" }",
                "\\markup { \\bold%{ x %} \"a\" }",
            ),
            // After other text a `%` belongs to the word.
            ("\\markup { \\bold1%x }", "\\markup { \\bold1%x }"),
            ("\\markup { \\bold-%x }", "\\markup { \\bold-%x }"),
            ("\\markup { a%x }", "\\markup { a%x }"),
        ] {
            assert_eq!(fold(text), expected, "{text:?}");
        }
    }

    #[test]
    fn scheme_folds_outside_strings_comments_and_characters() {
        for (text, expected) in [
            ("#'(1  .\n 2)", "#'(1 . 2)"),
            ("#(list \"a  b\"   1)", "#(list \"a  b\" 1)"),
            ("#(f ; why\n  x)", "#(f #| why |# x)"),
            ("#(f ;\n x)", "#(f #|  |# x)"),
            ("#(+ 1 #;2  1)", "#(+ 1 #;2 1)"),
            ("# #;x\n (f)", "# #;x (f)"),
            ("#(f #| a\n b |#  x)", "#(f #| a\n b |# x)"),
            ("#(list #\\space  #\\;)", "#(list #\\space #\\;)"),
            ("#(f #{  c'4\n  % x\n d'4 #})", "#(f #{ c'4 %{ x %} d'4 #})"),
            (
                "\\markup \\fontsize  #(+ 1\n 2) a",
                "\\markup \\fontsize #(+ 1 2) a",
            ),
        ] {
            assert_eq!(fold(text), expected, "{text:?}");
        }
    }

    #[test]
    fn other_tokens_and_folded_text_are_borrowed() {
        let toks = tokenize_in(
            "c'4  \\markup { a }",
            Start {
                mode: Mode::Note,
                language: Language::DEFAULT,
            },
        );
        assert!(toks.iter().all(|t| matches!(folded(t), Cow::Borrowed(_))));
    }
}
