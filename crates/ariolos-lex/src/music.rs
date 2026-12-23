//! Words, numbers and punctuation in every mode but lyric mode.

use crate::cursor::is_letter;
use crate::lexer::Lexer;
use crate::token::{Kind, Mode};
use crate::words;

/// Whether a plain digit run after a token of kind `last` is the length of that event.
/// In lyric mode a syllable, a string, a markup and a melisma `_` take a length as well.
fn owns_duration(last: Option<Kind>, mode: Mode) -> bool {
    match last {
        Some(
            Kind::Note
            | Kind::Octave
            | Kind::Accidental
            | Kind::OctaveCheck
            | Kind::Rest
            | Kind::ChordRepeat
            | Kind::AngleClose,
        ) => true,
        Some(Kind::Syllable | Kind::String | Kind::Markup | Kind::LyricMelisma) => {
            mode == Mode::Lyric
        }
        _ => false,
    }
}

impl Lexer<'_> {
    /// The token at `i`, which starts with none of `% " # $ { } \`.
    pub(crate) fn music(&mut self, i: usize, mode: Mode) -> (Kind, usize) {
        let Some(b) = self.cur.get(i) else {
            return (Kind::Other, i);
        };
        if is_letter(b) {
            return self.word(i, mode);
        }
        if b.is_ascii_digit() {
            return self.number(i, mode);
        }
        let one = i + 1;
        let after_direction = self.last == Some(Kind::Direction);
        let after_pitch = |kinds: &[Kind]| self.last.is_some_and(|last| kinds.contains(&last));
        // Octave marks follow a pitch, also after whitespace and after another run of marks.
        let octave = matches!(mode, Mode::Block | Mode::Note | Mode::Chord)
            && after_pitch(&[Kind::Note, Kind::Octave, Kind::OctaveCheck]);
        // Accidental marks and the octave check follow the pitch and its octave marks.
        let pitch_mark = matches!(mode, Mode::Block | Mode::Note)
            && after_pitch(&[Kind::Note, Kind::Octave, Kind::Accidental]);
        match b {
            b'\'' if octave => (Kind::Octave, self.cur.repeat(i, b'\'')),
            b',' if octave => (Kind::Octave, self.cur.repeat(i, b',')),
            b',' => (Kind::Comma, one),
            b'!' | b'?' if pitch_mark => (Kind::Accidental, one),
            b'!' if mode == Mode::Figure => (Kind::Sign, one),
            b'!' if after_direction => (Kind::Script, one),
            b'=' if pitch_mark => (Kind::OctaveCheck, one),
            b'=' => (Kind::Equals, one),
            b'.' if after_direction => (Kind::Script, one),
            b'.' if mode == Mode::Paper && self.cur.is_digit(one) => {
                (Kind::Number, self.cur.digits(one))
            }
            b'.' => (Kind::Dot, one),
            b'*' => self.scale(i),
            b':' => (Kind::Colon, one),
            b'~' => (Kind::Tie, one),
            b'(' | b')' => (Kind::Slur, one),
            b'[' | b']' => (Kind::Bracket, one),
            b'|' => (Kind::BarCheck, one),
            b'<' => self.angle_open(i, mode),
            // `>>` is read before a script: `c->>` closes a group after a lone direction.
            b'>' if mode != Mode::Figure && self.cur.is(one, b'>') => (Kind::SimClose, i + 2),
            b'>' if after_direction && mode != Mode::Figure => (Kind::Script, one),
            b'>' => (Kind::AngleClose, one),
            b'-' => self.minus(i, mode),
            // `^` removes chord steps; `_` is an empty figure.
            b'^' if mode == Mode::Chord => (Kind::Sign, one),
            b'_' if mode == Mode::Figure => (Kind::Sign, one),
            b'^' | b'_' if after_direction => (Kind::Script, one),
            b'^' | b'_' => (Kind::Direction, one),
            b'+' if after_direction && mode != Mode::Figure => (Kind::Script, one),
            b'+' => (Kind::Sign, one),
            // `/+` adds a bass note to a chord.
            b'/' if mode == Mode::Chord && self.cur.is(one, b'+') => (Kind::Sign, i + 2),
            b'/' => (Kind::Sign, one),
            _ => (Kind::Other, self.cur.char_end(i)),
        }
    }

    fn minus(&mut self, i: usize, mode: Mode) -> (Kind, usize) {
        let one = i + 1;
        match mode {
            // Lowers a chord step; a flat in figures.
            Mode::Chord | Mode::Figure => (Kind::Sign, one),
            _ if self.last == Some(Kind::Direction) => (Kind::Script, one),
            Mode::Paper => {
                let number = self.paper_number(one);
                if number > one {
                    (Kind::Number, number)
                } else {
                    (Kind::Sign, one)
                }
            }
            // Negation, subtraction and the range of `\tempo 4 = 60-70` stand in a value;
            // after a note, rest or bare length the `-` starts an articulation.
            _ => match self.last {
                Some(Kind::Equals | Kind::Sign) => (Kind::Sign, one),
                Some(Kind::Number) if self.operand => (Kind::Sign, one),
                _ => (Kind::Direction, one),
            },
        }
    }

    /// The end of the number at `i` as `\paper`, `\layout` and `\midi` read it:
    /// `digits`, `digits.`, `digits.digits` or `.digits`. `i` itself when none starts there.
    fn paper_number(&mut self, i: usize) -> usize {
        let whole = self.cur.digits(i);
        if !self.cur.is(whole, b'.') {
            return whole;
        }
        let fraction = self.cur.digits(whole + 1);
        if whole == i && fraction == whole + 1 {
            return i;
        }
        fraction
    }

    /// `*` with a glued factor `n` or `n/m` is one scale; any other `*` is an operator.
    pub(crate) fn scale(&mut self, i: usize) -> (Kind, usize) {
        let factor = self.cur.digits(i + 1);
        if factor == i + 1 {
            return (Kind::Sign, i + 1);
        }
        if self.cur.is(factor, b'/') {
            let divisor = self.cur.digits(factor + 1);
            if divisor > factor + 1 {
                return (Kind::Scale, divisor);
            }
        }
        (Kind::Scale, factor)
    }

    /// The number at the digit at `i`.
    pub(crate) fn number(&mut self, i: usize, mode: Mode) -> (Kind, usize) {
        let digits = self.cur.digits(i);
        if self.cur.is(digits, b'/') {
            let divisor = self.cur.digits(digits + 1);
            if divisor > digits + 1 {
                return (Kind::Fraction, divisor);
            }
        }
        if mode == Mode::Paper {
            return (Kind::Number, self.paper_number(i));
        }
        // A real has digits on both sides of the dot, also directly after a note. Chord
        // mode has no reals: the dot separates chord steps there.
        if mode != Mode::Chord && self.cur.is(digits, b'.') && self.cur.is_digit(digits + 1) {
            return (Kind::Number, self.cur.digits(digits + 1));
        }
        // After the bass note of a chord the digits are a chord step.
        if owns_duration(self.last, mode) && !self.bass {
            (Kind::Duration, digits)
        } else {
            (Kind::Number, digits)
        }
    }

    fn word(&mut self, i: usize, mode: Mode) -> (Kind, usize) {
        let end = self.cur.word(i);
        let text = self.cur.slice(i, end);
        let rest = || match text {
            "r" | "R" | "s" => Some(Kind::Rest),
            "q" => Some(Kind::ChordRepeat),
            _ => None,
        };
        let kind = match mode {
            Mode::Paper | Mode::Lyric => Kind::Word,
            Mode::Block if self.names(end) => Kind::Word,
            Mode::Block | Mode::Note | Mode::Chord => rest().unwrap_or({
                if self.language.is_note(text) {
                    Kind::Note
                } else {
                    Kind::Word
                }
            }),
            Mode::Figure => rest().unwrap_or(Kind::Word),
            Mode::Drum => rest().unwrap_or({
                if words::is_drum(text) {
                    Kind::Note
                } else {
                    Kind::Word
                }
            }),
        };
        (kind, end)
    }

    /// Whether the word ending at `end` is the name of an assignment or the head of a
    /// path: a `.` follows directly, or `=` after spaces and tabs.
    fn names(&mut self, end: usize) -> bool {
        if self.cur.is(end, b'.') {
            return true;
        }
        let next = self.cur.blanks(end);
        self.cur.is(next, b'=')
    }
}
