//! Strings and comments: text that is read as one unit in every mode.

use crate::cursor::Cursor;

/// The end of the string whose opening quote is at `i`. A backslash protects the next
/// character; a string may span lines; without a closing quote it reaches the end.
pub(crate) fn string_end(cur: &mut Cursor, i: usize) -> usize {
    let mut k = i + 1;
    loop {
        match cur.get(k) {
            None => return cur.len(),
            Some(b'"') => return k + 1,
            Some(b'\\') => k = (k + 2).min(cur.len()),
            Some(_) => k += 1,
        }
    }
}

/// The end of the comment whose `%` is at `i`: `%{ … %}` does not nest, any other comment
/// ends before the line feed or carriage return. The flag says which of the two it is.
pub(crate) fn comment_end(cur: &mut Cursor, i: usize) -> (bool, usize) {
    if cur.is(i + 1, b'{') {
        let mut k = i + 2;
        loop {
            match cur.get(k) {
                None => return (true, cur.len()),
                Some(b'%') if cur.is(k + 1, b'}') => return (true, k + 2),
                Some(_) => k += 1,
            }
        }
    }
    (false, cur.run(i, |b| b != b'\n' && b != b'\r'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strings_end_at_the_first_unprotected_quote() {
        for (text, end) in [
            ("\"a\" b", 3),
            ("\"a\\\"b\" c", 6),
            ("\"a\\\\\" c", 5),
            ("\"a\nb\" c", 5),
            ("\"open", 5),
            ("\"open\\", 6),
            ("\"é\\é\"", 7),
        ] {
            assert_eq!(string_end(&mut Cursor::new(text), 0), end, "{text:?}");
        }
    }

    #[test]
    fn comments_end_at_the_line_break_or_the_first_closing_mark() {
        for (text, block, end) in [
            ("% a\nb", false, 3),
            ("% a\rb", false, 3),
            ("% a", false, 3),
            ("%{ a %{ b %} c %}", true, 12),
            ("%{ a\nb", true, 6),
            ("%%{ a\n%}", false, 5),
            ("%} a\nb", false, 4),
        ] {
            assert_eq!(
                comment_end(&mut Cursor::new(text), 0),
                (block, end),
                "{text:?}"
            );
        }
    }
}
