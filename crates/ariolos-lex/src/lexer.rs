//! The lexer's state, its stack of groups and the loop that cuts the source into tokens.

use crate::cursor::Cursor;
use crate::language::Language;
use crate::markup::markup_end;
use crate::scheme::scheme_end;
use crate::token::{Kind, Mode, Start, Token};
use crate::units::{comment_end, string_end};
use crate::words;

/// An open `{` or `<<` and the mode of its content.
struct Frame {
    mode: Mode,
    brace: bool,
    /// The mode announced before a `\with` whose block this group is; it waits again for
    /// its group once this one closes.
    resume: Option<Pending>,
}

/// A mode that a mode word or block word has announced for the next `{` or `<<`.
#[derive(Clone, Copy)]
struct Pending {
    mode: Mode,
    /// `\lyricsto` still waits for the voice it names.
    voice: bool,
    /// One `\sequential` or `\simultaneous` may still come before the group.
    group: bool,
    /// Context modifications may still come before the group: `\with { … }` or
    /// `\with \name`, after `\drums`, `\chords`, `\figures`, `\lyrics` and `\addlyrics`,
    /// which create a context.
    with: bool,
}

/// What makes the next string name a note-name language.
#[derive(Clone, Copy)]
enum Naming {
    /// `\language "name"`.
    Language,
    /// `\include "name.ly"`.
    Include,
}

pub(crate) struct Lexer<'a> {
    pub(crate) cur: Cursor<'a>,
    base: Mode,
    stack: Vec<Frame>,
    braces: usize,
    sims: usize,
    pending: Option<Pending>,
    /// The pending mode that waits while the `\with` after its word is read.
    parked: Option<Pending>,
    /// The second `<` of a `<<` written directly after a figure mode word.
    figure_angle: bool,
    /// The mode of the token being cut, when it is not the mode in force.
    forced: Option<Mode>,
    /// Kind of the last token that is no comment.
    pub(crate) last: Option<Kind>,
    pub(crate) language: Language,
    naming: Option<Naming>,
    /// The last token is a number that stands after `=` or a sign.
    pub(crate) operand: bool,
    /// A `\tempo` in a paper block is being read.
    tempo: bool,
    /// The last token is `/` or `/+` in chord mode.
    slash: bool,
    /// The last tokens are the bass note of a chord and its octave marks.
    pub(crate) bass: bool,
}

/// The tokens of `source` and the number of bytes the lexer looked at.
pub(crate) fn lex(source: &str, start: Start) -> (Vec<Token>, u64) {
    let mut lexer = Lexer {
        cur: Cursor::new(source),
        base: start.mode,
        stack: Vec::new(),
        braces: 0,
        sims: 0,
        pending: None,
        parked: None,
        figure_angle: false,
        forced: None,
        last: None,
        language: start.language,
        naming: None,
        operand: false,
        slash: false,
        tempo: false,
        bass: false,
    };
    let mut tokens = Vec::new();
    // A byte order mark at the start of a file belongs to no token.
    let mut at = if source.starts_with('\u{feff}') { 3 } else { 0 };
    let mut chars = usize::from(at > 0);
    loop {
        let gap = lexer.cur.gap(at);
        chars += gap.end - at;
        let begin = gap.end;
        if begin >= lexer.cur.len() {
            break;
        }
        // LilyPond reads the arguments of `\tempo` in a paper block as in note mode.
        let mode = if lexer.tempo {
            Mode::Note
        } else {
            lexer.mode()
        };
        let (kind, mut end) = lexer.cut(begin, mode);
        if end <= begin {
            end = lexer.cur.char_end(begin);
        }
        let text = lexer.cur.slice(begin, end);
        let length = lexer.cur.chars(begin, end);
        let mode = lexer.note(kind, text, mode);
        tokens.push(Token {
            kind,
            mode,
            text: text.to_string(),
            start: chars,
            end: chars + length,
            byte: begin,
            space: gap.end > at,
            nl: gap.breaks >= 1,
            blank: gap.breaks >= 2,
        });
        chars += length;
        at = end;
    }
    (tokens, lexer.cur.steps())
}

impl Lexer<'_> {
    /// The mode in force.
    fn mode(&self) -> Mode {
        self.stack.last().map_or(self.base, |frame| frame.mode)
    }

    /// Kind and end of the token at `i`.
    fn cut(&mut self, i: usize, mode: Mode) -> (Kind, usize) {
        match self.cur.get(i) {
            Some(b'%') => match comment_end(&mut self.cur, i) {
                (true, end) => (Kind::BlockComment, end),
                (false, end) => (Kind::LineComment, end),
            },
            Some(b'"') => (Kind::String, string_end(&mut self.cur, i)),
            Some(b'#' | b'$') => (Kind::Scheme, scheme_end(&mut self.cur, i)),
            Some(b'{') => (Kind::BraceOpen, i + 1),
            Some(b'}') => (Kind::BraceClose, i + 1),
            Some(b'\\') => self.backslash(i, mode),
            // LilyPond reads figures from the mode word on, so a `<` between the word and
            // its group is a figure bracket whatever the mode around it is.
            Some(b'<') if self.figure_angle || self.figure_pending() => self.angle_open(i, mode),
            _ if mode == Mode::Lyric => self.lyric(i),
            _ => self.music(i, mode),
        }
    }

    /// The token that starts with the backslash at `i`. The rule is the same in every
    /// mode, but for the three pairs that are figure marks and for string numbers.
    fn backslash(&mut self, i: usize, mode: Mode) -> (Kind, usize) {
        let word = self.cur.word(i + 1);
        if word > i + 1 {
            return match self.cur.slice(i + 1, word) {
                "breve" | "longa" | "maxima" => (Kind::Duration, word),
                "markup" | "markuplist" => (Kind::Markup, markup_end(&mut self.cur, word)),
                name if words::defined(name) => (Kind::Command, word),
                _ => (Kind::Reference, self.label_end(word)),
            };
        }
        let figure = mode == Mode::Figure;
        match self.cur.get(i + 1) {
            Some(b'"') => (Kind::Reference, string_end(&mut self.cur, i + 1)),
            Some(b'\\') if figure => (Kind::Sign, i + 2),
            Some(b'\\') => (Kind::VoiceSeparator, i + 2),
            Some(b'(' | b')') => (Kind::Slur, i + 2),
            Some(b'!' | b'+') if figure => (Kind::Sign, i + 2),
            Some(b'<' | b'>' | b'!' | b'=' | b'[' | b']' | b'-' | b'^' | b'~' | b'*' | b'%') => {
                (Kind::Command, i + 2)
            }
            Some(b'0'..=b'9')
                if matches!(mode, Mode::Block | Mode::Note | Mode::Drum | Mode::Figure) =>
            {
                (Kind::StringNumber, self.cur.digits(i + 1))
            }
            _ => (Kind::Other, i + 1),
        }
    }

    /// The end of a reference whose word ends at `word`: one glued `.label` of ASCII
    /// letters and digits belongs to it.
    fn label_end(&mut self, word: usize) -> usize {
        if self.cur.is(word, b'.') {
            let label = self.cur.run(word + 1, |b| b.is_ascii_alphanumeric());
            if label > word + 1 {
                return label;
            }
        }
        word
    }

    /// Records the token just cut and returns the mode it carries.
    fn note(&mut self, kind: Kind, text: &str, mode: Mode) -> Mode {
        if kind.is_comment() {
            return mode;
        }
        let mut carried = self.forced.take().unwrap_or(mode);
        let pending = self.pending.take();
        let parked = self.parked.take();
        match kind {
            Kind::BraceOpen | Kind::SimOpen => {
                // A group without an announced mode starts music at block level and keeps
                // every other mode.
                carried = match pending {
                    Some(pending) => pending.mode,
                    None if mode == Mode::Block => Mode::Note,
                    None => mode,
                };
                let brace = kind == Kind::BraceOpen;
                self.stack.push(Frame {
                    mode: carried,
                    brace,
                    resume: parked,
                });
                *(if brace {
                    &mut self.braces
                } else {
                    &mut self.sims
                }) += 1;
            }
            Kind::BraceClose | Kind::SimClose => {
                if let Some((closed, resume)) = self.close(kind == Kind::BraceClose) {
                    carried = closed;
                    self.pending = resume;
                }
            }
            Kind::Command => {
                if let Some(entered) = Mode::entered_by(text) {
                    if text == "\\with" {
                        self.parked = pending.filter(|p| p.with);
                    }
                    self.pending = Some(Pending {
                        mode: entered,
                        voice: text == "\\lyricsto",
                        group: !entered.is_block(),
                        with: matches!(
                            text,
                            "\\drums" | "\\chords" | "\\figures" | "\\lyrics" | "\\addlyrics"
                        ),
                    });
                } else if matches!(text, "\\sequential" | "\\simultaneous") {
                    self.pending = pending.filter(|p| p.group).map(|p| Pending {
                        voice: false,
                        group: false,
                        with: false,
                        ..p
                    });
                }
            }
            // `\with \name` and `\with #mods` give the modifications by a variable.
            Kind::Reference | Kind::Scheme if parked.is_some() => self.pending = parked,
            // The voice of `\lyricsto`: a string, a word, a variable or a Scheme value.
            Kind::String | Kind::Word | Kind::Reference | Kind::Scheme => {
                self.pending = pending.filter(|p| p.voice).map(|p| Pending {
                    voice: false,
                    with: false,
                    ..p
                });
            }
            _ => {}
        }

        if kind == Kind::String {
            if let Some(naming) = self.naming {
                let name = text.strip_prefix('"').unwrap_or(text);
                let name = name.strip_suffix('"').unwrap_or(name);
                let name = match naming {
                    Naming::Language => Some(name),
                    Naming::Include => name.strip_suffix(".ly"),
                };
                if let Some(language) = name.and_then(Language::named) {
                    self.language = language;
                }
            }
        }
        self.naming = match (kind, text) {
            (Kind::Command, "\\language") => Some(Naming::Language),
            (Kind::Command, "\\include") => Some(Naming::Include),
            _ => None,
        };

        // A metronome mark in a paper block: `\tempo [text] [length = value[-value]]`. The
        // token after the mark is still read as in note mode, unless a range has ended it.
        self.tempo = match kind {
            Kind::Command if text == "\\tempo" => mode == Mode::Paper,
            _ if !self.tempo => false,
            Kind::Number if self.last == Some(Kind::Sign) => false,
            Kind::String
            | Kind::Markup
            | Kind::Scheme
            | Kind::Reference
            | Kind::Number
            | Kind::Duration
            | Kind::Dot
            | Kind::Equals => true,
            Kind::Sign => text == "-",
            _ => false,
        };
        self.operand = kind == Kind::Number && matches!(self.last, Some(Kind::Equals | Kind::Sign));
        self.bass = match kind {
            Kind::Note => self.slash,
            Kind::Octave => self.bass,
            _ => false,
        };
        self.slash = mode == Mode::Chord && kind == Kind::Sign && matches!(text, "/" | "/+");
        self.last = Some(kind);
        carried
    }

    /// Closes the innermost group of the closer's sort, together with the groups opened
    /// inside it that are still open, and returns its mode and the mode it resumes. `None`
    /// without such a group.
    fn close(&mut self, brace: bool) -> Option<(Mode, Option<Pending>)> {
        if (if brace { self.braces } else { self.sims }) == 0 {
            return None;
        }
        while let Some(frame) = self.stack.pop() {
            *(if frame.brace {
                &mut self.braces
            } else {
                &mut self.sims
            }) -= 1;
            if frame.brace == brace {
                return Some((frame.mode, frame.resume));
            }
        }
        None
    }

    /// Whether a figure mode word stands directly before the token being cut.
    fn figure_pending(&self) -> bool {
        self.pending.is_some_and(|p| p.mode == Mode::Figure)
    }

    /// The `<` at `i`: `<<` opens simultaneous music, but not in figure mode, where it is
    /// two figure brackets, and not directly after a figure mode word.
    pub(crate) fn angle_open(&mut self, i: usize, mode: Mode) -> (Kind, usize) {
        let double = self.cur.is(i + 1, b'<');
        if std::mem::take(&mut self.figure_angle) {
            self.forced = Some(Mode::Figure);
        } else if self.figure_pending() {
            self.figure_angle = double;
            self.forced = Some(Mode::Figure);
        } else if double && mode != Mode::Figure {
            return (Kind::SimOpen, i + 2);
        }
        (Kind::AngleOpen, i + 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lexes `unit` repeated up to `size` bytes on a 2 MiB stack and returns the bytes
    /// looked at per byte of input, and the number of tokens.
    fn steps_per_byte(unit: &str, size: usize) -> (f64, usize) {
        let source = unit.repeat(size / unit.len());
        let handle = std::thread::Builder::new()
            .stack_size(2 << 20)
            .spawn(move || {
                let (tokens, steps) = lex(&source, Start::default());
                (steps as f64 / source.len() as f64, tokens.len())
            })
            .expect("thread");
        handle.join().expect("no overflow")
    }

    /// The lexer looks at each byte a bounded number of times, whatever the input holds,
    /// and keeps its groups on the heap: the bytes looked at per byte of input stay under a
    /// fixed bound and do not grow when the input grows fourfold.
    #[test]
    fn the_bytes_looked_at_grow_with_the_length_only() {
        const BOUND: f64 = 16.0;
        let mut most: f64 = 0.0;
        let check = |unit: &str, size: usize, most: &mut f64| {
            let (small, _) = steps_per_byte(unit, size / 4);
            let (large, _) = steps_per_byte(unit, size);
            assert!(large <= BOUND, "{unit:?}: {large} steps per byte");
            assert!(
                large <= small * 1.01 + 0.01,
                "{unit:?}: {small} then {large} steps per byte"
            );
            *most = most.max(large);
        };
        for unit in [
            "{",
            "<<",
            "<",
            "a=",
            "\"a\"=",
            "#(",
            "\\markup {",
            "%{",
            "\\x.",
        ] {
            check(unit, 4 << 20, &mut most);
        }
        for unit in [
            "}",
            ">>",
            "a ",
            "c'",
            "\\markup \\bold ",
            "-",
            "\\",
            "c4*2",
            "1/",
            "a.",
            "\\lyricmode {",
            "% x\n",
            "#{",
            "\\markup % x\n",
            "a  ",
            "é",
            "\\figuremode <<",
            "a \t=",
            "#\\",
            "1.",
            "\\drums \\with { ",
            "\\drums \\with {} ",
            "\\midi { \\tempo 4 = 60-70 ",
            "\\midi { \\tempo 4. = 60 ",
            "# #| ",
            "# ;x\n",
            "#(#;",
        ] {
            check(unit, 1 << 20, &mut most);
        }
        println!("at most {most:.2} bytes looked at per byte of input");
    }

    #[test]
    fn four_million_open_braces_are_four_million_tokens() {
        assert_eq!(steps_per_byte("{", 4 << 20).1, 4 << 20);
    }

    #[test]
    fn closers_pop_each_group_once() {
        let (tokens, _) = lex("{ << { } >> } } >>", Start::default());
        let modes: Vec<Mode> = tokens.iter().map(|t| t.mode).collect();
        assert_eq!(
            modes,
            [
                Mode::Note,
                Mode::Note,
                Mode::Note,
                Mode::Note,
                Mode::Note,
                Mode::Note,
                Mode::Block,
                Mode::Block
            ]
        );
    }
}
