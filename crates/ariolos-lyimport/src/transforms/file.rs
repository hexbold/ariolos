//! T11, file: the file-level shape of strict notation.
//!
//! - `\version "2.26.0"` ([`crate::LILYPOND_VERSION`]).
//! - One top-level `\header` of plain strings: a field whose markup holds a single string and
//!   only formatting commands (`\markup { \center-column { \abs-fontsize #20 "I" } }`) becomes
//!   that string; `tagline = ##f`; [`Doc::title`](crate::ir::Doc) when the file has no title.
//!   Several headers, or one in `\score`, become one when their fields do not collide. Of a
//!   `\score`'s header LilyPond prints only `piece` and `opus`: another field there is refused
//!   (`header.field`) unless the top-level header gives it the same value.
//! - `\score` holds its music, then `\layout {}` and `\midi {}` (added when missing; the
//!   transform `layout` emptied them).
//! - The file order: the head holds only comments and the header; the tail lyric variables, then
//!   assemblies, then `\score` (a definition moves with the comment lines directly above it and the
//!   comment after it on its last line, which goes above it). A header that moves into the head or
//!   is added goes first there, so the file-head comments keep standing between it and the music.
//!   The printer writes the measures between head and tail, grouped by measure in stream order;
//!   when the source was written in another order that is reported too.
//! - Unused variables are removed and their names listed: variables the `\score` does not reach,
//!   the bars of streams no shown assembly references, and bars no assembly references. Their
//!   comments stay: a variable's where it stood, a bar's on bars that stay
//!   (`comments::rehome_comments`), all but a removed bar's `%@` annotations.
//!
//! Report: `ly.version` (detail the old version), `ly.header` (detail `\header`: headers were
//! merged or one was added), `ly.header_markup` (a field's markup made a plain string; details
//! the field, then the formatting commands dropped), `ly.tagline`, `ly.title`,
//! `ly.blocks` (details the blocks added to `\score`), `ly.reordered` (details the places that
//! move: `\header`, variables, `stream.label` of bars written out of measure order),
//! `ly.unused_removed` (details the names).
//! Refusals: `header.markup` (header markup with several strings, words or text commands),
//! `header.field` (a field strict notation does not list, a block in the header, or a field of
//! a `\score`'s header LilyPond does not print),
//! `header.collision` (two headers give one field different values), `score.music` (a `\score`
//! with more than one music expression).

use std::collections::{BTreeSet, HashSet};

use ariolos_lex::Kind;
use ariolos_score::model::{
    BlockAssign, BlockItem, Item, ScoreBlock, ScoreEntry, ScoreHead, Top, TopBlock, TopHead,
};
use ariolos_score::printer::quote;

use crate::ir::Doc;
use crate::report::Issue;
use crate::transforms::tree::{is_assembly, walk};
use crate::{LyError, LILYPOND_VERSION};

/// `\header` fields of strict notation, besides `tagline`.
const HEADER_FIELDS: &[&str] = &[
    "title",
    "subtitle",
    "subsubtitle",
    "composer",
    "arranger",
    "poet",
    "opus",
    "piece",
    "meter",
    "dedication",
    "copyright",
];

/// Markup commands that only format their argument (no text of their own).
const FORMATTING: &[&str] = &[
    "\\markup",
    "\\line",
    "\\column",
    "\\center-column",
    "\\left-column",
    "\\right-column",
    "\\fill-line",
    "\\center-align",
    "\\abs-fontsize",
    "\\fontsize",
    "\\vspace",
    "\\hspace",
    "\\bold",
    "\\italic",
    "\\medium",
    "\\upright",
    "\\large",
    "\\larger",
    "\\huge",
    "\\small",
    "\\smaller",
    "\\tiny",
    "\\teeny",
    "\\normalsize",
    "\\normal-text",
    "\\sans",
    "\\roman",
    // Not `\caps` or `\smallCaps`: they change the letters (LilyPond prints "refrain" as
    // REFRAIN in small capitals), which a plain string would not.
];

/// The formatting commands that place the words of a list apart instead of on one line.
const ARRANGING: &[&str] = &[
    "\\column",
    "\\center-column",
    "\\left-column",
    "\\right-column",
    "\\fill-line",
];

/// The character LilyPond 2.26's lexer reads for a backslash and `c` in a string, as
/// [`ariolos_score::parser::unquote`] does: `\n` a line feed, `\t` a tab, `\\` `\"` `\'` the
/// character itself. `None`: the backslash stays and `c` is read as usual (`"a\xb"` is
/// `a\xb`).
pub(crate) fn escaped(c: char) -> Option<char> {
    match c {
        'n' => Some('\n'),
        't' => Some('\t'),
        '\\' | '"' | '\'' => Some(c),
        _ => None,
    }
}

/// The text of a string literal's inside (without its quotes) as LilyPond reads it
/// ([`escaped`]); `None` when an unescaped `"` would end it early, a backslash would escape
/// its closing quote, or, unless `newline`, it spans a line break.
pub(crate) fn string_text(inner: &str, newline: bool) -> Option<String> {
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                let next = *chars.peek()?;
                match escaped(next) {
                    Some(e) => {
                        out.push(e);
                        chars.next();
                    }
                    None => out.push('\\'),
                }
            }
            '"' => return None,
            '\n' if !newline => return None,
            c => out.push(c),
        }
    }
    Some(out)
}

/// The text of a markup made only of formatting commands ([`FORMATTING`]), numbers, braces and
/// one string, with the formatting commands it drops (each once, in order, `\markup` left
/// out); `None` for anything else (several strings, other commands). With `words`, bare words
/// instead of the string are text too, joined by single spaces as LilyPond prints them
/// (`\bold 2. Strophe`); a string and bare words together are refused, and so are several
/// words under a command that sets them apart ([`ARRANGING`]: a column puts each on its own
/// line).
pub(crate) fn single_run(value: &str, words: bool) -> Option<(String, Vec<String>)> {
    let mut strings: Vec<String> = Vec::new();
    let mut bare: Vec<String> = Vec::new();
    let mut dropped: Vec<String> = Vec::new();
    let mut chars = value.trim().chars().peekable();
    let mut word = String::new();
    let mut flush = |w: &mut String, bare: &mut Vec<String>| -> Option<()> {
        if w.is_empty() {
            return Some(());
        }
        let number = w
            .strip_prefix('#')
            .is_some_and(|n| !n.is_empty() && n.parse::<f64>().is_ok());
        let ok = if FORMATTING.contains(&w.as_str()) {
            if w != "\\markup" && !dropped.contains(w) {
                dropped.push(w.clone());
            }
            true
        } else if number {
            true
        } else if words && !w.contains(['\\', '#', '$']) {
            bare.push(w.clone());
            true
        } else {
            false
        };
        w.clear();
        ok.then_some(())
    };
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                flush(&mut word, &mut bare)?;
                let mut s = String::new();
                loop {
                    match chars.next()? {
                        '\\' => {
                            let next = *chars.peek()?;
                            match escaped(next) {
                                Some(e) => {
                                    s.push(e);
                                    chars.next();
                                }
                                None => s.push('\\'),
                            }
                        }
                        '"' => break,
                        '\n' => return None,
                        c => s.push(c),
                    }
                }
                strings.push(s);
            }
            '{' | '}' => flush(&mut word, &mut bare)?,
            c if c.is_whitespace() => flush(&mut word, &mut bare)?,
            c => word.push(c),
        }
    }
    flush(&mut word, &mut bare)?;
    if bare.len() > 1 && dropped.iter().any(|d| ARRANGING.contains(&d.as_str())) {
        return None;
    }
    let text = match (strings.as_slice(), bare.is_empty()) {
        ([one], true) => one.clone(),
        ([], false) => bare.join(" "),
        _ => return None,
    };
    (!text.trim().is_empty()).then_some((text, dropped))
}

fn plain_string(value: &str) -> bool {
    let v = value.trim();
    v.len() >= 2 && v.starts_with('"') && v.ends_with('"') && !v.contains('\n')
}

/// See the module documentation.
pub fn apply(doc: &mut Doc<'_>) -> Result<(), LyError> {
    version(doc);
    header(doc)?;
    score_blocks(doc)?;
    unused(doc);
    order(doc);
    Ok(())
}

fn version(doc: &mut Doc<'_>) {
    if doc.score.lilypond_version.as_deref() == Some(LILYPOND_VERSION) {
        // A comment or `\language` before it: the printer writes `\version` first, a change
        // the model does not show.
        let first = ariolos_lex::tokenize(doc.source).into_iter().next();
        if first.is_some_and(|t| t.text != "\\version") {
            doc.report.add("ly.reordered", None, Some("\\version"));
        }
        return;
    }
    // The parser preserves arbitrary quoted text, including multiline values.
    // Report the conversion but only carry a safe identifier into diagnostics.
    let old = doc.score.lilypond_version.replace(LILYPOND_VERSION.to_string());
    let detail = old.as_deref().and_then(crate::report::identifier);
    doc.report.add("ly.version", None, detail);
}

// ---- header ---------------------------------------------------------------------------------

fn header(doc: &mut Doc<'_>) -> Result<(), LyError> {
    // Every header: the top-level ones and one inside `\score`.
    let mut found: Vec<Vec<BlockItem>> = Vec::new();
    let mut first_at: Option<(bool, usize)> = None;
    for (in_tail, list) in [(false, &mut doc.score.head), (true, &mut doc.score.tail)] {
        let mut k = 0;
        while k < list.len() {
            if let Top::Block(b) = &list[k] {
                if b.head == TopHead::Header {
                    if first_at.is_none() {
                        first_at = Some((in_tail, k));
                        if let Top::Block(b) = &list[k] {
                            found.push(b.items.clone());
                        }
                        k += 1;
                        continue;
                    }
                    if let Top::Block(b) = list.remove(k) {
                        found.push(b.items);
                    }
                    continue;
                }
            }
            k += 1;
        }
    }
    let mut merged_score = false;
    let mut in_score: Vec<Vec<BlockItem>> = Vec::new();
    for t in doc.score.head.iter_mut().chain(doc.score.tail.iter_mut()) {
        let Top::Score(s) = t else { continue };
        s.items.retain(|e| match e {
            ScoreEntry::Block(b) if b.head == ScoreHead::Header => {
                in_score.push(b.items.clone());
                merged_score = true;
                false
            }
            _ => true,
        });
    }
    // LilyPond prints only `piece` and `opus` of a `\score`'s header (`print-all-headers` is
    // off by default); in the top-level header any other field would print in the title block.
    // Such a field may only repeat what the top-level header already says.
    let top_value = |name: &str| {
        found.iter().flatten().find_map(|x| match x {
            BlockItem::Assign(b) if b.name == name => Some(b.value.trim().to_string()),
            _ => None,
        })
    };
    let unprinted: Vec<Issue> = in_score
        .iter()
        .flatten()
        .filter_map(|x| match x {
            BlockItem::Assign(a)
                if !matches!(a.name.as_str(), "piece" | "opus" | "tagline")
                    && top_value(&a.name).as_deref() != Some(a.value.trim()) =>
            {
                Some(Issue::new("header.field").at(&a.name))
            }
            _ => None,
        })
        .collect();
    if !unprinted.is_empty() {
        return Err(unprinted.into());
    }
    found.extend(in_score);
    let merged = found.len() > 1;
    // One list of fields: comments as they come, each field once.
    let mut items: Vec<BlockItem> = Vec::new();
    for list in found {
        for it in list {
            match &it {
                BlockItem::Assign(a) => {
                    let same = items.iter().find_map(|x| match x {
                        BlockItem::Assign(b) if b.name == a.name => Some(b.value.clone()),
                        _ => None,
                    });
                    match same {
                        Some(v) if v.trim() == a.value.trim() => {}
                        Some(_) => {
                            return Err(Issue::new("header.collision").at(&a.name).into());
                        }
                        None => items.push(it),
                    }
                }
                BlockItem::Comment(_) => items.push(it),
                _ => return Err(Issue::new("header.field").at("\\header").into()),
            }
        }
    }
    let mut refused = Vec::new();
    let mut plain_made: Vec<(String, Vec<String>)> = Vec::new();
    let mut tagline = false;
    let mut tagline_changed = false;
    for it in &mut items {
        let BlockItem::Assign(a) = it else { continue };
        if a.name == "tagline" {
            tagline = true;
            if a.value.trim() != "##f" {
                a.value = "##f".to_string();
                tagline_changed = true;
            }
            continue;
        }
        if !HEADER_FIELDS.contains(&a.name.as_str()) {
            refused.push(Issue::new("header.field").at(&a.name));
            continue;
        }
        if plain_string(&a.value) {
            continue;
        }
        match single_run(&a.value, false) {
            Some((text, dropped)) => {
                a.value = quote(&text);
                plain_made.push((a.name.clone(), dropped));
            }
            None => refused.push(Issue::new("header.markup").at(&a.name)),
        }
    }
    if !refused.is_empty() {
        return Err(refused.into());
    }
    let has_title = items
        .iter()
        .any(|i| matches!(i, BlockItem::Assign(a) if a.name == "title"));
    let mut added_title = false;
    if !has_title {
        if let Some(title) = doc.title.as_deref().filter(|t| !t.trim().is_empty()) {
            let one_line: String = title
                .chars()
                .map(|c| if c == '\n' || c == '\r' { ' ' } else { c })
                .collect();
            items.insert(
                0,
                BlockItem::Assign(BlockAssign {
                    name: "title".to_string(),
                    value: quote(one_line.trim()),
                }),
            );
            added_title = true;
        }
    }
    if !tagline {
        items.push(BlockItem::Assign(BlockAssign {
            name: "tagline".to_string(),
            value: "##f".to_string(),
        }));
    }
    let block = Top::Block(TopBlock {
        head: TopHead::Header,
        items,
    });
    match first_at {
        Some((false, k)) => doc.score.head[k] = block,
        Some((true, k)) => doc.score.tail[k] = block,
        None => {
            // Before the file-head comments, as `order` places a moved header.
            doc.score.head.insert(0, block);
            doc.report.add("ly.header", None, Some("\\header"));
        }
    }
    if merged || merged_score {
        doc.report.add("ly.header", None, Some("\\header"));
    }
    // A field's markup written as its string: the field, then the formatting it lost.
    for (name, dropped) in &plain_made {
        let details: Vec<&str> = std::iter::once(name.as_str())
            .chain(dropped.iter().map(String::as_str))
            .collect();
        doc.report.add_details("ly.header_markup", &[], &details);
    }
    if !tagline || tagline_changed {
        doc.report.add("ly.tagline", None, None);
    }
    if added_title {
        doc.report.add("ly.title", None, None);
    }
    Ok(())
}

// ---- \score ---------------------------------------------------------------------------------

fn score_blocks(doc: &mut Doc<'_>) -> Result<(), LyError> {
    for t in doc.score.head.iter_mut().chain(doc.score.tail.iter_mut()) {
        let Top::Score(s) = t else { continue };
        let mut music: Vec<ScoreEntry> = Vec::new();
        let mut layout: Option<ScoreEntry> = None;
        let mut midi: Option<ScoreEntry> = None;
        let mut extra = false;
        for e in s.items.drain(..) {
            match &e {
                ScoreEntry::Item(Item::Comment(_)) => music.push(e),
                ScoreEntry::Item(_) => music.push(e),
                ScoreEntry::Block(b) => {
                    let slot = match b.head {
                        ScoreHead::Layout => &mut layout,
                        ScoreHead::Midi => &mut midi,
                        ScoreHead::Header => unreachable!("headers were merged"),
                    };
                    match slot {
                        Some(ScoreEntry::Block(kept)) => {
                            // A second empty block says nothing more.
                            if b.items.iter().any(|i| !matches!(i, BlockItem::Comment(_))) {
                                return Err(Issue::new("score.music").at("\\score").into());
                            }
                            kept.items.extend(b.items.iter().cloned());
                            extra = true;
                        }
                        _ => *slot = Some(e),
                    }
                }
            }
        }
        let n_music = music
            .iter()
            .filter(|e| !matches!(e, ScoreEntry::Item(Item::Comment(_))))
            .count();
        if n_music > 1 {
            return Err(Issue::new("score.music").at("\\score").into());
        }
        let mut added: Vec<&str> = Vec::new();
        let block = |head| {
            ScoreEntry::Block(ScoreBlock {
                kind: ariolos_score::model::BlockTag,
                head,
                items: Vec::new(),
            })
        };
        let layout = layout.unwrap_or_else(|| {
            added.push("\\layout");
            block(ScoreHead::Layout)
        });
        let midi = midi.unwrap_or_else(|| {
            added.push("\\midi");
            block(ScoreHead::Midi)
        });
        let before: Vec<ScoreEntry> = std::mem::take(&mut s.items);
        drop(before);
        s.items = music;
        s.items.push(layout);
        s.items.push(midi);
        for a in added {
            doc.report.add("ly.blocks", None, Some(a));
        }
        if extra {
            doc.report.add("ly.blocks", None, Some("\\score"));
        }
    }
    Ok(())
}

// ---- unused variables ------------------------------------------------------------------------

fn unused(doc: &mut Doc<'_>) {
    let score = &doc.score;
    let Some(block) = crate::transforms::tree::score_block(score) else {
        return;
    };
    // Variables the `\score` reaches, and the bars they name.
    let mut reached: HashSet<String> = HashSet::new();
    let mut bars: HashSet<(String, String)> = HashSet::new();
    let mut todo: Vec<String> = Vec::new();
    let look = |it: &Item, todo: &mut Vec<String>, bars: &mut HashSet<(String, String)>| {
        walk(it, &mut |x| match x {
            Item::Ref(r) => todo.push(r.name.clone()),
            Item::BarRef(r) => {
                bars.insert((r.stream.clone(), r.label.clone()));
            }
            _ => {}
        });
    };
    for it in crate::transforms::tree::score_music(block) {
        look(it, &mut todo, &mut bars);
    }
    while let Some(name) = todo.pop() {
        if !reached.insert(name.clone()) {
            continue;
        }
        if let Some(a) = crate::transforms::tree::assign(score, &name) {
            look(&a.value, &mut todo, &mut bars);
        }
    }
    // Bars refer to variables only as zero-length helpers, which `tree` wrote out.
    let mut removed: BTreeSet<String> = BTreeSet::new();
    for list in [&mut doc.score.head, &mut doc.score.tail] {
        let mut out = Vec::with_capacity(list.len());
        for t in list.drain(..) {
            match t {
                Top::Assign(a) if !reached.contains(&a.name) => {
                    walk(&a.value, &mut |x| {
                        if let Item::Comment(c) = x {
                            out.push(Top::Comment(c.clone()));
                        }
                    });
                    removed.insert(a.name);
                }
                other => out.push(other),
            }
        }
        *list = out;
    }
    // A removed bar's comments stay with the bars that stay.
    let left = crate::transforms::comments::rehome_comments(
        &mut doc.score.measures,
        &doc.score.streams,
        &|stream, label| bars.contains(&(stream.to_string(), label.to_string())),
    );
    crate::transforms::comments::keep_after_measures(&mut doc.score.tail, left);
    let mut gone_bars: Vec<(String, String)> = Vec::new();
    for m in &mut doc.score.measures {
        let label = m.label.clone();
        m.bars.retain(|stream, _| {
            let keep = bars.contains(&(stream.clone(), label.clone()));
            if !keep {
                gone_bars.push((stream.clone(), label.clone()));
            }
            keep
        });
    }
    if gone_bars.is_empty() && removed.is_empty() {
        return;
    }
    doc.score.measures.retain(|m| !m.bars.is_empty());
    let used: HashSet<&str> = doc
        .score
        .measures
        .iter()
        .flat_map(|m| m.bars.keys().map(String::as_str))
        .collect();
    let kept: Vec<String> = doc
        .score
        .streams
        .iter()
        .filter(|s| used.contains(s.as_str()))
        .cloned()
        .collect();
    doc.score.streams = kept;
    for name in removed {
        doc.report.add("ly.unused_removed", None, Some(&name));
    }
    for (stream, label) in gone_bars {
        doc.report.add(
            "ly.unused_removed",
            None,
            Some(&format!("{stream}.{label}")),
        );
    }
}

// ---- order ------------------------------------------------------------------------------------

/// The text of the line comment after the top-level definition of `name` on that definition's
/// last line (`melody = { … } % the tune`), as the model keeps comment texts.
fn same_line_comment(source: &str, name: &str) -> Option<String> {
    let toks = ariolos_lex::tokenize(source);
    let comment = |t: &ariolos_lex::Token| matches!(t.kind, Kind::LineComment | Kind::BlockComment);
    let mut depth = 0usize;
    let mut at = None;
    for (i, t) in toks.iter().enumerate() {
        if comment(t) {
            continue;
        }
        if depth == 0
            && t.text == name
            && toks[i + 1..]
                .iter()
                .find(|x| !comment(x))
                .is_some_and(|x| x.kind == Kind::Equals)
        {
            at = Some(i);
            break;
        }
        if crate::read::opens(t.kind) {
            depth += 1;
        } else if crate::read::closes(t.kind) {
            depth = depth.saturating_sub(1);
        }
    }
    // The end of the value: the first group closed back to the top level.
    let mut depth = 0usize;
    let mut opened = false;
    let mut end = None;
    for (j, t) in toks.iter().enumerate().skip(at? + 1) {
        if comment(t) {
            continue;
        }
        if crate::read::opens(t.kind) {
            depth += 1;
            opened = true;
        } else if crate::read::closes(t.kind) {
            depth = depth.saturating_sub(1);
            if depth == 0 && opened {
                end = Some(j + 1);
                break;
            }
        }
    }
    let t = toks.get(end?)?;
    (t.kind == Kind::LineComment && !t.nl).then(|| {
        t.text
            .strip_prefix('%')
            .unwrap_or(&t.text)
            .trim_end()
            .to_string()
    })
}

/// Where a top-level item belongs: 0 the head, then the tail in rank order.
fn rank(t: &Top) -> Option<u8> {
    Some(match t {
        Top::Comment(_) => return None,
        Top::Block(b) if b.head == TopHead::Header => 0,
        Top::Assign(a) if matches!(a.value, Item::Lyrics(_)) => 1,
        Top::Assign(a) if is_assembly(&a.value) => 2,
        Top::Assign(_) | Top::Expr(_) | Top::Block(_) => 2,
        Top::Score(_) => 3,
    })
}

/// Splits a list into (comment run, item) chunks; the comments after the last item are the
/// rest.
fn chunks(list: Vec<Top>) -> (Vec<(Vec<Top>, Top)>, Vec<Top>) {
    let mut out = Vec::new();
    let mut lead = Vec::new();
    for t in list {
        if matches!(t, Top::Comment(_)) {
            lead.push(t);
        } else {
            out.push((std::mem::take(&mut lead), t));
        }
    }
    (out, lead)
}

fn top_name(t: &Top) -> String {
    match t {
        Top::Assign(a) => a.name.clone(),
        Top::Block(b) => b.head.text().to_string(),
        Top::Score(_) => "\\score".to_string(),
        _ => String::new(),
    }
}

fn order(doc: &mut Doc<'_>) {
    let mut moved: Vec<String> = Vec::new();
    // The head keeps its comments and the header; a definition there moves to the tail with
    // the comment lines directly above it in the source, the rest stay.
    let (head_chunks, mut head_rest) = chunks(std::mem::take(&mut doc.score.head));
    let mut head_chunks: std::collections::VecDeque<(Vec<Top>, Top)> = head_chunks.into();
    let mut head: Vec<Top> = Vec::new();
    let mut to_tail: Vec<(Vec<Top>, Top)> = Vec::new();
    while let Some((lead, t)) = head_chunks.pop_front() {
        if rank(&t) == Some(0) {
            head.extend(lead);
            head.push(t);
        } else {
            // The comment after it on its own line goes with it, above it.
            let trailing = match &t {
                Top::Assign(a) => same_line_comment(doc.source, &a.name),
                _ => None,
            };
            let next = match head_chunks.front_mut() {
                Some((next_lead, _)) => next_lead,
                None => &mut head_rest,
            };
            let after = trailing
                .filter(|text| {
                    matches!(next.first(), Some(Top::Comment(c)) if c.block.is_none() && c.text == *text)
                })
                .map(|_| match next.remove(0) {
                    // directly above the definition now
                    Top::Comment(mut c) => {
                        c.blank_after = None;
                        Top::Comment(c)
                    }
                    other => other,
                });
            let split = match &t {
                Top::Assign(a) => {
                    lead.len() - crate::transforms::comments::run_above(doc.source, &lead, &a.name)
                }
                _ => lead
                    .iter()
                    .rposition(|c| matches!(c, Top::Comment(c) if c.blank_after.is_some()))
                    .map_or(0, |k| k + 1),
            };
            let mut lead = lead;
            let mut own = lead.split_off(split);
            own.extend(after);
            head.extend(lead);
            moved.push(top_name(&t));
            to_tail.push((own, t));
        }
    }
    head.extend(head_rest);
    let (tail_chunks, tail_rest) = chunks(std::mem::take(&mut doc.score.tail));
    let mut all: Vec<(Vec<Top>, Top)> = to_tail;
    for (lead, t) in tail_chunks {
        if rank(&t) == Some(0) {
            // First in the head: the printer writes comments directly above the header, where
            // they would read as its own instead of standing above the music.
            moved.push(top_name(&t));
            head.splice(0..0, lead.into_iter().chain([t]));
        } else {
            all.push((lead, t));
        }
    }
    let before: Vec<String> = all.iter().map(|(_, t)| top_name(t)).collect();
    all.sort_by_key(|(_, t)| rank(t).unwrap_or(2));
    let after: Vec<String> = all.iter().map(|(_, t)| top_name(t)).collect();
    if before != after {
        for (b, a) in before.iter().zip(&after) {
            if b != a {
                moved.push(a.clone());
            }
        }
    }
    let mut tail: Vec<Top> = Vec::new();
    for (lead, t) in all {
        tail.extend(lead);
        tail.push(t);
    }
    tail.extend(tail_rest);
    doc.score.head = head;
    doc.score.tail = tail;
    // What the printer reorders by itself: bars written by stream or out of measure order,
    // and definitions between the bars.
    let present: HashSet<String> = doc
        .score
        .head
        .iter()
        .chain(&doc.score.tail)
        .map(top_name)
        .collect();
    for (at, bar) in source_order_issues(doc) {
        // A variable removed as unused moves nowhere.
        if bar.is_some() || present.contains(&at) {
            doc.report.add("ly.reordered", bar.as_deref(), Some(&at));
        }
    }
    moved.sort();
    moved.dedup();
    for m in moved.iter().filter(|m| !m.is_empty()) {
        doc.report.add("ly.reordered", None, Some(m));
    }
}

/// `file.order` and `bar.grouping` of the source: the places whose order the printed model
/// changes, as (detail, bar label).
fn source_order_issues(doc: &Doc<'_>) -> Vec<(String, Option<String>)> {
    let Ok(ex) = ariolos_score::parse_export(doc.source) else {
        return Vec::new();
    };
    crate::strict::order_issues(doc.source, &ex.parsed)
        .into_iter()
        .filter_map(|i| {
            let at = i.at?;
            let bar = at
                .rsplit_once('.')
                .map(|(_, l)| l.to_string())
                .filter(|l| !l.is_empty() && l.bytes().all(|b| b.is_ascii_digit()));
            Some((at, bar))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_markup_with_one_string_is_plain() {
        let text = |v: &str| single_run(v, false).map(|(t, _)| t);
        assert_eq!(
            text("\\markup { \\center-column { \\abs-fontsize #20 \"I\" \\vspace #1 } }"),
            Some("I".to_string())
        );
        assert_eq!(
            text(
                "\\markup { \\column { \\abs-fontsize #20 \\fill-line { \"III\" } \\vspace #1 } }"
            ),
            Some("III".to_string())
        );
        assert_eq!(text("\\markup { \"A\" \"B\" }"), None);
        assert_eq!(text("\\markup { Sonata }"), None);
        assert_eq!(text("\\markup { \\fromproperty #'header:title }"), None);
        assert_eq!(text("\\markup \\with-color #red \"A\""), None);
    }

    #[test]
    fn strings_read_their_escapes_as_lilypond_does() {
        assert_eq!(string_text("Vln\\nI", false), Some("Vln\nI".into()));
        assert_eq!(
            string_text("A\\tB \\\"c\\\" \\\\ \\'", false),
            Some("A\tB \"c\" \\ '".into())
        );
        // Any other backslash stays.
        assert_eq!(string_text("a\\xb", false), Some("a\\xb".into()));
        assert_eq!(string_text("a\"b", false), None);
        assert_eq!(string_text("a\\", false), None);
        assert_eq!(string_text("a\nb", false), None);
        assert_eq!(string_text("a\nb", true), Some("a\nb".into()));
        let text = |v: &str| single_run(v, false).map(|(t, _)| t);
        assert_eq!(
            text("\\markup { \\bold \"Hello\\nWorld\" }"),
            Some("Hello\nWorld".into())
        );
        assert_eq!(text("\\markup \\italic \"A\\tB\""), Some("A\tB".into()));
        assert_eq!(text("\\markup \\italic \"a\\xb\""), Some("a\\xb".into()));
    }

    #[test]
    fn a_single_run_names_the_commands_it_drops() {
        let got = |v: &str| single_run(v, true);
        let own =
            |t: &str, d: &[&str]| Some((t.to_string(), d.iter().map(|s| s.to_string()).collect()));
        assert_eq!(
            got("\\markup { \\bold \"Refrain\" }"),
            own("Refrain", &["\\bold"])
        );
        assert_eq!(
            got("\\markup \\bold \\fontsize #2 { \\bold \"A\" }"),
            own("A", &["\\bold", "\\fontsize"])
        );
        assert_eq!(got("\\markup { \"A\" }"), own("A", &[]));
        // Bare words, joined by single spaces.
        assert_eq!(
            got("\\markup { \\bold Refrain }"),
            own("Refrain", &["\\bold"])
        );
        assert_eq!(
            got("\\markup { \\bold  2.   Strophe }"),
            own("2. Strophe", &["\\bold"])
        );
        assert_eq!(
            got("\\markup { \\column { Refrain } }"),
            own("Refrain", &["\\column"])
        );
        // A string and words, several strings, other commands, scheme, words a column sets
        // apart: not one run.
        for v in [
            "\\markup { \\column { 2. Strophe } }",
            "\\markup \\fill-line { A B }",
            "\\markup { \"A\" B }",
            "\\markup { \"A\" \"B\" }",
            "\\markup { \\box \"A\" }",
            "\\markup { \\musicglyph \"scripts.segno\" }",
            "\\markup \\with-color #red \"A\"",
            "\\markup { a\\bold b }",
            "\\markup { $x }",
            "\\markup { }",
        ] {
            assert_eq!(got(v), None, "{v}");
        }
    }
}
