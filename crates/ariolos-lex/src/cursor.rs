//! Byte access to the source with a count of the bytes looked at, and the scans every
//! mode shares: whitespace, digit runs, words.
//!
//! All delimiters of the language are ASCII, and every non-ASCII character is a letter, so
//! the scans work on bytes and still end on character boundaries.

pub(crate) struct Cursor<'a> {
    text: &'a str,
    bytes: &'a [u8],
    steps: u64,
}

/// The whitespace before a token.
pub(crate) struct Gap {
    pub end: usize,
    /// Line breaks in it; CR LF is one.
    pub breaks: usize,
}

/// Space, tab, line feed, carriage return, form feed.
pub(crate) fn is_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0c)
}

/// An ASCII letter or any byte of a non-ASCII character.
pub(crate) fn is_letter(b: u8) -> bool {
    b.is_ascii_alphabetic() || b >= 0x80
}

impl<'a> Cursor<'a> {
    pub(crate) fn new(text: &'a str) -> Self {
        Cursor {
            text,
            bytes: text.as_bytes(),
            steps: 0,
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.bytes.len()
    }

    /// Bytes looked at so far.
    pub(crate) fn steps(&self) -> u64 {
        self.steps
    }

    pub(crate) fn get(&mut self, i: usize) -> Option<u8> {
        self.steps += 1;
        self.bytes.get(i).copied()
    }

    pub(crate) fn is(&mut self, i: usize, b: u8) -> bool {
        self.get(i) == Some(b)
    }

    pub(crate) fn is_digit(&mut self, i: usize) -> bool {
        self.get(i).is_some_and(|b| b.is_ascii_digit())
    }

    pub(crate) fn slice(&self, from: usize, to: usize) -> &'a str {
        &self.text[from..to]
    }

    /// Code points in `from..to`.
    pub(crate) fn chars(&mut self, from: usize, to: usize) -> usize {
        self.steps += (to - from) as u64;
        self.bytes[from..to]
            .iter()
            .filter(|&&b| b & 0xc0 != 0x80)
            .count()
    }

    /// The offset after the character at `i`.
    pub(crate) fn char_end(&mut self, i: usize) -> usize {
        let mut end = (i + 1).min(self.len());
        while self.get(end).is_some_and(|b| b & 0xc0 == 0x80) {
            end += 1;
        }
        end
    }

    /// The offset after the bytes from `i` on that satisfy `keep`.
    pub(crate) fn run(&mut self, i: usize, keep: fn(u8) -> bool) -> usize {
        let mut end = i;
        while self.get(end).is_some_and(keep) {
            end += 1;
        }
        end
    }

    pub(crate) fn digits(&mut self, i: usize) -> usize {
        self.run(i, |b| b.is_ascii_digit())
    }

    /// The offset after the bytes from `i` on that equal `b`.
    pub(crate) fn repeat(&mut self, i: usize, b: u8) -> usize {
        let mut end = i;
        while self.is(end, b) {
            end += 1;
        }
        end
    }

    /// The end of the word at `i`: letter runs joined by single `-` or `_`. Digits never
    /// belong to a word. `i` itself when no letter stands there.
    pub(crate) fn word(&mut self, i: usize) -> usize {
        let mut end = self.run(i, is_letter);
        while end > i
            && matches!(self.get(end), Some(b'-' | b'_'))
            && self.get(end + 1).is_some_and(is_letter)
        {
            end = self.run(end + 1, is_letter);
        }
        end
    }

    /// The whitespace from `i` on.
    pub(crate) fn gap(&mut self, i: usize) -> Gap {
        let mut end = i;
        let mut breaks = 0;
        while let Some(b) = self.get(end) {
            match b {
                b'\n' => breaks += 1,
                b'\r' => {
                    breaks += 1;
                    if self.is(end + 1, b'\n') {
                        end += 1;
                    }
                }
                b' ' | b'\t' | 0x0c => {}
                _ => break,
            }
            end += 1;
        }
        Gap { end, breaks }
    }

    /// The offset after spaces and tabs from `i` on.
    pub(crate) fn blanks(&mut self, i: usize) -> usize {
        self.run(i, |b| matches!(b, b' ' | b'\t'))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_join_letter_runs_by_single_marks() {
        for (text, len) in [
            ("system-system-spacing ", 21),
            ("c_foo", 5),
            ("a--b", 1),
            ("a-", 1),
            ("a_", 1),
            ("c4d4", 1),
            ("c-1", 1),
            ("ré4", 3),
            ("-a", 0),
            ("4", 0),
            ("\u{a0}x", 3),
        ] {
            assert_eq!(Cursor::new(text).word(0), len, "{text:?}");
        }
    }

    #[test]
    fn gaps_count_one_break_for_cr_lf() {
        for (text, end, breaks) in [
            (" \t x", 3, 0),
            ("\r\nx", 2, 1),
            ("\n\r\n x", 4, 2),
            ("\r\rx", 2, 2),
            ("\n\n\nx", 3, 3),
            ("\u{c}x", 1, 0),
            ("\u{b}x", 0, 0),
            ("\u{a0}x", 0, 0),
        ] {
            let gap = Cursor::new(text).gap(0);
            assert_eq!((gap.end, gap.breaks), (end, breaks), "{text:?}");
        }
    }

    #[test]
    fn characters_are_counted_and_stepped_over_whole() {
        let mut cur = Cursor::new("aé𝄞b");
        assert_eq!(cur.chars(0, 8), 4);
        assert_eq!(cur.char_end(0), 1);
        assert_eq!(cur.char_end(1), 3);
        assert_eq!(cur.char_end(3), 7);
        assert_eq!(cur.char_end(7), 8);
        assert_eq!(cur.char_end(8), 8);
    }
}
