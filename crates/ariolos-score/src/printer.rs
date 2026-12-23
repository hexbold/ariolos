//! Score model to barwise LilyPond in the house format.
//!
//! Deterministic: the same model always prints the same text. Layout rules:
//!
//! - `\version` and `\language "english"` first, then the head items, then one block per
//!   measure, then the tail (assemblies, lyrics, `\score`).
//! - A measure block prints every stream's bar variable on one line (`prefix.label = { }`)
//!   in stream order, each preceded by its own comment lines. Events that start at the same
//!   moment share a text column across the block; zero-length items (grace notes, clef or
//!   layout commands, level-2 verbatim) are glued to the event that follows them.
//! - Every note, rest and chord carries an explicit duration; spellings are canonical.
//!
//! Widths and padding count Unicode scalar values, and whitespace is Unicode `White_Space` plus
//! the separators U+001C to U+001F.

use std::collections::BTreeMap;

use crate::frac::Frac;
use crate::model::*;
use crate::vocab::{abbreviation_for, dur_text, is_timed, item_length, pitch_text};
use crate::PrintError;

/// Column limit of free-context text.
pub const WIDTH: usize = 100;

// ---- text helpers ---------------------------------------------------------------------------------

/// Whitespace: Unicode `White_Space` plus the separators U+001C to U+001F.
fn is_space(c: char) -> bool {
    matches!(c, '\u{9}'..='\u{d}' | '\u{1c}'..='\u{20}' | '\u{85}' | '\u{a0}' | '\u{1680}'
        | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}')
}

fn trim_space(s: &str) -> &str {
    s.trim_matches(is_space)
}

fn trim_space_end(s: &str) -> &str {
    s.trim_end_matches(is_space)
}

fn width(s: &str) -> usize {
    s.chars().count()
}

/// `s` padded with spaces on the right to `to` characters.
fn pad_right(s: &str, to: usize) -> String {
    let mut out = s.to_string();
    out.extend(std::iter::repeat_n(' ', to.saturating_sub(width(s))));
    out
}

fn pad(n: usize) -> String {
    " ".repeat(n)
}

/// LilyPond string literal that LilyPond reads back as `s`: a backslash and
/// a quote escaped, a line feed and a tab as `\n` and `\t` (the parser's `unquote`).
pub fn quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Insertion-ordered string-keyed map: re-inserting keeps the first position.
struct Ordered<V> {
    entries: Vec<(String, V)>,
}

impl<V> Ordered<V> {
    fn new() -> Self {
        Ordered {
            entries: Vec::new(),
        }
    }

    fn insert(&mut self, key: &str, value: V) {
        match self.entries.iter_mut().find(|(k, _)| k == key) {
            Some(slot) => slot.1 = value,
            None => self.entries.push((key.to_string(), value)),
        }
    }

    fn get(&self, key: &str) -> Option<&V> {
        self.entries.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }
}

// ---- whole file -----------------------------------------------------------------------------------

/// Prints a whole score.
pub fn print_score(m: &Score) -> Result<String, PrintError> {
    let mut head = Vec::new();
    if let Some(version) = m.lilypond_version.as_deref().filter(|v| !v.is_empty()) {
        head.push(format!("\\version {}", quote(version)));
    }
    head.push("\\language \"english\"".to_string());
    let mut body = top_items(&m.head)?;
    for meas in &m.measures {
        body.push(print_measure(meas, &m.streams)?);
    }
    body.extend(top_items(&m.tail)?);
    let mut text = head.join("\n");
    for chunk in body {
        text.push_str("\n\n");
        text.push_str(&chunk);
    }
    text.push('\n');
    Ok(text)
}

/// Top-level items to text chunks (a comment run joins the item it precedes).
fn top_items(items: &[Top]) -> Result<Vec<String>, PrintError> {
    let mut chunks = Vec::new();
    let mut lead: Vec<String> = Vec::new();
    for it in items {
        if let Top::Comment(c) = it {
            lead.push(comment_line(c));
            if c.blank_after.is_some() {
                chunks.push(lead.join("\n"));
                lead.clear();
            }
            continue;
        }
        lead.push(top_item(it)?);
        chunks.push(lead.join("\n"));
        lead.clear();
    }
    if !lead.is_empty() {
        chunks.push(lead.join("\n"));
    }
    Ok(chunks)
}

fn comment_line(c: &Comment) -> String {
    if c.block.is_some() {
        format!("%{{ {} %}}", c.text)
    } else {
        format!("%{}", c.text)
    }
}

fn top_item(it: &Top) -> Result<String, PrintError> {
    match it {
        Top::Comment(c) => Ok(comment_line(c)),
        Top::Assign(a) => Ok(format!("{} = {}", a.name, render(&a.value, 0)?)),
        Top::Block(b) => Ok(format!(
            "{} {}",
            b.head.text(),
            render_block(&b.items, 0, b.head == TopHead::Header)
        )),
        Top::Score(s) => {
            let mut lines = vec!["\\score {".to_string()];
            for x in &s.items {
                match x {
                    ScoreEntry::Block(b) => lines.push(format!(
                        "  {} {}",
                        b.head.text(),
                        render_block(&b.items, 2, false)
                    )),
                    ScoreEntry::Item(Item::Comment(c)) => {
                        lines.push(format!("  {}", comment_line(c)))
                    }
                    ScoreEntry::Item(it) => lines.push(format!("  {}", render(it, 2)?)),
                }
            }
            lines.push("}".to_string());
            Ok(lines.join("\n"))
        }
        Top::Expr(e) => render(&e.value, 0),
    }
}

// ---- measures -------------------------------------------------------------------------------------

/// Prints one measure label across `streams` (bar-local print): the block that
/// [`print_score`] emits for it. A single stream prints that bar alone.
pub fn print_measure(meas: &Measure, streams: &[String]) -> Result<String, PrintError> {
    let rows: Vec<(String, &Bar)> = streams
        .iter()
        .filter_map(|s| {
            meas.bars
                .get(s)
                .map(|bar| (format!("{s}.{}", meas.label), bar))
        })
        .collect();
    let namew = rows
        .iter()
        .map(|(n, _)| width(n))
        .max()
        .ok_or(PrintError::EmptyMeasure)?;
    let mut heads: Ordered<String> = Ordered::new();
    let mut cells: Ordered<Vec<(Frac, String)>> = Ordered::new();
    for (name, bar) in &rows {
        let Bar::Structured(bar) = bar else { continue };
        let drum = if bar.mode.is_some() {
            "\\drummode "
        } else {
            ""
        };
        heads.insert(name, format!("{} = {drum}", pad_right(name, namew)));
        cells.insert(name, bar_cells(bar)?);
    }
    // Opening braces share a column too (a \drummode bar has a longer head).
    let mut headw = heads
        .entries
        .iter()
        .map(|(_, h)| width(h))
        .max()
        .unwrap_or(0);
    for (_, h) in heads.entries.iter_mut() {
        *h = format!("{}{{ ", pad_right(h, headw));
    }
    headw += 2;
    let bodies = align(&cells);
    let bodyw = bodies
        .entries
        .iter()
        .map(|(_, b)| width(b))
        .max()
        .unwrap_or(0);
    let mut lines: Vec<String> = Vec::new();
    for (name, bar) in &rows {
        for c in bar.comments() {
            lines.push(format!("%{c}"));
        }
        let mut line = match bar {
            Bar::TextOnly(b) => format!("{} = {}", pad_right(name, namew), b.lily),
            Bar::Structured(_) => {
                let head = heads.get(name).map(String::as_str).unwrap_or("");
                let body = bodies.get(name).map(String::as_str).unwrap_or("");
                format!("{}{} }}", pad_right(head, headw), pad_right(body, bodyw))
            }
        };
        match bar.trailing_comment() {
            Some(t) => {
                line.push_str(" %");
                line.push_str(t);
                lines.push(line);
            }
            None => lines.push(trim_space_end(&line).to_string()),
        }
    }
    Ok(lines.join("\n"))
}

/// (onset, text) cells of one bar; zero-length items glue to the event that follows.
fn bar_cells(bar: &StructuredBar) -> Result<Vec<(Frac, String)>, PrintError> {
    let mut cells = Vec::new();
    let mut t = Frac::ZERO;
    let mut glue: Vec<String> = Vec::new();
    for it in &bar.items {
        let txt = item_text(it)?;
        let length = item_length(it)?;
        if length.is_zero() && !is_timed(it) {
            glue.push(txt);
            continue;
        }
        glue.push(txt);
        cells.push((t, glue.join(" ")));
        glue.clear();
        t = t.checked_add(length).ok_or(PrintError::Overflow)?;
    }
    if !glue.is_empty() {
        cells.push((t, glue.join(" ")));
    }
    Ok(cells)
}

/// Places cells so that equal onsets share a column across rows.
fn align(cells: &Ordered<Vec<(Frac, String)>>) -> Ordered<String> {
    let mut onsets: Vec<Frac> = cells
        .entries
        .iter()
        .flat_map(|(_, cs)| cs.iter().map(|(t, _)| *t))
        .collect();
    onsets.sort();
    onsets.dedup();
    let by_row: Vec<BTreeMap<Frac, String>> = cells
        .entries
        .iter()
        .map(|(_, cs)| {
            let mut row: BTreeMap<Frac, String> = BTreeMap::new();
            for (t, txt) in cs {
                row.entry(*t)
                    .and_modify(|s| {
                        s.push(' ');
                        s.push_str(txt);
                    })
                    .or_insert_with(|| txt.clone());
            }
            row
        })
        .collect();
    let mut cursor = vec![0usize; by_row.len()];
    let mut out: Vec<String> = vec![String::new(); by_row.len()];
    let mut len = vec![0usize; by_row.len()];
    for t in &onsets {
        let rows: Vec<usize> = (0..by_row.len())
            .filter(|&r| by_row[r].contains_key(t))
            .collect();
        let col = rows.iter().map(|&r| cursor[r]).max().unwrap_or(0);
        for &r in &rows {
            if len[r] < col {
                out[r].extend(std::iter::repeat_n(' ', col - len[r]));
            }
            out[r].push_str(&by_row[r][t]);
            len[r] = width(&out[r]);
            cursor[r] = len[r] + 1;
        }
    }
    let mut result = Ordered::new();
    for ((name, _), text) in cells.entries.iter().zip(out) {
        result.insert(name, text);
    }
    result
}

// ---- events ---------------------------------------------------------------------------------------

fn dir_prefix(dir: Option<Dir>) -> &'static str {
    match dir {
        Some(Dir::Up) => "^",
        Some(Dir::Down) => "_",
        None => "",
    }
}

/// Post-events as text (the string after a note head and duration).
pub fn post_text(post: &[Post]) -> String {
    let mut out = String::new();
    let mut spaced = false;
    for p in post {
        let (s, spaces_next) = match p {
            Post::Tie { dir } => (format!("{}~", dir_prefix(*dir)), false),
            Post::Slur { value, dir } => (format!("{}{}", dir_prefix(*dir), value.text()), false),
            Post::PhrasingSlur { value, dir } => {
                (format!("{}\\{}", dir_prefix(*dir), value.text()), false)
            }
            Post::Beam { value } => (value.text().to_string(), false),
            Post::Dynamic { value, dir } | Post::Hairpin { value, dir } => {
                (format!("{}\\{value}", dir_prefix(*dir)), false)
            }
            Post::Command { name, dir } => (format!("{}\\{name}", dir_prefix(*dir)), false),
            Post::Articulation { name, dir } => (
                match abbreviation_for(name) {
                    Some(abbr) => format!("{}{abbr}", direction_or_dash(*dir)),
                    None => format!("{}\\{name}", dir_prefix(*dir)),
                },
                false,
            ),
            Post::Fingering { value, dir } => {
                let v = match value {
                    FingeringValue::Number(n) => n.to_string(),
                    FingeringValue::Text(t) => t.clone(),
                };
                (format!("{}{v}", direction_or_dash(*dir)), false)
            }
            Post::StringNumber { value } => (format!("\\{value}"), false),
            Post::Text { text, dir } => {
                (format!("{}{}", direction_or_dash(*dir), quote(text)), false)
            }
            Post::Markup { lily, dir } => (format!("{}{lily}", direction_or_dash(*dir)), true),
            Post::Verbatim { lily } => (lily.clone(), true),
        };
        // A markup or verbatim post-event may end in a word; keep the next one apart.
        if spaced {
            out.push(' ');
        }
        out.push_str(&s);
        spaced = spaces_next;
    }
    out
}

fn direction_or_dash(dir: Option<Dir>) -> &'static str {
    match dir {
        Some(Dir::Up) => "^",
        Some(Dir::Down) => "_",
        None => "-",
    }
}

fn dur_with_tremolo(dur: &Duration, tremolo: Option<u32>) -> String {
    let mut s = dur_text(dur);
    if let Some(t) = tremolo {
        s.push(':');
        if t != 0 {
            s.push_str(&t.to_string());
        }
    }
    s
}

fn accidental_mark(a: Option<Accidental>) -> &'static str {
    match a {
        Some(Accidental::Force) => "!",
        Some(Accidental::Cautionary) => "?",
        None => "",
    }
}

fn head_text(
    drum: &Option<String>,
    pitch: &Option<Pitch>,
    acc: Option<Accidental>,
) -> Result<String, PrintError> {
    if let Some(d) = drum {
        return Ok(d.clone());
    }
    let p = pitch.as_ref().ok_or(PrintError::MissingPitch)?;
    Ok(format!("{}{}", pitch_text(p, true), accidental_mark(acc)))
}

fn posts(post: &Option<Vec<Post>>) -> String {
    post_text(post.as_deref().unwrap_or(&[]))
}

/// One bar or free-context item as single-line LilyPond.
pub fn item_text(it: &Item) -> Result<String, PrintError> {
    Ok(match it {
        Item::Note(n) => format!(
            "{}{}{}",
            head_text(&n.drum, &n.pitch, n.accidental)?,
            dur_with_tremolo(&n.dur, n.tremolo),
            posts(&n.post)
        ),
        Item::Rest(r) => match &r.position {
            Some(p) => format!(
                "{}{}\\rest{}",
                pitch_text(p, true),
                dur_with_tremolo(&r.dur, None),
                posts(&r.post)
            ),
            None => format!("r{}{}", dur_with_tremolo(&r.dur, None), posts(&r.post)),
        },
        Item::Mrest(r) => format!("R{}{}", dur_with_tremolo(&r.dur, None), posts(&r.post)),
        Item::Skip(r) => format!("s{}{}", dur_with_tremolo(&r.dur, None), posts(&r.post)),
        Item::Chord(c) => {
            let mut notes = Vec::new();
            for n in &c.notes {
                let mut parts: Vec<String> = n.pre.clone().unwrap_or_default();
                parts.push(format!(
                    "{}{}",
                    head_text(&n.drum, &n.pitch, n.accidental)?,
                    posts(&n.post)
                ));
                notes.push(parts.join(" "));
            }
            format!(
                "<{}>{}{}",
                notes.join(" "),
                dur_with_tremolo(&c.dur, c.tremolo),
                posts(&c.post)
            )
        }
        Item::Tuplet(t) => {
            let span = t
                .span
                .as_ref()
                .map(|s| format!(" {}", dur_text(s)))
                .unwrap_or_default();
            format!(
                "\\tuplet {}/{}{span} {{ {} }}{}",
                t.ratio[0],
                t.ratio[1],
                items_text(&t.items)?,
                posts(&t.post)
            )
        }
        Item::Grace(g) => {
            if g.braced.is_none() {
                format!("\\{} {{ {} }}", g.kind.name(), items_text(&g.items)?)
            } else {
                format!("\\{} {}", g.kind.name(), items_text(&g.items)?)
            }
        }
        Item::AfterGrace(a) => {
            let frac = a
                .fraction
                .map(|[n, m]| format!("{n}/{m} "))
                .unwrap_or_default();
            let inner = items_text(&a.items)?;
            let graces = if a.braced.is_none() {
                format!("{{ {inner} }}")
            } else {
                inner
            };
            format!("\\afterGrace {frac}{} {graces}", item_text(&a.main)?)
        }
        Item::Sim(g) => {
            let mut parts = Vec::new();
            for x in &g.items {
                parts.push(if matches!(x, Item::VoiceSep(_)) {
                    "\\\\".to_string()
                } else {
                    item_text(x)?
                });
            }
            format!("<< {} >>", parts.join(" "))
        }
        Item::Seq(g) => {
            if g.items.is_empty() {
                "{ }".to_string()
            } else {
                format!("{{ {} }}", items_text(&g.items)?)
            }
        }
        Item::Clef(c) => {
            let plain = !c.value.is_empty() && c.value.bytes().all(|b| b.is_ascii_alphabetic());
            format!(
                "\\clef {}",
                if plain {
                    c.value.clone()
                } else {
                    quote(&c.value)
                }
            )
        }
        Item::Key(k) => format!("\\key {} \\{}", pitch_text(&k.tonic, false), k.mode),
        Item::Time(t) => format!("\\time {}", t.value),
        Item::Tempo(t) => {
            let mut s = "\\tempo".to_string();
            if let Some(text) = &t.text {
                s.push(' ');
                s.push_str(&quote(text));
            } else if let Some(lily) = &t.text_lily {
                s.push(' ');
                s.push_str(lily);
            }
            if let Some(unit) = &t.unit {
                let bpm = t.bpm.as_ref().ok_or(PrintError::MissingBpm)?;
                let bpm: Vec<String> = bpm.values().iter().map(i64::to_string).collect();
                s.push_str(&format!(" {} = {}", dur_text(unit), bpm.join("-")));
            }
            s
        }
        Item::Partial(p) => format!("\\partial {}", dur_text(&p.dur)),
        Item::Barline(b) => format!("\\bar {}", quote(&b.value)),
        Item::Barcheck(_) => "|".to_string(),
        Item::Ottava(o) => format!("\\ottava #{}", o.value),
        Item::Change(c) => format!("\\change {} = {}", c.context, quote(&c.to)),
        Item::Mark(_) => "\\mark \\default".to_string(),
        Item::Command(c) => format!("\\{}", c.name),
        Item::Transposition(t) => format!("\\transposition {}", pitch_text(&t.pitch, true)),
        Item::Verbatim(v) => v.lily.clone(),
        Item::Comment(c) => format!("%{{ {} %}}", trim_space(&c.text)),
        Item::BarRef(b) => format!("\\{}.{}", b.stream, b.label),
        Item::Ref(r) => format!("\\{}", r.name),
        Item::VoiceSep(_) => "\\\\".to_string(),
        Item::Context(_)
        | Item::Repeat(_)
        | Item::Lyrics(_)
        | Item::Lyricsto(_)
        | Item::Addlyrics(_)
        | Item::Mode(_) => {
            let r = render(it, 0)?;
            if r.contains('\n') {
                return Err(PrintError::NotOneLine);
            }
            r
        }
    })
}

/// Items joined by single spaces.
pub fn items_text(items: &[Item]) -> Result<String, PrintError> {
    let mut parts = Vec::with_capacity(items.len());
    for x in items {
        parts.push(item_text(x)?);
    }
    Ok(parts.join(" "))
}

// ---- free-context rendering -----------------------------------------------------------------------

fn is_blocky(it: &Item) -> bool {
    matches!(
        it,
        Item::Context(_)
            | Item::Sim(_)
            | Item::Seq(_)
            | Item::Repeat(_)
            | Item::Lyrics(_)
            | Item::Lyricsto(_)
            | Item::Addlyrics(_)
            | Item::Mode(_)
            | Item::Comment(_)
    )
}

fn inline_all(items: &[Item]) -> Result<Vec<Option<String>>, PrintError> {
    items.iter().map(inline).collect()
}

fn all_present(parts: Vec<Option<String>>) -> Option<Vec<String>> {
    parts.into_iter().collect()
}

/// Single-line text of a free-context node, or `None` when it needs several lines.
fn inline(node: &Item) -> Result<Option<String>, PrintError> {
    Ok(match node {
        Item::Comment(_) => None,
        Item::Seq(g) => {
            let parts = inline_all(&g.items)?;
            let nested = g
                .items
                .iter()
                .any(|x| matches!(x, Item::Context(_) | Item::Sim(_)));
            match all_present(parts) {
                Some(p) if !nested => Some(if p.is_empty() {
                    "{ }".to_string()
                } else {
                    format!("{{ {} }}", p.join(" "))
                }),
                _ => None,
            }
        }
        Item::Sim(g) => {
            let parts = inline_all(&g.items)?;
            let nested = g.items.iter().any(|x| matches!(x, Item::Context(_)));
            match all_present(parts) {
                Some(p) if !nested => Some(format!("<< {} >>", p.join(" "))),
                _ => None,
            }
        }
        Item::Context(c) => {
            if c.with
                .as_ref()
                .is_some_and(|w| w.iter().any(|x| matches!(x, BlockItem::Comment(_))))
            {
                return Ok(None);
            }
            inline(&c.music)?.map(|m| format!("{} {m}", context_head(c, 0)))
        }
        Item::Repeat(r) => {
            let Some(music) = inline(&r.music)? else {
                return Ok(None);
            };
            let mut s = format!("{} {music}", repeat_head(r));
            if let Some(alternatives) = &r.alternatives {
                let Some(alts) = all_present(inline_all(alternatives)?) else {
                    return Ok(None);
                };
                s.push_str(&format!(" \\alternative {{ {} }}", alts.join(" ")));
            }
            Some(s)
        }
        Item::Lyrics(l) => {
            if l.items.iter().any(|x| matches!(x, Syllable::Comment(_))) {
                return Ok(None);
            }
            let syllables: Vec<String> = l.items.iter().map(syllable).collect();
            Some(format!(
                "{} {{ {} }}",
                lyrics_keyword(l),
                syllables.join(" ")
            ))
        }
        Item::Lyricsto(l) => {
            inline(&l.music)?.map(|m| format!("\\lyricsto {} {m}", quote(&l.voice)))
        }
        Item::Addlyrics(l) => inline(&l.music)?.map(|m| format!("\\addlyrics {m}")),
        Item::Mode(m) => inline(&m.music)?.map(|s| format!("\\{} {s}", m.mode.name())),
        other => Some(item_text(other)?),
    })
}

/// Free-context node to text; continuation lines are indented by `ind` spaces.
pub fn render(node: &Item, ind: usize) -> Result<String, PrintError> {
    if let Some(s) = inline(node)? {
        if ind + width(&s) <= WIDTH {
            return Ok(s);
        }
    }
    let margin = pad(ind);
    Ok(match node {
        Item::Seq(g) => format!("{{\n{}\n{margin}}}", children(&g.items, ind + 2, true)?),
        Item::Sim(g) => format!("<<\n{}\n{margin}>>", children(&g.items, ind + 2, false)?),
        Item::Context(c) => format!("{} {}", context_head(c, ind), render(&c.music, ind)?),
        Item::Repeat(r) => {
            let mut s = format!("{} {}", repeat_head(r), render(&r.music, ind)?);
            if let Some(alternatives) = &r.alternatives {
                s.push_str(&format!(
                    " \\alternative {{\n{}\n{margin}}}",
                    children(alternatives, ind + 2, false)?
                ));
            }
            s
        }
        Item::Lyrics(l) => format!(
            "{} {{\n{}\n{margin}}}",
            lyrics_keyword(l),
            lyric_lines(&l.items, ind + 2)
        ),
        Item::Lyricsto(l) => format!("\\lyricsto {} {}", quote(&l.voice), render(&l.music, ind)?),
        Item::Addlyrics(l) => format!("\\addlyrics {}", render(&l.music, ind)?),
        Item::Mode(m) => format!("\\{} {}", m.mode.name(), render(&m.music, ind)?),
        Item::Comment(c) => comment_line(c),
        other => item_text(other)?,
    })
}

fn children(items: &[Item], ind: usize, packed: bool) -> Result<String, PrintError> {
    fn flush(lines: &mut Vec<String>, cur: &mut Vec<String>, bars: &mut usize, margin: &str) {
        if !cur.is_empty() {
            lines.push(format!("{margin}{}", cur.join(" ")));
        }
        cur.clear();
        *bars = 0;
    }

    let margin = pad(ind);
    let mut lines: Vec<String> = Vec::new();
    let mut cur: Vec<String> = Vec::new();
    let mut bars = 0usize;
    for x in items {
        if let Item::Comment(c) = x {
            flush(&mut lines, &mut cur, &mut bars, &margin);
            lines.push(format!("{margin}{}", comment_line(c)));
            continue;
        }
        let single = inline(x)?;
        let Some(s) = single.filter(|_| packed && !is_blocky(x)) else {
            flush(&mut lines, &mut cur, &mut bars, &margin);
            lines.push(format!("{margin}{}", render(x, ind)?));
            continue;
        };
        if matches!(x, Item::BarRef(_))
            && !cur.is_empty()
            && !cur.iter().any(|c| c.starts_with('\\') && c.contains('.'))
            && bars == 0
        {
            flush(&mut lines, &mut cur, &mut bars, &margin);
        }
        if !cur.is_empty() {
            let joined: usize = cur.iter().map(|c| width(c) + 1).sum::<usize>() + width(&s);
            if ind + joined > WIDTH {
                flush(&mut lines, &mut cur, &mut bars, &margin);
            }
        }
        cur.push(s);
        if matches!(x, Item::Barcheck(_)) {
            bars += 1;
            if bars >= 4 {
                flush(&mut lines, &mut cur, &mut bars, &margin);
            }
        }
    }
    flush(&mut lines, &mut cur, &mut bars, &margin);
    Ok(lines.join("\n"))
}

fn context_head(c: &Context, ind: usize) -> String {
    let mut s = format!("\\{} {}", c.keyword.name(), c.context);
    if let Some(name) = &c.name {
        s.push_str(" = ");
        s.push_str(&quote(name));
    }
    if let Some(with) = &c.with {
        s.push_str(" \\with ");
        s.push_str(&render_block(with, ind, false));
    }
    s
}

fn repeat_head(r: &Repeat) -> String {
    let mut s = format!("\\repeat {}", r.kind);
    if let Some(count) = r.count {
        s.push_str(&format!(" {count}"));
    }
    s
}

fn lyrics_keyword(l: &Lyrics) -> String {
    format!("\\{}", l.keyword.map_or("lyricmode", |k| k.name()))
}

fn syllable(x: &Syllable) -> String {
    match x {
        Syllable::Comment(c) => format!("%{{ {} %}}", trim_space(&c.text)),
        Syllable::Lily(l) => l.lily.clone(),
        Syllable::Skip(_) => "_".to_string(),
        Syllable::Text(t) => {
            let mut s = t.text.clone();
            if let Some(d) = &t.dur {
                s.push_str(&dur_text(d));
            }
            if t.hyphen.is_some() {
                s.push_str(" --");
            }
            if t.extender.is_some() {
                s.push_str(" __");
            }
            s
        }
    }
}

fn syllable_comment_line(c: &SyllableComment) -> String {
    if c.block.is_some() {
        format!("%{{ {} %}}", c.text)
    } else {
        format!("%{}", c.text)
    }
}

fn lyric_lines(items: &[Syllable], ind: usize) -> String {
    let margin = pad(ind);
    let mut lines: Vec<String> = Vec::new();
    let mut cur: Vec<String> = Vec::new();
    for x in items {
        if let Syllable::Comment(c) = x {
            if !cur.is_empty() {
                lines.push(format!("{margin}{}", cur.join(" ")));
                cur.clear();
            }
            lines.push(format!("{margin}{}", syllable_comment_line(c)));
            continue;
        }
        let s = syllable(x);
        if !cur.is_empty() {
            let joined: usize = cur.iter().map(|c| width(c) + 1).sum::<usize>() + width(&s);
            if ind + joined > WIDTH - 10 {
                lines.push(format!("{margin}{}", cur.join(" ")));
                cur.clear();
            }
        }
        cur.push(s);
    }
    if !cur.is_empty() {
        lines.push(format!("{margin}{}", cur.join(" ")));
    }
    lines.join("\n")
}

fn block_item(x: &BlockItem, ind: usize) -> String {
    match x {
        BlockItem::Assign(a) => format!("{} = {}", a.name, a.value),
        BlockItem::Verbatim(v) => v.lily.clone(),
        BlockItem::Comment(c) => comment_line(c),
        BlockItem::Block(b) => format!("{} {}", b.head, render_block(&b.items, ind, false)),
    }
}

/// `{ ... }` block of assignments, verbatim runs, comments and nested blocks.
pub fn render_block(items: &[BlockItem], ind: usize, multiline: bool) -> String {
    if items.is_empty() {
        return "{}".to_string();
    }
    let complex = items
        .iter()
        .any(|x| matches!(x, BlockItem::Comment(_) | BlockItem::Block(_)));
    if !multiline && !complex {
        let parts: Vec<String> = items.iter().map(|x| block_item(x, ind)).collect();
        let s = format!("{{ {} }}", parts.join(" "));
        if ind + width(&s) <= WIDTH {
            return s;
        }
    }
    let margin = pad(ind + 2);
    let lines: Vec<String> = items
        .iter()
        .map(|x| format!("{margin}{}", block_item(x, ind + 2)))
        .collect();
    format!("{{\n{}\n{}}}", lines.join("\n"), pad(ind))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whitespace_set() {
        // Every code point that counts as whitespace.
        let expected: Vec<u32> = vec![
            0x9, 0xa, 0xb, 0xc, 0xd, 0x1c, 0x1d, 0x1e, 0x1f, 0x20, 0x85, 0xa0, 0x1680, 0x2000,
            0x2001, 0x2002, 0x2003, 0x2004, 0x2005, 0x2006, 0x2007, 0x2008, 0x2009, 0x200a, 0x2028,
            0x2029, 0x202f, 0x205f, 0x3000,
        ];
        let ours: Vec<u32> = (0..=0x10ffff)
            .filter_map(char::from_u32)
            .filter(|c| is_space(*c))
            .map(u32::from)
            .collect();
        assert_eq!(ours, expected);
        assert_eq!(trim_space("\u{a0} x \u{1f}"), "x");
        assert_eq!(trim_space_end(" x \u{3000}"), " x");
    }

    #[test]
    fn quoting_and_padding() {
        assert_eq!(quote("a\"b\\c"), "\"a\\\"b\\\\c\"");
        assert_eq!(pad_right("ab", 4), "ab  ");
        assert_eq!(pad_right("abcd", 2), "abcd");
        assert_eq!(pad_right("\u{1d11e}e\u{301}", 4), "\u{1d11e}e\u{301} ");
        assert_eq!(width("\u{1d11e}e\u{301}"), 3);
    }

    #[test]
    fn ordered_map_keeps_first_position() {
        let mut m = Ordered::new();
        m.insert("b", 1);
        m.insert("a", 2);
        m.insert("b", 3);
        assert_eq!(m.entries, vec![("b".to_string(), 3), ("a".to_string(), 2)]);
        assert_eq!(m.get("a"), Some(&2));
    }
}
