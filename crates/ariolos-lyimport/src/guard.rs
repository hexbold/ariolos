//! T0, the guard: refuses what must never be read, before anything else looks at the file.
//!
//! Built on the shared guard (`ariolos_lex::guard`, also the source check of `ariolos compile`),
//! plus the file-level constructs the import cannot place: `\include` (another file's content),
//! `\book` / `\bookpart` and the book output names, and a second `\score` (which one is the
//! piece?).
//!
//! The patterns run on a copy of the source with comment bodies and string interiors blanked,
//! so `E7/G# (V65/V)` in a harmony comment is not Scheme. The blanker only ever blanks text, so
//! a real gateway in code position is never hidden.
//!
//! Before the guard looks, [`rewrite`] replaces the file-level constructs whose meaning is
//! known, on the same lines (code blanked, comments kept where they were), and the import
//! reads that text (the meaning check compares the result with it):
//! - `#(set-global-staff-size n)`, `#(set-default-paper-size "name")` and
//!   `#(set-paper-size "name")` (with `'landscape` or `'portrait`) at top level or in a
//!   `\paper` block go: they size the page (`ly.layout_removed`, detail the function). The
//!   rest of such a block is the transform `layout`'s.
//! - `\include "english.ly"` and LilyPond's other note-name files at top level become
//!   `\language "english"`: each of those files holds only that command (LilyPond 2.26's
//!   `ly/` directory; `ly.include_language`, detail the language).
//! - Part books (`ly.books_dropped`, details the dropped books' output names): two or more
//!   top-level `\book`s, each one `\score` with `\bookOutputName` / `\bookOutputSuffix`, keep
//!   the one whose `\score` refers to every variable each other book's `\score` refers to, and
//!   more. That book must hold nothing else (its `\header` or `\paper` would apply to the
//!   piece), no dropped book may write MIDI or be more than a view of the kept score (music
//!   of references to defined variables in contexts, `\transpose` and print-only commands; no
//!   Scheme call, `\language` or `\include`, whose effects would reach the kept score), and no
//!   `\score` or `\bookpart` may stand outside them; otherwise the file stays as it is and the
//!   guard refuses it.
//! - A score printed and a score played (`ly.scores_merged`, details `articulate` and
//!   `unfoldRepeats` for the functions dropped): two top-level `\score`s, one with `\layout`
//!   (and `\header`) blocks and no `\midi`, one with a `\midi` block only, become the first one
//!   with that `\midi` block, and a top-level `\include "articulate.ly"` goes. Only comments and
//!   that include may stand between the two (a `\language`, a variable assigned again, an
//!   `\include` or Scheme there would make the same tokens other music), and only when the
//!   first note, rest or chord of their music writes its own duration and neither holds a
//!   `\language` (LilyPond's parser carries the last written duration and the note names from
//!   one `\score` into the next, checked with LilyPond 2.26). The played
//!   music must be the printed music token for token, apart from `\articulate` and
//!   `\unfoldRepeats` in it and from what only the printed one has and LilyPond's MIDI does
//!   not read: a staff group (`\new PianoStaff`, `GrandStaff`, `StaffGroup`, `ChoirStaff`)
//!   around a `<< >>`, a `\with` of names, an instrument name, direction and voice-role
//!   commands, `\mergeDifferently…`, `\shift…` and breaks (checked with LilyPond 2.26: the same
//!   MIDI). Our player plays repeats unfolded and never ran `\articulate`, whose note shortening
//!   LilyPond's MIDI of the result no longer has.

use std::collections::{BTreeSet, HashMap};

use ariolos_lex::guard::{
    blank_inert, command_at, directive_words, scheme_gateways, unreadable_datums,
};
use ariolos_lex::{Class, Kind, Mode, Token};

use ariolos_score::NoteNames;

use crate::explain::{late_sharp, sharp_sign};
use crate::ir::LineIndex;
use crate::read::{
    block_brace, block_close, closes, code_tokens, definitions, group_end, is_command,
    is_pitch_mark, is_reference, music_brace, opens, plain_sim, reference_name,
};
use crate::report::{identifier, Issue, Report};

/// Commands only the import refuses, found as whole words (letters and numbers are word
/// characters), with their codes.
const IMPORT_WORDS: &[(&str, &str)] = &[
    ("\\include", "include"),
    ("\\book", "book"),
    ("\\bookpart", "book"),
    ("\\bookOutputName", "book"),
    ("\\bookOutputSuffix", "book"),
];

/// Every refused construct in source order: `scheme` (a Scheme gateway `#(`, `` #` ``, `$(`,
/// `` $` `` with optional whitespace before the bracket, or `\scheme`; also `#` or `$` before a
/// Guile comment, `;`, `#;`, `#|` or `#!`, which Guile skips before it reads the expression
/// after it, and a datum after `#` or `$` the guard cannot read as Guile does),
/// `directive` (an external-resource markup command), `include`, `book`, and `scores` at each
/// `\score` after the first. Lines are 1-based. The first two are the shared guard's
/// (`ariolos_lex::guard`, as for `ariolos compile`).
pub fn issues(source: &str) -> Vec<Issue> {
    let b = blank_inert(source);
    let lines = LineIndex::new(source);
    let mut found: Vec<(usize, &'static str)> = Vec::new();
    let gateways = scheme_gateways(&b);
    let chars: Vec<char> = source.chars().collect();
    for i in unreadable_datums(&chars, &b) {
        if gateways.binary_search(&i).is_err() {
            found.push((i, "scheme"));
        }
    }
    found.extend(gateways.into_iter().map(|i| (i, "scheme")));
    found.extend(directive_words(&b).into_iter().map(|i| (i, "directive")));
    let mut scores = 0;
    for (i, &c) in b.iter().enumerate() {
        if c != '\\' {
            continue;
        }
        for (word, code) in IMPORT_WORDS {
            if command_at(&b, i, word) {
                found.push((i, *code));
            }
        }
        if command_at(&b, i, "\\score") {
            scores += 1;
            if scores > 1 {
                found.push((i, "scores"));
            }
        }
    }
    found.sort_by_key(|&(i, _)| i);
    found
        .into_iter()
        .map(|(i, code)| {
            let issue = Issue::new(code).line(lines.line(i));
            match sharp_after_note(&chars, i) {
                Some(text) if code == "scheme" => issue.detail(text),
                _ => issue,
            }
        })
        .collect()
}

/// The message for a `#` at `i` that stands as a sharp: right after a note name (`c#''4`,
/// `c##4`), or after its octave marks or duration (`c''4#`).
fn sharp_after_note(chars: &[char], i: usize) -> Option<String> {
    let sharp = |c: &&char| **c == '#';
    let before = chars[..i].iter().rev().take_while(sharp).count();
    let after = chars[i..].iter().take_while(sharp).count();
    if after == 0 {
        return None;
    }
    let end = i - before;
    let name_end = end
        - chars[..end]
            .iter()
            .rev()
            .take_while(|c| c.is_ascii_digit() || matches!(c, '\'' | ',' | '.'))
            .count();
    let start = name_end
        - chars[..name_end]
            .iter()
            .rev()
            .take_while(|c| c.is_alphanumeric())
            .count();
    let name: String = chars[start..name_end].iter().collect();
    let note = (1..=4).contains(&name.len())
        && NoteNames::English
            .pitch(&name.to_ascii_lowercase())
            .is_some();
    if !note || start > 0 && matches!(chars[start - 1], '\\' | '.' | '"') {
        return None;
    }
    Some(if name_end < end {
        late_sharp()
    } else {
        sharp_sign(&name, before + after)
    })
}

/// [`issues`] as the stage: `Err` with every refused construct.
pub fn check(source: &str) -> Result<(), Vec<Issue>> {
    let found = issues(source);
    if found.is_empty() {
        Ok(())
    } else {
        Err(found)
    }
}

// ---- file-level rewrites ---------------------------------------------------------------------

/// What [`rewrite`] made of a file: the text the import reads instead of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rewritten {
    /// The input with the rewrites made on its lines.
    pub text: String,
    /// One `ly.*` code with its details per change.
    changes: Vec<(&'static str, Vec<String>)>,
    /// `instrumentName` values only the printed score of a merged pair wrote (unquoted).
    pub print_names: Vec<String>,
}

impl Rewritten {
    /// Adds the changes to `report` (file-level: no bars).
    pub fn report(&self, report: &mut Report) {
        for (code, details) in &self.changes {
            let details: Vec<&str> = details.iter().map(String::as_str).collect();
            report.add_details(code, &[], &details);
        }
    }

    /// The changes as report entries.
    pub fn entries(&self) -> Vec<ariolos_import::ReportEntry> {
        let mut report = Report::new();
        self.report(&mut report);
        report.entries()
    }
}

/// The input with the file-level rewrites of the module documentation, or `None` when none
/// applies. Lines stay: code is blanked or replaced on its line, comments stay in place.
pub fn rewrite(source: &str) -> Option<Rewritten> {
    type Pass = fn(&str, &mut Vec<(&'static str, Vec<String>)>) -> Option<String>;
    const PASSES: [Pass; 3] = [page_settings, language_includes, part_books];
    let mut text: Option<String> = None;
    let mut changes = Vec::new();
    for pass in PASSES {
        if let Some(t) = pass(text.as_deref().unwrap_or(source), &mut changes) {
            text = Some(t);
        }
    }
    let mut print_names = Vec::new();
    if let Some(t) = score_pair(
        text.as_deref().unwrap_or(source),
        &mut changes,
        &mut print_names,
    ) {
        text = Some(t);
    }
    text.map(|text| Rewritten {
        text,
        changes,
        print_names,
    })
}

/// A text and its tokens, for one pass.
struct Lexed {
    chars: Vec<char>,
    /// Code tokens (comments left out).
    code: Vec<Token>,
    /// Whether each character belongs to a comment.
    comment: Vec<bool>,
}

impl Lexed {
    fn new(text: &str) -> Lexed {
        let chars: Vec<char> = text.chars().collect();
        let all = ariolos_lex::tokenize(text);
        let mut comment = vec![false; chars.len()];
        for t in &all {
            if t.kind.is_comment() {
                for c in comment.iter_mut().take(t.end).skip(t.start) {
                    *c = true;
                }
            }
        }
        Lexed {
            chars,
            code: code_tokens(&all),
            comment,
        }
    }

    fn slice(&self, t: &Token) -> String {
        self.chars[t.start..t.end].iter().collect()
    }

    /// `[start, end)` with code blanked: comments and newlines stay.
    fn blanked(&self, start: usize, end: usize) -> String {
        (start..end)
            .map(|i| {
                if self.chars[i] == '\n' || self.comment[i] {
                    self.chars[i]
                } else {
                    ' '
                }
            })
            .collect()
    }

    /// The text with `edits` (`[start, end)` in characters, not overlapping) made.
    fn apply(&self, mut edits: Vec<(usize, usize, String)>) -> String {
        edits.sort_by_key(|e| e.0);
        let mut out = String::with_capacity(self.chars.len());
        let mut at = 0;
        for (start, end, with) in edits {
            out.extend(&self.chars[at..start]);
            out.push_str(&with);
            at = end;
        }
        out.extend(&self.chars[at..]);
        out
    }

    /// The code tokens at top level (index, token), with the end of each group they open.
    fn top_level(&self) -> Vec<(usize, &Token)> {
        let mut out = Vec::new();
        let mut depth = 0usize;
        for (i, t) in self.code.iter().enumerate() {
            if depth == 0 {
                out.push((i, t));
            }
            if opens(t.kind) {
                depth += 1;
            } else if closes(t.kind) {
                depth = depth.saturating_sub(1);
            }
        }
        out
    }
}

/// `#(set-global-staff-size n)` and the paper sizes: the function, when `scheme` is one.
fn page_setting(scheme: &str) -> Option<&'static str> {
    let body = scheme
        .strip_prefix('#')?
        .trim_start()
        .strip_prefix('(')?
        .trim_end()
        .strip_suffix(')')?;
    let words: Vec<&str> = body.split_whitespace().collect();
    let digits = |w: &str| !w.is_empty() && w.bytes().all(|b| b.is_ascii_digit());
    let number = |w: &str| match w.split_once('.') {
        Some((a, b)) => digits(a) && digits(b),
        None => digits(w),
    };
    let paper = |w: &str| {
        w.len() > 2
            && w.starts_with('"')
            && w.ends_with('"')
            && w[1..w.len() - 1].bytes().all(|b| b.is_ascii_alphanumeric())
    };
    let orientation = |w: &str| matches!(w, "'landscape" | "'portrait");
    let function = |f: &str| match f {
        "set-default-paper-size" => Some("set-default-paper-size"),
        "set-paper-size" => Some("set-paper-size"),
        _ => None,
    };
    match words.as_slice() {
        ["set-global-staff-size", n] if number(n) => Some("set-global-staff-size"),
        [f, p] if paper(p) => function(f),
        [f, p, o] if paper(p) && orientation(o) => function(f),
        _ => None,
    }
}

/// Page-size Scheme at top level or in a `\paper` block goes. A `\paper` block left without
/// code goes with it (its comments stay where they were); one that keeps other settings is
/// the transform `layout`'s (it removes a block of page settings and keeps its comments).
fn page_settings(text: &str, changes: &mut Vec<(&'static str, Vec<String>)>) -> Option<String> {
    if !text.contains("set-") {
        return None;
    }
    let lx = Lexed::new(text);
    let code = &lx.code;
    let mut edits = Vec::new();
    let setting = |t: &Token| {
        (t.kind == Kind::Scheme)
            .then(|| page_setting(&lx.slice(t)))
            .flatten()
    };
    for (_, t) in lx.top_level() {
        if let Some(f) = setting(t) {
            edits.push((t.start, t.end, lx.blanked(t.start, t.end)));
            changes.push(("ly.layout_removed", vec![f.to_string()]));
        }
    }
    let mut i = 0;
    while i + 1 < code.len() {
        if !is_command(&code[i], "\\paper") || !block_brace(&code[i + 1]) {
            i += 1;
            continue;
        }
        let Some(end) = group_end(code, i + 1) else {
            break;
        };
        // The block's own items: (token, the page setting it is).
        let mut items: Vec<(&Token, Option<&'static str>)> = Vec::new();
        let mut j = i + 2;
        while j < end - 1 {
            items.push((&code[j], setting(&code[j])));
            j = if opens(code[j].kind) {
                group_end(code, j).unwrap_or(end)
            } else {
                j + 1
            };
        }
        let functions: Vec<&'static str> = items.iter().filter_map(|x| x.1).collect();
        let (from, to) = (code[i].start, code[end - 1].end);
        let blank = match functions.len() {
            0 => Vec::new(),
            n if n == items.len() => vec![(from, to)],
            _ => items
                .iter()
                .filter(|x| x.1.is_some())
                .map(|(t, _)| (t.start, t.end))
                .collect(),
        };
        if !blank.is_empty() {
            edits.extend(blank.into_iter().map(|(a, b)| (a, b, lx.blanked(a, b))));
            for f in functions {
                changes.push(("ly.layout_removed", vec![f.to_string()]));
            }
        }
        i = end;
    }
    (!edits.is_empty()).then(|| lx.apply(edits))
}

/// LilyPond's note-name files (`ly/<name>.ly` holds only `\language "<name>"`).
const LANGUAGE_FILES: &[&str] = &[
    "catalan",
    "deutsch",
    "english",
    "espanol",
    "italiano",
    "nederlands",
    "norsk",
    "portugues",
    "suomi",
    "svenska",
    "vlaams",
];

/// The language a `"<name>.ly"` string includes, when it is a note-name file.
fn language_file(string: &str) -> Option<&'static str> {
    let name = string.strip_prefix('"')?.strip_suffix(".ly\"")?;
    LANGUAGE_FILES.iter().copied().find(|l| *l == name)
}

/// A top-level `\include "<language>.ly"` becomes `\language "<language>"`.
fn language_includes(text: &str, changes: &mut Vec<(&'static str, Vec<String>)>) -> Option<String> {
    if !text.contains("\\include") {
        return None;
    }
    let lx = Lexed::new(text);
    let top = lx.top_level();
    let mut edits = Vec::new();
    for w in top.windows(2) {
        let ((_, inc), (_, file)) = (w[0], w[1]);
        if inc.text != "\\include" || file.kind != Kind::String {
            continue;
        }
        if let Some(lang) = language_file(&lx.slice(file)) {
            edits.push((inc.start, inc.end, "\\language".to_string()));
            edits.push((file.start, file.end, format!("\"{lang}\"")));
            changes.push(("ly.include_language", vec![lang.to_string()]));
        }
    }
    (!edits.is_empty()).then(|| lx.apply(edits))
}

/// One top-level `\book` that holds one `\score`.
struct Book {
    /// Code tokens: `\book` and the token after its `}`.
    start: usize,
    end: usize,
    /// The `\score` keyword and the token after its block.
    score: (usize, usize),
    /// `\bookOutputName` / `\bookOutputSuffix` strings, unquoted.
    names: Vec<String>,
    /// A `\header` or `\paper` block besides the score.
    other: bool,
    /// The variables its `\score` refers to.
    refs: BTreeSet<String>,
    midi: bool,
}

/// Part books: the full-score book stays as its `\score`, the others go.
fn part_books(text: &str, changes: &mut Vec<(&'static str, Vec<String>)>) -> Option<String> {
    if !text.contains("\\book") {
        return None;
    }
    let lx = Lexed::new(text);
    let code = &lx.code;
    if code.iter().any(|t| is_command(t, "\\bookpart")) {
        return None;
    }
    let defs = definitions(code);
    let mut books = Vec::new();
    for (i, t) in lx.top_level() {
        if is_command(t, "\\score") {
            return None;
        }
        if is_command(t, "\\book") {
            books.push(read_book(code, i, &defs)?);
        }
    }
    if books.len() < 2 {
        return None;
    }
    let full = (0..books.len()).find(|&k| {
        books.iter().enumerate().all(|(b, other)| {
            b == k || (books[k].refs.is_superset(&other.refs) && books[k].refs != other.refs)
        })
    })?;
    if books[full].other || books.iter().enumerate().any(|(b, x)| b != full && x.midi) {
        return None;
    }
    // A dropped book must be a view of music the kept score holds, and must do nothing while
    // LilyPond reads it (a Scheme call there can redefine a variable the kept score uses).
    if books
        .iter()
        .enumerate()
        .any(|(b, x)| b != full && !view_only(code, x, &defs))
    {
        return None;
    }
    let mut edits = Vec::new();
    for (b, book) in books.iter().enumerate() {
        let (start, end) = (code[book.start].start, code[book.end - 1].end);
        if b == full {
            // `\book { \bookOutputName "…"` before the score, `}` after it.
            let score = (code[book.score.0].start, code[book.score.1 - 1].end);
            edits.push((start, score.0, lx.blanked(start, score.0)));
            edits.push((score.1, end, lx.blanked(score.1, end)));
        } else {
            edits.push((start, end, lx.blanked(start, end)));
            let names: Vec<String> = book
                .names
                .iter()
                .filter(|n| identifier(n).is_some())
                .cloned()
                .collect();
            changes.push(("ly.books_dropped", names));
        }
    }
    Some(lx.apply(edits))
}

/// The `\book` at code token `i`, when it is one `\score` with output names (and, for a
/// dropped book, `\header` or `\paper`).
fn read_book(code: &[Token], i: usize, defs: &HashMap<String, usize>) -> Option<Book> {
    let open = i + 1;
    if !block_brace(code.get(open)?) {
        return None;
    }
    let end = group_end(code, open)?;
    let mut book = Book {
        start: i,
        end,
        score: (0, 0),
        names: Vec::new(),
        other: false,
        refs: BTreeSet::new(),
        midi: false,
    };
    let mut scores = 0;
    let mut j = open + 1;
    while j < end - 1 {
        let t = &code[j];
        if is_command(t, "\\bookOutputName") || is_command(t, "\\bookOutputSuffix") {
            let name = code.get(j + 1).filter(|s| s.kind == Kind::String)?;
            book.names.push(name.text.trim_matches('"').to_string());
            j += 2;
        } else if is_command(t, "\\score") && block_brace(code.get(j + 1)?) {
            let after = group_end(code, j + 1)?;
            book.score = (j, after);
            for x in &code[j..after] {
                if is_reference(x) && defs.contains_key(&reference_name(x)) {
                    book.refs.insert(reference_name(x));
                }
                book.midi |= is_command(x, "\\midi");
            }
            scores += 1;
            j = after;
        } else if (is_command(t, "\\header") || is_command(t, "\\paper"))
            && block_brace(code.get(j + 1)?)
        {
            book.other = true;
            j = group_end(code, j + 1)?;
        } else {
            return None;
        }
    }
    (scores == 1).then_some(book)
}

/// A Scheme token that only names a value (`#'tag`, `##t`, `#3`, `#"text"`): it runs nothing.
fn plain_scheme(text: &str) -> bool {
    let Some(v) = text.strip_prefix('#') else {
        return false;
    };
    let word = |s: &str| {
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };
    matches!(v, "#t" | "#f")
        || v.strip_prefix('\'').is_some_and(word)
        || (!v.is_empty() && v.bytes().all(|b| b.is_ascii_digit() || b == b'.'))
        || (v.len() >= 2 && v.starts_with('"') && v.ends_with('"') && !v.contains('\\'))
}

/// Music commands a part book may apply to the full score's variables: they change only
/// what the part shows.
fn view_command(name: &str) -> bool {
    print_command(name)
        || matches!(
            name,
            "compressMMRests" | "compressEmptyMeasures" | "keepWithTag" | "removeWithTag"
        )
}

/// A dropped book is a view of the kept score: nothing in it runs Scheme (only plain values),
/// changes the note names or reads a file, and its `\score` music is references to defined
/// variables in contexts (`\new`, `\with`, ids, `<< >>`, `{ }`, `\lyricsto`), `\transpose`
/// and the commands of [`view_command`]. A note, rest, markup, text or bar line of its own
/// would be lost with the book.
fn view_only(code: &[Token], book: &Book, defs: &HashMap<String, usize>) -> bool {
    let runs = code[book.start..book.end].iter().any(|t| {
        (t.kind == Kind::Scheme && !plain_scheme(&t.text))
            || matches!(t.text.as_str(), "\\language" | "\\include")
    });
    if runs {
        return false;
    }
    let (from, to) = (book.score.0 + 2, book.score.1 - 1);
    let mut j = from;
    while j < to {
        let t = &code[j];
        let block = ["\\layout", "\\header", "\\paper", "\\with"]
            .iter()
            .any(|w| is_command(t, w));
        if block && code.get(j + 1).is_some_and(block_brace) {
            match group_end(code, j + 1) {
                Some(e) => j = e,
                None => return false,
            }
            continue;
        }
        if is_command(t, "\\transpose") {
            // two pitches, each with its octave marks
            let mut k = j + 1;
            for _ in 0..2 {
                if code.get(k).is_none_or(|x| !pitch_name(x)) {
                    return false;
                }
                k += 1;
                while code
                    .get(k)
                    .is_some_and(|x| !x.space && x.kind == Kind::Octave)
                {
                    k += 1;
                }
            }
            j = k;
            continue;
        }
        let lyric_word =
            |x: &Token| x.kind == Kind::Command && Mode::entered_by(&x.text) == Some(Mode::Lyric);
        let ok = match t.kind {
            _ if music_brace(t) || plain_sim(t) => true,
            Kind::BraceClose => !t.mode.is_block(),
            Kind::SimClose => plain_mode(t),
            Kind::VoiceSeparator => true,
            Kind::Word => t.is(Class::ContextName),
            _ if is_command(t, "\\new") || is_command(t, "\\context") => true,
            // `\new Staff = "id"`, `\lyricsto "id"`
            Kind::Equals => code.get(j + 1).is_some_and(|x| x.kind == Kind::String),
            Kind::String => j > 0 && (code[j - 1].kind == Kind::Equals || lyric_word(&code[j - 1])),
            _ if lyric_word(t) => t.text == "\\lyricsto" || t.text == "\\addlyrics",
            Kind::Reference => defs.contains_key(&reference_name(t)),
            Kind::Command => view_command(t.name()),
            Kind::Scheme => j > 0 && code[j - 1].text.ends_with("WithTag"),
            _ => false,
        };
        if !ok {
            return false;
        }
        j += 1;
    }
    true
}

/// The note name of a pitch outside drum music.
fn pitch_name(t: &Token) -> bool {
    t.kind == Kind::Note && t.mode != Mode::Drum
}

/// A `>>` of note music (see [`plain_sim`]).
fn plain_mode(t: &Token) -> bool {
    !matches!(t.mode, Mode::Drum | Mode::Chord | Mode::Lyric)
}

/// Group contexts LilyPond's MIDI does not read (no performer of their own).
const PRINT_GROUPS: &[&str] = &["PianoStaff", "GrandStaff", "StaffGroup", "ChoirStaff"];

/// Commands that change only the print, never LilyPond's MIDI: directions, voice roles,
/// collision settings, breaks.
fn print_command(name: &str) -> bool {
    let sides = ["Up", "Down", "Neutral"];
    let grobs = [
        "stem",
        "slur",
        "tie",
        "dynamic",
        "phrasingSlur",
        "tuplet",
        "textSpanner",
        "dots",
        "arpeggio",
    ];
    grobs.iter().any(|g| {
        name.strip_prefix(g)
            .is_some_and(|rest| sides.contains(&rest))
    }) || name.starts_with("mergeDifferently")
        || matches!(
            name,
            "shiftOn"
                | "shiftOnn"
                | "shiftOnnn"
                | "shiftOff"
                | "voiceOne"
                | "voiceTwo"
                | "voiceThree"
                | "voiceFour"
                | "oneVoice"
                | "break"
                | "noBreak"
                | "pageBreak"
                | "noPageBreak"
        )
}

/// How many tokens at the start of `a` only the printed score has (see the module
/// documentation), or `None`.
fn print_only(a: &[Token]) -> Option<usize> {
    let names = |toks: &[Token]| -> Option<usize> {
        // `instrumentName = "…"`, `shortInstrumentName = "…"`
        let [p, eq, v, ..] = toks else { return None };
        let named = matches!(p.text.as_str(), "instrumentName" | "shortInstrumentName");
        (named && eq.kind == Kind::Equals && v.kind == Kind::String).then_some(3)
    };
    let with = |toks: &[Token]| -> Option<usize> {
        if !is_command(toks.first()?, "\\with") || !block_brace(toks.get(1)?) {
            return None;
        }
        let mut k = 2;
        while !block_close(toks.get(k)?) {
            k += names(&toks[k..])?;
        }
        Some(k + 1)
    };
    let first = a.first()?;
    if first.kind == Kind::Command && print_command(first.name()) {
        return Some(1);
    }
    if is_command(first, "\\with") {
        return with(a);
    }
    if is_command(first, "\\new") && PRINT_GROUPS.contains(&a.get(1)?.text.as_str()) {
        let mut k = 2;
        if a.get(k)?.kind == Kind::Equals {
            k += 2;
        }
        if is_command(a.get(k)?, "\\with") {
            k += with(&a[k..])?;
        }
        return plain_sim(a.get(k)?).then_some(k);
    }
    names(a)
}

/// Whether the played music `b` is the printed music `a` (see the module documentation):
/// `Some((articulate, unfoldRepeats, names))`, the functions `b` had and the instrument
/// names only `a` wrote (unquoted).
fn same_music(a: &[Token], b: &[Token]) -> Option<(bool, bool, Vec<String>)> {
    let (mut i, mut j) = (0, 0);
    let (mut articulate, mut unfold) = (false, false);
    let mut names = Vec::new();
    loop {
        match b.get(j).map(|t| t.text.as_str()) {
            Some("\\articulate") => {
                articulate = true;
                j += 1;
                continue;
            }
            Some("\\unfoldRepeats") => {
                unfold = true;
                j += 1;
                continue;
            }
            _ => {}
        }
        match (a.get(i), b.get(j)) {
            (None, None) => return Some((articulate, unfold, names)),
            (Some(x), Some(y)) if x.kind == y.kind && x.text == y.text => {
                i += 1;
                j += 1;
            }
            _ => {
                let n = print_only(&a[i..])?;
                for w in a[i..i + n].windows(3) {
                    if w[0].text == "instrumentName" && w[1].kind == Kind::Equals {
                        names.push(w[2].text.trim_matches('"').to_string());
                    }
                }
                i += n;
            }
        }
    }
}

/// Whether the first note, rest, spacer, chord, `q`, drum, figure or syllable of `music` writes
/// its own duration (or there is none): then LilyPond reads `music` alike whatever duration the
/// parser carries in. Pitches that are arguments (`\key c`, `\transpose c d`, `\relative c'`,
/// `\fixed c'`) are no events; a duration of a function (`\partial 4`, `\tempo 4 = 60`, `\skip
/// 4`) sets no default, so the next event still needs its own.
fn own_first_duration(music: &[Token]) -> bool {
    let marks = |k: &mut usize| {
        while music.get(*k).is_some_and(is_pitch_mark) {
            *k += 1;
        }
    };
    let mut i = 0;
    while i < music.len() {
        let t = &music[i];
        let pitches = if t.kind == Kind::Command {
            pitch_arguments(t.name())
        } else {
            0
        };
        if pitches > 0 {
            i += 1;
            for _ in 0..pitches {
                if music.get(i).is_some_and(pitch_name) {
                    i += 1;
                    marks(&mut i);
                }
            }
            continue;
        }
        let event = match t.kind {
            Kind::Note | Kind::Rest | Kind::ChordRepeat | Kind::LyricMelisma => true,
            Kind::Syllable => !lyric_argument(music, i),
            _ => false,
        };
        let mut after = if event {
            i + 1
        } else if t.kind == Kind::AngleOpen {
            // a chord, a drum chord or a figure group
            match group_end(music, i) {
                Some(e) => e,
                None => return false,
            }
        } else {
            i += 1;
            continue;
        };
        marks(&mut after);
        return music.get(after).is_some_and(|d| d.kind == Kind::Duration);
    }
    true
}

/// How many pitches the music function `name` takes before its other arguments: the
/// functions of LilyPond 2.26.0 whose signature holds `ly:pitch?` arguments (`\relative`'s
/// and `\autoChange`'s is optional).
fn pitch_arguments(name: &str) -> usize {
    match name {
        "transpose" | "modalTranspose" | "modalInversion" | "inversion" => 2,
        "relative"
        | "fixed"
        | "key"
        | "transposition"
        | "octaveCheck"
        | "resetRelativeOctave"
        | "autoChange" => 1,
        _ => 0,
    }
}

/// Whether the lyric word at `music[i]` is the argument of a command and no syllable: the
/// property after `\set`, `\unset`, `\override`, `\revert` or `\tweak`, a value after `=`, the
/// context after `\new` or `\context`, the type after `\repeat`.
fn lyric_argument(music: &[Token], i: usize) -> bool {
    let Some(before) = i.checked_sub(1).map(|k| &music[k]) else {
        return false;
    };
    before.kind == Kind::Equals
        || (before.kind == Kind::Command
            && matches!(
                before.name(),
                "set" | "unset" | "override" | "revert" | "tweak" | "new" | "context" | "repeat"
            ))
}

/// A top-level `\score`: its keyword, the token after its block, its music tokens and its
/// blocks (keyword kind, first token, token after).
struct ScoreBlock {
    start: usize,
    end: usize,
    music: (usize, usize),
    blocks: Vec<(String, usize, usize)>,
}

fn read_score(code: &[Token], i: usize) -> Option<ScoreBlock> {
    if !block_brace(code.get(i + 1)?) {
        return None;
    }
    let end = group_end(code, i + 1)?;
    let mut blocks = Vec::new();
    let mut music: Option<(usize, usize)> = None;
    let mut j = i + 2;
    while j < end - 1 {
        let t = &code[j];
        let block = ["\\layout", "\\midi", "\\header"]
            .iter()
            .any(|w| is_command(t, w))
            && code.get(j + 1).is_some_and(block_brace);
        if block {
            let after = group_end(code, j + 1)?;
            blocks.push((t.text.clone(), j, after));
            j = after;
            continue;
        }
        music = match music {
            None => Some((j, j + 1)),
            // The music is one stretch of tokens.
            Some((s, e)) if e == j => Some((s, j + 1)),
            Some(_) => return None,
        };
        if opens(t.kind) {
            let after = group_end(code, j)?;
            music = music.map(|(s, _)| (s, after));
            j = after;
        } else {
            j += 1;
        }
    }
    Some(ScoreBlock {
        start: i,
        end,
        music: music?,
        blocks,
    })
}

/// A printed and a played `\score` of the same music become one.
fn score_pair(
    text: &str,
    changes: &mut Vec<(&'static str, Vec<String>)>,
    print_names: &mut Vec<String>,
) -> Option<String> {
    let lx = Lexed::new(text);
    let code = &lx.code;
    let top = lx.top_level();
    if top.iter().any(|(_, t)| is_command(t, "\\book")) {
        return None;
    }
    let scores: Vec<ScoreBlock> = top
        .iter()
        .filter(|(_, t)| is_command(t, "\\score"))
        .map(|(i, _)| read_score(code, *i))
        .collect::<Option<_>>()?;
    let [x, y] = scores.as_slice() else {
        return None;
    };
    let printed = |s: &ScoreBlock| {
        s.blocks
            .iter()
            .all(|b| matches!(b.0.as_str(), "\\layout" | "\\header"))
    };
    let played = |s: &ScoreBlock| s.blocks.len() == 1 && s.blocks[0].0 == "\\midi";
    let (a, b) = match (printed(x) && played(y), played(x) && printed(y)) {
        (true, _) => (x, y),
        (_, true) => (y, x),
        _ => return None,
    };
    // The same tokens mean the same music only when nothing between the two scores changes
    // how LilyPond reads them (a `\language`, a variable assigned again, an `\include`,
    // Scheme): only comments and `\include "articulate.ly"` may stand there.
    let between = &code[x.end..y.start];
    let mut k = 0;
    while k < between.len() {
        let articulate = between[k].text == "\\include"
            && between
                .get(k + 1)
                .is_some_and(|f| f.text == "\"articulate.ly\"");
        if !articulate {
            return None;
        }
        k += 2;
    }
    // LilyPond's parser carries the last written duration from one `\score` into the next, so
    // the same tokens read alike only when their first event writes its own duration; and a
    // `\language` in the first score would change how the second one's note names read.
    for s in [x, y] {
        let music = &code[s.music.0..s.music.1];
        if !own_first_duration(music) || music.iter().any(|t| t.text == "\\language") {
            return None;
        }
    }
    let (articulate, unfold, names) =
        same_music(&code[a.music.0..a.music.1], &code[b.music.0..b.music.1])?;
    *print_names = names;
    // The `\midi` block, on one line, after the printed score's last token.
    let (_, from, to) = b.blocks[0].clone();
    let mut midi = String::new();
    for (k, t) in code[from..to].iter().enumerate() {
        if k > 0 && t.space {
            midi.push(' ');
        }
        midi.push_str(&lx.slice(t));
    }
    let last = code[a.end - 2].end;
    let mut edits = vec![(last, last, format!(" {midi}"))];
    let (start, end) = (code[b.start].start, code[b.end - 1].end);
    edits.push((start, end, lx.blanked(start, end)));
    for w in top.windows(2) {
        let ((_, inc), (_, file)) = (w[0], w[1]);
        if inc.text == "\\include" && file.text == "\"articulate.ly\"" {
            edits.push((inc.start, inc.end, lx.blanked(inc.start, inc.end)));
            edits.push((file.start, file.end, lx.blanked(file.start, file.end)));
        }
    }
    let mut details = Vec::new();
    if articulate {
        details.push("articulate".to_string());
    }
    if unfold {
        details.push("unfoldRepeats".to_string());
    }
    changes.push(("ly.scores_merged", details));
    Some(lx.apply(edits))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn codes(src: &str) -> Vec<(String, Option<u32>)> {
        issues(src).into_iter().map(|i| (i.code, i.line)).collect()
    }

    #[test]
    fn gateways_outside_comments_and_strings_are_refused() {
        assert_eq!(codes("a = #(display 1)"), [("scheme".into(), Some(1))]);
        assert_eq!(codes("\n\na = # \n (x)"), [("scheme".into(), Some(3))]);
        assert_eq!(codes("a = $`(x)"), [("scheme".into(), Some(1))]);
        assert_eq!(codes("\\scheme"), [("scheme".into(), Some(1))]);
        // inert: harmony comments, block comments, strings, safe Scheme literals
        assert!(
            codes("% E7/G# (V65/V)\n%{ #(x) %}\nt = \"#(x)\"\nx = ##f y = #'(1) z = #red")
                .is_empty()
        );
        assert!(codes("\\schemey \\images").is_empty());
        // a carriage return ends a line comment, as for LilyPond 2.26
        assert_eq!(codes("% c\r#(foo)\n"), [("scheme".into(), Some(1))]);
        assert_eq!(
            codes("% x\r\\with-url \"u\"\n"),
            [("directive".into(), Some(1))]
        );
        assert_eq!(codes("% c\r\n#(foo)\n"), [("scheme".into(), Some(2))]);
    }

    #[test]
    fn whitespace_and_word_characters_are_unicode_classes() {
        // `\s` includes U+001C..U+001F, `\w` is letters and numbers only
        assert_eq!(codes("#\u{1c}(x)"), [("scheme".into(), Some(1))]);
        assert_eq!(codes("$\u{85}`x"), [("scheme".into(), Some(1))]);
        assert_eq!(codes("\\image\u{345}"), [("directive".into(), Some(1))]);
        assert_eq!(codes("\\book\u{24b6}"), [("book".into(), Some(1))]);
        assert!(codes("\\image\u{e9} \\include\u{b2}").is_empty());
        // U+200B is no `\s`, but Guile may read it into the datum
        assert_eq!(codes("#\u{200b}(x)"), [("scheme".into(), Some(1))]);
    }

    #[test]
    fn a_guile_comment_after_the_gateway_is_one() {
        // LilyPond 2.26 runs each of these: Guile skips the comment and evaluates the `(…)`
        let finger = "mel.1 = { c'1\\finger #\n; x\n(begin (display \"P\\n\") 3) }\n";
        assert_eq!(codes(finger), [("scheme".into(), Some(1))]);
        let line = "\\version \"2.26.0\"\n# ;note\n(display \"P\\n\")\n";
        assert_eq!(codes(line), [("scheme".into(), Some(2))]);
        let datum = "\\version \"2.26.0\"\n# #;x (display \"P\\n\")\n{ c'1 }\n";
        // both `#`: the first before `#;`, the second before `;`
        assert_eq!(
            codes(datum),
            [("scheme".into(), Some(2)), ("scheme".into(), Some(2))]
        );
        assert_eq!(
            codes("x = { c'1\\finger # #;x (display 1) }")[0],
            ("scheme".into(), Some(1))
        );
        assert_eq!(
            codes("x = $ #| c |# (display 1)")[0],
            ("scheme".into(), Some(1))
        );
        assert_eq!(
            codes("x = #\n#! c !#\n(display 1)")[0],
            ("scheme".into(), Some(1))
        );
        assert_eq!(codes("x = $;c\n`(1)")[0], ("scheme".into(), Some(1)));
        // still inert: literals, `##t`, a `;` in a comment or string
        assert!(codes("x = ##t y = #'a z = #\"; x\" % # ;\n").is_empty());
    }

    #[test]
    fn file_constructs_are_refused_by_code() {
        assert_eq!(
            codes("\\include \"x.ly\"\n\\book { \\score { } }\n\\score { }"),
            [
                ("include".into(), Some(1)),
                ("book".into(), Some(2)),
                ("scores".into(), Some(3)),
            ]
        );
        assert_eq!(
            codes("\\markup \\with-url"),
            [("directive".into(), Some(1))]
        );
        assert_eq!(codes("\\bookpart {}"), [("book".into(), Some(1))]);
        assert!(codes("\\score { } % \\score").is_empty());
    }

    /// The rewritten text, or `None`.
    fn rewritten(src: &str) -> Option<String> {
        rewrite(src).map(|r| r.text)
    }

    #[test]
    fn page_settings_are_the_known_forms_only() {
        for ok in [
            "#(set-global-staff-size 20)",
            "#(set-global-staff-size 17.5)",
            "# ( set-global-staff-size  20 )",
            "#(set-default-paper-size \"a4\")",
            "#(set-default-paper-size \"letter\" 'landscape)",
            "#(set-paper-size \"a5\" 'portrait)",
        ] {
            assert!(page_setting(ok).is_some(), "{ok}");
        }
        for no in [
            "#(set-global-staff-size (* 2 10))",
            "#(set-global-staff-size x)",
            "#(set-global-staff-size 20 1)",
            "#(set-default-paper-size \"a4\" (quote landscape))",
            "#(set-default-paper-size \"a 4\")",
            "#(set-paper-size \"a4\" 'sideways)",
            "#(layout-set-staff-size 20)",
            "#(display 1)",
        ] {
            assert!(page_setting(no).is_none(), "{no}");
        }
    }

    #[test]
    fn page_settings_go_on_their_lines() {
        let src = "#(set-global-staff-size 18) % size\n\\paper {\n  #(set-paper-size \"a4\")\n  % paper\n}\nx = 1\n";
        let r = rewrite(src).unwrap();
        assert_eq!(r.text.lines().count(), src.lines().count());
        assert!(issues(&r.text).is_empty(), "{}", r.text);
        // the `\paper` block holds nothing else: it goes, its comment stays
        assert!(!r.text.contains("\\paper"), "{}", r.text);
        assert!(r.text.contains("% size") && r.text.contains("% paper"));
        let details: Vec<String> = r.entries().into_iter().flat_map(|e| e.details).collect();
        assert_eq!(details, ["set-global-staff-size", "set-paper-size"]);
        // with other settings: only the function goes ...
        let other = "\\paper {\n  #(set-paper-size \"a4\")\n  indent = 0\n}\n";
        let text = rewritten(other).unwrap();
        assert!(text.contains("\\paper {") && text.contains("indent = 0") && !text.contains('#'));
        // ... also beside a comment, which stays (the transform `layout` keeps a removed
        // block's comments); inside music or `\layout` it stays
        let commented = "\\paper {\n  #(set-paper-size \"a4\")\n  indent = 0 % flush\n}\n";
        let text = rewritten(commented).unwrap();
        assert!(
            text.contains("indent = 0 % flush") && !text.contains('#'),
            "{text}"
        );
        assert!(rewritten("\\layout { #(set-global-staff-size 18) }\n").is_none());
        assert!(rewritten("x = { #(set-global-staff-size 18) c'1 }\n").is_none());
        // in a comment or string it was never code
        assert!(
            rewritten("% #(set-global-staff-size 18)\nt = \"#(set-global-staff-size 18)\"\n")
                .is_none()
        );
    }

    #[test]
    fn note_name_includes_become_language() {
        let src = "\\version \"2.24.0\"\n\\include \"deutsch.ly\" % names\n";
        let r = rewrite(src).unwrap();
        assert_eq!(
            r.text,
            "\\version \"2.24.0\"\n\\language \"deutsch\" % names\n"
        );
        assert_eq!(r.entries()[0].details, ["deutsch"]);
        for no in [
            "\\include \"arabic.ly\"\n",
            "\\include \"english.ily\"\n",
            "\\include \"lib/english.ly\"\n",
            "x = { \\include \"english.ly\" }\n",
        ] {
            assert!(rewritten(no).is_none(), "{no}");
        }
    }

    fn pair(printed: &str, played: &str) -> String {
        format!("m = {{ c'1 }}\n\\score {{ {printed} \\layout {{ }} }}\n\\score {{ {played} \\midi {{ }} }}\n")
    }

    #[test]
    fn a_printed_and_a_played_score_merge_only_when_they_are_the_same_music() {
        let same = [
            ("\\new Staff \\m", "\\new Staff \\m"),
            ("\\new Staff \\m", "\\articulate \\unfoldRepeats \\new Staff \\m"),
            (
                "\\new PianoStaff = \"p\" \\with { instrumentName = \"P\" } << \\new Staff \\m >>",
                "<< \\new Staff \\m >>",
            ),
            (
                "\\new Staff \\with { instrumentName = \"V\" midiInstrument = \"violin\" } { \\voiceOne \\stemUp \\m }",
                "\\new Staff \\with { midiInstrument = \"violin\" } { \\m }",
            ),
        ];
        for (a, b) in same {
            let r = rewrite(&pair(a, b)).unwrap_or_else(|| panic!("{a} / {b}"));
            assert_eq!(r.text.matches("\\score").count(), 1, "{}", r.text);
            assert!(r.text.contains("\\layout { } \\midi { }"), "{}", r.text);
            assert!(issues(&r.text).is_empty());
        }
        let differ = [
            // what the played score has more of plays
            (
                "\\new Staff \\m",
                "\\new Staff \\with { midiInstrument = \"violin\" } \\m",
            ),
            // a tempo, other music, a group without `<< >>`
            ("\\new Staff { \\tempo 4 = 60 \\m }", "\\new Staff { \\m }"),
            ("\\new Staff { \\m \\m }", "\\new Staff { \\m }"),
            ("\\new PianoStaff \\new Staff \\m", "\\new Staff \\m"),
            // only the played score may drop the functions
            ("\\articulate \\new Staff \\m", "\\new Staff \\m"),
            (
                "\\new Staff \\with { instrumentName = #\"V\" } \\m",
                "\\new Staff \\m",
            ),
        ];
        for (a, b) in differ {
            assert!(rewritten(&pair(a, b)).is_none(), "{a} / {b}");
        }
        // both blocks in one score, a second played one, three scores
        let both =
            "m = { c'1 }\n\\score { \\m \\layout { } \\midi { } }\n\\score { \\m \\midi { } }\n";
        assert!(rewritten(both).is_none());
        let three = format!("{}\\score {{ \\m \\layout {{ }} }}\n", pair("\\m", "\\m"));
        assert!(rewritten(&three).is_none());
    }

    #[test]
    fn scores_merge_only_when_the_carried_duration_cannot_change_them() {
        // LilyPond 2.26 reads the second score's `c'` with the duration the first one ended on
        for music in [
            "\\new Staff { c' d'2 }",
            "\\new Staff { \\key g \\major g' a'2 }",
            "\\new Staff { \\partial 4 c' d'2 }",
            "\\new Staff { \\tempo 4 = 60 <c' e'> d'2 }",
            "\\new Staff { \\skip 4 c' }",
            "\\new Staff { \\language \"deutsch\" c'4 h'4 }",
        ] {
            assert!(rewritten(&pair(music, music)).is_none(), "{music}");
        }
        for music in [
            "\\new Staff { c'4 d' }",
            "\\new Staff { \\key g \\major \\transpose c d { g'4 a' } }",
            "\\new Staff { \\partial 4 c'4 d'2 }",
            "\\new Staff { <c' e'>4 q }",
            "\\new Staff { \\relative c' { c4 d } }",
        ] {
            assert!(rewritten(&pair(music, music)).is_some(), "{music}");
        }
    }

    #[test]
    fn the_played_score_leaves_its_comments_and_the_articulate_include_goes() {
        let src = "m = { c'1 }\n\\score {\n  \\m\n  \\layout { } % print\n}\n\\include \"articulate.ly\"\n\\score {\n  \\articulate \\m % played\n  \\midi {\n    \\context { \\Score midiChannelMapping = #'instrument }\n  }\n}\n";
        let r = rewrite(src).unwrap();
        assert_eq!(r.text.lines().count(), src.lines().count());
        assert!(r.text.contains("\\layout { } \\midi { \\context { \\Score midiChannelMapping = #'instrument } } % print"), "{}", r.text);
        assert!(!r.text.contains("articulate"), "{}", r.text);
        assert!(r.text.contains("% played"));
        assert_eq!(r.entries()[0].code, "ly.scores_merged");
        assert_eq!(r.entries()[0].details, ["articulate"]);
    }

    fn books(full: &str, parts: &[&str]) -> String {
        let mut s = "a = { c'1 }\nb = { e'1 }\n".to_string();
        s.push_str(&format!("\\book {{ {full} }}\n"));
        for p in parts {
            s.push_str(&format!("\\book {{ {p} }}\n"));
        }
        s
    }

    #[test]
    fn the_full_score_book_stays() {
        let full = "\\bookOutputName \"Full\" \\score { << \\new Staff \\a \\new Staff \\b >> \\layout { } \\midi { } }";
        let parts = [
            "\\bookOutputSuffix \"part-a\" \\header { piece = \"A\" } \\score { \\new Staff \\a \\layout { } }",
            "\\paper { indent = 0 } \\score { \\new Staff \\b }",
        ];
        let r = rewrite(&books(full, &parts)).unwrap();
        assert_eq!(r.text.matches("\\score").count(), 1);
        assert!(
            !r.text.contains("\\book") && !r.text.contains("Full"),
            "{}",
            r.text
        );
        assert!(r.text.contains("\\new Staff \\a \\new Staff \\b"));
        assert!(issues(&r.text).is_empty(), "{}", r.text);
        let e = r.entries();
        assert_eq!((e[0].code.as_str(), e[0].count), ("ly.books_dropped", 2));
        assert_eq!(e[0].details, ["part-a"]);
        // the full score need not come first
        assert!(rewrite(&books(parts[0], &[full, parts[1]])).is_some());
        // no book shows more than every other one
        let same = "\\score { << \\new Staff \\b \\new Staff \\a >> \\layout { } }";
        assert!(rewritten(&books(full, &[same])).is_none());
        // one book; a played part; settings on the full book; a part outside a book
        assert!(rewritten(&books(full, &[])).is_none());
        let played = "\\score { \\new Staff \\a \\midi { } }";
        assert!(rewritten(&books(full, &[played])).is_none());
        let header = format!("\\header {{ title = \"T\" }} {full}");
        assert!(rewritten(&books(&header, &[parts[0]])).is_none());
        let outside = format!(
            "{}\\score {{ \\new Staff \\a }}\n",
            books(full, &[parts[0]])
        );
        assert!(rewritten(&outside).is_none());
        // a book of two scores, a `\markup` in a book
        let two = format!("{full} \\score {{ \\new Staff \\a }}");
        assert!(rewritten(&books(&two, &[parts[0]])).is_none());
        assert!(rewritten(&books(
            full,
            &["\\markup { x } \\score { \\new Staff \\a }"]
        ))
        .is_none());
    }
}
