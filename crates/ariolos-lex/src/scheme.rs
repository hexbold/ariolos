//! The extent of one Scheme datum after `#` or `$`.

use crate::cursor::Cursor;
use crate::units::{comment_end, string_end};

/// Whitespace between the parts of a datum.
pub(crate) fn is_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
}

/// Whitespace and comments from `i` on: the offset after them, and the offset after the
/// last comment (`i` without one). A Scheme comment is `;` up to the line feed,
/// `#| … |#`, which nests, or `#! … !#`, which does not.
fn skip(cur: &mut Cursor, mut i: usize) -> (usize, usize) {
    let mut comments = i;
    loop {
        i = cur.run(i, is_space);
        i = match (cur.get(i), cur.get(i + 1)) {
            (Some(b';'), _) => line_comment_end(cur, i),
            (Some(b'#'), Some(b'|')) => block_comment_end(cur, i),
            (Some(b'#'), Some(b'!')) => bang_comment_end(cur, i),
            _ => return (i, comments),
        };
        comments = i;
    }
}

/// The end of the Scheme token whose `#` or `$` is at `mark`: the mark, an optional `@`,
/// whitespace and comments, quote prefixes, commented-out data and one datum. Without a
/// datum the token ends after the last mark, prefix, comment or commented-out datum, so
/// every comment read here lies in this token.
pub(crate) fn scheme_end(cur: &mut Cursor, mark: usize) -> usize {
    let mut end = mark + 1;
    if cur.is(end, b'@') {
        end += 1;
    }
    let (mut i, comments) = skip(cur, end);
    end = comments;
    // Each `#;` comments out one datum after it; prefixes belong to that datum.
    let mut discard: u64 = 0;
    loop {
        match cur.get(i) {
            Some(b'\'' | b'`') => i += 1,
            Some(b',') => {
                i += 1;
                if cur.is(i, b'@') {
                    i += 1;
                }
            }
            Some(b'#') if cur.is(i + 1, b';') => {
                discard += 1;
                i += 2;
            }
            _ if discard > 0 => {
                let datum = datum_end(cur, i);
                if datum == i {
                    break;
                }
                discard -= 1;
                i = datum;
            }
            _ => break,
        }
        let (next, comments) = skip(cur, i);
        end = comments;
        i = next;
    }
    let datum = datum_end(cur, i);
    if datum > i {
        datum
    } else {
        end
    }
}

/// The end of the datum at `i`; `i` itself when none starts there.
fn datum_end(cur: &mut Cursor, i: usize) -> usize {
    match cur.get(i) {
        None => i,
        Some(b'(') => list_end(cur, i),
        Some(b'"') => string_end(cur, i),
        Some(b'#') => match cur.get(i + 1) {
            Some(b'{') => embedded_end(cur, i),
            Some(b'(') => list_end(cur, i + 1),
            Some(b'\\') => {
                let after = cur.char_end((i + 2).min(cur.len()));
                atom_end(cur, after)
            }
            // `#t` and `#f` end after the letter, unless the long form is written.
            Some(b't') => boolean_end(cur, i, b"rue"),
            Some(b'f') => boolean_end(cur, i, b"alse"),
            _ => atom_end(cur, i + 1),
        },
        Some(_) => atom_end(cur, i),
    }
}

fn boolean_end(cur: &mut Cursor, i: usize, rest: &[u8]) -> usize {
    let mut k = i + 2;
    for &b in rest {
        if !cur.is(k, b) {
            return i + 2;
        }
        k += 1;
    }
    k
}

/// An atom ends at whitespace or one of `( ) " ;`, and not at a brace.
fn atom_end(cur: &mut Cursor, i: usize) -> usize {
    cur.run(i, |b| {
        !is_space(b) && !matches!(b, b'(' | b')' | b'"' | b';')
    })
}

/// The end of the list whose `(` is at `i`. Parentheses are counted; strings, comments,
/// character literals and embedded LilyPond are passed over whole.
fn list_end(cur: &mut Cursor, i: usize) -> usize {
    let mut depth = 0usize;
    let mut k = i;
    loop {
        match cur.get(k) {
            None => return cur.len(),
            Some(b'(') => {
                depth += 1;
                k += 1;
            }
            Some(b')') => {
                depth -= 1;
                k += 1;
                if depth == 0 {
                    return k;
                }
            }
            Some(b'"') => k = string_end(cur, k),
            Some(b';') => k = line_comment_end(cur, k),
            Some(b'#') => match cur.get(k + 1) {
                Some(b'|') => k = block_comment_end(cur, k),
                Some(b'!') => k = bang_comment_end(cur, k),
                // `#;` comments out the next datum, whose parentheses are counted as usual.
                Some(b';') => k += 2,
                Some(b'\\') => k = cur.char_end((k + 2).min(cur.len())),
                Some(b'{') => k = embedded_end(cur, k),
                _ => k += 1,
            },
            Some(_) => k += 1,
        }
    }
}

/// The end of the `;` comment at `i`: the line feed, which is not part of it. A carriage
/// return does not end it.
pub(crate) fn line_comment_end(cur: &mut Cursor, i: usize) -> usize {
    cur.run(i, |b| b != b'\n')
}

/// The end of the `#! … !#` comment at `i`: after the first `!#`. These comments do not
/// nest; without a closing mark the comment reaches the end.
pub(crate) fn bang_comment_end(cur: &mut Cursor, i: usize) -> usize {
    let mut k = i + 2;
    loop {
        match cur.get(k) {
            None => return cur.len(),
            Some(b'!') if cur.is(k + 1, b'#') => return k + 2,
            Some(_) => k += 1,
        }
    }
}

/// The end of the `#| … |#` comment at `i`; these comments nest.
pub(crate) fn block_comment_end(cur: &mut Cursor, i: usize) -> usize {
    let mut depth = 0usize;
    let mut k = i;
    loop {
        match (cur.get(k), cur.get(k + 1)) {
            (None, _) => return cur.len(),
            (Some(b'#'), Some(b'|')) => {
                depth += 1;
                k += 2;
            }
            (Some(b'|'), Some(b'#')) => {
                depth -= 1;
                k += 2;
                if depth == 0 {
                    return k;
                }
            }
            _ => k += 1,
        }
    }
}

/// The end of the embedded LilyPond `#{ … #}` at `i`: the first `#}` outside a string or
/// comment.
pub(crate) fn embedded_end(cur: &mut Cursor, i: usize) -> usize {
    let mut k = i + 2;
    loop {
        match cur.get(k) {
            None => return cur.len(),
            Some(b'"') => k = string_end(cur, k),
            Some(b'%') => k = comment_end(cur, k).1,
            Some(b'#') if cur.is(k + 1, b'}') => return k + 2,
            Some(_) => k += 1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn token(text: &str) -> &str {
        let end = scheme_end(&mut Cursor::new(text), 0);
        &text[..end]
    }

    #[test]
    fn atoms_end_at_whitespace_parentheses_quotes_and_semicolons() {
        for (text, expected) in [
            ("#red c", "#red"),
            ("#red} c", "#red}"),
            ("#1.5 c", "#1.5"),
            ("#'italic c", "#'italic"),
            ("#a)b", "#a"),
            ("#a\"b\"", "#a"),
            ("#a;b", "#a"),
            ("$var.x c", "$var.x"),
            ("#:key x", "#:key"),
            ("# red c", "# red"),
            ("#{ c", "#{"),
        ] {
            assert_eq!(token(text), expected, "{text:?}");
        }
    }

    #[test]
    fn booleans_end_after_the_letter() {
        for (text, expected) in [
            ("##t c", "##t"),
            ("##f}", "##f"),
            ("##tc", "##t"),
            ("##true c", "##true"),
            ("##false}", "##false"),
            ("##tru", "##t"),
        ] {
            assert_eq!(token(text), expected, "{text:?}");
        }
    }

    #[test]
    fn lists_count_parentheses_outside_strings_comments_and_characters() {
        for (text, expected) in [
            ("#(a (b) c) d", "#(a (b) c)"),
            ("#'(1 . 2) d", "#'(1 . 2)"),
            ("#`(a ,b ,@c) d", "#`(a ,b ,@c)"),
            ("#(a \")\" b) d", "#(a \")\" b)"),
            ("#(a ; )\n b) d", "#(a ; )\n b)"),
            ("#(a #| ) #| ) |# |# b) d", "#(a #| ) #| ) |# |# b)"),
            ("#(a #\\) b) d", "#(a #\\) b)"),
            ("#(a #{ c) #} b) d", "#(a #{ c) #} b)"),
            ("##(1 2) d", "##(1 2)"),
            ("$@(list a) d", "$@(list a)"),
            ("#(a (b", "#(a (b"),
        ] {
            assert_eq!(token(text), expected, "{text:?}");
        }
    }

    #[test]
    fn strings_characters_and_embedded_text_are_one_datum() {
        for (text, expected) in [
            ("#\"a b\" c", "#\"a b\""),
            ("#\"a \\\" b\" c", "#\"a \\\" b\""),
            ("##\\a b", "##\\a"),
            ("##\\space b", "##\\space"),
            ("##\\( b", "##\\("),
            ("##{ c4 #} d", "##{ c4 #}"),
            ("$#{ c \"#}\" % #}\n #} d", "$#{ c \"#}\" % #}\n #}"),
            ("##{ c", "##{ c"),
        ] {
            assert_eq!(token(text), expected, "{text:?}");
        }
    }

    /// Scheme comments inside a list and before a datum are skipped: LilyPond reads
    /// `#(list 1 #;2 3)`, `#(list 1 #!x ( !# 3)` and `#(list 1 #;#;2 4 3)` as `(1 3)`, and
    /// `# ; c` + line feed + `3`, `##!c!# 3`, `# #|c|# 3`, `##;4 3`, `##;#;2 4 3` as `3` and
    /// `##;' a b` as `b`.
    #[test]
    fn comments_inside_and_before_a_datum_are_part_of_it() {
        for (text, expected) in [
            ("#(list 1 #;2 3) d", "#(list 1 #;2 3)"),
            ("#(list 1 #;(2 \")\") 3) d", "#(list 1 #;(2 \")\") 3)"),
            ("#(list 1 #;#;2 4 3) d", "#(list 1 #;#;2 4 3)"),
            ("#(list 1 #!x ( !# 3) d", "#(list 1 #!x ( !# 3)"),
            ("#(list 1 #!a #!b!# 3) d", "#(list 1 #!a #!b!# 3)"),
            ("#(a ; )\r b)\n c) d", "#(a ; )\r b)\n c)"),
            ("# ; c\n 3 d", "# ; c\n 3"),
            ("##!c!# 3 d", "##!c!# 3"),
            ("# #|c|# 3 d", "# #|c|# 3"),
            ("##;4 3 d", "##;4 3"),
            ("#;c\n3 d", "#;c\n3"),
            ("#'#;a b c", "#'#;a b"),
            ("##;#;2 4 3 d", "##;#;2 4 3"),
            ("##;' a b c", "##;' a b"),
            ("##; #;(2) #| c |# 4 3 d", "##; #;(2) #| c |# 4 3"),
        ] {
            assert_eq!(token(text), expected, "{text:?}");
        }
    }

    #[test]
    fn unterminated_comments_in_scheme_reach_the_end() {
        for (text, expected) in [
            ("#(a #!b ) c", "#(a #!b ) c"),
            ("#(a #|b ) c", "#(a #|b ) c"),
            ("##!b c", "##!b c"),
        ] {
            assert_eq!(token(text), expected, "{text:?}");
        }
    }

    /// Comments read after the mark belong to the token even when no datum follows, so no
    /// text is read twice.
    #[test]
    fn comments_after_the_mark_belong_to_the_token_without_a_datum() {
        for (text, expected) in [
            ("# ; c", "# ; c"),
            ("# ; c\n) d", "# ; c"),
            ("# #|c|# ) d", "# #|c|#"),
            ("##; ) d", "##;"),
            ("##; #|c|# ) d", "##; #|c|#"),
            ("#'#;", "#'#;"),
            ("#' ) d", "#'"),
        ] {
            assert_eq!(token(text), expected, "{text:?}");
        }
    }

    #[test]
    fn a_mark_without_a_datum_stands_alone() {
        for (text, expected) in [
            ("#", "#"),
            ("# ", "#"),
            ("#' ", "#'"),
            ("#)", "#"),
            ("$", "$"),
        ] {
            assert_eq!(token(text), expected, "{text:?}");
        }
    }
}
