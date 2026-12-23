//! Free-context structures: repeats, contexts, modes, lyrics, `\header`-like blocks and
//! `\score`.

use ariolos_lex::{words, Class, Kind};

use super::text::*;
use super::{comment_item, hard, Category, Ctx, Fail, Parser, R};
use crate::model::*;

impl<'a> Parser<'a> {
    pub(super) fn repeat(&mut self) -> R<Item> {
        self.i += 1;
        self.hoist_comments(Ctx::Free);
        let kind = self.take()?.text.clone();
        let mut count = None;
        self.hoist_comments(Ctx::Free);
        // In lyric mode the type is a syllable and the count the length written after it.
        if self.at(|t| is_integer(t) || (t.kind == Kind::Duration && is_digits(&t.text))) {
            let text = &self.take()?.text;
            count = Some(self.int::<i64>(text)?);
        }
        self.hoist_comments(Ctx::Free);
        let music = self.item(Ctx::Free)?;
        let mut alternatives = None;
        self.hoist_comments_before(Ctx::Free, "\\alternative");
        if self.at_command("alternative") {
            self.i += 1;
            self.hoist_comments(Ctx::Free);
            if !self.at_kind(Kind::BraceOpen) {
                return Err(Fail::Free);
            }
            self.i += 1;
            alternatives = Some(self.items(Ctx::Free, closes_braces)?);
            self.take()?;
        }
        Ok(Item::Repeat(Repeat {
            kind,
            count,
            music: Box::new(music),
            alternatives,
        }))
    }

    pub(super) fn context(&mut self) -> R<Item> {
        let t = self.take()?;
        let keyword = match t.text.as_str() {
            "\\new" => ContextKeyword::New,
            "\\context" => ContextKeyword::Context,
            _ => {
                self.spoil();
                ContextKeyword::New
            }
        };
        self.hoist_comments(Ctx::Free);
        if !self.at_kind(Kind::Word) {
            return Err(Fail::Free);
        }
        let context = self.take()?.text.clone();
        let mut name = None;
        self.hoist_comments_before(Ctx::Free, "=");
        if self.at_kind(Kind::Equals) {
            self.i += 1;
            self.hoist_comments(Ctx::Free);
            name = Some(unquote(&self.take()?.text));
        }
        let mut with = None;
        self.hoist_comments_before(Ctx::Free, "\\with");
        if self.at_command("with") {
            self.i += 1;
            self.hoist_comments(Ctx::Free);
            with = Some(self.block()?);
        }
        self.hoist_comments(Ctx::Free);
        let music = self.item(Ctx::Free)?;
        Ok(Item::Context(Context {
            keyword,
            context,
            name,
            with,
            music: Box::new(music),
        }))
    }

    pub(super) fn mode(&mut self, x: &str) -> R<Item> {
        self.i += 1;
        let mode = match x {
            "\\drummode" => Some(ModeKind::Drummode),
            "\\drums" => Some(ModeKind::Drums),
            "\\notemode" => Some(ModeKind::Notemode),
            _ => None,
        };
        self.hoist_comments(Ctx::Free);
        if let Some(mode) = mode {
            let chord_mode = std::mem::replace(&mut self.chord_mode, false);
            let music = self.item(Ctx::Free);
            self.chord_mode = chord_mode;
            return Ok(Item::Mode(Mode {
                mode,
                music: Box::new(music?),
            }));
        }
        // Export mode: chord-mode music is the note chords it stands for; `\chords` puts them
        // in a ChordNames context. Music it cannot read stays text.
        if self.export.is_some() && matches!(x, "\\chordmode" | "\\chords") {
            let mark = self.mark();
            match self.chord_mode_music() {
                Ok(music) if self.poison == mark.poison => {
                    return Ok(if x == "\\chords" {
                        Item::Context(Context {
                            keyword: ContextKeyword::New,
                            context: "ChordNames".to_string(),
                            name: None,
                            with: None,
                            music: Box::new(music),
                        })
                    } else {
                        music
                    });
                }
                Ok(_) | Err(Fail::Free) => self.reset(&mark),
                Err(e) => return Err(e),
            }
        }
        // Chord names and figured bass: level 2, kept verbatim.
        let start = self.i;
        self.skip_value();
        let word = after_first(x);
        let kind = word.trim_end_matches('s').replace("mode", "");
        Ok(Item::Verbatim(Verbatim {
            kind: if kind.is_empty() {
                word.to_string()
            } else {
                kind
            },
            lily: format!("{x} {}", self.join(start)),
        }))
    }

    pub(super) fn lyric_mode(&mut self) -> R<Item> {
        let x = self.take()?.text.as_str();
        self.hoist_comments(Ctx::Free);
        if x == "\\lyricsto" {
            let voice = unquote(&self.take()?.text);
            self.hoist_comments(Ctx::Free);
            let music = self.item(Ctx::Free)?;
            return Ok(Item::Lyricsto(Lyricsto {
                voice,
                music: Box::new(music),
            }));
        }
        let keyword = match x {
            "\\lyricmode" => None,
            "\\addlyrics" => Some(LyricsKeyword::Addlyrics),
            "\\lyrics" => Some(LyricsKeyword::Lyrics),
            _ => return Err(Fail::Free),
        };
        // Export mode: `\addlyrics \with { .. } { .. }` gives the new Lyrics context settings,
        // which the model of `\addlyrics` has no place for. Read on, the syllables would be
        // notes of a staff of their own: refused.
        if self.export.is_some()
            && keyword == Some(LyricsKeyword::Addlyrics)
            && self.at_command("with")
        {
            return hard(Category::Malformed);
        }
        if !self.at_kind(Kind::BraceOpen) {
            if keyword == Some(LyricsKeyword::Addlyrics) {
                let music = self.item(Ctx::Free)?;
                return Ok(Item::Addlyrics(Addlyrics {
                    music: Box::new(music),
                }));
            }
            return Err(Fail::Free);
        }
        self.i += 1;
        let items = self.lyric_items()?;
        self.take()?;
        Ok(Item::Lyrics(Lyrics { keyword, items }))
    }

    fn lyric_items(&mut self) -> R<Vec<Syllable>> {
        let mut items: Vec<Syllable> = Vec::new();
        while !self.at_kind(Kind::BraceClose) {
            let Some(t) = self.cur() else {
                return hard(Category::Unterminated);
            };
            // Export mode: see `item_inner` (the names of the music after the lyrics change).
            if self.export.is_some() && super::music::is_language_command(t) {
                return hard(Category::Language);
            }
            // A hyphen or extender marks the previous item, which may also be a comment.
            let last_has_text =
                matches!(items.last(), Some(Syllable::Text(_) | Syllable::Comment(_)));
            // The type after `\repeat` and a context after `\new` or `\context` belong to
            // the command; lyric mode reads them as syllables.
            let command_word = t.kind == Kind::Syllable
                && self.toks[..self.i]
                    .iter()
                    .rev()
                    .find(|p| !is_comment(p))
                    .is_some_and(|p| {
                        is_command(p, "repeat")
                            || ((is_command(p, "new") || is_command(p, "context"))
                                && words::is(&t.text, Class::ContextName))
                    });
            match t.kind {
                Kind::LineComment | Kind::BlockComment => {
                    self.i += 1;
                    let c = comment_item(t);
                    items.push(Syllable::Comment(SyllableComment {
                        kind: CommentTag,
                        text: c.text,
                        block: c.block,
                        blank_after: None,
                    }));
                }
                Kind::Syllable if command_word => {
                    self.i += 1;
                    items.push(Syllable::Lily(SyllableLily {
                        lily: t.text.clone(),
                    }));
                }
                Kind::Syllable | Kind::String => {
                    self.i += 1;
                    let mut dur = None;
                    if self.at_kind(Kind::Duration) && self.glued() {
                        let raw = self.duration(Ctx::Free, true)?;
                        dur = Some(self.dur(raw));
                    }
                    items.push(Syllable::Text(SyllableText {
                        text: t.text.clone(),
                        dur,
                        hyphen: None,
                        extender: None,
                    }));
                }
                Kind::LyricHyphen | Kind::LyricExtender if last_has_text => {
                    self.i += 1;
                    match items.last_mut() {
                        Some(Syllable::Text(s)) if t.kind == Kind::LyricHyphen => {
                            s.hyphen = Some(True)
                        }
                        Some(Syllable::Text(s)) => s.extender = Some(True),
                        // A comment with a hyphen is outside the schema.
                        _ => self.spoil(),
                    }
                }
                Kind::LyricMelisma => {
                    self.i += 1;
                    items.push(Syllable::Skip(SyllableSkip { skip: True }));
                }
                // `<<` in lyrics is read below, as one item.
                Kind::BraceOpen => {
                    let start = self.i;
                    self.skip_value();
                    items.push(Syllable::Lily(SyllableLily {
                        lily: self.join(start),
                    }));
                }
                _ if is_override_head(t) || is_prefix(t) => {
                    let (_, lily) = self.override_(Ctx::Free)?;
                    items.push(Syllable::Lily(SyllableLily { lily }));
                }
                _ => {
                    let start = self.i;
                    self.i += 1;
                    // A value, or a length with its dots (`\skip 2.`).
                    while self
                        .cur()
                        .is_some_and(|t| is_arg(t) || is_length(t) || t.kind == Kind::Dot)
                    {
                        self.i += 1;
                    }
                    items.push(Syllable::Lily(SyllableLily {
                        lily: self.join(start),
                    }));
                }
            }
        }
        Ok(items)
    }

    /// `{ ... }` of `\header`, `\paper`, `\layout`, `\midi`, `\with` and `\context` (layout).
    pub(super) fn block(&mut self) -> R<Vec<BlockItem>> {
        self.enter()?;
        let items = self.block_inner();
        self.leave();
        items
    }

    fn block_inner(&mut self) -> R<Vec<BlockItem>> {
        if !self.at_kind(Kind::BraceOpen) {
            return Err(Fail::Free);
        }
        self.i += 1;
        let mut items = Vec::new();
        let mut run_start: Option<usize> = None;
        while !self.at_kind(Kind::BraceClose) {
            let Some(t) = self.cur() else {
                return hard(Category::Unterminated);
            };
            if is_comment(t) {
                self.flush_run(&mut run_start, &mut items);
                self.i += 1;
                items.push(BlockItem::Comment(comment_item(t)));
                continue;
            }
            let next_opens = self.peek(1).is_some_and(|n| n.kind == Kind::BraceOpen);
            if is_command(t, "context") && next_opens {
                self.flush_run(&mut run_start, &mut items);
                self.i += 1;
                let inner = self.block()?;
                items.push(BlockItem::Block(InnerBlock {
                    head: t.text.clone(),
                    items: inner,
                }));
                continue;
            }
            if is_override_head(t) || is_prefix(t) {
                self.flush_run(&mut run_start, &mut items);
                let (_, lily) = self.override_(Ctx::Free)?;
                items.push(BlockItem::Verbatim(BlockVerbatim { lily }));
                continue;
            }
            // name = value: a word and the name parts glued to it (`\tempo 4 = 72` is none).
            let mut j = 0;
            if t.kind == Kind::Word {
                j = 1;
                while self.peek(j).is_some_and(|n| is_name_part(n) && !n.space) {
                    j += 1;
                }
            }
            if j > 0 && self.peek(j).is_some_and(|n| n.kind == Kind::Equals) {
                self.flush_run(&mut run_start, &mut items);
                let name = join(&self.toks[self.i..self.i + j]);
                self.i += j + 1;
                let vstart = self.i;
                if self.cur().is_some_and(is_open) {
                    self.skip_value();
                } else {
                    self.take()?;
                    while self
                        .cur()
                        .is_some_and(|t| !t.space && !is_close(t) && !is_comment(t))
                    {
                        self.i += 1;
                    }
                }
                items.push(BlockItem::Assign(BlockAssign {
                    name,
                    value: self.join(vstart),
                }));
                continue;
            }
            if is_open(t) {
                run_start.get_or_insert(self.i);
                self.skip_value();
                continue;
            }
            run_start.get_or_insert(self.i);
            self.i += 1;
        }
        self.flush_run(&mut run_start, &mut items);
        self.i += 1;
        Ok(items)
    }

    fn flush_run(&self, run_start: &mut Option<usize>, items: &mut Vec<BlockItem>) {
        if let Some(start) = run_start.take() {
            items.push(BlockItem::Verbatim(BlockVerbatim {
                lily: self.join(start),
            }));
        }
    }

    pub(super) fn score_block(&mut self) -> R<Vec<ScoreEntry>> {
        if !self.at_kind(Kind::BraceOpen) {
            return Err(Fail::Free);
        }
        self.i += 1;
        let mut items = Vec::new();
        while !self.at_kind(Kind::BraceClose) {
            let Some(t) = self.cur() else {
                return hard(Category::Unterminated);
            };
            let head = match t.text.as_str() {
                _ if t.kind != Kind::Command => None,
                "\\layout" => Some(ScoreHead::Layout),
                "\\midi" => Some(ScoreHead::Midi),
                "\\header" => Some(ScoreHead::Header),
                _ => None,
            };
            if let Some(head) = head {
                self.i += 1;
                let block = self.block()?;
                items.push(ScoreEntry::Block(ScoreBlock {
                    kind: BlockTag,
                    head,
                    items: block,
                }));
                continue;
            }
            items.extend(
                self.items(Ctx::Free, ends_score_music)?
                    .into_iter()
                    .map(ScoreEntry::Item),
            );
        }
        self.score_end = Some(self.toks[self.i].start);
        self.i += 1;
        Ok(items)
    }
}
