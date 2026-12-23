//! The state the transforms rewrite: the score model of the file as read, plus what the
//! transforms need beside it.
//!
//! There is no second music representation: `ariolos_score::Score` already holds the head,
//! the bar variables by measure and stream, and the tail, and the printer turns it into the
//! strict text. A transform rewrites `Doc::score` in place and records each change in
//! `Doc::report`.

use std::cell::OnceCell;
use std::collections::{BTreeMap, HashMap};
use std::fmt;

use ariolos_musicxml::{interpret_source, Interpreted};
use ariolos_score::{NoteNames, Score};

use crate::report::{Issue, Report};
use crate::LyError;

/// Line numbers by code-point offset (the lexer's and the guard's offsets).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineIndex {
    /// Code-point offset of each line's first character.
    starts: Vec<usize>,
}

impl LineIndex {
    pub fn new(text: &str) -> LineIndex {
        let mut starts = vec![0];
        for (i, c) in text.chars().enumerate() {
            if c == '\n' {
                starts.push(i + 1);
            }
        }
        LineIndex { starts }
    }

    /// The 1-based line of code-point offset `at`.
    pub fn line(&self, at: usize) -> u32 {
        let k = self.starts.partition_point(|&s| s <= at);
        u32::try_from(k.max(1)).unwrap_or(u32::MAX)
    }
}

/// The file being converted.
pub struct Doc<'s> {
    /// The input text, guarded and UTF-8.
    pub source: &'s str,
    /// The model being rewritten. As read it is `parse_export`'s model of `source`: english
    /// pitches, `\relative` / `\fixed` / `\absolute` resolved to absolute pitches, level-1
    /// spellings normalised; `\transpose` is still a `pitch_function` verbatim item followed
    /// by its music.
    pub score: Score,
    /// The note-name language of `source`. Verbatim items keep the source's spelling, so a
    /// transform that reads pitches out of one (`\transpose g af`) reads them in this
    /// language.
    pub names: NoteNames,
    /// JSON pointer of each note, rest, chord and chord note of the model as read -> the
    /// code-point offset of its head token in `source` ([`Doc::line_at`]). Not updated when a
    /// transform moves items.
    pub positions: Vec<(String, usize)>,
    /// The changes made so far.
    pub report: Report,
    /// `--title`: the header title to insert when the file has none (transform `file`).
    pub title: Option<String>,
    /// (stream, label in the source) -> the label of the bar's first use, for every bar when
    /// `unfold` gave the bars new labels; empty when every bar kept its label. Bar numbers in
    /// comments are read by it (transform `comments`).
    pub first_uses: BTreeMap<(String, String), String>,
    /// Section banners (`% ==== CELLO ====`) taken off the first bar of a stream whose bars
    /// the source lists in a section of their own, as (stream, lines): they go above that
    /// stream's assembly (transform `comments`).
    pub stream_banners: Vec<(String, Vec<String>)>,
    /// The streams whose bars the source lists in a section of their own (transform
    /// `comments`: their measure comments are named after them).
    pub sectioned: Vec<String>,
    /// (stream, label in the source) -> how many measures a bar variable of several measures
    /// was cut into (transform `unfold`; `comments` follows a bar range through them).
    pub pieces: BTreeMap<(String, String), usize>,
    /// Instrument names that only the printed `\score` of a printed and a played one wrote
    /// (`guard::rewrite` merged them): LilyPond's MIDI of the original never read them
    /// (transform `parts`: no `ly.midi_equalizer` for them).
    pub print_names: Vec<String>,
    /// Places the transforms made that the source has no definition of (`stream.label` of a
    /// bar cut from music outside bar variables, a new assembly) -> the source line their
    /// music was written on: refusals the checks find there name it.
    pub made_lines: HashMap<String, u32>,
    lines: LineIndex,
    original: OnceCell<Result<Interpreted, ()>>,
}

impl fmt::Debug for Doc<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Doc")
            .field("score", &self.score)
            .field("names", &self.names)
            .field("report", &self.report)
            .field("title", &self.title)
            .finish_non_exhaustive()
    }
}

impl<'s> Doc<'s> {
    pub fn new(
        source: &'s str,
        score: Score,
        names: NoteNames,
        positions: Vec<(String, usize)>,
        title: Option<String>,
    ) -> Doc<'s> {
        Doc {
            source,
            score,
            names,
            positions,
            report: Report::new(),
            title,
            first_uses: BTreeMap::new(),
            stream_banners: Vec::new(),
            sectioned: Vec::new(),
            pieces: BTreeMap::new(),
            print_names: Vec::new(),
            made_lines: HashMap::new(),
            lines: LineIndex::new(source),
            original: OnceCell::new(),
        }
    }

    /// The 1-based line of code-point offset `at` in `source`.
    pub fn line_at(&self, at: usize) -> u32 {
        self.lines.line(at)
    }

    /// The original as our tools interpret it (`interpret_source(source)`), read once on first
    /// use: the score-wide timing (meter map, partials, repeats) a transform cuts bars by.
    /// `Err` is the refusal `unverifiable`: our tools cannot read the original.
    pub fn original(&self) -> Result<&Interpreted, LyError> {
        self.original
            .get_or_init(|| interpret_source(self.source).map_err(|_| ()))
            .as_ref()
            .map_err(|()| Issue::new("unverifiable").into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_one_based_by_code_point() {
        let idx = LineIndex::new("ä\nb\n\nc");
        assert_eq!(idx.line(0), 1);
        assert_eq!(idx.line(1), 1);
        assert_eq!(idx.line(2), 2);
        assert_eq!(idx.line(4), 3);
        assert_eq!(idx.line(5), 4);
        assert_eq!(idx.line(99), 4);
    }
}
