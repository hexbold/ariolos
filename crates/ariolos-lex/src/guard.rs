//! The source guard refuses a source that holds embedded Scheme or one of the directives
//! that read an external resource (`\with-url`, `\epsfile`, `\image`, `\verbatim-file`).

use crate::classes;

pub const SCHEME_ERROR: &str = "error: embedded Scheme is not permitted";
pub const DIRECTIVE_ERROR: &str = "error: external-resource directives are not permitted";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Scheme,
    Directive,
}

impl Verdict {
    pub fn message(self) -> &'static str {
        match self {
            Verdict::Scheme => SCHEME_ERROR,
            Verdict::Directive => DIRECTIVE_ERROR,
        }
    }
}

/// The source with comment bodies and string interiors replaced by spaces, by code point:
/// `%{ %}` non-nesting block comments, `%` line comments, `"`
/// strings with backslash escapes; newlines and the delimiters stay. A line comment ends at a
/// line feed or, as in LilyPond 2.26, at a carriage return.
pub fn blank_inert(source: &str) -> Vec<char> {
    let s: Vec<char> = source.chars().collect();
    let mut out = s.clone();
    let n = s.len();
    #[derive(PartialEq)]
    enum St {
        Normal,
        Str,
        Line,
        Block,
    }
    let mut state = St::Normal;
    let mut i = 0;
    while i < n {
        let ch = s[i];
        match state {
            St::Normal => {
                if ch == '"' {
                    state = St::Str;
                } else if ch == '%' {
                    if i + 1 < n && s[i + 1] == '{' {
                        state = St::Block;
                        i += 1;
                    } else {
                        state = St::Line;
                    }
                }
            }
            St::Str => {
                if ch == '\\' && i + 1 < n {
                    out[i] = ' ';
                    out[i + 1] = if s[i + 1] == '\n' { '\n' } else { ' ' };
                    i += 2;
                    continue;
                }
                if ch == '"' {
                    state = St::Normal;
                } else if ch != '\n' {
                    out[i] = ' ';
                }
            }
            St::Line => {
                // LilyPond 2.26 ends a line comment at a carriage return as well.
                if ch == '\n' || ch == '\r' {
                    state = St::Normal;
                } else {
                    out[i] = ' ';
                }
            }
            St::Block => {
                if ch == '%' && i + 1 < n && s[i + 1] == '}' {
                    state = St::Normal;
                    i += 1;
                } else if ch != '\n' {
                    out[i] = ' ';
                }
            }
        }
        i += 1;
    }
    out
}

/// Whitespace: the Unicode `White_Space` characters and U+001C..U+001F.
pub fn is_space(c: char) -> bool {
    classes::is_ws(c)
}

/// A word character: a letter, a number or `_`, by the Unicode 16.0 tables.
pub fn is_word(c: char) -> bool {
    classes::flags(c) & classes::W != 0
}

/// `word` at char index `i` of `blanked`, followed by a word boundary: for the guard's words,
/// which end in a letter, the end of the text or a character that is no word character.
pub fn command_at(blanked: &[char], i: usize, word: &str) -> bool {
    let mut k = i;
    for w in word.chars() {
        if blanked.get(k) != Some(&w) {
            return false;
        }
        k += 1;
    }
    let before = k.checked_sub(1).and_then(|p| blanked.get(p));
    let after = blanked.get(k);
    before.is_some_and(|&c| is_word(c)) != after.is_some_and(|&c| is_word(c))
}

/// Whether the Scheme gateway of a `#` or `$` at `i` follows: after optional whitespace `(`,
/// `` ` ``, `;`, or `#` before `;`, `|` or `!` (the Scheme comments).
fn gateway_after(blanked: &[char], i: usize) -> bool {
    let mut k = i;
    while blanked.get(k).is_some_and(|&c| is_space(c)) {
        k += 1;
    }
    match blanked.get(k) {
        Some('(' | '`' | ';') => true,
        Some('#') => matches!(blanked.get(k + 1), Some(';' | '|' | '!')),
        _ => false,
    }
}

/// Char indexes of the Scheme gateways (`#` or `$` before `(`, `` ` ``, `;`, `#;`, `#|`, `#!`
/// after optional whitespace, and `\scheme`), sorted.
pub fn scheme_gateways(blanked: &[char]) -> Vec<usize> {
    let mut found = Vec::new();
    for (i, &c) in blanked.iter().enumerate() {
        let hit = match c {
            '#' | '$' => gateway_after(blanked, i + 1),
            '\\' => command_at(blanked, i, "\\scheme"),
            _ => false,
        };
        if hit {
            found.push(i);
        }
    }
    found
}

/// Char indexes of the `#` and `$` whose Scheme datum the guard cannot read exactly as
/// LilyPond does, sorted. LilyPond reads `#'%x` as a symbol, so the guard must
/// not take that `%` for a comment and blank the code after it. Readable, after optional ASCII
/// whitespace, are: nothing (the end of the input), a string with no escape but `\\` and `\"`,
/// a token of ASCII letters, digits and `_.:+-*/<>=!?~^&`, `#t`, `#f`, `#true`, `#false`, and a
/// `'` before one of those or before a list of them (nested, ASCII whitespace between). A token
/// must end at the end, ASCII whitespace, `(`, `)` or `"`.
pub fn unreadable_datums(source: &[char], blanked: &[char]) -> Vec<usize> {
    let mut found = Vec::new();
    let mut next = 0;
    for (i, &c) in blanked.iter().enumerate() {
        if i < next || (c != '#' && c != '$') {
            continue;
        }
        next = match datum_end(source, i + 1) {
            Ok(end) => end,
            Err(stop) => {
                found.push(i);
                stop.max(i + 1)
            }
        };
    }
    found
}

fn is_ascii_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r' | '\u{b}' | '\u{c}')
}

fn is_token(c: char) -> bool {
    c.is_ascii_alphanumeric() || "_.:+-*/<>=!?~^&".contains(c)
}

/// `Ok` with the index after the datum from `k` on, else `Err` with where reading stopped.
fn datum_end(s: &[char], mut k: usize) -> Result<usize, usize> {
    while s.get(k).is_some_and(|&c| is_ascii_space(c)) {
        k += 1;
    }
    match s.get(k) {
        None => Ok(k),
        Some('\'') if s.get(k + 1) == Some(&'(') => list_end(s, k + 1),
        Some('\'') => atom_end(s, k + 1),
        Some(_) => atom_end(s, k),
    }
}

/// The list opening at `k`, nested by count rather than by recursion.
fn list_end(s: &[char], mut k: usize) -> Result<usize, usize> {
    let mut depth = 0usize;
    loop {
        match s.get(k) {
            Some('(') => {
                depth += 1;
                k += 1;
            }
            Some(')') => {
                depth -= 1;
                k += 1;
                if depth == 0 {
                    return Ok(k);
                }
            }
            Some(&c) if is_ascii_space(c) => k += 1,
            Some(_) => k = atom_end(s, k)?,
            None => return Err(k),
        }
    }
}

fn atom_end(s: &[char], k: usize) -> Result<usize, usize> {
    if s.get(k) == Some(&'"') {
        return string_end(s, k + 1);
    }
    let start = if s.get(k) == Some(&'#') { k + 1 } else { k };
    let mut end = start;
    while s.get(end).is_some_and(|&c| is_token(c)) {
        end += 1;
    }
    let token: String = s[start..end].iter().collect();
    let readable = match start > k {
        true => matches!(token.as_str(), "t" | "f" | "true" | "false"),
        false => !token.is_empty(),
    };
    match s.get(end) {
        _ if !readable => Err(end),
        None => Ok(end),
        Some(&c) if is_ascii_space(c) || matches!(c, '(' | ')' | '"') => Ok(end),
        Some(_) => Err(end),
    }
}

fn string_end(s: &[char], mut k: usize) -> Result<usize, usize> {
    loop {
        match s.get(k) {
            Some('"') => return Ok(k + 1),
            Some('\\') if matches!(s.get(k + 1), Some('\\' | '"')) => k += 2,
            Some('\\') | None => return Err(k),
            Some(_) => k += 1,
        }
    }
}

const DIRECTIVES: [&str; 4] = ["\\with-url", "\\epsfile", "\\image", "\\verbatim-file"];

/// Char indexes of `\with-url`, `\epsfile`, `\image` and `\verbatim-file`, sorted.
pub fn directive_words(blanked: &[char]) -> Vec<usize> {
    let mut found = Vec::new();
    for (i, &c) in blanked.iter().enumerate() {
        if c == '\\' && DIRECTIVES.iter().any(|w| command_at(blanked, i, w)) {
            found.push(i);
        }
    }
    found
}

fn scheme_in(source: &str, blanked: &[char]) -> bool {
    let chars: Vec<char> = source.chars().collect();
    !scheme_gateways(blanked).is_empty() || !unreadable_datums(&chars, blanked).is_empty()
}

pub fn has_embedded_scheme(source: &str) -> bool {
    scheme_in(source, &blank_inert(source))
}

pub fn has_forbidden_directive(source: &str) -> bool {
    !directive_words(&blank_inert(source)).is_empty()
}

/// The first verdict, Scheme before Directive; `None` when the source is permitted.
pub fn check(source: &str) -> Option<Verdict> {
    let blanked = blank_inert(source);
    if scheme_in(source, &blanked) {
        Some(Verdict::Scheme)
    } else if !directive_words(&blanked).is_empty() {
        Some(Verdict::Directive)
    } else {
        None
    }
}
