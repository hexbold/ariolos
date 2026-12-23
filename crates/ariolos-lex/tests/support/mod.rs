//! Shared helpers of the lexer tests.
#![allow(dead_code)]

pub mod rules;

use ariolos_lex::{tokenize, tokenize_in, Kind, Language, Mode, Start, Token};

/// Kind and text of each token.
pub fn pairs(tokens: &[Token]) -> Vec<(Kind, &str)> {
    tokens.iter().map(|t| (t.kind, t.text.as_str())).collect()
}

/// The tokens of `source` read as a fragment in `mode`, with the default note names.
pub fn in_mode(source: &str, mode: Mode) -> Vec<Token> {
    tokenize_in(
        source,
        Start {
            mode,
            language: Language::DEFAULT,
        },
    )
}

/// Asserts kind and text of every token of `source` read as a whole file.
#[track_caller]
pub fn file(source: &str, expected: &[(Kind, &str)]) {
    assert_eq!(pairs(&tokenize(source)), expected, "{source:?}");
}

/// Asserts kind and text of every token of `source` read as a fragment in `mode`.
#[track_caller]
pub fn fragment(mode: Mode, source: &str, expected: &[(Kind, &str)]) {
    assert_eq!(
        pairs(&in_mode(source, mode)),
        expected,
        "{mode:?} {source:?}"
    );
}

/// Asserts the kinds of the tokens of `source` read as a fragment in `mode`.
#[track_caller]
pub fn kinds(mode: Mode, source: &str, expected: &[Kind]) {
    let found: Vec<Kind> = in_mode(source, mode).iter().map(|t| t.kind).collect();
    assert_eq!(found, expected, "{mode:?} {source:?}");
}

/// Checks that tokens and the whitespace between them rebuild `source` and that every
/// offset and flag agrees with that whitespace.
#[track_caller]
pub fn assert_total(source: &str, tokens: &[Token]) {
    let rest = source.strip_prefix('\u{feff}').unwrap_or(source);
    let mut byte = source.len() - rest.len();
    let mut chars = source[..byte].chars().count();
    for token in tokens {
        assert!(!token.text.is_empty(), "empty token at byte {byte}");
        assert!(
            token.byte >= byte,
            "token at {} overlaps its predecessor",
            token.byte
        );
        let gap = &source[byte..token.byte];
        assert!(
            gap.chars()
                .all(|c| matches!(c, ' ' | '\t' | '\n' | '\r' | '\u{c}')),
            "gap {gap:?} before byte {} is not whitespace",
            token.byte
        );
        let breaks = gap
            .replace("\r\n", "\n")
            .chars()
            .filter(|c| matches!(c, '\n' | '\r'))
            .count();
        assert_eq!(token.space, !gap.is_empty(), "space at byte {}", token.byte);
        assert_eq!(token.nl, breaks >= 1, "nl at byte {}", token.byte);
        assert_eq!(token.blank, breaks >= 2, "blank at byte {}", token.byte);
        chars += gap.chars().count();
        assert_eq!(token.start, chars, "start at byte {}", token.byte);
        assert_eq!(
            &source[token.byte..token.byte_end()],
            token.text,
            "text at byte {}",
            token.byte
        );
        chars += token.text.chars().count();
        assert_eq!(token.end, chars, "end at byte {}", token.byte);
        byte = token.byte_end();
    }
    let tail = &source[byte..];
    assert!(
        tail.chars()
            .all(|c| matches!(c, ' ' | '\t' | '\n' | '\r' | '\u{c}')),
        "tail {tail:?} is not whitespace"
    );
}
