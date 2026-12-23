//! T1, read: the guarded text to the model the transforms rewrite ([`Doc`]).
//!
//! `parse_export` reads what LilyPond reads beyond the editor's subset, and each of its
//! readings is a change the report names:
//! - note names in `deutsch` or `nederlands` (also a file without `\language`) become english
//!   (`ly.language`, detail the language);
//! - `\relative`, `\fixed` and `\absolute` music becomes absolute pitches (`ly.absolute`,
//!   detail the command);
//! - the level-1 spellings the model normalises: missing durations (`ly.duration`), `q`
//!   (`ly.chord_repeat`), second spellings such as `\times` (`ly.spelling`) and a post-event
//!   written apart from its note, moved onto the event LilyPond engraves it on: the next note
//!   or chord, also the first one inside `{ }`, a grace group or a tuplet, and after the end of
//!   such music the event after it (`ly.late_post`);
//! - a file without `\score` whose music is one top-level music expression is LilyPond's
//!   implicit score: the expression goes into a `\score` (`ly.score_wrapped`).
//!
//! Variables used inside octave entry (checked with LilyPond 2.26): LilyPond copies a
//! variable's music into the `\relative` or `\fixed` music that uses it and reads its notes
//! there, unless they stand in an octave entry of their own (`\relative`, `\fixed`,
//! `\absolute`), which keeps its pitches and leaves the outer reference pitch as it was. The
//! parser reads a variable where it is defined, so a reference is kept only when both readings
//! agree: the variable holds no pitches (`\global` with `\key` and `\time`, a markup, a lyric
//! variable) or all of its music is one octave entry. [`expand_references`], which runs
//! before `read`, writes the other references out as LilyPond reads them
//! (`ly.relative_expanded`).
//!
//! Refused here: a post-event written on `\caesura` or `\breathe` (`music.breath_post`:
//! LilyPond puts `\caesura ^\fermata` on the caesura, the model has no place for it), a
//! top-level variable LilyPond's lexer does not read as a name, a note name of
//! the `\language` in force, `r`, `R`, `s`, `q` or a keyword (`name.keyword`: LilyPond does not
//! compile such a file), a parser refusal (`unsupported:<category>`), octave entry whose music is not
//! one `{ }`, `<< >>`, reference, `\new` context or `\repeat`, or that holds a `\transpose` or a reference this stage
//! cannot read as LilyPond does (`relative.reference`), a text-only bar (`text_only`, except a
//! `\drummode` bar with voices, which the engraver reads from the export parse and the strict
//! check judges), a post-event written apart from its note that LilyPond engraves on no note
//! (at the end of a variable, a `\score` or a part of `<< >>`) or that stands next to music the
//! parser cannot place it in (`<< >>`, `\repeat`, `\new`, a reference: `music.unattached`), and
//! a file without `\score` that is not one music expression (`no_score`).

use std::collections::{HashMap, HashSet};

use ariolos_lex::{Kind, Mode, Token};
use ariolos_score::model::{Bar, Item, LyricsKeyword, ScoreEntry, ScoreItems, Top};
use ariolos_score::{parse_export, NoteNames, Score};

use crate::ir::{Doc, LineIndex};
use crate::report::{identifier, Issue, Report};
use crate::{LyError, Options, MAX_INPUT_BYTES};

/// The language's `\language` name.
pub fn language_name(names: NoteNames) -> &'static str {
    match names {
        NoteNames::English => "english",
        NoteNames::Nederlands => "nederlands",
        NoteNames::Deutsch => "deutsch",
    }
}

/// The report code of a parser finding the printed model no longer has, if it is one.
fn finding_code(rule: &str) -> Option<&'static str> {
    match rule {
        "L1.duration" => Some("ly.duration"),
        "L1.q" => Some("ly.chord_repeat"),
        "L1.syntax" => Some("ly.spelling"),
        "L1.late_post" => Some("ly.late_post"),
        // A comment between a command and its argument, moved before the command.
        "L1.comment_moved" => Some("ly.comments_moved"),
        // `L1.absolute` is a `\transpose` (transform `pitch`); `L3.text_only` and
        // `L1.unresolved` are refused below.
        _ => None,
    }
}

/// Reads `source` (already guarded).
pub fn read<'s>(source: &'s str, opts: &Options) -> Result<Doc<'s>, LyError> {
    let mut report = Report::new();
    let scan = Scan::new(source);
    scan.count(&mut report);
    let mut shape = scan.name_issues();
    shape.extend(scan.shape_issues());
    shape.extend(scan.breath_posts());
    if !shape.is_empty() {
        shape.sort_by_key(|i| i.line);
        return Err(shape.into());
    }
    let ex = match parse_export(source) {
        Ok(ex) => ex,
        // Without the model the references cannot be told apart.
        Err(_) if !scan.refs.is_empty() => return Err(scan.ref_issues(|_| true).into()),
        Err(u) => return Err(Issue::new(&format!("unsupported:{}", u.category().code())).into()),
    };
    let uses = Uses::new(&ex.parsed.score, &scan);
    let refs = scan.ref_issues(|name| uses.of(name) != Use::Neutral);
    if !refs.is_empty() {
        return Err(refs.into());
    }
    let mut score = ex.parsed.score;
    let mut refused = Vec::new();
    let lines = LineIndex::new(source);
    let mut text_bars = ex
        .text_bars
        .iter()
        .enumerate()
        .map(|(k, c)| (c.measure, c.stream.as_str(), k))
        .collect::<Vec<_>>();
    text_bars.sort_unstable();
    for (m, stream, k) in text_bars {
        let meas = &score.measures[m];
        let drums = matches!(meas.bars.get(stream), Some(Bar::TextOnly(b)) if b.lily.trim_start().starts_with("\\drummode"));
        if drums {
            continue;
        }
        let mut issue = Issue::new("text_only").at(&format!("{stream}.{}", meas.label));
        // The line of the bar's first event, when it has one (`/text/{k}/...` pointers).
        let prefix = format!("/text/{k}/");
        if let Some((_, at)) = ex
            .parsed
            .positions
            .iter()
            .find(|(p, _)| p.starts_with(&prefix))
        {
            issue = issue.line(lines.line(*at));
        }
        refused.push(issue);
    }
    let has_score = score
        .head
        .iter()
        .chain(&score.tail)
        .any(|t| matches!(t, Top::Score(_)));
    if !has_score {
        if wrap_implicit_score(&mut score) {
            report.add("ly.score_wrapped", None, None);
        } else {
            refused.push(Issue::new("no_score"));
        }
    }
    // A standalone post-event LilyPond engraves on no note (at the end of the music) or on one
    // the parser cannot tell (next to `<< >>`, `\repeat`, `\new` or a reference): the model
    // dropped it or guessed, so the meaning would change. One refusal per variable or section.
    let mut unattached: Vec<Issue> = Vec::new();
    for f in ex
        .parsed
        .findings
        .iter()
        .filter(|f| f.rule == "L1.unattached_post")
    {
        let place = if f.location == "score" {
            "\\score"
        } else {
            f.location.as_str()
        };
        let issue = Issue::new("music.unattached").at(place);
        if !unattached.contains(&issue) {
            unattached.push(issue);
        }
    }
    // `q` or a bare duration with nothing before it in its own definition or `\score`: what
    // LilyPond repeats there depends on the music played before it, so the parser kept it as
    // text. One refusal per variable or section, named by what it repeats.
    for f in ex
        .parsed
        .findings
        .iter()
        .filter(|f| f.rule == "L1.unresolved")
    {
        let code = if f.detail == "q" {
            "L1.q"
        } else {
            "L1.duration"
        };
        let place = if f.location == "score" {
            "\\score"
        } else {
            f.location.as_str()
        };
        let issue = Issue::new(code).at(place);
        if !unattached.contains(&issue) {
            unattached.push(issue);
        }
    }
    crate::transforms::visit::fill_lines(source, &mut unattached);
    refused.extend(unattached);
    if !refused.is_empty() {
        return Err(refused.into());
    }
    if ex.names != NoteNames::English {
        report.add("ly.language", None, Some(language_name(ex.names)));
    }
    for f in &ex.parsed.findings {
        let Some(code) = finding_code(f.rule) else {
            continue;
        };
        let bar = f.location.split_once('.').map(|(_, label)| label);
        let bar = bar.filter(|l| !l.is_empty() && l.bytes().all(|b| b.is_ascii_digit()));
        report.add(code, bar, Some(&f.location));
    }
    let mut doc = Doc::new(
        source,
        score,
        ex.names,
        ex.parsed.positions,
        opts.title.clone(),
    );
    doc.report = report;
    Ok(doc)
}

// ---- the implicit score -------------------------------------------------------------------------

/// LilyPond engraves a top-level music expression as a score of its own. A file without
/// `\score` whose top-level expressions are one music expression (a `\transpose` before it
/// and `\addlyrics` after it included) gets that `\score`, where the expression stood; `false` when the file has no such
/// expression or more than one (LilyPond would make several scores), or other top-level
/// items such as markup.
fn wrap_implicit_score(score: &mut Score) -> bool {
    let place = |list: &[Top]| -> Option<Vec<usize>> {
        let at: Vec<usize> = (0..list.len())
            .filter(|&i| matches!(list[i], Top::Expr(_)))
            .collect();
        (!at.is_empty()).then_some(at)
    };
    let (head, tail) = (place(&score.head), place(&score.tail));
    let (in_head, at) = match (head, tail) {
        (Some(at), None) => (true, at),
        (None, Some(at)) => (false, at),
        _ => return false,
    };
    let list = if in_head { &score.head } else { &score.tail };
    let consecutive = at.windows(2).all(|w| w[1] == w[0] + 1);
    let exprs: Vec<&Item> = at
        .iter()
        .filter_map(|&i| match &list[i] {
            Top::Expr(e) => Some(&e.value),
            _ => None,
        })
        .collect();
    // `\transpose c d` before the music, `\addlyrics { … }` after it: one expression.
    let lyrics = exprs
        .iter()
        .rev()
        .take_while(|x| matches!(x, Item::Lyrics(l) if l.keyword == Some(LyricsKeyword::Addlyrics)))
        .count();
    let Some((music, before)) = exprs[..exprs.len() - lyrics].split_last() else {
        return false;
    };
    let functions = before
        .iter()
        .all(|x| matches!(x, Item::Verbatim(v) if v.kind == "pitch_function"));
    if !consecutive || !functions || !is_music(score, music, 0) {
        return false;
    }
    let items: Vec<ScoreEntry> = exprs.into_iter().cloned().map(ScoreEntry::Item).collect();
    let list = if in_head {
        &mut score.head
    } else {
        &mut score.tail
    };
    let first = at[0];
    list.drain(first + 1..=at[at.len() - 1]);
    list[first] = Top::Score(ScoreItems { items });
    true
}

/// Music LilyPond would engrave as a score: a group, a context, a repeat, an event, or a
/// variable holding one of them.
fn is_music(score: &Score, it: &Item, depth: usize) -> bool {
    match it {
        Item::Seq(_)
        | Item::Sim(_)
        | Item::Context(_)
        | Item::Repeat(_)
        | Item::Mode(_)
        | Item::Note(_)
        | Item::Chord(_)
        | Item::Rest(_)
        | Item::Mrest(_)
        | Item::Skip(_)
        | Item::Tuplet(_)
        | Item::Grace(_)
        | Item::AfterGrace(_) => true,
        Item::Ref(r) if depth < MAX_DEPTH => score
            .head
            .iter()
            .chain(&score.tail)
            .find_map(|t| match t {
                Top::Assign(a) if a.name == r.name => Some(&a.value),
                _ => None,
            })
            .is_some_and(|v| is_music(score, v, depth + 1)),
        _ => false,
    }
}

// ---- octave entry -------------------------------------------------------------------------------

/// Deepest chain of variables followed (LilyPond needs a variable defined before its use, so
/// a real chain is short).
const MAX_DEPTH: usize = 32;

/// The octave entry a token's music is read in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Entry {
    Absolute,
    /// `\relative` or `\fixed`: the written octaves depend on where the music stands.
    Placed,
}

/// One `\relative`, `\fixed` or `\absolute`.
struct Block {
    /// Its command token.
    command: usize,
    entry: Entry,
    /// Its music, `[from, to)` in code tokens; `None` when that is not one `{ }`, `<< >>`,
    /// reference, context or repeat.
    music: Option<(usize, usize)>,
}

/// The octave entries of a file and the variable references read in `\relative` or `\fixed`.
struct Scan<'s> {
    source: &'s str,
    /// The code tokens (comments left out).
    toks: Vec<Token>,
    /// Every token, comments included (for copying text).
    all: Vec<Token>,
    blocks: Vec<Block>,
    /// Per code token: the innermost block whose music holds it.
    owner: Vec<Option<usize>>,
    /// References read in `\relative` or `\fixed`: code token and variable name.
    refs: Vec<(usize, String)>,
    /// Top-level definitions: variable name -> the code token its value starts at.
    defs: HashMap<String, usize>,
    /// Variables defined more than once at top level: LilyPond reads the definition in force
    /// at each use, this stage only the first.
    redefined: HashSet<String>,
    /// Per code token: the `\language` in force there (LilyPond's default `nederlands` before
    /// the first one).
    language: Vec<String>,
    lines: LineIndex,
}

/// The code tokens (comments left out).
pub(crate) fn code_tokens(all: &[Token]) -> Vec<Token> {
    all.iter()
        .filter(|t| !t.kind.is_comment())
        .cloned()
        .collect()
}

fn is_octave_command(t: &Token) -> bool {
    matches!(t.text.as_str(), "\\relative" | "\\fixed" | "\\absolute")
}

/// A variable reference: `\name`, `\name.label` or `\"name"`.
pub(crate) fn is_reference(t: &Token) -> bool {
    t.kind == Kind::Reference
}

/// The variable a reference token names.
pub(crate) fn reference_name(t: &Token) -> String {
    let name = t.name();
    match name.strip_prefix('"') {
        Some(quoted) => quoted.trim_end_matches('"').to_string(),
        None => name.to_string(),
    }
}

/// The backslash word `name` (written with its backslash).
pub(crate) fn is_command(t: &Token, name: &str) -> bool {
    t.kind == Kind::Command && t.text == name
}

/// `{` of music, not of a block (`\score`, `\header`, `\paper`, `\with` …).
pub(crate) fn music_brace(t: &Token) -> bool {
    t.kind == Kind::BraceOpen && !t.mode.is_block()
}

/// `{` of a block.
pub(crate) fn block_brace(t: &Token) -> bool {
    t.kind == Kind::BraceOpen && t.mode.is_block()
}

/// `}` of a block.
pub(crate) fn block_close(t: &Token) -> bool {
    t.kind == Kind::BraceClose && t.mode.is_block()
}

/// `<<` of note music; drum, chord and lyric music have their own.
pub(crate) fn plain_sim(t: &Token) -> bool {
    t.kind == Kind::SimOpen && !matches!(t.mode, Mode::Drum | Mode::Chord | Mode::Lyric)
}

/// `<` of a chord or drum chord (in figure music it opens a figure group).
pub(crate) fn chord_open(t: &Token) -> bool {
    t.kind == Kind::AngleOpen && t.mode != Mode::Figure
}

/// The glued marks between a note name and its length: octave marks, `!`, `?`, an octave
/// check.
pub(crate) fn is_pitch_mark(t: &Token) -> bool {
    !t.space && matches!(t.kind, Kind::Octave | Kind::OctaveCheck | Kind::Accidental)
}

/// A part of a bar label after the dot of `stream.label`: a word or digits.
pub(crate) fn is_label_part(t: &Token) -> bool {
    matches!(
        t.kind,
        Kind::Word | Kind::Number | Kind::Note | Kind::Rest | Kind::ChordRepeat
    )
}

/// `{`, `<<` and `<`: the openers of a group.
pub(crate) fn opens(k: Kind) -> bool {
    matches!(k, Kind::BraceOpen | Kind::SimOpen | Kind::AngleOpen)
}

pub(crate) fn closes(k: Kind) -> bool {
    matches!(k, Kind::BraceClose | Kind::SimClose | Kind::AngleClose)
}

/// The token after the group opened at `i`.
pub(crate) fn group_end(toks: &[Token], i: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (k, t) in toks.iter().enumerate().skip(i) {
        if opens(t.kind) {
            depth += 1;
        } else if closes(t.kind) {
            depth = depth.checked_sub(1)?;
            if depth == 0 {
                return Some(k + 1);
            }
        }
    }
    None
}

/// The token after the pitch argument of the octave command at `i` (optional for
/// `\relative`, none for `\absolute`), with the marks glued to it.
fn after_pitch(toks: &[Token], i: usize) -> usize {
    let mut j = i + 1;
    if toks[i].text == "\\absolute" {
        return j;
    }
    if toks
        .get(j)
        .is_some_and(|a| matches!(a.kind, Kind::Note | Kind::Word))
    {
        j += 1;
        while toks.get(j).is_some_and(|a| {
            !a.space
                && match a.kind {
                    Kind::Octave | Kind::OctaveCheck | Kind::Note | Kind::Word | Kind::Number => {
                        true
                    }
                    Kind::Accidental => a.text == "!",
                    _ => false,
                }
        }) {
            j += 1;
        }
    }
    j
}

/// The end of the music expression starting at code token `i`, for the shapes a variable's
/// value is copied in: a group, a reference, octave entry, `\new` or `\context` with an id
/// and `\with`, a mode, `\repeat` with endings. `None` for anything else.
fn expr_end(toks: &[Token], i: usize, depth: usize) -> Option<usize> {
    let t = toks.get(i)?;
    if depth > MAX_DEPTH {
        return None;
    }
    if music_brace(t) || plain_sim(t) {
        return group_end(toks, i);
    }
    if is_reference(t) {
        return Some(i + 1);
    }
    if is_command(t, "\\new") || is_command(t, "\\context") {
        let mut j = i + 2;
        if toks.get(j).is_some_and(|x| x.kind == Kind::Equals) {
            j += 2;
        }
        if toks.get(j).is_some_and(|x| is_command(x, "\\with")) {
            j = group_end(toks, j + 1)?;
        }
        return expr_end(toks, j, depth + 1);
    }
    if t.kind == Kind::Command
        && matches!(
            Mode::entered_by(&t.text),
            Some(Mode::Drum | Mode::Lyric | Mode::Chord | Mode::Note)
        )
    {
        return expr_end(toks, i + 1, depth + 1);
    }
    if is_command(t, "\\repeat") {
        let mut j = i + 2;
        if toks.get(j).is_some_and(|x| x.kind == Kind::Number) {
            j += 1;
        }
        let mut end = expr_end(toks, j, depth + 1)?;
        if toks.get(end).is_some_and(|x| x.text == "\\alternative") {
            end = group_end(toks, end + 1)?;
        }
        return Some(end);
    }
    if is_octave_command(t) {
        return expr_end(toks, after_pitch(toks, i), depth + 1);
    }
    None
}

impl<'s> Scan<'s> {
    fn new(source: &'s str) -> Scan<'s> {
        let all = ariolos_lex::tokenize(source);
        let toks = code_tokens(&all);
        let mut blocks = Vec::new();
        let mut owner = vec![None; toks.len()];
        for (i, t) in toks.iter().enumerate() {
            if !is_octave_command(t) {
                continue;
            }
            let j = after_pitch(&toks, i);
            let music = match toks.get(j) {
                Some(m) if music_brace(m) || plain_sim(m) => group_end(&toks, j).map(|e| (j, e)),
                Some(m) if is_reference(m) => Some((j, j + 1)),
                // `\relative c' \new Voice = "v" { … }`, `\relative \repeat volta 2 { … }`:
                // LilyPond's octave entry reads the music inside as it reads a group.
                Some(m)
                    if ["\\new", "\\context", "\\repeat"]
                        .iter()
                        .any(|c| is_command(m, c)) =>
                {
                    expr_end(&toks, j, 0).map(|e| (j, e))
                }
                _ => None,
            };
            let entry = if t.text == "\\absolute" {
                Entry::Absolute
            } else {
                Entry::Placed
            };
            // Blocks come in order of their commands, so an inner one overwrites its outer one.
            if let Some((from, to)) = music {
                for o in &mut owner[from..to] {
                    *o = Some(blocks.len());
                }
            }
            blocks.push(Block {
                command: i,
                entry,
                music,
            });
        }
        let mut refs = Vec::new();
        for (k, t) in toks.iter().enumerate() {
            let placed = owner[k].is_some_and(|b| blocks[b].entry == Entry::Placed);
            if placed && is_reference(t) {
                refs.push((k, reference_name(t)));
            }
        }
        let defs = definitions(&toks);
        let mut seen = HashSet::new();
        let redefined = top_definitions(&toks)
            .into_iter()
            .filter(|(name, _)| !seen.insert(name.clone()))
            .map(|(name, _)| name)
            .collect();
        let mut language = Vec::with_capacity(toks.len());
        let mut current = "nederlands".to_string();
        for (k, t) in toks.iter().enumerate() {
            language.push(current.clone());
            if t.text == "\\language" {
                if let Some(name) = toks.get(k + 1).filter(|x| x.kind == Kind::String) {
                    current = name.text.trim_matches('"').to_string();
                }
            }
        }
        Scan {
            source,
            toks,
            all,
            blocks,
            owner,
            refs,
            defs,
            redefined,
            language,
            lines: LineIndex::new(source),
        }
    }

    /// `ly.absolute` for every octave command.
    fn count(&self, report: &mut Report) {
        for b in &self.blocks {
            report.add("ly.absolute", None, Some(&self.toks[b.command].text));
        }
    }

    /// Octave entry whose music is not one of the shapes [`Block::music`] reads, or holds a
    /// `\transpose`
    /// (`relative.reference`, at the command's line).
    fn shape_issues(&self) -> Vec<Issue> {
        let mut transposed = vec![false; self.blocks.len()];
        for (t, o) in self.toks.iter().zip(&self.owner) {
            if let Some(b) = o {
                transposed[*b] |= t.text == "\\transpose" && self.blocks[*b].entry == Entry::Placed;
            }
        }
        let mut out = Vec::new();
        for (b, transposed) in self.blocks.iter().zip(transposed) {
            if b.music.is_none() || transposed {
                let line = self.lines.line(self.toks[b.command].start);
                out.push(Issue::new("relative.reference").line(line));
            }
        }
        out
    }

    /// `name.keyword` at every top-level definition LilyPond does not read as one: a name its
    /// lexer reads as a note name in the `\language` in force there (`a`, `es`, `cis`), a rest,
    /// spacer or chord repeat (`r`, `R`, `s`, `q`; for `mel.1` the part before the dot), or a
    /// keyword (`drums`: its reference `\drums` is the mode). LilyPond refuses such a file
    /// (`syntax error, unexpected NOTENAME_PITCH`), so it has no meaning to keep; the strict
    /// check refuses the same names in the result. A quoted name (`"a" = …`) is a string.
    fn name_issues(&self) -> Vec<Issue> {
        let mut out = Vec::new();
        let mut depth = 0usize;
        for (i, t) in self.toks.iter().enumerate() {
            if opens(t.kind) {
                depth += 1;
                continue;
            } else if closes(t.kind) {
                depth = depth.saturating_sub(1);
                continue;
            }
            if depth != 0 || t.kind != Kind::Equals || i == 0 {
                continue;
            }
            let mut s = i - 1;
            while s > 0 && !self.toks[s].space {
                s -= 1;
            }
            let name = &self.toks[s..i];
            if name.iter().any(|x| x.kind == Kind::String) {
                continue;
            }
            let name: String = name.iter().map(|x| x.text.as_str()).collect();
            let first = name.split('.').next().unwrap_or_default();
            let note = matches!(first, "r" | "R" | "s" | "q")
                || NoteNames::from_name(&self.language[i])
                    .is_some_and(|n| n.pitch(first).is_some());
            if note || crate::strict::KEYWORDS.contains(&name.as_str()) {
                let line = self.lines.line(self.toks[s].start);
                out.push(Issue::new("name.keyword").line(line));
            }
        }
        out
    }

    /// `music.breath_post` at every post-event written directly after `\caesura` or
    /// `\breathe` (`\caesura ^\fermata`): LilyPond 2.26 puts it on that mark (a fermata over
    /// the caesura), the model has no place for it and would move it to the next note.
    fn breath_posts(&self) -> Vec<Issue> {
        let post = |t: &Token| {
            matches!(t.kind, Kind::Direction | Kind::Script)
                || t.is(ariolos_lex::Class::Articulation)
        };
        self.toks
            .windows(2)
            .filter(|w| matches!(w[0].text.as_str(), "\\caesura" | "\\breathe") && post(&w[1]))
            .map(|w| Issue::new("music.breath_post").line(self.lines.line(w[1].start)))
            .collect()
    }

    /// `relative.reference` at the line of every reference `refused` names.
    fn ref_issues(&self, refused: impl Fn(&str) -> bool) -> Vec<Issue> {
        self.refs
            .iter()
            .filter(|(_, name)| refused(name))
            .map(|(k, _)| {
                Issue::new("relative.reference").line(self.lines.line(self.toks[*k].start))
            })
            .collect()
    }

    /// The octave entry code token `k` is read in, `outer` when no block of the file holds it.
    fn entry_at(&self, k: usize, outer: Option<Entry>) -> Option<Entry> {
        self.owner[k].map(|b| self.blocks[b].entry).or(outer)
    }

    /// The value of a definition is all one octave entry.
    fn wrapped(&self, name: &str) -> bool {
        self.defs
            .get(name)
            .is_some_and(|&v| is_octave_command(&self.toks[v]))
    }
}

/// Top-level definitions `name = value` (also `mel.1 =`, `"name" =`): name -> the code token
/// its value starts at (the first definition of a name defined more than once).
pub(crate) fn definitions(toks: &[Token]) -> HashMap<String, usize> {
    let mut out = HashMap::new();
    for (name, at) in top_definitions(toks) {
        out.entry(name).or_insert(at);
    }
    out
}

/// Every top-level definition in order: the name and the code token its value starts at.
fn top_definitions(toks: &[Token]) -> Vec<(String, usize)> {
    let mut out = Vec::new();
    let mut depth = 0usize;
    for (i, t) in toks.iter().enumerate() {
        if opens(t.kind) {
            depth += 1;
        } else if closes(t.kind) {
            depth = depth.saturating_sub(1);
        } else if depth == 0 && t.kind == Kind::Equals && i > 0 {
            // The name: the tokens glued together before `=`.
            let mut s = i - 1;
            while s > 0 && !toks[s].space {
                s -= 1;
            }
            let name: String = toks[s..i].iter().map(|x| x.text.as_str()).collect();
            let name = name.trim_matches('"').to_string();
            if i + 1 < toks.len() {
                out.push((name, i + 1));
            }
        }
    }
    out
}

/// How a variable read inside `\relative` or `\fixed` relates to LilyPond's reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Use {
    /// No pitches outside an octave entry of its own: the parser reads it as LilyPond does.
    Neutral,
    /// Pitches LilyPond reads where the variable is used: it must be written out there.
    Notes,
    /// Not found, text-only or a pitch function: nothing this stage can rewrite.
    Unknown,
}

/// The [`Use`] of every variable referenced in `\relative` or `\fixed` music.
struct Uses {
    of: HashMap<String, Use>,
}

impl Uses {
    fn new(score: &Score, scan: &Scan<'_>) -> Uses {
        let mut uses = Uses { of: HashMap::new() };
        for (_, name) in &scan.refs {
            uses.classify(score, scan, name, 0);
        }
        uses
    }

    fn of(&self, name: &str) -> Use {
        self.of.get(name).copied().unwrap_or(Use::Unknown)
    }

    fn classify(&mut self, score: &Score, scan: &Scan<'_>, name: &str, depth: usize) -> Use {
        if let Some(u) = self.of.get(name) {
            return *u;
        }
        // A variable defined twice: which definition LilyPond reads depends on the place of
        // the use, so nothing here can copy or keep it.
        let u = if depth > MAX_DEPTH || scan.redefined.contains(name) {
            Use::Unknown
        } else if scan.wrapped(name) {
            Use::Neutral
        } else {
            match value_items(score, name) {
                Some(items) => {
                    let mut u = Use::Neutral;
                    for it in items {
                        u = u.max(self.of_item(score, scan, it, depth));
                    }
                    u
                }
                None => Use::Unknown,
            }
        };
        self.of.insert(name.to_string(), u);
        u
    }

    fn of_item(&mut self, score: &Score, scan: &Scan<'_>, it: &Item, depth: usize) -> Use {
        let mut u = Use::Neutral;
        let mut refs = Vec::new();
        crate::transforms::tree::walk(it, &mut |x| {
            let here = match x {
                Item::Note(n) if n.pitch.is_some() => Use::Notes,
                // `<>^\markup { … }` holds no pitch: octave entry passes over it.
                Item::Chord(c) if !c.notes.is_empty() => Use::Notes,
                Item::Rest(r) if r.position.is_some() => Use::Notes,
                Item::Verbatim(v) if v.kind == "pitch_function" => Use::Unknown,
                Item::Ref(r) => {
                    refs.push(r.name.clone());
                    Use::Neutral
                }
                Item::BarRef(r) => {
                    refs.push(format!("{}.{}", r.stream, r.label));
                    Use::Neutral
                }
                _ => Use::Neutral,
            };
            u = u.max(here);
        });
        for r in refs {
            u = u.max(self.classify(score, scan, &r, depth + 1));
        }
        u
    }
}

/// The music of a variable: a top-level definition, else a bar `stream.label`.
fn value_items<'a>(score: &'a Score, name: &str) -> Option<Vec<&'a Item>> {
    let top = score.head.iter().chain(&score.tail).find_map(|t| match t {
        Top::Assign(a) if a.name == name => Some(&a.value),
        _ => None,
    });
    if let Some(v) = top {
        return Some(vec![v]);
    }
    let (stream, label) = name.rsplit_once('.')?;
    let bar = score
        .measures
        .iter()
        .find(|m| m.label == label)?
        .bars
        .get(stream)?;
    match bar {
        Bar::Structured(b) => Some(b.items.iter().collect()),
        Bar::TextOnly(_) => None,
    }
}

// ---- writing references out ---------------------------------------------------------------------

/// A source with the references of octave entry written out, see [`expand_references`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expanded {
    /// The source as LilyPond reads it, on the same lines.
    pub text: String,
    /// The variables written out, once per reference.
    pub names: Vec<String>,
}

impl Expanded {
    /// `ly.relative_expanded` once per reference written out, details the variables.
    pub fn report(&self, report: &mut Report) {
        for name in &self.names {
            report.add("ly.relative_expanded", None, identifier(name));
        }
    }
}

/// Writes out, in `\relative` and `\fixed` music, every reference to a variable whose notes
/// LilyPond reads there (see the module documentation): the variable's music, one line, its
/// comments left at its definition, replaces the reference, and inside it the same is done
/// for the references it holds. The text keeps its lines, so the places of later refusals
/// stay those of `source`; the import then reads this text instead of `source`.
///
/// `None` when there is nothing to write out, or when a copy could change what LilyPond reads
/// besides the octaves (then `read` refuses the reference as `relative.reference`): the copy's
/// first note, rest or chord has no duration of its own or it starts with `q` (LilyPond took
/// them from the definition's place), the first event after the reference has none or is a `q`
/// (it would take them from the copy), the variable's value is a shape this stage does not
/// copy, it holds a string over several lines, it is defined more than once (LilyPond reads
/// the definition in force at the reference), its definition was read under another
/// `\language` than the reference stands under (its note names would be other pitches there),
/// or the text would grow beyond the input limit.
pub fn expand_references(source: &str) -> Option<Expanded> {
    let scan = Scan::new(source);
    if scan.refs.is_empty() || !scan.shape_issues().is_empty() {
        return None;
    }
    let ex = parse_export(source).ok()?;
    let mut uses = Uses::new(&ex.parsed.score, &scan);
    let mut names = Vec::new();
    let mut out = String::with_capacity(source.len());
    let bytes = byte_offsets(source);
    let mut copied = 0usize;
    for (k, name) in &scan.refs {
        match uses.of(name) {
            Use::Neutral => continue,
            Use::Unknown => return None,
            Use::Notes => {}
        }
        if !explicit_after(&scan.toks, *k) {
            return None;
        }
        let t = &scan.toks[*k];
        let text = copy(
            &scan,
            &ex.parsed.score,
            &mut uses,
            name,
            &bytes,
            &mut names,
            (&scan.language[*k], 0),
        )?;
        out.push_str(&source[bytes[copied]..bytes[t.start]]);
        out.push_str(&text);
        copied = t.end;
        names.push(name.clone());
        if out.len() > MAX_INPUT_BYTES {
            return None;
        }
    }
    if names.is_empty() {
        return None;
    }
    out.push_str(&source[bytes[copied]..]);
    (out.len() <= MAX_INPUT_BYTES).then_some(Expanded { text: out, names })
}

/// Byte offset of each code-point offset (one past the end included).
fn byte_offsets(source: &str) -> Vec<usize> {
    source
        .char_indices()
        .map(|(b, _)| b)
        .chain(std::iter::once(source.len()))
        .collect()
}

/// Tokens that start a note, rest, spacer or chord, which take the duration last written
/// when they have none.
fn timed(t: &Token) -> bool {
    matches!(t.kind, Kind::Note | Kind::Rest | Kind::ChordRepeat) || chord_open(t)
}

/// The event starting at `i` writes its duration (`q` never counts: it repeats a chord from
/// before).
fn has_duration(toks: &[Token], i: usize) -> bool {
    let mut j = match toks[i].kind {
        Kind::ChordRepeat => return false,
        _ if chord_open(&toks[i]) => match group_end(toks, i) {
            Some(e) => e,
            None => return false,
        },
        _ => i + 1,
    };
    while toks.get(j).is_some_and(is_pitch_mark) {
        j += 1;
    }
    toks.get(j).is_some_and(|t| t.kind == Kind::Duration)
}

/// The first event after code token `k` (anywhere later in the file) writes its duration, or
/// there is none.
fn explicit_after(toks: &[Token], k: usize) -> bool {
    toks.iter()
        .enumerate()
        .skip(k + 1)
        .find(|(_, t)| timed(t))
        .is_none_or(|(i, _)| has_duration(toks, i))
}

/// The music of variable `name` as one line of text, its references in `\relative` or
/// `\fixed` (all of them here: the copy stands in placed music unless an `\absolute` of its
/// own holds them) written out in turn. `None`: see [`expand_references`].
fn copy(
    scan: &Scan<'_>,
    score: &Score,
    uses: &mut Uses,
    name: &str,
    bytes: &[usize],
    names: &mut Vec<String>,
    (language, depth): (&str, usize),
) -> Option<String> {
    if depth > MAX_DEPTH {
        return None;
    }
    let &from = scan.defs.get(name)?;
    // The note names were read in the definition's language; pasted where another one is in
    // force they would be read as other pitches.
    if scan.language[from] != language {
        return None;
    }
    let to = expr_end(&scan.toks, from, 0)?;
    let toks = &scan.toks[from..to];
    let first = toks.iter().position(timed);
    if first.is_some_and(|i| !has_duration(toks, i)) {
        return None;
    }
    let (start, end) = (toks[0].start, toks[toks.len() - 1].end);
    let mut out = String::new();
    let mut last_end = start;
    // Whitespace or a comment since the last code token: one space.
    let mut apart = false;
    let mut code = from;
    for t in scan.all.iter().filter(|t| t.start >= start && t.end <= end) {
        let gap = &scan.source[bytes[last_end]..bytes[t.start]];
        if !gap.trim().is_empty() {
            return None;
        }
        last_end = t.end;
        apart |= !gap.is_empty();
        if t.kind.is_comment() {
            apart = true;
            continue;
        }
        if apart && !out.is_empty() {
            out.push(' ');
        }
        apart = false;
        let k = code;
        code += 1;
        let placed = scan.entry_at(k, Some(Entry::Placed)) == Some(Entry::Placed);
        if placed && is_reference(t) {
            let inner = reference_name(t);
            match uses.classify(score, scan, &inner, depth + 1) {
                Use::Neutral => {}
                Use::Unknown => return None,
                Use::Notes => {
                    // The next event inside this copy must not take its duration from the
                    // inner one; after the copy the outer check holds.
                    let next = scan.toks[k + 1..to].iter().position(timed);
                    if next.is_some_and(|i| !has_duration(&scan.toks, k + 1 + i)) {
                        return None;
                    }
                    out.push_str(&copy(
                        scan,
                        score,
                        uses,
                        &inner,
                        bytes,
                        names,
                        (language, depth + 1),
                    )?);
                    names.push(inner);
                    continue;
                }
            }
        }
        let text = &scan.source[bytes[t.start]..bytes[t.end]];
        if text.contains('\n') {
            return None;
        }
        out.push_str(text);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refusals(src: &str) -> Vec<(String, Option<u32>)> {
        match read(src, &Options::default()) {
            Err(LyError::Refused(v)) => v.into_iter().map(|i| (i.code, i.line)).collect(),
            Err(e) => panic!("{e}"),
            Ok(_) => vec![],
        }
    }

    const HEAD: &str = "\\version \"2.24.0\"\n\\language \"english\"\nfoo = { c'4 }\n";

    #[test]
    fn a_variable_named_as_lilypond_reads_no_name_is_refused() {
        // LilyPond 2.26: `syntax error, unexpected NOTENAME_PITCH` (or RESTNAME) at each one
        for name in [
            "a", "es", "bf", "s", "r", "R", "q", "a.1", "drums", "lyrics",
        ] {
            let src = format!("{HEAD}{name} = {{ c'1 }}\n\\score {{ \\foo }}\n");
            assert_eq!(
                refusals(&src),
                [("name.keyword".to_string(), Some(4))],
                "{name}"
            );
        }
        // the language in force: `cis` and `es` are notes in nederlands, not in english
        let dutch = "es = { c'1 }\n\\language \"english\"\ncis = { c'1 }\n\\score { \\cis }\n";
        assert_eq!(refusals(dutch), [("name.keyword".to_string(), Some(1))]);
        // names LilyPond reads: no note word, a quoted name, a music function's name
        for name in ["bes", "cis", "x", "skip", "time", "mel.1", "\"a\""] {
            let src = format!("{HEAD}{name} = {{ c'1 }}\n\\score {{ \\foo }}\n");
            assert!(refusals(&src).is_empty(), "{name}");
        }
    }

    #[test]
    fn octave_entry_around_references_to_notes_is_refused() {
        for music in [
            "\\relative c' { \\foo d e }",
            "\\relative { << \\foo >> }",
            "\\relative c' \\foo",
            "\\fixed c' { \\transpose c d { e } }",
            "\\relative c' \\new Voice { \\foo d }",
            "\\relative c' \\makeClusters { d }",
            "\\relative c' { \\undefined d }",
        ] {
            let src = format!("{HEAD}\\score {{ {music} }}\n");
            assert_eq!(
                refusals(&src),
                [("relative.reference".to_string(), Some(4))],
                "{music}"
            );
        }
        let src = format!("{HEAD}\\score {{ \\relative c'' {{ d4 e \\clef bass c,, }} }}\n");
        assert!(refusals(&src).is_empty());
        // in a comment it is no command
        let src = format!("{HEAD}% \\relative c' {{ \\foo }}\n\\score {{ \\foo }}\n");
        assert!(refusals(&src).is_empty());
        // the reference's own line
        let src = format!("{HEAD}\\score {{ \\relative c' {{ d4\n\\foo }} }}\n");
        assert_eq!(
            refusals(&src),
            [("relative.reference".to_string(), Some(5))]
        );
    }

    #[test]
    fn references_lilypond_reads_alike_are_kept() {
        let defs = "global = { \\key g \\major \\time 3/4 }\n\
                    words = \\lyricmode { la la }\n\
                    dolce = \\markup { \\italic dolce }\n\
                    rel = \\relative c'' { c4 e }\n\
                    fix = \\fixed c' { c4 e }\n\
                    abs = \\absolute { c4 e }\n\
                    both = { \\global \\rel }\n";
        for music in [
            "\\relative c' { \\global d4 e }",
            "\\relative c' { \\rel d4 \\fix \\abs e }",
            "\\fixed c' { \\both d4 }",
            "\\relative c' { d4 _\\dolce e }",
            "\\relative c' { \\absolute { \\foo } d4 }",
            "\\relative c' { \\relative c'' { d4 } \\fixed c { e4 } }",
        ] {
            let src = format!("{HEAD}{defs}\\score {{ {music} }}\n");
            assert!(refusals(&src).is_empty(), "{music}: {:?}", refusals(&src));
        }
    }

    /// LilyPond 2.26 reads `foo = { c4 e }` used in `\relative c' { \foo d4 }` as `c' e' d'`
    /// (the copy is read there), and `\relative c { \rel d4 }` with `rel = \relative c'' { c4
    /// e }` as `c'' e'' d` (an inner octave entry keeps its pitches and the outer reference).
    #[test]
    fn references_to_notes_are_written_out_on_their_line() {
        let src = "\\version \"2.24.0\"\n\\language \"english\"\n\
                   foo = { c4 % a comment\n e }\n\
                   phrase = { g4 \\foo }\n\
                   \\score { \\relative c' { \\phrase d4 \\foo d4 } }\n";
        let e = expand_references(src).expect("written out");
        assert_eq!(
            e.text,
            "\\version \"2.24.0\"\n\\language \"english\"\n\
             foo = { c4 % a comment\n e }\n\
             phrase = { g4 \\foo }\n\
             \\score { \\relative c' { { g4 { c4 e } } d4 { c4 e } d4 } }\n"
        );
        assert_eq!(e.names, ["foo", "phrase", "foo"]);
        assert_eq!(e.text.lines().count(), src.lines().count());
        assert!(read(&e.text, &Options::default()).is_ok());
        // nothing to write out
        let plain = "\\version \"2.24.0\"\nglobal = { \\time 3/4 }\n\\score { \\relative c' { \\global d4 } }\n";
        assert_eq!(expand_references(plain), None);
    }

    #[test]
    fn copies_that_would_change_durations_are_not_written_out() {
        let head = "\\version \"2.24.0\"\n\\language \"english\"\n";
        for (def, music) in [
            // the copy's first note took its duration at the definition
            ("foo = { c e4 }", "\\relative c' { d4 \\foo d4 }"),
            ("foo = { q4 e4 }", "\\relative c' { <d f>4 \\foo d4 }"),
            // the note after the reference takes the duration written before it
            ("foo = { c8 e }", "\\relative c' { d4 \\foo d }"),
            ("foo = { <c e>8 }", "\\relative c' { <d f>4 \\foo q4 }"),
            // a shape that is not copied
            ("foo = c4", "\\relative c' { d4 \\foo d4 }"),
        ] {
            let src = format!("{head}{def}\n\\score {{ {music} }}\n");
            assert_eq!(expand_references(&src), None, "{def} {music}");
            assert_eq!(
                refusals(&src),
                [("relative.reference".to_string(), Some(4))],
                "{def} {music}"
            );
        }
    }

    #[test]
    fn a_file_without_score_is_refused() {
        assert_eq!(
            refusals("\\language \"english\"\nmel = { c'4 }\n"),
            [("no_score".to_string(), None)]
        );
        // two top-level expressions are two scores; markup is no music
        for tail in [
            "{ c'4 }\n{ d'4 }\n",
            "\\markup { x }\n{ c'4 }\n",
            "\\pointAndClickOff\n{ c'4 }\n",
        ] {
            assert_eq!(
                refusals(&format!("\\language \"english\"\n{tail}")),
                [("no_score".to_string(), None)],
                "{tail}"
            );
        }
    }

    #[test]
    fn one_top_level_expression_is_the_score() {
        for (music, items) in [
            ("{ c'4 }", 1),
            ("\\new Staff \\mel", 1),
            ("\\mel", 1),
            ("<< \\mel >>", 1),
            ("\\transpose c d { c'4 }", 2),
            ("{ c'4 } \\addlyrics { la }", 2),
        ] {
            let src =
                format!("\\language \"english\"\nmel = {{ c'4 }}\n% above\n{music}\n% below\n");
            let doc = read(&src, &Options::default()).unwrap();
            let codes: Vec<String> = doc.report.entries().into_iter().map(|e| e.code).collect();
            assert_eq!(codes, ["ly.score_wrapped"], "{music}");
            let tops: Vec<&Top> = doc.score.head.iter().chain(&doc.score.tail).collect();
            let scores: Vec<&ScoreItems> = tops
                .iter()
                .filter_map(|t| match t {
                    Top::Score(s) => Some(s),
                    _ => None,
                })
                .collect();
            assert_eq!(scores.len(), 1, "{music}");
            assert_eq!(scores[0].items.len(), items, "{music}");
            assert!(!tops.iter().any(|t| matches!(t, Top::Expr(_))), "{music}");
            // both comments stay, in their order
            let comments: Vec<&str> = tops
                .iter()
                .filter_map(|t| match t {
                    Top::Comment(c) => Some(c.text.as_str()),
                    _ => None,
                })
                .collect();
            assert_eq!(comments, [" above", " below"], "{music}");
        }
        // a variable holding markup is no music
        let src = "\\language \"english\"\nm = \\markup { x }\n\\m\n";
        assert_eq!(refusals(src), [("no_score".to_string(), None)]);
    }

    #[test]
    fn other_languages_and_octave_entry_are_reported() {
        let src = "\\version \"2.24.0\"\n\\language \"deutsch\"\n\\score { \\relative c'' { cis4 b h es } }\n";
        let doc = read(src, &Options::default()).unwrap();
        let codes: Vec<(String, usize, Vec<String>)> = doc
            .report
            .entries()
            .into_iter()
            .map(|e| (e.code, e.count, e.details))
            .collect();
        assert_eq!(
            codes,
            [
                ("ly.absolute".into(), 1, vec!["\\relative".into()]),
                // `b h es` inherit the quarter: the printed model writes it out
                ("ly.duration".into(), 3, vec!["score".into()]),
                ("ly.language".into(), 1, vec!["deutsch".into()]),
            ]
        );
        assert_eq!(doc.names, NoteNames::Deutsch);
    }

    #[test]
    fn posts_on_no_note_are_refused_where_they_stand() {
        // At the end of a variable and of a `\score`'s music LilyPond engraves them on nothing;
        // before `\repeat` the parser cannot tell where.
        let var = format!("{HEAD}mel = {{ c'1 | \\fermata }}\n\\score {{ \\mel }}\n");
        assert_eq!(refusals(&var), [("music.unattached".to_string(), Some(4))]);
        let score = format!("{HEAD}\\score {{\n  {{ c'1 | \\fermata }}\n}}\n");
        assert_eq!(
            refusals(&score),
            [("music.unattached".to_string(), Some(4))]
        );
        let repeat = format!("{HEAD}\\score {{ {{ c'1 | \\ff \\repeat volta 2 {{ d'1 }} }} }}\n");
        assert_eq!(
            refusals(&repeat),
            [("music.unattached".to_string(), Some(4))]
        );
    }

    #[test]
    fn late_posts_have_a_report_code() {
        assert_eq!(finding_code("L1.late_post"), Some("ly.late_post"));
        assert_eq!(finding_code("L1.comment_moved"), Some("ly.comments_moved"));
        // Refused in `read`, never reported as moved.
        assert_eq!(finding_code("L1.unattached_post"), None);
        assert_eq!(finding_code("L1.unresolved"), None);
    }

    #[test]
    fn a_comment_between_a_command_and_its_music_is_reported_moved() {
        let src = format!("{HEAD}\\score {{ {{ \\repeat volta 2 % twice\n {{ c'1 | }} }} }}\n");
        let doc = read(&src, &Options::default()).unwrap();
        assert!(
            doc.report.has("ly.comments_moved"),
            "{:?}",
            doc.report.entries()
        );
    }

    #[test]
    fn repeats_with_nothing_before_them_are_refused_by_what_they_repeat() {
        // `vc` is played after `va`, so LilyPond repeats `va`'s last chord or length there;
        // `vc` alone does not say so.
        let tail = "\\score { \\new Staff { \\time 4/4 \\va \\vc } }\n";
        let q = format!("{HEAD}va = {{ <c' e'>1 | }}\nvc = {{ q2 q2 | }}\n{tail}");
        assert_eq!(refusals(&q), [("L1.q".to_string(), Some(5))]);
        let bare = format!("{HEAD}va = {{ c'1 | }}\nvc = {{ 2 4 4 | }}\n{tail}");
        assert_eq!(refusals(&bare), [("L1.duration".to_string(), Some(5))]);
    }
}
