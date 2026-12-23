//! Lexer for LilyPond input.
//!
//! [`tokenize`] cuts a source into [`Token`]s. A byte order mark at the start of the source
//! belongs to no token and is not whitespace; every other character lies in one token or in
//! the whitespace between two, so the tokens and their offsets rebuild the text after that
//! mark. Malformed input gives tokens as well: an unterminated string, comment, Scheme
//! datum or markup reaches the end of the input, and a closer without an opener keeps
//! its kind.
//!
//! A token has a [`Kind`], the lexical shape the language defines, and the [`Mode`] its
//! surroundings are read in. What a word means beyond that is asked of [`words`].

mod classes;
mod cursor;
mod fold;
pub mod guard;
mod language;
mod lexer;
mod lyric;
mod markup;
mod music;
mod scheme;
mod token;
mod ucd;
mod units;
pub mod words;

pub use fold::folded;
pub use language::Language;
pub use token::{Kind, Mode, Start, Token};
pub use words::Class;

/// The tokens of a whole file.
pub fn tokenize(source: &str) -> Vec<Token> {
    tokenize_in(source, Start::default())
}

/// The tokens of a part of a file that is read in `start.mode` with the note names of
/// `start.language`.
pub fn tokenize_in(source: &str, start: Start) -> Vec<Token> {
    lexer::lex(source, start).0
}
