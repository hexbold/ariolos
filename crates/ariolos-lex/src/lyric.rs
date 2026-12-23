//! Lyric mode: runs of text between whitespace.

use crate::cursor::is_space;
use crate::lexer::Lexer;
use crate::token::{Kind, Mode};

/// A lyric run ends at whitespace, a digit or one of these.
fn ends_run(b: u8) -> bool {
    is_space(b) || b.is_ascii_digit() || matches!(b, b'{' | b'}' | b'"' | b'\\' | b'#' | b'$')
}

impl Lexer<'_> {
    /// The token at `i`, which starts with none of `% " # $ { } \`.
    pub(crate) fn lyric(&mut self, i: usize) -> (Kind, usize) {
        match self.cur.get(i) {
            Some(b'0'..=b'9') => return self.number(i, Mode::Lyric),
            // A run cannot start with one of these four.
            Some(b'|') => return (Kind::BarCheck, i + 1),
            Some(b'*') => return self.scale(i),
            Some(b'.') => return (Kind::Dot, i + 1),
            Some(b'=') => return (Kind::Equals, i + 1),
            _ => {}
        }
        // Inside a run every other character is text, `%` and the four above included.
        let end = self.cur.run(i, |b| !ends_run(b));
        let kind = match self.cur.slice(i, end) {
            "--" => Kind::LyricHyphen,
            "__" => Kind::LyricExtender,
            "_" => Kind::LyricMelisma,
            "<<" => Kind::SimOpen,
            ">>" => Kind::SimClose,
            _ => Kind::Syllable,
        };
        (kind, end)
    }
}
