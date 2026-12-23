//! Tokens: their kinds, the input modes and the start state of a fragment.

use crate::language::Language;
use crate::words::{self, Class};

/// The lexical shape of a token.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    /// `%` up to the line break, which is not part of it.
    LineComment,
    /// `%{ … %}`.
    BlockComment,
    /// `"…"`.
    String,
    /// `#` or `$` and one Scheme datum.
    Scheme,
    /// `\markup` or `\markuplist` and one markup expression.
    Markup,
    BraceOpen,
    BraceClose,
    /// `<<`.
    SimOpen,
    /// `>>`.
    SimClose,
    /// `<`: a chord, or a figure group in figure mode.
    AngleOpen,
    AngleClose,
    /// A bare word with no musical reading.
    Word,
    /// A note name of the language in force; in drum mode a percussion name.
    Note,
    /// `r`, `R` or `s`.
    Rest,
    /// `q`.
    ChordRepeat,
    /// A backslash word LilyPond defines, or one of the backslash pairs
    /// `\< \> \! \= \[ \] \- \^ \~ \* \%`.
    Command,
    /// A backslash word LilyPond does not define, with one glued `.label`, or `\"name"`.
    Reference,
    /// A backslash and digits.
    StringNumber,
    /// `\\`.
    VoiceSeparator,
    /// A run of `'` or of `,` after a pitch.
    Octave,
    /// `!` or `?` after a pitch.
    Accidental,
    /// `=` after a pitch; its marks are the `Octave` tokens that follow.
    OctaveCheck,
    /// The digits of a length after a note, rest or chord; `\breve`, `\longa`, `\maxima`.
    Duration,
    /// `.`.
    Dot,
    /// `*n` or `*n/m`.
    Scale,
    /// `:`.
    Colon,
    /// A digit run or a real.
    Number,
    /// `n/m` without spaces.
    Fraction,
    /// A `,` that is no octave mark.
    Comma,
    /// An `=` that is no octave check.
    Equals,
    /// `~`.
    Tie,
    /// `(`, `)`, `\(` or `\)`.
    Slur,
    /// `[` or `]`.
    Bracket,
    /// `|`.
    BarCheck,
    /// `-`, `^` or `_` before an articulation, a fingering or a text.
    Direction,
    /// One of `. > - ^ + ! _` after a direction.
    Script,
    /// A run of lyric text.
    Syllable,
    /// A lyric run that is exactly `--`.
    LyricHyphen,
    /// A lyric run that is exactly `__`.
    LyricExtender,
    /// A lyric run that is exactly `_`: one more note of the melisma on the syllable before.
    LyricMelisma,
    /// An operator of a value, or an alteration in chord and figure mode.
    Sign,
    /// One character that no other kind takes.
    Other,
}

impl Kind {
    /// Every kind, in declaration order.
    pub const ALL: [Kind; 42] = [
        Kind::LineComment,
        Kind::BlockComment,
        Kind::String,
        Kind::Scheme,
        Kind::Markup,
        Kind::BraceOpen,
        Kind::BraceClose,
        Kind::SimOpen,
        Kind::SimClose,
        Kind::AngleOpen,
        Kind::AngleClose,
        Kind::Word,
        Kind::Note,
        Kind::Rest,
        Kind::ChordRepeat,
        Kind::Command,
        Kind::Reference,
        Kind::StringNumber,
        Kind::VoiceSeparator,
        Kind::Octave,
        Kind::Accidental,
        Kind::OctaveCheck,
        Kind::Duration,
        Kind::Dot,
        Kind::Scale,
        Kind::Colon,
        Kind::Number,
        Kind::Fraction,
        Kind::Comma,
        Kind::Equals,
        Kind::Tie,
        Kind::Slur,
        Kind::Bracket,
        Kind::BarCheck,
        Kind::Direction,
        Kind::Script,
        Kind::Syllable,
        Kind::LyricHyphen,
        Kind::LyricExtender,
        Kind::LyricMelisma,
        Kind::Sign,
        Kind::Other,
    ];

    /// A line or block comment.
    pub const fn is_comment(self) -> bool {
        matches!(self, Kind::LineComment | Kind::BlockComment)
    }
}

/// How the text of a group is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Mode {
    /// File level and the blocks `\header`, `\score`, `\book`, `\bookpart`, `\with`,
    /// `\context { }`.
    Block,
    /// Inside `\paper`, `\layout` and `\midi`.
    Paper,
    Note,
    Chord,
    Drum,
    Figure,
    Lyric,
}

impl Mode {
    /// Every mode, in declaration order.
    pub const ALL: [Mode; 7] = [
        Mode::Block,
        Mode::Paper,
        Mode::Note,
        Mode::Chord,
        Mode::Drum,
        Mode::Figure,
        Mode::Lyric,
    ];

    /// The mode that the group after `command` is read in, for a mode word or a block
    /// word written with its backslash. `\context` opens a block only directly before `{`.
    pub fn entered_by(command: &str) -> Option<Mode> {
        Some(match command {
            "\\notemode" => Mode::Note,
            "\\lyricmode" | "\\lyrics" | "\\addlyrics" | "\\lyricsto" => Mode::Lyric,
            "\\chordmode" | "\\chords" => Mode::Chord,
            "\\drummode" | "\\drums" => Mode::Drum,
            "\\figuremode" | "\\figures" => Mode::Figure,
            "\\header" | "\\score" | "\\book" | "\\bookpart" | "\\with" | "\\context" => {
                Mode::Block
            }
            "\\paper" | "\\layout" | "\\midi" => Mode::Paper,
            _ => return None,
        })
    }

    /// `Block` or `Paper`: a group of assignments and settings, not of music.
    pub const fn is_block(self) -> bool {
        matches!(self, Mode::Block | Mode::Paper)
    }
}

/// Where the lexer starts in a fragment of a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Start {
    /// The mode of the text outside every group of the fragment.
    pub mode: Mode,
    /// The note-name language in force at its first character.
    pub language: Language,
}

impl Default for Start {
    /// The start of a file.
    fn default() -> Self {
        Start {
            mode: Mode::Block,
            language: Language::DEFAULT,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub kind: Kind,
    /// The mode the token is read in; `{ } << >>` carry the mode of their group.
    pub mode: Mode,
    /// The source text.
    pub text: String,
    /// Offset of the first character, in code points.
    pub start: usize,
    /// Offset after the last character, in code points.
    pub end: usize,
    /// Byte offset of the first character.
    pub byte: usize,
    /// Whitespace stands before the token.
    pub space: bool,
    /// That whitespace holds a line break.
    pub nl: bool,
    /// It holds two or more line breaks.
    pub blank: bool,
}

impl Token {
    /// Byte offset after the last character.
    pub fn byte_end(&self) -> usize {
        self.byte + self.text.len()
    }

    /// The text without its leading backslash: the word of a `Command` or `Reference`.
    pub fn name(&self) -> &str {
        self.text.strip_prefix('\\').unwrap_or(&self.text)
    }

    /// Whether the token is a word of `class`. `ContextName` is asked of a `Word`, every
    /// other class of a `Command`; any other pairing is false.
    pub fn is(&self, class: Class) -> bool {
        let fits = match class {
            Class::ContextName => self.kind == Kind::Word,
            _ => self.kind == Kind::Command,
        };
        fits && words::is(self.name(), class)
    }
}
