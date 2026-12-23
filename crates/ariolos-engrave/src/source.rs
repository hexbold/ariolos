//! Source positions for click-to-source: where each engraved object is written, given as
//! LilyPond's point-and-click links give it (line, column, end column), so a selection in the
//! engraved view resolves exactly as a selection in LilyPond's PDF does.
//!
//! Offsets count code points. Where they come from:
//! - Note, rest and chord-tone heads: the parser's own offsets (`Parsed::positions`, the
//!   offset of each event's head token), recorded by the front end on the event it builds
//!   ([`crate::front::build_with_sources`]).
//! - Post-events (`-.`, `\p`, `(`, `~`, `^"dolce"`): the parser keeps no offsets for them. They
//!   are the tokens after the head, read with the parser's lexer (`ariolos-lex`) one
//!   post-event at a time as the parser reads them (`post_inner`: one token, or a direction
//!   and one token; `\finger "4-5"` is one post-event of two tokens, three with a direction).
//!   When the tokens found and the event's post-events in the model differ in number, that
//!   list gets no positions: no anchor rather than a wrong one.
//! - `\tuplet`: the keyword before the tuplet's first event.
//! - Lyric syllables, `--` and `__`: the tokens of the verse's `\lyricmode { … }`, matched to
//!   the syllables in order when their numbers agree. LilyPond links a quoted syllable
//!   (`"won't you"`) to its closing quote, and so does this index.
//! - Tremolos: the `:` of `c'4:16`, the `\repeat` of `\repeat tremolo` (as LilyPond links its
//!   stroke and beams).
//!
//! LilyPond's link for an object is `textedit://FILE:LINE:COL:END`, measured on LilyPond 2.26:
//! LINE counts from 1 (lines end at U+000A), COL is the token's
//! start in code points from the line start (also for multibyte characters, in any locale),
//! END is one more than its display column, where a tab advances to the next multiple of 8.
//! For a line without tabs END = COL + 1. [`Lines::position`] gives the three numbers.

use std::collections::HashMap;

use ariolos_lex::{Class, Kind, Mode, Token};
use ariolos_score::model as m;

/// Source positions of one event (an element, [`crate::scene::Element`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EventSrc {
    /// The event's first head token: a note's pitch, a rest's `r` or `R`, a spacer's `s`, a
    /// chord's first tone.
    pub head: Option<usize>,
    /// Each head's pitch token, in source order ([`crate::ir::EventKind::Chord`]).
    pub heads: Vec<Option<usize>>,
    /// The first token of each mark's post-event ([`crate::ir::Event::marks`]); `None` for
    /// marks without one (a `:16` tremolo, a drum's technique sign).
    pub marks: Vec<Option<usize>>,
    /// Per head, the `~` that ties it to the next note.
    pub ties: Vec<Option<usize>>,
    /// The `\tuplet` keywords starting at this event, outermost first.
    pub tuplets: Vec<Option<usize>>,
}

/// Source positions of one syllable ([`crate::ir::Syllable`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SyllableSrc {
    pub text: Option<usize>,
    /// The closing quote of the verse label before this syllable.
    pub stanza: Option<usize>,
    /// The `--` after it.
    pub hyphen: Option<usize>,
    /// The `__` after it.
    pub extender: Option<usize>,
}

/// Source positions of a piece, beside its [`crate::ir::Piece`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SourceMap {
    /// By element id (`stream.label:index`, [`crate::ir::SrcRef::id`]).
    pub events: HashMap<String, EventSrc>,
    /// Per lyric line of [`crate::ir::Piece::lyrics`], per syllable.
    pub lyrics: Vec<Vec<SyllableSrc>>,
    /// Written ottava directive: (bar label, staff, change index), None for the bar start.
    pub ottavas: HashMap<(u32, usize, Option<usize>), usize>,
}

/// LilyPond's line and columns of offsets in one source text ([`Lines::position`]).
pub struct Lines {
    /// Code point offset of the first character of each line.
    starts: Vec<usize>,
    /// For each tab, its offset and the accumulated extra columns on its line.
    tabs: Vec<(usize, usize)>,
    len: usize,
}

impl Lines {
    pub fn new(text: &str) -> Lines {
        let mut starts = vec![0];
        let mut tabs = Vec::new();
        let mut len = 0;
        let mut extra = 0;
        for c in text.chars() {
            if c == '\t' {
                let col = len - starts.last().unwrap() + extra;
                extra += 7 - col % 8;
                tabs.push((len, extra));
            } else if c == '\n' {
                starts.push(len + 1);
                extra = 0;
            }
            len += 1;
        }
        Lines { starts, tabs, len }
    }

    /// Source and display columns count Unicode code points. A tab advances to the
    /// next multiple of eight. Lookup never rescans a potentially long line per head.
    pub fn position(&self, offset: usize) -> Option<(u32, u32, u32)> {
        if offset >= self.len {
            return None;
        }
        let line = self.starts.partition_point(|&cp| cp <= offset) - 1;
        let start = self.starts[line];
        let col = offset - start;
        let before = self.tabs.partition_point(|&(cp, _)| cp < offset);
        let extra = self.tabs[..before].last().filter(|&&(cp, _)| cp >= start).map_or(0, |t| t.1);
        let n = |v: usize| u32::try_from(v).ok();
        Some((n(line + 1)?, n(col)?, n(col + extra + 1)?))
    }
}

/// Where the post-events read by [`SrcIndex::post_units`] start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PostsAt {
    /// After a note, rest or spacer and its duration.
    Event,
    /// After a chord tone, inside `< >`.
    Member,
    /// After a chord's `>` and its duration; the offset given is its first tone's.
    Chord,
}

/// A token of a verse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LyricTok {
    Text,
    Stanza,
    Hyphen,
    Extender,
    Skip,
}

/// The tokens of a source and the parser's head offsets by model node, for the front end.
pub(crate) struct SrcIndex {
    toks: Vec<Token>,
    by_start: HashMap<usize, usize>,
    /// Address of a model note, rest, spacer or chord tone -> offset of its head token.
    heads: HashMap<usize, usize>,
    /// Model Ottava node address to its exact command token, including assemblies.
    ottavas: HashMap<usize, usize>,
}

fn addr<T>(x: &T) -> usize {
    std::ptr::from_ref(x) as usize
}

impl SrcIndex {
    /// `positions` are the parser's (`Parsed::positions`) for `score`, parsed from `text`.
    pub(crate) fn new(text: &str, score: &m::Score, positions: &[(String, usize)]) -> SrcIndex {
        let toks = ariolos_lex::tokenize(text);
        let by_start = toks.iter().enumerate().map(|(i, t)| (t.start, i)).collect();
        let heads = positions.iter().filter_map(|(p, o)| node_at(score, p).map(|n| (n, *o))).collect();
        let mut index = SrcIndex { toks, by_start, heads, ottavas: HashMap::new() };
        for top in score.head.iter().chain(&score.tail) {
            if let m::Top::Assign(a) = top {
                index.ottava_assignment(&a.name, std::slice::from_ref(&a.value));
            }
        }
        for measure in &score.measures {
            for (stream, bar) in &measure.bars {
                if let m::Bar::Structured(b) = bar {
                    index.ottava_assignment(&format!("{stream}.{}", measure.label), &b.items);
                }
            }
        }
        index
    }

    pub(crate) fn ottava(&self, o: &m::Ottava) -> Option<usize> { self.ottavas.get(&addr(o)).copied() }

    /// Match typed directives within one assignment to lexer tokens in the same source
    /// range. Pair only complete lists; an unrecognised form gives no misleading anchor.
    fn ottava_assignment(&mut self, name: &str, items: &[m::Item]) {
        fn collect(item: &m::Item, out: &mut Vec<usize>) {
            match item {
                m::Item::Ottava(o) => out.push(addr(o)),
                m::Item::Seq(g) | m::Item::Sim(g) => for i in &g.items { collect(i, out); },
                m::Item::Tuplet(g) => for i in &g.items { collect(i, out); },
                m::Item::Grace(g) => for i in &g.items { collect(i, out); },
                m::Item::Repeat(r) => {
                    collect(&r.music, out);
                    for a in r.alternatives.iter().flatten() { collect(a, out); }
                }
                m::Item::Context(c) => collect(&c.music, out),
                m::Item::Mode(m) => collect(&m.music, out),
                _ => {}
            }
        }
        let mut nodes = Vec::new();
        for i in items { collect(i, &mut nodes); }
        if nodes.is_empty() { return; }
        let Some(eq) = self.assignment(name) else { return };
        let Some(open) = (eq + 1..self.toks.len()).find(|&i| is_music_brace(&self.toks[i])) else { return };
        let mut depth = 0usize;
        let mut offsets = Vec::new();
        for t in &self.toks[open..] {
            match t.kind {
                Kind::BraceOpen => depth += 1,
                Kind::BraceClose => { depth -= 1; if depth == 0 { break; } }
                _ => {}
            }
            if t.text == "\\ottava" { offsets.push(t.start); }
        }
        if nodes.len() == offsets.len() { self.ottavas.extend(nodes.into_iter().zip(offsets)); }
    }

    /// Adds the head offsets of the text-only bars' music of the export parse of the same
    /// source (positions `/text/{k}/items/…`), which the front end walks for two-voice drum bars.
    pub(crate) fn add_text_bars(&mut self, e: &ariolos_score::ExportParsed) {
        for (pointer, o) in &e.parsed.positions {
            let segs: Vec<String> = pointer.split('/').skip(1).map(|s| s.to_string()).collect();
            if segs.len() < 4 || segs[0] != "text" || segs[2] != "items" {
                continue;
            }
            let Some(bar) = segs[1].parse::<usize>().ok().and_then(|k| e.text_bars.get(k)) else { continue };
            let Some(item) = segs[3].parse::<usize>().ok().and_then(|j| bar.items.get(j)) else { continue };
            if let Some(n) = item_at(item, &segs[4..]) {
                self.heads.insert(n, *o);
            }
        }
    }

    /// The head offset of a model node (the `n` of `Item::Note(n)`, a chord's tone).
    pub(crate) fn head<T>(&self, node: &T) -> Option<usize> {
        self.heads.get(&addr(node)).copied()
    }

    fn glued(&self, i: usize) -> Option<&Token> {
        self.toks.get(i).filter(|t| !t.space)
    }

    /// The token after the head at `head` and its octave marks; for [`PostsAt::Chord`] the
    /// token after the chord's `>`. `None` when the head is unknown or the tokens are not the
    /// expected ones.
    fn after_head(&self, head: Option<usize>, at: PostsAt) -> Option<usize> {
        let i = *self.by_start.get(&head?)?;
        let mut j = i + 1;
        while self.glued(j).is_some_and(|t| matches!(t.kind, Kind::Octave | Kind::Accidental | Kind::OctaveCheck)) {
            j += 1;
        }
        if at == PostsAt::Chord {
            let close = |t: &Token| t.kind == Kind::AngleClose && t.mode != Mode::Figure;
            let limit = j + 4096;
            while j < self.toks.len().min(limit) && !close(&self.toks[j]) {
                if is_chord_open(&self.toks[j]) {
                    return None;
                }
                j += 1;
            }
            if !self.toks.get(j).is_some_and(close) {
                return None;
            }
            j += 1;
        }
        Some(j)
    }

    /// The token after the length at `j` (digits, dots, scale factors), glued to it.
    fn after_length(&self, mut j: usize) -> usize {
        while self.glued(j).is_some_and(|t| matches!(t.kind, Kind::Duration | Kind::Dot | Kind::Scale)) {
            j += 1;
        }
        j
    }

    /// The token after a glued tremolo `:` at `j` and its glued digits, as the parser reads
    /// them; `j` itself when no `:` stands there.
    fn after_tremolo(&self, j: usize) -> usize {
        if !self.glued(j).is_some_and(|t| t.kind == Kind::Colon && t.mode != Mode::Chord) {
            return j;
        }
        if self.glued(j + 1).is_some_and(|t| t.kind == Kind::Number && is_digits(&t.text)) {
            j + 2
        } else {
            j + 1
        }
    }

    /// The `:` of a `:16` tremolo after the head at `head` and its duration.
    pub(crate) fn tremolo_colon(&self, head: Option<usize>, at: PostsAt) -> Option<usize> {
        let j = self.after_length(self.after_head(head, at)?);
        self.glued(j).filter(|t| t.kind == Kind::Colon && t.mode != Mode::Chord).map(|t| t.start)
    }

    /// The start of each post-event after the head at `head`, read as the parser reads them.
    /// `None` when the head is unknown or the tokens are not the expected ones.
    pub(crate) fn post_units(&self, head: Option<usize>, at: PostsAt) -> Option<Vec<usize>> {
        let mut j = self.after_head(head, at)?;
        if at != PostsAt::Member {
            j = self.after_tremolo(self.after_length(j));
        }
        let mut out = Vec::new();
        while let Some(t) = self.toks.get(j) {
            match t.kind {
                Kind::Tie | Kind::Slur | Kind::Bracket | Kind::StringNumber => j += 1,
                _ if t.is(Class::Dynamic) || t.is(Class::Articulation) => j += 1,
                Kind::Command if ariolos_score::parser::is_post_command(t.name()) => j += 1,
                Kind::Command if self.post_function(j) => j += 2,
                Kind::Direction => match self.toks.get(j + 1) {
                    // One token after the direction, except `\tweak` (not strict notation).
                    Some(u) if u.kind == Kind::Command && u.name() == "tweak" => return None,
                    None => return None,
                    Some(_) if self.post_function(j + 1) => j += 3,
                    Some(_) => j += 2,
                },
                _ => break,
            }
            out.push(t.start);
        }
        Some(out)
    }

    /// Whether token `i` is a post-event function and its argument (the parser's
    /// `post_function_at`): `\finger "4-5"`, `\finger 3`, `\rightHandFinger #2`. Digits with a
    /// glued dot or scale factor (`\finger 2.`) are no argument: LilyPond refuses them.
    fn post_function(&self, i: usize) -> bool {
        let named = self.toks.get(i).is_some_and(|t| matches!(t.text.as_str(), "\\finger" | "\\rightHandFinger"));
        named
            && self.toks.get(i + 1).is_some_and(|a| match a.kind {
                Kind::String | Kind::Markup | Kind::Scheme => true,
                Kind::Number => {
                    !is_digits(&a.text)
                        || self.toks.get(i + 2).is_none_or(|n| n.space || !matches!(n.kind, Kind::Dot | Kind::Scale))
                }
                _ => false,
            })
    }

    /// Tuplets whose first event's head is at `head`, in source (outer-to-inner) order.
    /// Only unmatched opening groups enclose the head. Empty preceding subgroups and
    /// comments are harmless; any earlier event means an enclosing tuplet started there.
    pub(crate) fn tuplets_before(&self, head: Option<usize>) -> Vec<usize> {
        let Some(&end) = head.and_then(|h| self.by_start.get(&h)) else { return Vec::new() };
        let mut out = Vec::new();
        let mut closed = 0usize;
        for i in (0..end).rev() {
            let t = &self.toks[i];
            match t.kind {
                Kind::BraceClose => closed += 1,
                Kind::BraceOpen if closed > 0 => closed -= 1,
                Kind::BraceOpen => {
                    let mut before = self.toks[..i].iter().rev().filter(|t| !t.kind.is_comment());
                    if before.next().is_some_and(|t| t.kind == Kind::Fraction) {
                        if let Some(command) = before.next().filter(|t| matches!(t.text.as_str(), "\\tuplet" | "\\times")) {
                            out.push(command.start);
                        }
                    }
                }
                Kind::Note | Kind::Rest | Kind::ChordRepeat | Kind::VoiceSeparator | Kind::Equals => break,
                _ => {}
            }
        }
        out.reverse();
        out
    }

    /// The `\breathe` or `\caesura` after the note, chord or rest whose (first) head is at
    /// `head`: the first such command after it, before any other note, rest, chord or `<< >>`
    /// starts (`}` of a tuplet or a tremolo, a `\clef`, comments may stand between).
    pub(crate) fn breath_after(&self, head: Option<usize>) -> Option<usize> {
        let i = *self.by_start.get(&head?)?;
        let chord = i.checked_sub(1).is_some_and(|p| is_chord_open(&self.toks[p]));
        let mut j = self.after_head(head, if chord { PostsAt::Chord } else { PostsAt::Event })?;
        for _ in 0..256 {
            let t = self.toks.get(j)?;
            match t.kind {
                Kind::Command if matches!(t.text.as_str(), "\\breathe" | "\\caesura") => return Some(t.start),
                Kind::Note | Kind::Rest | Kind::ChordRepeat | Kind::SimOpen | Kind::SimClose | Kind::VoiceSeparator => {
                    return None
                }
                _ if is_chord_open(t) => return None,
                Kind::BraceClose if t.mode.is_block() => return None,
                _ => j += 1,
            }
        }
        None
    }

    /// The `\repeat` of a `\repeat tremolo` whose first note's head is at `head`.
    pub(crate) fn repeat_before(&self, head: Option<usize>) -> Option<usize> {
        let mut i = *self.by_start.get(&head?)?;
        for _ in 0..6 {
            i = i.checked_sub(1)?;
            let t = &self.toks[i];
            match t.kind {
                Kind::Command if t.name() == "repeat" => return Some(t.start),
                // The repeat type, its count and the openers before the first note.
                Kind::Word | Kind::Number => {}
                Kind::BraceOpen if !t.mode.is_block() => {}
                _ if is_chord_open(t) => {}
                _ => return None,
            }
        }
        None
    }

    /// The tokens of the verse `var = \lyricmode { … }` (the last assignment of that name):
    /// syllables (unquoted or quoted), `--`, `__` and `_`, with their offsets.
    pub(crate) fn lyric_tokens(&self, var: &str) -> Option<Vec<(LyricTok, usize)>> {
        let eq = self.assignment(var)?;
        let mut i = eq + 1;
        while self.toks.get(i).is_some_and(|t| Mode::entered_by(&t.text) != Some(Mode::Lyric)) {
            if i > eq + 3 {
                return None;
            }
            i += 1;
        }
        i += 1;
        let opens = |k: Kind| matches!(k, Kind::BraceOpen | Kind::SimOpen);
        let closes = |k: Kind| matches!(k, Kind::BraceClose | Kind::SimClose);
        if !self.toks.get(i).is_some_and(|t| opens(t.kind)) {
            return None;
        }
        let mut depth = 0usize;
        let mut out = Vec::new();
        while let Some(t) = self.toks.get(i) {
            // A verse setting's property path and value are no sung syllables. The stanza label
            // keeps its own position; the syllable tokens after it stay aligned with the model.
            if t.kind == Kind::Command && t.name() == "set" {
                let end = (i + 1..self.toks.len()).find(|&j| self.toks[j].kind == Kind::Equals);
                if let Some(eq) = end.filter(|&j| j <= i + 4) {
                    let name: String = self.toks[i + 1..eq].iter().map(|t| t.text.as_str()).collect();
                    if let Some(value) = self.toks.get(eq + 1) {
                        if matches!(name.as_str(), "stanza" | "Lyrics.stanza") && value.kind == Kind::String {
                            out.push((LyricTok::Stanza, value.end.saturating_sub(1)));
                        }
                        i = eq + 2;
                        continue;
                    }
                }
            }
            if t.kind == Kind::Command && t.name() == "unset" {
                i = self.path_end(i + 1);
                continue;
            }
            match t.kind {
                k if opens(k) => depth += 1,
                k if closes(k) => {
                    depth = depth.checked_sub(1)?;
                    if depth == 0 {
                        return Some(out);
                    }
                }
                Kind::Syllable => out.push((LyricTok::Text, t.start)),
                // LilyPond links a quoted syllable to its closing quote.
                Kind::String => out.push((LyricTok::Text, t.end.saturating_sub(1))),
                Kind::LyricHyphen => out.push((LyricTok::Hyphen, t.start)),
                Kind::LyricExtender => out.push((LyricTok::Extender, t.start)),
                Kind::LyricMelisma => out.push((LyricTok::Skip, t.start)),
                _ => {}
            }
            i += 1;
        }
        None
    }

    /// The index after a property path starting at `i`: its first token and the tokens glued
    /// to it (in a verse an unspaced path is one syllable).
    fn path_end(&self, i: usize) -> usize {
        let mut j = i + 1;
        while self.glued(j).is_some_and(|t| !t.kind.is_comment()) {
            j += 1;
        }
        j.min(self.toks.len())
    }

    /// Index of the `=` of the last top-level assignment to `name`.
    fn assignment(&self, name: &str) -> Option<usize> {
        let mut depth = 0i64;
        let mut found = None;
        for (i, t) in self.toks.iter().enumerate() {
            match t.kind {
                Kind::BraceOpen | Kind::SimOpen => depth += 1,
                Kind::BraceClose | Kind::SimClose => depth -= 1,
                Kind::Equals if depth == 0 && i > 0 => {
                    // The name is the glued run of tokens before `=` (`mel.1`, `words`).
                    let mut k = i - 1;
                    let mut text = self.toks[k].text.clone();
                    while k > 0 && !self.toks[k].space {
                        k -= 1;
                        text.insert_str(0, &self.toks[k].text);
                    }
                    if text.trim_matches('"') == name {
                        found = Some(i);
                    }
                }
                _ => {}
            }
        }
        found
    }
}

/// A `{` of music, not of a block such as `\header` or `\with`.
fn is_music_brace(t: &Token) -> bool {
    t.kind == Kind::BraceOpen && !t.mode.is_block()
}

/// A `<` that opens a chord; in figure music `<` opens a figure group.
fn is_chord_open(t: &Token) -> bool {
    t.kind == Kind::AngleOpen && t.mode != Mode::Figure
}

/// A run of ASCII digits.
fn is_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

/// The address of the model node a position's JSON pointer names (bars only: strict notation
/// writes all music in bar variables).
fn node_at(score: &m::Score, pointer: &str) -> Option<usize> {
    let segs: Vec<String> = pointer.split('/').skip(1).map(|s| s.replace("~1", "/").replace("~0", "~")).collect();
    if segs.len() < 6 || segs[0] != "measures" || segs[2] != "bars" || segs[4] != "items" {
        return None;
    }
    let meas = score.measures.get(segs[1].parse::<usize>().ok()?)?;
    let m::Bar::Structured(bar) = meas.bars.get(&segs[3])? else {
        return None;
    };
    item_at(bar.items.get(segs[5].parse::<usize>().ok()?)?, &segs[6..])
}

fn item_at(item: &m::Item, segs: &[String]) -> Option<usize> {
    let Some(first) = segs.first() else {
        return match item {
            m::Item::Note(n) => Some(addr(n)),
            m::Item::Rest(r) => Some(addr(r)),
            m::Item::Mrest(s) | m::Item::Skip(s) => Some(addr(s)),
            m::Item::Chord(c) => Some(addr(c)),
            _ => None,
        };
    };
    let index = |s: Option<&String>| s.and_then(|s| s.parse::<usize>().ok());
    let rest = &segs[1..];
    match (item, first.as_str()) {
        (m::Item::Chord(c), "notes") if rest.len() == 1 => c.notes.get(index(rest.first())?).map(addr),
        (m::Item::Tuplet(t), "items") => item_at(t.items.get(index(rest.first())?)?, &rest[1..]),
        (m::Item::Grace(g), "items") => item_at(g.items.get(index(rest.first())?)?, &rest[1..]),
        (m::Item::Seq(g) | m::Item::Sim(g), "items") => item_at(g.items.get(index(rest.first())?)?, &rest[1..]),
        (m::Item::AfterGrace(a), "main") => item_at(&a.main, rest),
        (m::Item::AfterGrace(a), "items") => item_at(a.items.get(index(rest.first())?)?, &rest[1..]),
        (m::Item::Context(c), "music") => item_at(&c.music, rest),
        (m::Item::Repeat(r), "music") => item_at(&r.music, rest),
        (m::Item::Repeat(r), "alternatives") => {
            item_at(r.alternatives.as_deref()?.get(index(rest.first())?)?, &rest[1..])
        }
        (m::Item::Mode(md), "music") => item_at(&md.music, rest),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_tuplet_keywords_cross_comments_and_empty_groups() {
        // Lexer-only context: strict notation deliberately refuses anonymous subgroups.
        let comments = "% boundary comment\n".repeat(20);
        let text = format!("mel.1 = {{ \\tuplet 3/2 {{ {{}} {{ \\tuplet 5/4 {{ {comments}\\slashedGrace {{ a'16 }} c''8 }} }} }} }}");
        let toks = ariolos_lex::tokenize(&text);
        let by_start = toks.iter().enumerate().map(|(i, t)| (t.start, i)).collect();
        let index = SrcIndex { toks, by_start, heads: HashMap::new(), ottavas: HashMap::new() };
        let head = text.find("a'16").unwrap();
        let expected: Vec<_> = text.match_indices("\\tuplet").map(|(at, _)| at).collect();
        assert_eq!(index.tuplets_before(Some(head)), expected);
    }

    fn index(text: &str) -> SrcIndex {
        let toks = ariolos_lex::tokenize(text);
        let by_start = toks.iter().enumerate().map(|(i, t)| (t.start, i)).collect();
        SrcIndex { toks, by_start, heads: HashMap::new(), ottavas: HashMap::new() }
    }

    #[test]
    fn verse_settings_are_no_syllables() {
        let text = "\\language \"english\"\nwords = \\lyricmode { \\set stanza = \"1.\" \
                    \\set Lyrics.ignoreMelismata = ##t Hel -- lo __ _ \"won't you\" \\unset ignoreMelismata a }";
        let at = |needle: &str| text.find(needle).unwrap();
        let toks = index(text).lyric_tokens("words").unwrap();
        assert_eq!(
            toks,
            [
                (LyricTok::Stanza, at("1.\"") + 2),
                (LyricTok::Text, at("Hel")),
                (LyricTok::Hyphen, at("--")),
                (LyricTok::Text, at("lo")),
                (LyricTok::Extender, at("__")),
                (LyricTok::Skip, at("_ \"")),
                (LyricTok::Text, at("you\"") + 3),
                (LyricTok::Text, at("a }")),
            ]
        );
    }

    #[test]
    fn one_unit_per_post_event() {
        let text = "\\language \"english\"\nmel.1 = { c'4:16-.\\p( d'='2\\finger 2 <c' e'>8.:32^\\finger \"3\"~ \
                    e'4\\fermata\\1[ r4\\breathe \\repeat tremolo 4 { c'16 d' } }";
        let at = |needle: &str| text.find(needle).unwrap();
        let ix = index(text);
        assert_eq!(ix.post_units(Some(at("c'4")), PostsAt::Event), Some(vec![at("-."), at("\\p"), at("(")]));
        assert_eq!(ix.tremolo_colon(Some(at("c'4")), PostsAt::Event), Some(at(":16")));
        assert_eq!(ix.post_units(Some(at("d'=")), PostsAt::Event), Some(vec![at("\\finger 2")]));
        assert_eq!(ix.post_units(Some(at("c' e'")), PostsAt::Chord), Some(vec![at("^\\finger"), at("~")]));
        assert_eq!(ix.tremolo_colon(Some(at("c' e'")), PostsAt::Chord), Some(at(":32")));
        assert_eq!(ix.post_units(Some(at("e'4")), PostsAt::Event), Some(vec![at("\\fermata"), at("\\1"), at("[")]));
        assert_eq!(ix.breath_after(Some(at("r4"))), Some(at("\\breathe")));
        assert_eq!(ix.repeat_before(Some(at("c'16"))), Some(at("\\repeat")));
    }

    #[test]
    fn tab_expansion_is_local_to_each_line() {
        let text = "\t二\tZ\nÄ\nabcdefg\t\tY\n\t";
        let lines = Lines::new(text);
        let (mut line, mut col, mut display) = (1, 0, 0);
        for (i, c) in text.chars().enumerate() {
            assert_eq!(lines.position(i), Some((line, col, display + 1)));
            if c == '\n' {
                (line, col, display) = (line + 1, 0, 0);
            } else {
                col += 1;
                display += if c == '\t' { 8 - display % 8 } else { 1 };
            }
        }
    }

    #[test]
    fn lilypond_columns() {
        // Measured on LilyPond 2.26 (module comment): code points, tabs to multiples of 8.
        let text = "ab\n\t\tmel.2 = { \tr4 e'2. }\n%{ é€😀 %} c'4 %{\t%} d'4";
        let at = |needle: &str| text[..text.find(needle).unwrap()].chars().count();
        let l = Lines::new(text);
        assert_eq!(l.position(0), Some((1, 0, 1)));
        assert_eq!(l.position(at("r4")), Some((2, 13, 33)));
        assert_eq!(l.position(at("e'2.")), Some((2, 16, 36)));
        assert_eq!(l.position(at("c'4")), Some((3, 10, 11)));
        assert_eq!(l.position(at("d'4")), Some((3, 20, 28)));
        assert_eq!(l.position(text.chars().count()), None);
    }
}
