//! Bar slices of a score: where each bar variable `stream.label = { … }` is written, so that
//! a caller can read one bar or write new music over it (`score parse --slices`; `--parts`
//! shares the token helpers).
//!
//! ariolos-score's public parse API carries no definition spans (only head-token offsets), so
//! the spans come from the lexer's top-level tokens (`ariolos-lex`) and are checked against the
//! parsed model: a source is sliceable only when the model's bars and the bar definitions found
//! are the same set, one definition each, every label a bar number.
//!
//! The contract:
//! - A slice is one bar of one stream: the whole definition, from the first byte of its name to
//!   its closing brace (`upper.3 = { c'4 d'4 }`, or `= \drummode { … }`); a trailing comment and
//!   the line end stay outside.
//! - Slices are disjoint and in source order; `bytes` index the source, `chars` the same range in
//!   code points (the lexer's and the parser's offsets).
//! - Writing a slice's own text back over its range gives the source unchanged, and writing other
//!   music over one range changes only that bar of the parsed model.

use std::collections::BTreeMap;
use std::ops::Range;

use ariolos_lex::{Kind, Token};
use ariolos_score::parser::{parse_detailed, Parsed};

/// The highest bar number a slice carries.
pub const MAX_BAR: u64 = 100_000;

/// One bar variable's definition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slice {
    pub stream: String,
    /// The label as written, a bar number (`0` is a pickup).
    pub label: String,
    pub bar: u64,
    pub bytes: Range<usize>,
    pub chars: Range<usize>,
}

/// Why a source has no slices; such a score can only be replaced as a whole.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotSliceable {
    /// The score parser refuses the source.
    Parse,
    /// The model has no bar variables.
    NoBars,
    /// A label is not a bar number.
    Label,
    /// A bar's value is not `{ … }` or `\drummode { … }`, or its braces do not close.
    Shape,
    /// A bar variable is defined twice.
    Duplicate,
    /// The bars found and the model's bars differ.
    Unmatched,
}

impl NotSliceable {
    pub fn code(self) -> &'static str {
        match self {
            Self::Parse => "parse",
            Self::NoBars => "no_bars",
            Self::Label => "label",
            Self::Shape => "shape",
            Self::Duplicate => "duplicate",
            Self::Unmatched => "unmatched",
        }
    }
}

/// The slices of `source`, in source order.
pub fn slices(source: &str) -> Result<Vec<Slice>, NotSliceable> {
    let parsed = parse_detailed(source).map_err(|_| NotSliceable::Parse)?;
    let tokens = ariolos_lex::tokenize(source);
    slices_of(&tokens, &parsed)
}

/// [`slices`] on a parse and the tokens of the same source.
fn slices_of(tokens: &[Token], parsed: &Parsed) -> Result<Vec<Slice>, NotSliceable> {
    let mut expected: BTreeMap<(String, String), bool> = BTreeMap::new();
    for measure in &parsed.score.measures {
        for stream in measure.bars.keys() {
            expected.insert((stream.clone(), measure.label.clone()), false);
        }
    }
    if expected.is_empty() {
        return Err(NotSliceable::NoBars);
    }
    let code: Vec<&Token> = tokens.iter().filter(|t| !t.kind.is_comment()).collect();
    let runs = glued_runs(&code);
    let mut found = Vec::new();
    let mut depth = 0usize;
    for (i, token) in code.iter().enumerate() {
        if opens(token.kind) {
            depth += 1;
        } else if closes(token.kind) {
            depth = depth.saturating_sub(1);
        } else if depth == 0 && token.kind == Kind::Equals && i > 0 {
            let first = name_start(&runs, i - 1);
            let name: String = code[first..i].iter().map(|t| t.text.as_str()).collect();
            let Some((stream, label)) = bar_name(&name) else {
                continue;
            };
            let Some(seen) = expected.get_mut(&(stream.to_owned(), label.to_owned())) else {
                return Err(NotSliceable::Unmatched);
            };
            if std::mem::replace(seen, true) {
                return Err(NotSliceable::Duplicate);
            }
            let end = value_end(&code, i + 1).ok_or(NotSliceable::Shape)?;
            found.push(Slice {
                stream: stream.to_owned(),
                label: label.to_owned(),
                bar: bar_number(label).ok_or(NotSliceable::Label)?,
                bytes: code[first].byte..code[end].byte_end(),
                chars: code[first].start..code[end].end,
            });
        }
    }
    if expected.values().any(|seen| !seen) {
        return Err(NotSliceable::Unmatched);
    }
    Ok(found)
}

/// The most tokens a variable's name is read from: a name is a few glued tokens (`upper` `.`
/// `3`), so a longer glued run is no name, and reading only its end keeps the scans linear.
const MAX_NAME_TOKENS: usize = 16;

/// The first token of the name that ends at `last` (`runs`: [`glued_runs`]): its glued run, at
/// most [`MAX_NAME_TOKENS`] long.
pub fn name_start(runs: &[usize], last: usize) -> usize {
    runs[last].max((last + 1).saturating_sub(MAX_NAME_TOKENS))
}

/// For each token, the first of the tokens glued to it (`upper` `.` `1`), in one pass.
fn glued_runs(code: &[&Token]) -> Vec<usize> {
    let mut runs: Vec<usize> = Vec::with_capacity(code.len());
    for (k, token) in code.iter().enumerate() {
        let run = match runs.last() {
            Some(&first) if !token.space => first,
            _ => k,
        };
        runs.push(run);
    }
    runs
}

/// `stream.label` of a bar variable's name: the stream ASCII letters, the label not empty.
fn bar_name(name: &str) -> Option<(&str, &str)> {
    let (stream, label) = name.split_once('.')?;
    let letters = !stream.is_empty() && stream.bytes().all(|b| b.is_ascii_alphabetic());
    (letters && !label.is_empty() && !label.contains('.')).then_some((stream, label))
}

/// A bar number: decimal digits without a leading zero (but `0`), at most [`MAX_BAR`].
fn bar_number(label: &str) -> Option<u64> {
    let digits = label.bytes().all(|b| b.is_ascii_digit());
    let canonical = label == "0" || !label.starts_with('0');
    (digits && canonical)
        .then(|| label.parse().ok())
        .flatten()
        .filter(|bar| *bar <= MAX_BAR)
}

/// The last token of the value starting at `at`: `{ … }` or `\drummode { … }`.
fn value_end(code: &[&Token], at: usize) -> Option<usize> {
    let open = match code.get(at)? {
        t if t.text == "\\drummode" => at + 1,
        _ => at,
    };
    if code.get(open)?.kind != Kind::BraceOpen {
        return None;
    }
    let mut depth = 0usize;
    for (k, token) in code.iter().enumerate().skip(open) {
        if opens(token.kind) {
            depth += 1;
        } else if closes(token.kind) {
            depth = depth.checked_sub(1)?;
            if depth == 0 {
                return Some(k);
            }
        }
    }
    None
}

/// A group opener, `{` or `<<`. Angle brackets are not counted: they hold no braces, and a
/// stray `>` (`\chordmode { c4-> }`) must not close a bar.
pub fn opens(kind: Kind) -> bool {
    matches!(kind, Kind::BraceOpen | Kind::SimOpen)
}

pub fn closes(kind: Kind) -> bool {
    matches!(kind, Kind::BraceClose | Kind::SimClose)
}

#[cfg(test)]
#[path = "slices/tests.rs"]
pub(crate) mod tests;
