//! Rules that hold for the tokens of any input: which kind a mode can produce, which
//! token a mark has to follow, and which mode a closer carries.

use ariolos_lex::{Kind as K, Mode, Token};

/// Whether a token of this kind and text can carry `mode`.
pub fn fits(token: &Token) -> bool {
    use Mode::{Block as B, Chord as C, Drum as D, Figure as F, Lyric as L, Note as N, Paper as P};
    let text = token.text.as_str();
    let mode = token.mode;
    let within = |modes: &[Mode]| modes.contains(&mode);
    match token.kind {
        K::LineComment
        | K::BlockComment
        | K::String
        | K::Scheme
        | K::Markup
        | K::BraceOpen
        | K::BraceClose
        | K::Reference
        | K::Dot
        | K::Scale
        | K::Number
        | K::Fraction
        | K::Equals
        | K::BarCheck
        | K::Other => true,
        K::SimOpen | K::SimClose | K::VoiceSeparator => mode != F,
        K::AngleOpen | K::AngleClose | K::Word | K::Colon | K::Comma | K::Tie | K::Bracket => {
            mode != L
        }
        K::Note => within(&[B, N, C, D]),
        K::Rest | K::ChordRepeat => within(&[B, N, C, D, F]),
        K::Command => !(text == "\\!" && mode == F),
        K::StringNumber => within(&[B, N, D, F]),
        K::Octave => within(&[B, N, C]),
        K::Accidental | K::OctaveCheck => within(&[B, N]),
        K::Duration => text.starts_with('\\') || mode != P,
        K::Slur => text.starts_with('\\') || mode != L,
        K::Direction => match text {
            "-" => within(&[B, N, D]),
            "^" => within(&[B, P, N, D, F]),
            "_" => within(&[B, P, N, C, D]),
            _ => false,
        },
        K::Script => mode != L && matches!(text, "." | ">" | "-" | "^" | "+" | "!" | "_"),
        K::Syllable | K::LyricHyphen | K::LyricExtender | K::LyricMelisma => mode == L,
        K::Sign => match mode {
            C => matches!(text, "^" | "-" | "+" | "/" | "/+" | "*"),
            F => matches!(
                text,
                "+" | "-" | "!" | "_" | "/" | "\\+" | "\\!" | "\\\\" | "*"
            ),
            B | P | N | D => matches!(text, "+" | "/" | "-" | "*"),
            L => text == "*",
        },
    }
}

/// Asserts that every token fits its mode and that every mark follows a token it can
/// follow, comments set aside.
#[track_caller]
pub fn assert_rules(tokens: &[Token]) {
    let mut last: Option<&Token> = None;
    for token in tokens {
        assert!(fits(token), "{token:?} does not fit its mode");
        let after = |kinds: &[K]| last.is_some_and(|l| kinds.contains(&l.kind));
        let follows = match token.kind {
            K::Octave => after(&[K::Note, K::Octave, K::OctaveCheck]),
            K::Accidental | K::OctaveCheck => after(&[K::Note, K::Octave, K::Accidental]),
            K::Script => after(&[K::Direction]),
            K::Duration if !token.text.starts_with('\\') => after(&[
                K::Note,
                K::Octave,
                K::Accidental,
                K::OctaveCheck,
                K::Rest,
                K::ChordRepeat,
                K::AngleClose,
                K::Syllable,
                K::String,
                K::Markup,
                K::LyricMelisma,
            ]),
            _ => true,
        };
        assert!(follows, "{token:?} after {last:?}");
        if !token.kind.is_comment() {
            last = Some(token);
        }
    }
    assert_closers(tokens);
}

/// Asserts that a `}` or `>>` carries the mode of the group it closes. A closer closes the
/// innermost open group of its sort and every group opened inside that one; without such a
/// group it closes nothing.
#[track_caller]
pub fn assert_closers(tokens: &[Token]) {
    // Each open group: whether it is a brace, and its mode.
    let mut open: Vec<(bool, Mode)> = Vec::new();
    for token in tokens {
        let brace = match token.kind {
            K::BraceOpen | K::SimOpen => {
                open.push((token.kind == K::BraceOpen, token.mode));
                continue;
            }
            K::BraceClose => true,
            K::SimClose => false,
            _ => continue,
        };
        let Some(at) = open.iter().rposition(|&(b, _)| b == brace) else {
            continue;
        };
        assert_eq!(
            token.mode, open[at].1,
            "{token:?} closes a group of another mode"
        );
        open.truncate(at);
    }
}
