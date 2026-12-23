//! T12, comments: comments where strict notation puts them.
//!
//! - Bar headers (`% === BAR 12 === a minor: i`, `% === TAKT 12 === …`, also with more `=`
//!   around them) become `% a minor: i`; an empty one is dropped. The label says the bar
//!   number now. A range on its first bar keeps its end: `% === BAR 5-8 === Theme`
//!   becomes `% Bars 5-8: Theme` (`Takte` for `TAKT`, the header's dash), in the labels the
//!   bars have now; when they no longer follow each other, the range goes with the decoration
//!   (the measures of a bar variable cut into several follow its first one). A header of other
//!   bars (`=== BAR 2 === …` on bar 3) keeps its numbers, `% Bar 2: …`. Outside the bars a
//!   header keeps its numbers (`% Bars 1-2: Intro`, `% Bar 3: x`), in labels now, read as bars
//!   of every stream (they must agree). On bar `0`, `% === PICKUP === text` (also `AUFTAKT`,
//!   `ANACRUSIS`) becomes `% text`; a header that names its own bar, `% === INTRO 1 (bar 17)
//!   === F: I` on the bar the source calls 17, becomes `% INTRO 1: F: I`.
//! - Bar numbers after a relabelling (some first use got another label; bars used again are
//!   copies with labels of their own): every `bar 17` / `bars 17-20` / `bars 17 and 18` (also
//!   `Bar`, `Takt`, `Takte`, `Takten`, `T.`, `measure(s)`, `m.`, `mm.`; a list only after a
//!   plural) in a bar's comment, read as bars of its stream in the source, and a `(17)` or
//!   `(17-20)` that names the bar itself (`=== MODULATION (17) ===`) is written in the labels
//!   now (`Doc::first_uses`), each number mapped once, the dash kept. When one names a bar
//!   without a label now, or a singular is followed by a list (`bar 17, 3 voices`), none is,
//!   so a comment never mixes the two numberings. Any other number stays as written.
//! - Measure comments: the comment lines above each of a measure's bar variables, and those
//!   inside a bar's braces, become one block in stream order above the measure's first printed
//!   bar variable (the parser attaches them there again), inside a bar in written order. In
//!   that block a line that a line of an earlier stream says too goes and stands for both: the
//!   same text (a banner by its title), never only its start, which says less. In a measure of
//!   several streams, each line gets the names of the streams that had it in front, `% [bass]
//!   D: V`, `% [fl, ob] tacet`, when lines of more than one stream stay or when its stream's
//!   banner went above its assembly; not a line every stream of the measure had, not one that
//!   names its stream (or streams) already, and not the first stream's in a source written
//!   measure by measure (it reads as the measure's own; in a source that lists that stream in
//!   a section of its own it is named too). `%@` lines, banners (a measure's form labels),
//!   rules and empty lines are never named.
//! - Stream banners ([`stream_banners`], on the model as read): in a source that lists a
//!   stream's bars in a section of their own (its first bar after bars of later measures; the
//!   first stream when its bars come in a row), a banner at the top of each such stream's first
//!   bar (`% ==== CELLO ====`, a box of rule lines), with the lines under it before the bar's
//!   header up to a line shaped like a banner (the measure's form label, `% --- Verse ---`), is
//!   about the stream, not that measure: it goes directly above the assembly that shows the
//!   stream, when another section has a banner of the same shape or its title names the stream
//!   (its name, its assembly's, its staff's instrument; for a later stream's section its first
//!   words will do, `BRASS (chorale in the refrain)`). The first stream's banner may also be
//!   the head's last comment, a line of its own a blank line above its first bar: it moves
//!   when its first words name the stream, or when the other sections' banners have its shape
//!   and are titled with their streams' names.
//! - `%{ … %}` becomes one `%` line per line (`% text`): the common indentation of its lines
//!   after the first goes, an empty line inside stays as a bare `%`. A bar variable's block
//!   comments are rewritten on the model as read ([`bar_blocks`]); a one-line block that ends
//!   a bar variable's line becomes its trailing comment.
//! - Line comments after music ([`line_comments`], the first transform, on the model as
//!   read): a line comment, or a one-line block comment, that ends a source line of music in a
//!   definition (an assembly, a helper, lyrics, a bar variable) or in `\score` (also
//!   LilyPond's implicit one) moves before the first item of that line at its level (an
//!   `\alternative` list is a level), a block comment as a line comment. The line is read on its
//!   own (in drum mode for drum notes, after the chord a `q` repeats). The printer writes a
//!   comment in music on its own line, so it stands above the music it describes instead of
//!   above the next line's.
//! - Every other comment stays as it is, where it is: the file head, line comments after a bar or
//!   after a definition's closing brace, own-line comments in assemblies and in `\score`. `%@`
//!   lines are kept verbatim; no annotation is invented.
//!
//! A transform that removes bars (`unfold`, `file`) first gives their comments to bars that stay
//! ([`rehome_comments`], named after the removed bar's stream; `% @todo …` too, a free comment), so
//! no comment line goes with an unused bar; only its `%@` annotations do, since they annotate its
//! music. No line is lost; a line goes only when another line of its measure says it.
//!
//! Report: `ly.bar_header` (bars), `ly.comments_moved` (bars), `ly.comments_merged` (bars),
//! `ly.comments_tagged` (bars), `ly.comment_renumbered` (bars; none for a header outside the
//! bars), `ly.stream_banner` (details the streams), `ly.block_comment`, `ly.line_comment`
//! (details the definition, or `\score`).
//! Refusals, `comment.place` with the comment's line: a block comment with a line that would
//! read as an annotation (`%{ @allow … %}`; above or after a bar the source references, in its
//! braces, in the head, an assembly or `\score`), and `%@` after code on its line (malformed;
//! written on a line of its own it would be one), except a bar variable's trailing comment,
//! which stays as it was.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::Range;

use ariolos_lex::{Class, Kind, Mode, Token};
use ariolos_score::model::{Bar, BlockItem, Comment, Item, Measure, ScoreEntry, Syllable, Top};
use ariolos_score::{parse_export, NoteNames};

use crate::ir::Doc;
use crate::read::{chord_open, is_command, is_label_part, language_name};
use crate::report::{identifier, Issue};
use crate::transforms::tree::walk;
use crate::transforms::visit;
use crate::LyError;

// ---- headers ---------------------------------------------------------------------------------

/// The number of ASCII digits `s` starts with.
fn digits_at(s: &str) -> usize {
    s.len() - s.trim_start_matches(|c: char| c.is_ascii_digit()).len()
}

/// What follows the opening rule of `=== X ===`.
fn after_rule(text: &str) -> Option<&str> {
    let s = text.trim();
    Some(s.strip_prefix('=')?.trim_start_matches('=').trim_start())
}

/// What follows the closing rule of `=== X === rest`, without `=` at its end.
fn after_close(s: &str) -> Option<&str> {
    let s = s.trim_start().strip_prefix('=')?.trim_start_matches('=');
    Some(s.trim().trim_end_matches('=').trim_end())
}

/// A bar header (`=== BAR a === rest`, `=== BAR a-b === rest`, also `TAKT`, `–` and more `=`
/// around it). `text` is the comment without its `%`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Header<'t> {
    /// The plural it is written with as a range: `Bars`, `Takte`.
    words: &'static str,
    a: u64,
    /// The range's end and the dash it is written with.
    range: Option<(&'t str, u64)>,
    rest: &'t str,
}

impl Header<'_> {
    /// `Bars a-b` (the header's own dash) or `Bar a` (`Takte`, `Takt`).
    fn head(&self, a: u64, b: Option<u64>) -> String {
        match (self.range, b) {
            (Some((dash, _)), Some(b)) => format!("{} {a}{dash}{b}", self.words),
            _ => format!("{} {a}", self.words.trim_end_matches(['s', 'e'])),
        }
    }

    /// The header's numbers as written: `Bars a-b` or `Bar a`.
    fn source_head(&self) -> String {
        self.head(self.a, self.range.map(|(_, b)| b))
    }
}

fn header_parts(text: &str) -> Option<Header<'_>> {
    let s = after_rule(text)?;
    let (words, s) = match s.strip_prefix("BAR") {
        Some(r) => ("Bars", r),
        None => ("Takte", s.strip_prefix("TAKT")?),
    };
    let s = s
        .strip_prefix(|c: char| c == ' ' || c == '\t')?
        .trim_start();
    let n = digits_at(s);
    let a = s[..n].parse().ok()?;
    let mut s = &s[n..];
    let mut range = None;
    let rest = s.trim_start();
    if let Some(dash) = ["-", "–"].into_iter().find(|d| rest.starts_with(d)) {
        let r = rest[dash.len()..].trim_start();
        let m = digits_at(r);
        range = Some((dash, r[..m].parse().ok()?));
        s = &r[m..];
    }
    Some(Header {
        words,
        a,
        range,
        rest: after_close(s)?,
    })
}

/// `head: rest`, `head` or ` rest` as a comment's text; `None` when both are empty.
fn compose(head: &str, rest: &str) -> Option<String> {
    match (head.is_empty(), rest.is_empty()) {
        (true, true) => None,
        (true, false) => Some(format!(" {rest}")),
        (false, true) => Some(format!(" {head}")),
        (false, false) => Some(format!(" {head}: {rest}")),
    }
}

/// A comment line outside the bars rewritten as a bar header, if it is one: (the text,
/// `None` drops it; whether a bar number changed). No label says which bars it is about, so its
/// numbers stay, `Bars a-b: rest` or `Bar a: rest` (`Takte`, `Takt`), in the labels now
/// ([`renumber_text`], read as bars of every stream: they must agree); when one of the line's
/// numbers has no label now, the header's go with the decoration and the rest stays as written.
fn rewrite(text: &str, nums: &Numbers<'_>) -> Option<(Option<String>, bool)> {
    if text.trim_start().starts_with('@') {
        return None;
    }
    let h = header_parts(text)?;
    let line = compose(&h.source_head(), h.rest).expect("a head");
    Some(match renumber_text(&line, nums) {
        Renum::Same => (Some(line), false),
        Renum::New(t) => (Some(t), true),
        Renum::Lost => (compose("", h.rest), false),
    })
}

/// A pickup header (`=== PICKUP === rest`, also `AUFTAKT`, `ANACRUSIS`, in any case): the rest.
fn pickup_header(text: &str) -> Option<&str> {
    let s = after_rule(text)?;
    let word = ["PICKUP", "AUFTAKT", "ANACRUSIS"]
        .into_iter()
        .find(|w| s.get(..w.len()).is_some_and(|x| x.eq_ignore_ascii_case(w)))?;
    after_close(&s[word.len()..])
}

/// A header naming its bar (`=== INTRO 1 (bar 17) === F: I`, also `Bar`, `Takt`, `T.`) with
/// `source` the bar's label in the source: (the name, the rest).
fn named_header<'t>(text: &'t str, source: &str) -> Option<(&'t str, &'t str)> {
    let s = after_rule(text)?;
    let close = s.find("===")?;
    let title = s[..close].trim_end();
    let rest = after_close(&s[close..])?;
    let open = title.rfind('(')?;
    let (word, num) = title[open + 1..].strip_suffix(')')?.split_once(' ')?;
    if !["bar", "Bar", "Takt", "T."].contains(&word) || num.trim() != source {
        return None;
    }
    let name = title[..open].trim_end();
    (!name.is_empty()).then_some((name, rest))
}

/// Whether a comment of bar `source` (its label in the source) is a header [`header_line`]
/// rewrites: never a banner.
fn is_header(text: &str, source: &str) -> bool {
    header_parts(text).is_some()
        || (source == "0" && pickup_header(text).is_some())
        || named_header(text, source).is_some()
}

/// Longest range of bars a comment's bar numbers are followed through.
const MAX_RANGE: u64 = 9999;

/// The labels of the result by the labels of the source ([`Doc::first_uses`]).
struct Labels {
    /// (stream, label in the source) -> the label of its first use; `None`: every first use
    /// kept its label.
    now: Option<HashMap<(String, u64), u64>>,
    /// (stream, label now) -> label in the source, for first uses that got a new label.
    source: HashMap<(String, String), String>,
    /// (stream, label in the source) -> the measures a bar variable of several was cut into.
    pieces: HashMap<(String, u64), u64>,
    /// The streams of `now`.
    streams: Vec<String>,
}

impl Labels {
    fn new(
        first_uses: &BTreeMap<(String, String), String>,
        pieces: &BTreeMap<(String, String), usize>,
    ) -> Labels {
        let mut now = HashMap::new();
        let mut source = HashMap::new();
        let mut streams: Vec<String> = Vec::new();
        for ((stream, old), new) in first_uses {
            if let (Ok(o), Ok(n)) = (old.parse::<u64>(), new.parse::<u64>()) {
                now.insert((stream.clone(), o), n);
            }
            if old != new {
                source.insert((stream.clone(), new.clone()), old.clone());
            }
            if !streams.contains(stream) {
                streams.push(stream.clone());
            }
        }
        let pieces = pieces
            .iter()
            .filter_map(|((s, l), n)| Some(((s.clone(), l.parse().ok()?), *n as u64)))
            .collect();
        // Every first use kept its label (a bar used again is a copy with a label of its own,
        // after them): the source's numbers are the result's, also those of the copies.
        let relabelled = first_uses.iter().any(|((_, old), new)| old != new);
        Labels {
            now: relabelled.then_some(now),
            source,
            pieces,
            streams,
        }
    }

    /// The label now of bar `old` of the source, when it is still used. A number the source
    /// has no bar of is a later measure of a bar variable of several before it (`mel.1` of
    /// two measures, then `mel.3`): it follows that bar's first measure.
    fn now(&self, stream: &str, old: u64) -> Option<u64> {
        let Some(map) = &self.now else {
            return Some(old);
        };
        if let Some(n) = map.get(&(stream.to_string(), old)) {
            return Some(*n);
        }
        self.pieces.iter().find_map(|((s, o), n)| {
            (s == stream && *o < old && old < o + n)
                .then(|| {
                    map.get(&(stream.to_string(), *o))
                        .map(|first| first + (old - o))
                })
                .flatten()
        })
    }

    /// [`Labels::now`] for a number that names no stream: the label every stream that still
    /// has bar `old` gives it, when they agree.
    fn now_any(&self, old: u64) -> Option<u64> {
        if self.now.is_none() {
            return Some(old);
        }
        let mut found = None;
        for s in &self.streams {
            if let Some(n) = self.now(s, old) {
                if found.is_some_and(|f| f != n) {
                    return None;
                }
                found = Some(n);
            }
        }
        found
    }

    /// The label in the source of the bar labelled `label` now. A bar used again, or a later
    /// part of a cut bar, has no comments of its own; it keeps `label`.
    fn source<'a>(&'a self, stream: &str, label: &'a str) -> &'a str {
        self.source
            .get(&(stream.to_string(), label.to_string()))
            .map_or(label, String::as_str)
    }
}

/// How the bar numbers of a comment are read: as bars of `stream` in the source, or (a comment
/// outside the bars) of any stream.
struct Numbers<'a> {
    labels: &'a Labels,
    stream: Option<&'a str>,
}

impl Numbers<'_> {
    fn now(&self, old: u64) -> Option<u64> {
        match self.stream {
            Some(s) => self.labels.now(s, old),
            None => self.labels.now_any(old),
        }
    }

    /// Bars `a` to `b` of the source as labels now, when they still follow each other.
    fn range(&self, a: u64, b: u64) -> Option<(u64, u64)> {
        if b < a || b - a > MAX_RANGE {
            return None;
        }
        let first = self.now(a)?;
        (a..=b)
            .all(|x| self.now(x) == Some(first + (x - a)))
            .then_some((first, first + (b - a)))
    }
}

/// The bar whose comments are rewritten: its stream, its label now and in the source.
struct At<'a> {
    stream: &'a str,
    label: &'a str,
    source: &'a str,
    labels: &'a Labels,
}

impl At<'_> {
    fn nums(&self) -> Numbers<'_> {
        Numbers {
            labels: self.labels,
            stream: Some(self.stream),
        }
    }

    /// Bars `a` to `b` of the source as labels now: when `a` is this bar and the stream's bars
    /// `a` to `b` follow each other now as well.
    fn range_now(&self, a: u64, b: u64) -> Option<(u64, u64)> {
        let old: u64 = self.source.parse().ok()?;
        let now: u64 = self.label.parse().ok()?;
        if a != old || b < a || b - a > MAX_RANGE {
            return None;
        }
        (a..=b)
            .all(|x| self.labels.now(self.stream, x) == Some(now + (x - a)))
            .then_some((now, now + (b - a)))
    }
}

/// `text` with its free bar numbers ([`renumber_text`]) in labels now: the text, and whether
/// one changed; `None` when one has no label now (the text then stays as written).
fn renumbered_rest(text: &str, nums: &Numbers<'_>) -> Option<(String, bool)> {
    match renumber_text(text, nums) {
        Renum::Same => Some((text.to_string(), false)),
        Renum::New(t) => Some((t, true)),
        Renum::Lost => None,
    }
}

/// A comment line of bar `at` rewritten as a header, if it is one: (the text, `None` drops
/// it; whether a bar number in it changed). Each number is mapped once, from the source:
/// - this bar's header loses its decoration; a range that starts at this bar stays as `Bars
///   a-b` (`Takte a-b`, the header's dash) in labels now when its bars follow each other now
///   too, else its numbers go;
/// - a header of other bars (`=== BAR 2 === …` on bar 3) keeps its numbers, `Bar 2: …`;
/// - a pickup header on bar `0`, and a header that names this bar (`=== INTRO 1 (bar 17) ===
///   F: I` becomes `INTRO 1: F: I`).
///
/// The rest's bar numbers are written in labels now too ([`renumber_text`]); when one of the
/// line's numbers has none, the line keeps the source's numbering throughout (this bar's
/// range then goes).
fn header_line(text: &str, at: &At<'_>) -> Option<(Option<String>, bool)> {
    if text.trim_start().starts_with('@') {
        return None;
    }
    let nums = at.nums();
    if let Some(h) = header_parts(text) {
        if at.source.parse::<u64>().ok() != Some(h.a) {
            let line = compose(&h.source_head(), h.rest).expect("a head");
            return Some(match renumber_text(&line, &nums) {
                Renum::New(t) => (Some(t), true),
                _ => (Some(line), false),
            });
        }
        let (rest, changed, head) = match renumbered_rest(h.rest, &nums) {
            Some((rest, changed)) => {
                let head = h
                    .range
                    .and_then(|(_, b)| at.range_now(h.a, b))
                    .map(|(x, y)| h.head(x, Some(y)));
                (rest, changed, head)
            }
            None => (h.rest.to_string(), false, None),
        };
        return Some((compose(head.as_deref().unwrap_or(""), &rest), changed));
    }
    if at.label == "0" {
        if let Some(rest) = pickup_header(text) {
            let (rest, changed) = renumbered_rest(rest, &nums).unwrap_or((rest.to_string(), false));
            return Some((compose("", &rest), changed));
        }
    }
    let (name, rest) = named_header(text, at.source)?;
    let line = compose(name, rest);
    Some(match line.as_deref().map(|l| renumber_text(l, &nums)) {
        Some(Renum::New(t)) => (Some(t), true),
        _ => (line, false),
    })
}

/// A comment of bar `at` with a `(N)` or `(N-M)` that names this bar in the source (a banner
/// `=== MODULATION (21) ===`, a label `Bridge (22-29): …`), in labels now (`None`: no such
/// number, or its bars no longer follow each other). The line's other bar numbers are
/// [`renumber_text`]'s.
fn paren_numbers(text: &str, at: &At<'_>) -> Option<String> {
    if text.trim_start().starts_with('@') {
        return None;
    }
    let old: u64 = at.source.parse().ok()?;
    let mut k = 0;
    while let Some(open) = text[k..].find('(') {
        let from = k + open + 1;
        k = from;
        let s = &text[from..];
        let n = digits_at(s);
        if n == 0 || s[..n].parse::<u64>().ok() != Some(old) {
            continue;
        }
        let tail = &s[n..];
        let (now, used) = match ["-", "–"].into_iter().find(|d| tail.starts_with(d)) {
            Some(dash) => {
                let r = &tail[dash.len()..];
                let m = digits_at(r);
                if m == 0 || !r[m..].starts_with(')') {
                    continue;
                }
                let (x, y) = at.range_now(old, r[..m].parse().ok()?)?;
                (format!("{x}{dash}{y}"), n + dash.len() + m)
            }
            None if tail.starts_with(')') => (at.label.to_string(), n),
            None => continue,
        };
        let mut out = String::with_capacity(text.len());
        out.push_str(&text[..from]);
        out.push_str(&now);
        out.push_str(&text[from + used..]);
        return (out != text).then_some(out);
    }
    None
}

/// The words a bar number follows in a comment, and whether the word is a plural (a list of
/// numbers may follow it: `bars 17 and 18`, `Takte 3, 5`).
const BAR_WORDS: [(&str, bool); 14] = [
    ("bars ", true),
    ("Bars ", true),
    ("bar ", false),
    ("Bar ", false),
    ("Takten ", true),
    ("Takte ", true),
    ("Takt ", false),
    ("T. ", false),
    ("measures ", true),
    ("Measures ", true),
    ("measure ", false),
    ("Measure ", false),
    ("mm. ", true),
    ("m. ", false),
];

/// How a range of bar numbers is written (`17-20`, `17–20`, `17 to 20`): kept as written.
const RANGE_DASHES: [&str; 4] = ["-", "–", " to ", " bis "];

/// How the numbers of a list are joined (`bars 17 and 18`).
const LIST_JOINS: [&str; 8] = [", ", ",", " and ", " & ", " und ", " or ", " oder ", "/"];

/// A bar number or range in a comment: (first, the dash and the last, the bytes it takes).
type NumberItem = (u64, Option<(&'static str, u64)>, usize);

/// One number or range at the start of `s` (`17`, `17-20`) that ends there.
fn number_item(s: &str) -> Option<NumberItem> {
    let ends = |t: &str| t.chars().next().is_none_or(|c| !c.is_alphanumeric());
    let n = digits_at(s);
    let first: u64 = s[..n].parse().ok()?;
    let tail = &s[n..];
    let range = RANGE_DASHES
        .into_iter()
        .find(|d| tail.starts_with(d) && digits_at(&tail[d.len()..]) > 0);
    match range {
        Some(dash) => {
            let r = &tail[dash.len()..];
            let m = digits_at(r);
            if !ends(&r[m..]) {
                return None;
            }
            Some((
                first,
                Some((dash, r[..m].parse().ok()?)),
                n + dash.len() + m,
            ))
        }
        None => ends(tail).then_some((first, None, n)),
    }
}

/// `bar N`, `bars N-M`, `bars N and M` at the start of `s`: `None` when no bar number starts
/// there, `Some(None)` when one names a bar that has no label now (or a range whose bars no
/// longer follow each other), or when a singular word is followed by a list (`bar 17, 18`:
/// which of its numbers are bars is not known); else the text in labels now and how many bytes
/// of `s` it replaces.
fn bar_number(s: &str, nums: &Numbers<'_>) -> Option<Option<(String, usize)>> {
    let (w, plural) = BAR_WORDS.into_iter().find(|(w, _)| s.starts_with(w))?;
    let mut out = w.to_string();
    let mut used = w.len();
    let mut item = number_item(&s[used..])?;
    loop {
        let (first, range, len) = item;
        match range {
            Some((dash, last)) => match nums.range(first, last) {
                Some((x, y)) => out.push_str(&format!("{x}{dash}{y}")),
                None => return Some(None),
            },
            None => match nums.now(first) {
                Some(x) => out.push_str(&x.to_string()),
                None => return Some(None),
            },
        }
        used += len;
        let rest = &s[used..];
        let next = LIST_JOINS.into_iter().find_map(|j| {
            let r = rest.strip_prefix(j)?;
            number_item(r).map(|it| (j, it))
        });
        match next {
            Some(_) if !plural => return Some(None),
            Some((j, it)) => {
                out.push_str(j);
                used += j.len();
                item = it;
            }
            None => return Some(Some((out, used))),
        }
    }
}

/// What [`renumber_text`] made of a comment.
#[derive(Debug, PartialEq, Eq)]
enum Renum {
    /// No bar number changes.
    Same,
    New(String),
    /// A bar number names a bar without a label now.
    Lost,
}

/// A comment's bar numbers (`bar N`, `bars N-M`, `bars N and M`, also `Bar`, `Takt`,
/// `Takte`, `T.`, `measure`, `m.`, `mm.`; [`bar_number`]) in labels now. When one of them
/// names a bar without a label now, the comment keeps the source's numbering throughout,
/// never a mix of the two. Other numbers stay as written: which bar they mean is not known.
fn renumber_text(text: &str, nums: &Numbers<'_>) -> Renum {
    if nums.labels.now.is_none() || text.trim_start().starts_with('@') {
        return Renum::Same;
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    let mut changed = false;
    while let Some(c) = rest.chars().next() {
        if out.chars().next_back().is_none_or(|p| !p.is_alphanumeric()) {
            match bar_number(rest, nums) {
                Some(Some((now, used))) => {
                    changed |= now != rest[..used];
                    out.push_str(&now);
                    rest = &rest[used..];
                    continue;
                }
                Some(None) => return Renum::Lost,
                None => {}
            }
        }
        out.push(c);
        rest = &rest[c.len_utf8()..];
    }
    if changed {
        Renum::New(out)
    } else {
        Renum::Same
    }
}

/// A comment of bar `at` with its bar numbers in labels now ([`renumber_text`], read as bars of
/// the comment's stream in the source); `None` when nothing changes.
fn renumber(text: &str, at: &At<'_>) -> Option<String> {
    match renumber_text(text, &at.nums()) {
        Renum::New(t) => Some(t),
        _ => None,
    }
}

// ---- banners and repeated lines ----------------------------------------------------------------

fn is_rule_char(c: char) -> bool {
    matches!(c, '=' | '-' | '%' | '*' | '#' | '~' | '_' | '+')
}

/// A comment's text without the second `%` of the `%% text` style.
fn plain(text: &str) -> &str {
    let s = text.trim();
    match s.strip_prefix('%') {
        Some(r) if r.starts_with(char::is_whitespace) => r.trim_start(),
        _ => s,
    }
}

/// The title of a banner line `=== TITLE ===` (one rule character, at least three of it on
/// both sides).
fn banner_title(text: &str) -> Option<&str> {
    let s = plain(text);
    let c = s.chars().next().filter(|&c| is_rule_char(c))?;
    let lead = s.len() - s.trim_start_matches(c).len();
    let trail = s.len() - s.trim_end_matches(c).len();
    if lead < 3 || trail < 3 || lead + trail >= s.len() {
        return None;
    }
    let title = s[lead..s.len() - trail].trim();
    (!title.is_empty()).then_some(title)
}

/// Whether a comment starts like a banner, a rule of three characters or more and a space
/// (`% --- Intro (gentle) …`, also when its closing rule is on a later line).
fn opens_banner(text: &str) -> bool {
    let s = plain(text);
    let Some(c) = s.chars().next().filter(|&c| is_rule_char(c)) else {
        return false;
    };
    let rest = s.trim_start_matches(c);
    s.len() - rest.len() >= 3 && rest.starts_with(char::is_whitespace)
}

/// Whether a comment is a rule line (`% ======`).
fn is_rule(text: &str) -> bool {
    let s = plain(text);
    let mut cs = s.chars();
    let Some(c) = cs.next().filter(|&c| is_rule_char(c)) else {
        return false;
    };
    s.chars().count() >= 3 && cs.all(|x| x == c)
}

/// How many of the comments at the start of bar `source`'s comments are a banner: one
/// `=== TITLE ===` line that is no header of the bar, or a box (a rule line, one to three
/// lines, a rule line).
fn leading_banner(lines: &[String], source: &str) -> usize {
    match lines.first() {
        Some(l) if banner_title(l).is_some() => usize::from(!is_header(l, source)),
        Some(l) if is_rule(l) => (1..lines.len().min(5))
            .find(|&k| is_rule(&lines[k]))
            .map_or(0, |k| if k >= 2 { k + 1 } else { 0 }),
        _ => 0,
    }
}

/// What two comment lines are compared by: a banner's title, else the text.
fn core(text: &str) -> &str {
    banner_title(text).unwrap_or_else(|| plain(text))
}

/// Whether comment `later` says what `earlier` says: the same text (a banner by its title).
/// Only then may one line stand for both streams: the start of a line (`Tutti` against `Tutti:
/// melody an octave above`) says less, so the longer line would claim it for both. A line with
/// no letter or digit (a rule, an empty `%`) is never said already.
fn subsumed(earlier: &str, later: &str) -> bool {
    let (e, l) = (core(earlier), core(later));
    l.chars().any(char::is_alphanumeric) && e == l
}

fn is_note(text: &str) -> bool {
    text.trim_start().starts_with('@')
}

/// Whether a comment starts with the name of its stream (`bass: the root`).
fn names_stream(text: &str, stream: &str) -> bool {
    let t = plain(text);
    t.get(..stream.len())
        .is_some_and(|h| h.eq_ignore_ascii_case(stream))
        && t[stream.len()..].starts_with([':', ' '])
}

/// `text` with its stream's name in front (`% [bass] D: V`), after the `%` of the `%% text`
/// style.
fn with_stream(text: &str, stream: &str) -> String {
    match text.strip_prefix('%') {
        Some(r) if r.starts_with(char::is_whitespace) => format!("% [{stream}]{r}"),
        _ if text.starts_with(char::is_whitespace) => format!(" [{stream}]{text}"),
        _ => format!(" [{stream}] {text}"),
    }
}

/// One measure's comment block from each stream's lines, in stream order. A line that a line
/// of an earlier stream already says goes ([`subsumed`]); the line then stands for both. In a
/// measure of several streams (`present` counts them), a line gets the names of the streams
/// that had it in front (`% [bass] D: V`, `% [fl, ob] tacet`) when lines of more than one
/// stream stay, or when its stream's banner went above its assembly (`alone`: its lines no
/// longer stand under it); except a line every stream of the measure had, and the lines of the
/// first stream with lines (also those it shares) in a source written measure by measure: they
/// read as the measure's own. In a source that lists that stream's bars in a section of their
/// own (`sectioned`), its lines are named too. `%@` lines are neither merged nor named; nor are
/// banners (`=== TITLE ===`, a form label of the measure), lines with no letter or digit, and
/// lines that name their stream (or streams) already.
fn one_block(
    groups: Vec<(String, Vec<String>)>,
    label: &str,
    n: &mut Counts,
    present: usize,
    sectioned: &dyn Fn(&str) -> bool,
    alone: &dyn Fn(&str) -> bool,
) -> Vec<String> {
    // (the streams that had the line, the line)
    let mut entries: Vec<(Vec<String>, String)> = Vec::new();
    for (stream, lines) in groups {
        let earlier = entries.len();
        for l in lines {
            if !is_note(&l) {
                let said = entries[..earlier]
                    .iter_mut()
                    .find(|e| !is_note(&e.1) && subsumed(&e.1, &l));
                if let Some(e) = said {
                    if !e.0.contains(&stream) {
                        e.0.push(stream.clone());
                    }
                    n.merged.push(label.to_string());
                    continue;
                }
            }
            entries.push((vec![stream.clone()], l));
        }
    }
    let lead = entries.first().map(|e| e.0[0].clone());
    let mut writers: Vec<&String> = entries.iter().flat_map(|e| &e.0).collect();
    writers.sort();
    writers.dedup();
    let many = writers.len() > 1;
    let lead_own = lead.as_deref().is_some_and(|s| !sectioned(s));
    entries
        .into_iter()
        .map(|(streams, l)| {
            // A line every stream of the measure had is the measure's own.
            let exempt = streams.len() >= present
                || (lead_own && lead.as_ref().is_some_and(|s| streams.contains(s)));
            let name = present > 1
                && (many || streams.iter().any(|s| alone(s)))
                && !exempt
                && !is_note(&l)
                && banner_title(&l).is_none()
                && l.chars().any(char::is_alphanumeric)
                && !tagged(&l)
                && !(streams.len() == 1 && names_stream(&l, &streams[0]));
            if name {
                n.tagged.push(label.to_string());
                with_stream(&l, &streams.join(", "))
            } else {
                l
            }
        })
        .collect()
}

/// The top-level bar variables of `source` in source order, as (stream, label).
fn bars_in_source(source: &str) -> Vec<(String, String)> {
    let toks = ariolos_lex::tokenize(source);
    definitions(&toks)
        .into_iter()
        .filter_map(|(o, _)| {
            let Owner::Var(name) = o else {
                return None;
            };
            let (stream, label) = name.split_once('.')?;
            let ok = !stream.is_empty()
                && stream.bytes().all(|b| b.is_ascii_alphabetic())
                && !label.is_empty()
                && label.bytes().all(|b| b.is_ascii_alphanumeric());
            ok.then(|| (stream.to_string(), label.to_string()))
        })
        .collect()
}

/// Takes the section banners of streams off their first bars (see the module documentation).
/// Runs on the model as read: the source order of the bar variables decides, and the bars
/// still have their labels and comments of the source.
pub fn stream_banners(doc: &mut Doc<'_>) -> Result<(), LyError> {
    let order = bars_in_source(doc.source);
    let num = |l: &str| l.parse::<u64>().ok();
    // The first bar of each stream that the source defines after a bar of a later measure.
    let mut seen: HashSet<&str> = HashSet::new();
    let mut starts: Vec<&(String, String)> = Vec::new();
    for (k, def) in order.iter().enumerate() {
        if !seen.insert(&def.0) {
            continue;
        }
        if k > 0 && matches!((num(&order[k - 1].1), num(&def.1)), (Some(p), Some(x)) if p > x) {
            starts.push(def);
        }
    }
    if starts.is_empty() {
        return Ok(());
    }
    // The first stream has a section of its own only when its bars come in a row before any
    // other stream's; a banner above a measure of several streams is about that measure.
    let first_sectioned = order.len() > 1 && order[1].0 == order[0].0;
    if first_sectioned {
        starts.insert(0, &order[0]);
    }
    doc.sectioned = starts.iter().map(|d| d.0.clone()).collect();

    // The candidates: (stream, label, banner lines, its shape, from the head).
    struct Found {
        stream: String,
        label: String,
        lines: Vec<String>,
        boxed: bool,
        head: bool,
        /// It may be taken (a head banner that closes a block of comments only shows the
        /// shape of the source's banners).
        take: bool,
    }
    let mut found: Vec<Found> = Vec::new();
    for (k, (stream, label)) in starts.iter().map(|d| (&d.0, &d.1)).enumerate() {
        let Some(bar) = doc
            .score
            .measures
            .iter()
            .find(|m| &m.label == label)
            .and_then(|m| m.bars.get(stream))
        else {
            continue;
        };
        let comments = match bar {
            Bar::Structured(b) => &b.comments,
            Bar::TextOnly(b) => &b.comments,
        };
        let lines = comments.clone().unwrap_or_default();
        let mut n = leading_banner(&lines, label);
        if n > 0 {
            // The stream's description under its banner, before the bar's own header, goes
            // with the banner; from a line shaped like a banner or a rule on, the lines are the
            // measure's (a form label, `--- Verse ---`).
            if let Some(h) = lines[n..].iter().position(|l| is_header(l, label)) {
                n += lines[n..n + h]
                    .iter()
                    .position(|l| banner_title(l).is_some() || is_rule(l) || opens_banner(l))
                    .unwrap_or(h);
            }
            found.push(Found {
                stream: stream.clone(),
                label: label.clone(),
                boxed: banner_title(&lines[0]).is_none(),
                lines: lines[..n].to_vec(),
                head: false,
                take: true,
            });
            continue;
        }
        if k == 0 && first_sectioned {
            // The first stream's banner may stand in the head, a blank line above its first
            // bar: a banner line of its own, with a blank line or code before it.
            let head = &doc.score.head;
            let alone = match head.len().checked_sub(2).map(|i| &head[i]) {
                Some(Top::Comment(c)) => c.blank_after.is_some(),
                _ => true,
            };
            if let Some(Top::Comment(c)) = head.last() {
                if c.block.is_none()
                    && banner_title(&c.text).is_some()
                    && !is_header(&c.text, label)
                {
                    found.push(Found {
                        stream: stream.clone(),
                        label: label.clone(),
                        lines: vec![c.text.clone()],
                        boxed: false,
                        head: true,
                        take: alone,
                    });
                }
            }
        }
    }
    // A banner is about its stream when another stream's section has one of the same shape,
    // or when its title names the stream (its name, its assembly's, its staff's instrument; in
    // the head and for a later stream's section its first words will do: `BRASS (chorale in
    // the refrain)`); else it is a comment of that measure and stays. A banner in the file head
    // moves only when its title names the stream, or when it has the shape of the other
    // sections' banners and those are titled with their streams' names.
    let names = stream_names(&doc.score);
    let first = order.first().map(|d| d.0.as_str());
    // A box's title is its first line inside the rules.
    let title_of = |f: &Found| -> String {
        if f.boxed {
            f.lines
                .iter()
                .find(|l| !is_rule(l))
                .map(|l| plain(l).to_string())
                .unwrap_or_default()
        } else {
            banner_title(&f.lines[0]).unwrap_or_default().to_string()
        }
    };
    let named = |f: &Found, word: bool| {
        let title = title_of(f);
        let ns = names.get(&f.stream).map(Vec::as_slice).unwrap_or_default();
        ns.contains(&normal_name(&title)) || (word && names_a_word(&title, ns))
    };
    let keep: Vec<bool> = found
        .iter()
        .enumerate()
        .map(|(k, f)| {
            // The other sections' banners of the same shape (a head banner shows no shape).
            let others: Vec<&Found> = found
                .iter()
                .enumerate()
                .filter(|(j, g)| *j != k && !g.head && g.boxed == f.boxed && g.stream != f.stream)
                .map(|(_, g)| g)
                .collect();
            if f.head {
                let shown = !others.is_empty() && others.iter().all(|g| named(g, false));
                return named(f, true) || shown;
            }
            !others.is_empty() || named(f, first != Some(f.stream.as_str()))
        })
        .collect();
    for (f, keep) in found.into_iter().zip(keep) {
        if !keep || !f.take {
            continue;
        }
        if f.head {
            doc.score.head.pop();
        } else if let Some(bar) = doc
            .score
            .measures
            .iter_mut()
            .find(|m| m.label == f.label)
            .and_then(|m| m.bars.get_mut(&f.stream))
        {
            let comments = match bar {
                Bar::Structured(b) => &mut b.comments,
                Bar::TextOnly(b) => &mut b.comments,
            };
            let mut lines = comments.take().unwrap_or_default();
            let rest = lines.split_off(f.lines.len());
            *comments = (!rest.is_empty()).then_some(rest);
        }
        doc.report
            .add("ly.stream_banner", None, identifier(&f.stream));
        doc.stream_banners.push((f.stream, f.lines));
    }
    Ok(())
}

/// A name as a banner title is compared by: its letters and digits, lower case.
fn normal_name(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// Whether the first words of `title` ([`normal_name`] each, joined) are one of `names`:
/// `BRASS (chorale in the refrain)` names `brass`, `Verse (piano enters)` names no `piano`.
fn names_a_word(title: &str, names: &[String]) -> bool {
    let mut run = String::new();
    title
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .any(|w| {
            run.push_str(&normal_name(w));
            names.contains(&run)
        })
}

/// The names each stream goes by ([`normal_name`]): its own, the assemblies that show its
/// bars, and the `instrumentName` and `shortInstrumentName` of the contexts that show those.
fn stream_names(score: &ariolos_score::Score) -> HashMap<String, Vec<String>> {
    let mut out: HashMap<String, Vec<String>> = HashMap::new();
    let mut shown_by: HashMap<String, Vec<String>> = HashMap::new();
    for a in crate::transforms::tree::assigns(score) {
        walk(&a.value, &mut |x| {
            if let Item::BarRef(r) = x {
                let v = shown_by.entry(a.name.clone()).or_default();
                if !v.contains(&r.stream) {
                    v.push(r.stream.clone());
                }
            }
        });
    }
    for stream in &score.streams {
        out.entry(stream.clone())
            .or_default()
            .push(normal_name(stream));
    }
    for (asm, streams) in &shown_by {
        for s in streams {
            out.entry(s.clone()).or_default().push(normal_name(asm));
        }
    }
    if let Some(block) = crate::transforms::tree::score_block(score) {
        for m in crate::transforms::tree::score_music(block) {
            walk(m, &mut |x| {
                let Item::Context(c) = x else { return };
                let mut refs = Vec::new();
                walk(&c.music, &mut |y| {
                    if let Item::Ref(r) = y {
                        refs.push(r.name.clone());
                    }
                });
                for b in c.with.iter().flatten() {
                    let BlockItem::Assign(a) = b else { continue };
                    if !matches!(a.name.as_str(), "instrumentName" | "shortInstrumentName") {
                        continue;
                    }
                    let name = normal_name(a.value.trim().trim_matches('"'));
                    for r in &refs {
                        for s in shown_by.get(r).into_iter().flatten() {
                            out.entry(s.clone()).or_default().push(name.clone());
                        }
                    }
                }
            });
        }
    }
    out
}

/// Whether `it` shows a bar of `stream`.
fn shows(it: &Item, stream: &str) -> bool {
    let mut found = false;
    walk(it, &mut |x| {
        if let Item::BarRef(r) = x {
            found |= r.stream == stream;
        }
    });
    found
}

/// The lines of a block comment's text (without `%{ %}`) as line comment texts (` line`):
/// the common indentation of the lines after the first (which follows `%{`) and the empty
/// lines at the start and the end go; an empty line inside stays, as a bare `%`.
fn block_text_lines(text: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().map(str::trim_end).collect();
    let indent = lines
        .iter()
        .skip(1)
        .filter(|l| !l.is_empty())
        .map(|l| l.len() - l.trim_start().len())
        .min()
        .unwrap_or(0);
    let mut out: Vec<String> = lines
        .iter()
        .enumerate()
        .map(|(k, l)| {
            let l = match k {
                0 => l.trim_start(),
                _ => l.get(indent..).unwrap_or_else(|| l.trim_start()),
            };
            if l.is_empty() {
                String::new()
            } else {
                format!(" {l}")
            }
        })
        .collect();
    while out.last().is_some_and(String::is_empty) {
        out.pop();
    }
    let lead = out.iter().take_while(|l| l.is_empty()).count();
    out.drain(..lead);
    out
}

/// Whether a comment text written by the import would read as an annotation (`%@…`) or as a
/// malformed one (`% @allow`): it starts with `@` after the `%` and spaces. Only the
/// writer may decide to write one, so a block comment with such a line is refused.
fn reads_as_annotation(text: &str) -> bool {
    text.trim_start().starts_with('@')
}

/// The lines of a block comment as line comments ([`block_text_lines`]); `None` when a line
/// would read as an annotation ([`reads_as_annotation`]).
fn block_lines(text: &str) -> Option<Vec<String>> {
    let lines = block_text_lines(text);
    (!lines.iter().any(|l| reads_as_annotation(l))).then_some(lines)
}

/// The text of a bar's comment entry that holds a block comment of several lines. The parser
/// keeps a block comment above a bar variable as its inner text, which the printer writes
/// after one `%`: only its first line would still be a comment.
fn block_entry(entry: &str) -> Option<&str> {
    entry.contains('\n').then_some(entry)
}

#[derive(Default)]
struct Counts {
    headers: Vec<Option<String>>,
    blocks: usize,
    moved: Vec<String>,
    merged: Vec<String>,
    tagged: Vec<String>,
    renumbered: Vec<Option<String>>,
}

/// Rewrites one bar's comment lines: block comments as lines, headers ([`header_line`]), bar
/// numbers ([`renumber`], [`paren_numbers`]), each number mapped once. `Err` for a block
/// comment with a line that would read as an annotation (see [`take_inner_comments`]): the
/// text of that block.
fn bar_lines(lines: Vec<String>, at: &At<'_>, n: &mut Counts) -> Result<Vec<String>, String> {
    let mut out = Vec::with_capacity(lines.len());
    let mut renumbered = 0;
    let mut free = |l: String, out: &mut Vec<String>| {
        let paren = paren_numbers(&l, at);
        let l = match renumber(paren.as_deref().unwrap_or(&l), at) {
            Some(r) => Some(r),
            // The bar's own `(N)` alone changes only when the line's other numbers keep their
            // meaning.
            None if paren.is_some() && renumber_text(&l, &at.nums()) != Renum::Lost => paren,
            None => None,
        }
        .map_or(l, |r| {
            renumbered += 1;
            r
        });
        out.push(l);
    };
    for l in lines {
        if let Some(entry) = block_entry(&l) {
            n.blocks += 1;
            for b in block_lines(entry).ok_or_else(|| entry.to_string())? {
                free(b, &mut out);
            }
            continue;
        }
        match header_line(&l, at) {
            Some((kept, changed)) => {
                n.headers.push(Some(at.label.to_string()));
                if changed {
                    n.renumbered.push(Some(at.label.to_string()));
                }
                out.extend(kept);
            }
            None => free(l, &mut out),
        }
    }
    for _ in 0..renumbered {
        n.renumbered.push(Some(at.label.to_string()));
    }
    Ok(out)
}

/// Takes the comments out of a bar's items (any depth), in written order. `Err` for a block
/// comment with a line that would read as an annotation (`%{ @allow … %}`), its text: written
/// as line comments it would become one, which only the writer may decide (`comment.place`).
fn take_inner_comments(
    items: &mut Vec<Item>,
    out: &mut Vec<String>,
    n: &mut Counts,
) -> Result<(), String> {
    fn list(items: &mut Vec<Item>, out: &mut Vec<Comment>) {
        let mut kept = Vec::with_capacity(items.len());
        for mut it in items.drain(..) {
            if let Item::Comment(c) = it {
                out.push(c);
                continue;
            }
            inside(&mut it, out);
            kept.push(it);
        }
        *items = kept;
    }
    fn inside(it: &mut Item, out: &mut Vec<Comment>) {
        match it {
            Item::Seq(g) | Item::Sim(g) => list(&mut g.items, out),
            Item::Tuplet(t) => list(&mut t.items, out),
            Item::Grace(g) => list(&mut g.items, out),
            Item::AfterGrace(a) => {
                inside(&mut a.main, out);
                list(&mut a.items, out);
            }
            Item::Context(c) => inside(&mut c.music, out),
            Item::Repeat(r) => {
                inside(&mut r.music, out);
                if let Some(alts) = &mut r.alternatives {
                    list(alts, out);
                }
            }
            Item::Lyricsto(l) => inside(&mut l.music, out),
            Item::Addlyrics(l) => inside(&mut l.music, out),
            Item::Mode(m) => inside(&mut m.music, out),
            _ => {}
        }
    }
    let mut found = Vec::new();
    list(items, &mut found);
    for c in found {
        if c.block.is_some() {
            n.blocks += 1;
            out.extend(block_lines(&c.text).ok_or(c.text)?);
        } else {
            out.push(c.text);
        }
    }
    Ok(())
}

/// The comment lines of a bar about to be removed, as bar comment entries (the text after
/// `%`): those above it, inside its braces (a block comment as its lines), after it. Its `%@`
/// annotations (a line comment that starts with `%@`) are left out: they annotate the removed
/// music, and only the writer may place an annotation. Any other line stays, `% @todo …`
/// included (a free comment).
/// The lines above it come first: `(above, the others)`.
fn removed_bar_lines(b: &Bar) -> (Vec<String>, Vec<String>) {
    let (above, after) = match b {
        Bar::Structured(s) => (&s.comments, &s.trailing_comment),
        Bar::TextOnly(c) => (&c.comments, &c.trailing_comment),
    };
    let annotation = |l: &String| l.starts_with('@');
    let mut above: Vec<String> = above.clone().unwrap_or_default();
    above.retain(|l| !annotation(l));
    let mut out: Vec<String> = Vec::new();
    if let Bar::Structured(s) = b {
        for it in &s.items {
            walk(it, &mut |x| {
                if let Item::Comment(c) = x {
                    match c.block {
                        Some(_) => out.extend(block_text_lines(&c.text)),
                        None if !annotation(&c.text) => out.push(c.text.clone()),
                        None => {}
                    }
                }
            });
        }
    }
    out.extend(after.iter().filter(|l| !annotation(l)).cloned());
    (above, out)
}

/// Whether a comment line starts with the names of streams already (`% [alt] …`).
fn tagged(text: &str) -> bool {
    plain(text)
        .strip_prefix('[')
        .is_some_and(|r| r.split_once("] ").is_some_and(|(n, _)| !n.contains('[')))
}

fn add_lines(bar: &mut Bar, lines: Vec<String>, front: bool) {
    if lines.is_empty() {
        return;
    }
    let comments = match bar {
        Bar::Structured(b) => &mut b.comments,
        Bar::TextOnly(b) => &mut b.comments,
    };
    let own = comments.take().unwrap_or_default();
    *comments = Some(if front {
        lines.into_iter().chain(own).collect()
    } else {
        own.into_iter().chain(lines).collect()
    });
}

/// Before bars are removed: gives the comments of every bar `keep(stream, label)` rejects to
/// a bar that stays, each line named after the removed bar's stream (`% [alt] …`). In its measure, after the comments of the nearest staying bar before it
/// in stream order, else before those of the measure's first staying bar; in a measure where
/// no bar stays, before the first staying bar of the next such measure. Returns the lines no
/// staying bar follows, for the caller to keep after the last measure.
pub(crate) fn rehome_comments(
    measures: &mut [Measure],
    streams: &[String],
    keep: &dyn Fn(&str, &str) -> bool,
) -> Vec<String> {
    let rank = |s: &str| streams.iter().position(|x| x == s).unwrap_or(usize::MAX);
    let mut carry: Vec<String> = Vec::new();
    for m in measures.iter_mut() {
        let label = m.label.clone();
        let mut names: Vec<String> = m.bars.keys().cloned().collect();
        names.sort_by_key(|s| (rank(s), s.clone()));
        // (staying bar, lines after its own comments)
        let mut after: Vec<(String, Vec<String>)> = Vec::new();
        let mut lead = std::mem::take(&mut carry);
        let mut first: Option<String> = None;
        for s in &names {
            if keep(s, &label) {
                first.get_or_insert_with(|| s.clone());
                after.push((s.clone(), Vec::new()));
                continue;
            }
            // Named after the removed bar's stream: on a bar that stays they would read as that
            // bar's. The lines above the measure's first bar read as the measure's own and stay so,
            // unless a bar that stays has a bar header of its own: then each bar has its own lines,
            // and these are the removed bar's. Rules, empty lines and banners (form labels of the
            // measure) are not named. A named bar header loses its decoration first: its number
            // named the removed bar. A block comment becomes its lines, each named.
            let (above, others) = removed_bar_lines(&m.bars[s]);
            let own_header = |x: &String| {
                keep(x, &label)
                    && match &m.bars[x] {
                        Bar::Structured(b) => &b.comments,
                        Bar::TextOnly(b) => &b.comments,
                    }
                    .iter()
                    .flatten()
                    .any(|l| header_parts(l).is_some())
            };
            let measure_own = s == &names[0]
                && names.iter().any(|x| keep(x, &label))
                && !names.iter().any(own_header);
            let name = |l: String| -> Vec<String> {
                let l = match header_parts(&l) {
                    Some(h) if h.rest.is_empty() => return Vec::new(),
                    Some(h) => format!(" {}", h.rest),
                    None => l,
                };
                let lines = match block_entry(&l) {
                    Some(e) => block_text_lines(e),
                    None => vec![l],
                };
                lines
                    .into_iter()
                    .map(|l| {
                        let plain_line = l.chars().any(char::is_alphanumeric)
                            && banner_title(&l).is_none()
                            && !names_stream(&l, s)
                            && !tagged(&l);
                        if plain_line {
                            with_stream(&l, s)
                        } else {
                            l
                        }
                    })
                    .collect()
            };
            let mut lines: Vec<String> = if measure_own {
                above
            } else {
                above.into_iter().flat_map(name).collect()
            };
            lines.extend(others.into_iter().flat_map(name));
            match after.last_mut() {
                Some((_, v)) => v.extend(lines),
                None => lead.extend(lines),
            }
        }
        let Some(first) = first else {
            carry = lead;
            continue;
        };
        for (s, lines) in after {
            if let Some(bar) = m.bars.get_mut(&s) {
                add_lines(bar, lines, false);
            }
        }
        if let Some(bar) = m.bars.get_mut(&first) {
            add_lines(bar, lead, true);
        }
    }
    carry
}

/// `lines` as top-level comments at the start of the tail: the printer writes them after the
/// last measure.
pub(crate) fn keep_after_measures(tail: &mut Vec<Top>, lines: Vec<String>) {
    tail.splice(0..0, lines.into_iter().map(line_comment));
}

/// A top-level line comment.
fn line_comment(text: String) -> Top {
    Top::Comment(Comment {
        text,
        block: None,
        blank_after: None,
    })
}

/// The lines of the block comments of `source` that would read as an annotation as line
/// comments, by their text as the model keeps it: where a refusal points.
struct BlockLines(Vec<(String, u32)>);

impl BlockLines {
    fn new(source: &str) -> BlockLines {
        let lines = crate::ir::LineIndex::new(source);
        BlockLines(
            ariolos_lex::tokenize(source)
                .iter()
                .filter(|t| t.kind == Kind::BlockComment)
                .map(|t| (comment_text(t), lines.line(t.start)))
                .filter(|(text, _)| block_lines(text).is_none())
                .collect(),
        )
    }

    /// `comment.place` for the block comment `text` at `at`, with its line when the source
    /// has it.
    fn refuse(&self, text: &str, at: Option<&str>) -> Issue {
        let mut issue = Issue::new("comment.place");
        if let Some(at) = at {
            issue = issue.at(at);
        }
        match self.0.iter().find(|(t, _)| t == text.trim()) {
            Some((_, line)) => issue.line(*line),
            None => issue,
        }
    }
}

/// See the module documentation.
pub fn apply(doc: &mut Doc<'_>) -> Result<(), LyError> {
    let mut n = Counts::default();
    let streams = doc.score.streams.clone();
    let labels = Labels::new(&doc.first_uses, &doc.pieces);
    let sectioned: HashSet<String> = doc.sectioned.iter().cloned().collect();
    let banner_moved: HashSet<String> = doc.stream_banners.iter().map(|(s, _)| s.clone()).collect();
    let refusals = BlockLines::new(doc.source);
    for m in &mut doc.score.measures {
        let label = m.label.clone();
        let present = m.bars.len();
        // Each bar's comments in stream order, then what was inside its braces.
        let mut groups: Vec<(String, Vec<String>)> = Vec::new();
        let mut moved = false;
        let mut first: Option<String> = None;
        for s in &streams {
            let Some(bar) = m.bars.get_mut(s) else {
                continue;
            };
            let is_first = first.is_none();
            if is_first {
                first = Some(s.clone());
            }
            let (comments, items) = match bar {
                Bar::Structured(b) => (&mut b.comments, Some(&mut b.items)),
                Bar::TextOnly(b) => (&mut b.comments, None),
            };
            let mut lines = comments.take().unwrap_or_default();
            moved |= !is_first && !lines.is_empty();
            let at_bar = format!("{s}.{label}");
            if let Some(items) = items {
                let before = lines.len();
                if let Err(text) = take_inner_comments(items, &mut lines, &mut n) {
                    return Err(refusals.refuse(&text, Some(&at_bar)).into());
                }
                moved |= lines.len() != before;
            }
            let at = At {
                stream: s,
                label: &label,
                source: labels.source(s, &label),
                labels: &labels,
            };
            let lines = match bar_lines(lines, &at, &mut n) {
                Ok(lines) => lines,
                Err(text) => return Err(refusals.refuse(&text, Some(&at_bar)).into()),
            };
            groups.push((s.clone(), lines));
        }
        let block = one_block(
            groups,
            &label,
            &mut n,
            present,
            &|s| sectioned.contains(s),
            &|s| banner_moved.contains(s),
        );
        if moved {
            n.moved.push(label.clone());
        }
        if let Some(s) = first {
            if !block.is_empty() {
                let bar = m.bars.get_mut(&s).expect("found above");
                let comments = match bar {
                    Bar::Structured(b) => &mut b.comments,
                    Bar::TextOnly(b) => &mut b.comments,
                };
                *comments = Some(block);
            }
        }
    }
    // Stream banners directly above the assembly that shows the stream.
    for (stream, lines) in std::mem::take(&mut doc.stream_banners) {
        let tail = &mut doc.score.tail;
        match tail
            .iter()
            .position(|t| matches!(t, Top::Assign(a) if shows(&a.value, &stream)))
        {
            Some(k) => {
                tail.splice(k..k, lines.into_iter().map(line_comment));
            }
            None => keep_after_measures(tail, lines),
        }
    }
    // Top-level comments: bar headers and block comments. Their bar numbers are read as bars of
    // any stream.
    let nums = Numbers {
        labels: &labels,
        stream: None,
    };
    let mut issues: Vec<Issue> = Vec::new();
    for list in [&mut doc.score.head, &mut doc.score.tail] {
        let mut out = Vec::with_capacity(list.len());
        for t in list.drain(..) {
            match t {
                Top::Comment(c) => match top_comment(c, &mut n, &nums) {
                    Ok(cs) => out.extend(cs.into_iter().map(Top::Comment)),
                    Err(c) => {
                        issues.push(refusals.refuse(&c.text, None));
                        out.push(Top::Comment(c));
                    }
                },
                other => out.push(other),
            }
        }
        *list = out;
    }
    // Comments in assemblies and in `\score`.
    visit::all_lists(&mut doc.score, &mut |place, items| {
        if matches!(place, visit::Place::Bar { .. }) {
            return;
        }
        let mut out = Vec::with_capacity(items.len());
        for it in items.drain(..) {
            match it {
                Item::Comment(c) => match top_comment(c, &mut n, &nums) {
                    Ok(cs) => out.extend(cs.into_iter().map(Item::Comment)),
                    Err(c) => {
                        issues.push(refusals.refuse(&c.text, Some(&place.at())));
                        out.push(Item::Comment(c));
                    }
                },
                other => out.push(other),
            }
        }
        *items = out;
    });
    if !issues.is_empty() {
        return Err(LyError::Refused(issues));
    }
    for bar in &n.headers {
        doc.report.add("ly.bar_header", bar.as_deref(), None);
    }
    for bar in &n.moved {
        doc.report.add("ly.comments_moved", Some(bar), None);
    }
    for _ in 0..n.blocks {
        doc.report.add("ly.block_comment", None, None);
    }
    for bar in &n.merged {
        doc.report.add("ly.comments_merged", Some(bar), None);
    }
    for bar in &n.tagged {
        doc.report.add("ly.comments_tagged", Some(bar), None);
    }
    for bar in &n.renumbered {
        doc.report
            .add("ly.comment_renumbered", bar.as_deref(), None);
    }
    Ok(())
}

/// One comment outside the bars, rewritten: a bar header loses its decoration
/// ([`rewrite`]), a block comment becomes line comments (the last keeps the blank line after
/// it). `Err` gives back a block comment with a line that would read as an annotation.
fn top_comment(c: Comment, n: &mut Counts, nums: &Numbers<'_>) -> Result<Vec<Comment>, Comment> {
    if c.block.is_some() {
        let Some(lines) = block_lines(&c.text) else {
            return Err(c);
        };
        n.blocks += 1;
        let count = lines.len();
        return Ok(lines
            .into_iter()
            .enumerate()
            .map(|(k, text)| Comment {
                text,
                block: None,
                blank_after: if k + 1 == count { c.blank_after } else { None },
            })
            .collect());
    }
    Ok(match rewrite(&c.text, nums) {
        Some((kept, changed)) => {
            n.headers.push(None);
            if changed {
                n.renumbered.push(None);
            }
            match kept {
                Some(text) => vec![Comment { text, ..c }],
                None => Vec::new(),
            }
        }
        None => vec![c],
    })
}

// ---- line comments after music ------------------------------------------------------------------

/// Whose music a token range holds: a top-level definition `name = …` or the `\score`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Owner {
    Var(String),
    Score,
}

fn is_comment(t: &Token) -> bool {
    t.kind.is_comment()
}

fn opens(k: Kind) -> bool {
    matches!(k, Kind::BraceOpen | Kind::SimOpen)
}

fn closes(k: Kind) -> bool {
    matches!(k, Kind::BraceClose | Kind::SimClose)
}

/// The word at `toks[i]` continues the code token before it: the context of `\new` or
/// `\context`, the property path of `\set`, `\unset`, `\override` or `\revert`, a part after
/// a dot.
fn command_argument(toks: &[Token], i: usize) -> bool {
    toks[..i]
        .iter()
        .rev()
        .find(|t| !is_comment(t))
        .is_some_and(|t| {
            t.kind == Kind::Dot
                || (t.kind == Kind::Command
                    && matches!(
                        t.name(),
                        "new" | "context" | "set" | "unset" | "override" | "revert"
                    ))
        })
}

/// The name and the `=` of a definition starting at `toks[i]`, as the parser reads one: a
/// name or dotted name (`stream.label`), or a plain string, then `=`.
fn definition_at(toks: &[Token], i: usize) -> Option<(String, usize)> {
    let t = &toks[i];
    if t.kind == Kind::String {
        let name = t.text.strip_prefix('"')?.strip_suffix('"')?;
        let eq = (toks.get(i + 1)?.kind == Kind::Equals && !name.contains('\\')).then_some(i + 1);
        return eq.map(|eq| (name.to_string(), eq));
    }
    // A context name is no variable name, nor is the word a command takes.
    if t.kind != Kind::Word || t.is(Class::ContextName) || command_argument(toks, i) {
        return None;
    }
    let mut name = t.text.clone();
    let mut j = i + 1;
    while toks
        .get(j)
        .is_some_and(|dot| dot.kind == Kind::Dot && !dot.space)
    {
        let parts = toks[j + 1..]
            .iter()
            .take_while(|x| !x.space && is_label_part(x))
            .count();
        if parts == 0 {
            break;
        }
        name.push('.');
        for x in &toks[j + 1..j + 1 + parts] {
            name.push_str(&x.text);
        }
        j += 1 + parts;
    }
    (toks.get(j)?.kind == Kind::Equals).then_some((name, j))
}

/// Whether a top-level statement starts at `toks[j]`: a definition or a block.
fn statement_at(toks: &[Token], j: usize) -> bool {
    [
        "\\score",
        "\\header",
        "\\paper",
        "\\layout",
        "\\midi",
        "\\book",
        "\\bookpart",
    ]
    .iter()
    .any(|w| is_command(&toks[j], w))
        || definition_at(toks, j).is_some()
}

/// Where the value from `toks[first]` ends: after its first group for `\score`, else at the
/// next top-level statement (top-level comments after the value are then inside the range).
fn value_end(toks: &[Token], first: usize, group: bool) -> usize {
    let mut depth = 0usize;
    for j in first..toks.len() {
        if depth == 0 && j > first && statement_at(toks, j) {
            return j;
        }
        if opens(toks[j].kind) {
            depth += 1;
        } else if closes(toks[j].kind) {
            depth = depth.saturating_sub(1);
            if group && depth == 0 {
                return j + 1;
            }
        }
    }
    toks.len()
}

/// The token ranges of the top-level definitions' values and of `\score`, in source order.
fn definitions(toks: &[Token]) -> Vec<(Owner, Range<usize>)> {
    definition_starts(toks)
        .into_iter()
        .map(|(o, _, r)| (o, r))
        .collect()
}

/// [`definitions`] with the index of each one's first token (its name, or `\score`).
fn definition_starts(toks: &[Token]) -> Vec<(Owner, usize, Range<usize>)> {
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut i = 0;
    while i < toks.len() {
        if depth == 0 {
            let found = if is_command(&toks[i], "\\score") {
                Some((Owner::Score, i + 1))
            } else {
                definition_at(toks, i).map(|(name, eq)| (Owner::Var(name), eq + 1))
            };
            if let Some((owner, first)) = found {
                let end = value_end(toks, first, owner == Owner::Score);
                out.push((owner, i, first..end));
                i = end.max(i + 1);
                continue;
            }
        }
        if opens(toks[i].kind) {
            depth += 1;
        } else if closes(toks[i].kind) {
            depth = depth.saturating_sub(1);
        }
        i += 1;
    }
    out
}

/// The music before comment `toks[c]` on its source line, at the comment's level, as (its
/// first token, its code-point range): after a group that opened on an earlier line and closes
/// on this one, and after the bracket of the group the comment stands in when that opened on
/// this line. `None` when the comment does not end a line of music: it has a newline before
/// it, follows another comment, is a block comment of several lines or one with more on its
/// line, starts with `@` (see [`annotations_after_code`]), or nothing of its range `first..` is
/// before it.
fn line_before(toks: &[Token], first: usize, c: usize) -> Option<(usize, Range<usize>)> {
    let t = &toks[c];
    let ends_line = match t.kind {
        Kind::LineComment => !comment_text(t).starts_with('@'),
        Kind::BlockComment => {
            !t.text.contains('\n')
                && toks.get(c + 1).is_none_or(|n| n.nl)
                && !reads_as_annotation(&comment_text(t))
        }
        _ => false,
    };
    if !ends_line || t.nl || c <= first || is_comment(&toks[c - 1]) {
        return None;
    }
    let mut s = c - 1;
    while s > first && !toks[s].nl {
        s -= 1;
    }
    let mut open: Vec<usize> = Vec::new();
    let mut start = s;
    for (j, tok) in toks.iter().enumerate().take(c).skip(s) {
        if opens(tok.kind) {
            open.push(j);
        } else if closes(tok.kind) && open.pop().is_none() {
            start = j + 1;
        }
    }
    if let Some(&j) = open.last() {
        start = j + 1;
    }
    (start < c).then(|| (start, toks[start].start..t.start))
}

/// What a line of music needs from before it to be read alone: the last chord before
/// `toks[at]` (from `first`) and the last single note after it, which a `q` or a bare duration
/// repeats, as source text and its number of items.
fn note_context(toks: &[Token], chars: &[char], first: usize, at: usize) -> (String, usize) {
    let mut chord: Option<Range<usize>> = None;
    let mut note: Option<Range<usize>> = None;
    let mut open: Option<usize> = None;
    for t in &toks[first..at] {
        if chord_open(t) {
            open = Some(t.start);
        } else if t.kind == Kind::AngleClose && t.mode != Mode::Figure {
            if let Some(s) = open.take() {
                chord = Some(s..t.end);
                note = None;
            }
        } else if t.kind == Kind::Note && open.is_none() {
            note = Some(t.start..t.end);
        }
    }
    let mut out = String::new();
    let mut n = 0;
    for r in [chord, note].into_iter().flatten() {
        out.extend(&chars[r]);
        out.push(' ');
        n += 1;
    }
    (out, n)
}

/// The line of music a comment ends ([`line_before`]), with what it needs to be read alone.
fn music_line(toks: &[Token], chars: &[char], first: usize, c: usize) -> Option<Line> {
    let (start, range) = line_before(toks, first, c)?;
    let own = &toks[start..c];
    let drum = own
        .iter()
        .any(|t| t.mode == Mode::Drum && matches!(t.kind, Kind::Note | Kind::AngleOpen));
    // A line that starts with a length alone repeats the note before it.
    let bare = &toks[start];
    let bare_length = match bare.kind {
        Kind::Duration => true,
        Kind::Number => bare.text.bytes().all(|b| b.is_ascii_digit()),
        _ => false,
    };
    let repeats = own.iter().any(|t| t.kind == Kind::ChordRepeat) || bare_length;
    let (prefix, prefix_items) = if repeats {
        note_context(toks, chars, first, start)
    } else {
        (String::new(), 0)
    };
    Some(Line {
        text: chars[range].iter().collect(),
        prefix,
        prefix_items,
        drum,
    })
}

/// A line of music before a comment, as [`parse_line`] reads it.
struct Line {
    text: String,
    /// Source text read before the line: the chord and note a `q` or bare duration of the line
    /// repeats ([`note_context`]).
    prefix: String,
    /// The items `prefix` reads as.
    prefix_items: usize,
    /// The line is drum mode music (`bd4 sn`).
    drum: bool,
}

/// The text of a comment token as the parser keeps it.
fn comment_text(t: &Token) -> String {
    let s = t.text.as_str();
    match t.kind {
        Kind::BlockComment => s
            .strip_prefix("%{")
            .and_then(|s| s.strip_suffix("%}"))
            .unwrap_or(s)
            .trim()
            .to_string(),
        _ => s.strip_prefix('%').unwrap_or(s).trim_end().to_string(),
    }
}

/// One comment token of a definition's range.
struct Slot {
    block: bool,
    text: String,
    /// The music before it on its line, when it ends a line of music.
    line: Option<Line>,
}

/// The music of one source line as the parser reads it, standing alone as `{ line }` (or
/// `\lyricmode { line }`, `\drummode { line }`) in the file's note names, after what it
/// repeats ([`Line::prefix`]): the items the comment after it moves before.
fn parse_line(line: &Line, names: NoteNames, lyrics: bool) -> Option<Item> {
    let mode = if lyrics {
        "\\lyricmode "
    } else if line.drum {
        "\\drummode "
    } else {
        ""
    };
    let text = format!(
        "\\language \"{}\"\nline = {mode}{{ {}{}\n}}\n",
        language_name(names),
        line.prefix,
        line.text
    );
    let score = parse_export(&text).ok()?.parsed.score;
    if !score.measures.is_empty() {
        return None;
    }
    let mut defs = score
        .head
        .into_iter()
        .chain(score.tail)
        .filter_map(|t| match t {
            Top::Assign(a) => Some(a.value),
            _ => None,
        });
    match (defs.next(), defs.next()) {
        (Some(value), None) => Some(value),
        _ => None,
    }
}

/// The items of a line of music ([`parse_line`]) without those of its prefix.
fn line_items(line: &Line, names: NoteNames) -> Option<Vec<Item>> {
    let items = match parse_line(line, names, false)? {
        Item::Seq(g) => g.items,
        Item::Mode(m) if line.drum => match *m.music {
            Item::Seq(g) => g.items,
            _ => return None,
        },
        _ => return None,
    };
    (items.len() > line.prefix_items).then(|| items[line.prefix_items..].to_vec())
}

/// One walk over a definition's music in source order. Every comment it meets is the next
/// slot; with `apply`, one that ends a line of music moves before the items of that line.
struct Pass<'a> {
    names: NoteNames,
    slots: &'a [Slot],
    apply: bool,
    seen: usize,
    /// A comment of the model that is not the next slot: the walk does not follow the
    /// source, so nothing may move.
    lost: bool,
    moved: usize,
    /// Block comments made line comments ([`Pass::unblock`]).
    blocks: usize,
}

impl<'a> Pass<'a> {
    fn new(names: NoteNames, slots: &'a [Slot], apply: bool) -> Pass<'a> {
        Pass {
            names,
            slots,
            apply,
            seen: 0,
            lost: false,
            moved: 0,
            blocks: 0,
        }
    }

    /// A block comment that moves before its line becomes a line comment: it is one line, and
    /// a transform that cuts music into bars keeps a line comment with the bar after it.
    fn unblock(&mut self, c: &mut Comment) {
        if c.block.take().is_some() {
            c.text = format!(" {}", c.text);
            self.blocks += 1;
        }
    }

    /// Counts the next comment; its line's music when it is to move.
    fn next(&mut self, block: bool, text: &str) -> Option<&'a Line> {
        let slots = self.slots;
        let slot = slots.get(self.seen);
        self.seen += 1;
        match slot {
            Some(s) if s.block == block && s.text == text => s.line.as_ref().filter(|_| self.apply),
            _ => {
                self.lost = true;
                None
            }
        }
    }
}

/// How many items before `i` the line's items `line` are, when `before` ends with them.
fn line_start<T>(before: &[T], line: &[T], eq: impl Fn(&T, &T) -> bool) -> Option<usize> {
    let n = line.len();
    let ok = n > 0
        && n <= before.len()
        && before[before.len() - n..]
            .iter()
            .zip(line)
            .all(|(a, b)| eq(a, b));
    ok.then_some(n)
}

/// Whether an item of the model and one of a source line read on its own are the same music
/// as far as the line alone can tell: the line is read without the octave entry, the duration
/// and the chord it continues from (`\relative`, `c4 d e` then `f g`), so pitches compare by
/// step and alteration and durations not at all.
fn same_shape(a: &Item, b: &Item) -> bool {
    use ariolos_score::model::Pitch;
    let step = |p: &Option<Pitch>| p.map(|p| (p.step, p.alter));
    let all = |x: &[Item], y: &[Item]| {
        x.len() == y.len() && x.iter().zip(y).all(|(a, b)| same_shape(a, b))
    };
    match (a, b) {
        (Item::Note(x), Item::Note(y)) => step(&x.pitch) == step(&y.pitch) && x.drum == y.drum,
        (Item::Chord(x), Item::Chord(y)) => {
            x.notes.len() == y.notes.len()
                && x.notes
                    .iter()
                    .zip(&y.notes)
                    .all(|(m, n)| step(&m.pitch) == step(&n.pitch) && m.drum == n.drum)
        }
        (Item::Rest(_), Item::Rest(_))
        | (Item::Mrest(_), Item::Mrest(_))
        | (Item::Skip(_), Item::Skip(_)) => true,
        (Item::Seq(x), Item::Seq(y)) | (Item::Sim(x), Item::Sim(y)) => all(&x.items, &y.items),
        (Item::Tuplet(x), Item::Tuplet(y)) => x.ratio == y.ratio && all(&x.items, &y.items),
        (Item::Grace(x), Item::Grace(y)) => x.kind == y.kind && all(&x.items, &y.items),
        (Item::Context(x), Item::Context(y)) => {
            x.context == y.context && x.name == y.name && same_shape(&x.music, &y.music)
        }
        (Item::Repeat(x), Item::Repeat(y)) => {
            x.kind == y.kind && x.count == y.count && same_shape(&x.music, &y.music)
        }
        _ => a == b,
    }
}

fn pass_items(list: &mut [Item], p: &mut Pass<'_>) {
    let mut moves: Vec<(usize, usize)> = Vec::new();
    for i in 0..list.len() {
        let Item::Comment(c) = &list[i] else {
            pass_item(&mut list[i], p);
            continue;
        };
        let Some(line) = p.next(c.block.is_some(), &c.text) else {
            continue;
        };
        if let Some(items) = line_items(line, p.names) {
            if let Some(n) = line_start(&list[..i], &items, same_shape) {
                moves.push((i, n));
            }
        }
    }
    for (i, n) in moves {
        if let Item::Comment(c) = &mut list[i] {
            p.unblock(c);
        }
        list[i - n..=i].rotate_right(1);
        p.moved += 1;
    }
}

fn pass_syllables(list: &mut [Syllable], p: &mut Pass<'_>) {
    let mut moves: Vec<(usize, usize)> = Vec::new();
    for i in 0..list.len() {
        let Syllable::Comment(c) = &list[i] else {
            continue;
        };
        let Some(line) = p.next(c.block.is_some(), &c.text) else {
            continue;
        };
        if c.block.is_some() {
            continue;
        }
        if let Some(Item::Lyrics(l)) = parse_line(line, p.names, true) {
            if let Some(n) = line_start(&list[..i], &l.items, |a, b| a == b) {
                moves.push((i, n));
            }
        }
    }
    for (i, n) in moves {
        list[i - n..=i].rotate_right(1);
        p.moved += 1;
    }
}

fn pass_entries(list: &mut [ScoreEntry], p: &mut Pass<'_>) {
    let mut moves: Vec<(usize, usize)> = Vec::new();
    for i in 0..list.len() {
        let c = match &mut list[i] {
            ScoreEntry::Item(Item::Comment(c)) => c.clone(),
            ScoreEntry::Item(it) => {
                pass_item(it, p);
                continue;
            }
            ScoreEntry::Block(b) => {
                pass_block(&b.items, p);
                continue;
            }
        };
        let Some(line) = p.next(c.block.is_some(), &c.text) else {
            continue;
        };
        if let Some(items) = line_items(line, p.names) {
            let eq = |e: &ScoreEntry, x: &ScoreEntry| match (e, x) {
                (ScoreEntry::Item(a), ScoreEntry::Item(b)) => same_shape(a, b),
                _ => e == x,
            };
            let line: Vec<ScoreEntry> = items.into_iter().map(ScoreEntry::Item).collect();
            if let Some(n) = line_start(&list[..i], &line, eq) {
                moves.push((i, n));
            }
        }
    }
    for (i, n) in moves {
        if let ScoreEntry::Item(Item::Comment(c)) = &mut list[i] {
            p.unblock(c);
        }
        list[i - n..=i].rotate_right(1);
        p.moved += 1;
    }
}

/// Comments in blocks (`\with`, `\layout`) are counted, never moved: they are not music.
fn pass_block(items: &[BlockItem], p: &mut Pass<'_>) {
    for x in items {
        match x {
            BlockItem::Comment(c) => {
                p.next(c.block.is_some(), &c.text);
            }
            BlockItem::Block(b) => pass_block(&b.items, p),
            _ => {}
        }
    }
}

fn pass_item(it: &mut Item, p: &mut Pass<'_>) {
    match it {
        Item::Seq(g) | Item::Sim(g) => pass_items(&mut g.items, p),
        Item::Tuplet(t) => pass_items(&mut t.items, p),
        Item::Grace(g) => pass_items(&mut g.items, p),
        Item::AfterGrace(a) => {
            pass_item(&mut a.main, p);
            pass_items(&mut a.items, p);
        }
        Item::Context(c) => {
            if let Some(with) = &c.with {
                pass_block(with, p);
            }
            pass_item(&mut c.music, p);
        }
        Item::Repeat(r) => {
            pass_item(&mut r.music, p);
            // The endings are a list of their own: a comment that ends an ending's line
            // stands in it, between the endings.
            if let Some(alts) = &mut r.alternatives {
                pass_items(alts, p);
            }
        }
        Item::Lyrics(l) => pass_syllables(&mut l.items, p),
        Item::Lyricsto(l) => pass_item(&mut l.music, p),
        Item::Addlyrics(l) => pass_item(&mut l.music, p),
        Item::Mode(m) => pass_item(&mut m.music, p),
        _ => {}
    }
}

fn pass_top(top: &mut Top, p: &mut Pass<'_>) {
    match top {
        Top::Assign(a) => pass_item(&mut a.value, p),
        Top::Score(s) => pass_entries(&mut s.items, p),
        _ => {}
    }
}

/// Moves each comment that ends a source line of music before the first item of that line at
/// its level, and writes the block comments of bar variables as line comments ([`bar_blocks`];
/// see the module documentation). Runs on the model as read: the comments are found by their
/// tokens in `doc.source`, a definition's or the `\score`'s comments in source order; one whose
/// comments the model does not hold in that order is left alone. Refuses `%@` after code on its
/// line ([`annotations_after_code`]).
pub fn line_comments(doc: &mut Doc<'_>) -> Result<(), LyError> {
    let toks = ariolos_lex::tokenize(doc.source);
    let lines = crate::ir::LineIndex::new(doc.source);
    let defs = definition_starts(&toks);
    let late: Vec<Issue> = annotations_after_code(&toks, &defs, &doc.score)
        .into_iter()
        .map(|c| Issue::new("comment.place").line(lines.line(toks[c].start)))
        .collect();
    if !late.is_empty() {
        return Err(LyError::Refused(late));
    }
    bar_blocks(doc, &toks, &defs, &lines)?;
    if !(0..toks.len()).any(|c| line_before(&toks, 0, c).is_some()) {
        return Ok(());
    }
    let chars: Vec<char> = doc.source.chars().collect();
    let mut ranges = definitions(&toks);
    // LilyPond's implicit score (`read` wrapped the top-level music in a `\score`): its music
    // runs from its first token.
    if !toks.iter().any(|t| is_command(t, "\\score")) {
        if let Some(start) = implicit_music(&toks, &ranges) {
            ranges.push((Owner::Score, start..toks.len()));
        }
    }
    let mut met: HashMap<Owner, usize> = HashMap::new();
    let names = doc.names;
    let score = &mut doc.score;
    let slots_of = |range: &Range<usize>| -> Vec<Slot> {
        range
            .clone()
            .filter(|&c| is_comment(&toks[c]))
            .map(|c| Slot {
                block: toks[c].kind == Kind::BlockComment,
                text: comment_text(&toks[c]),
                line: music_line(&toks, &chars, range.start, c),
            })
            .collect()
    };
    let mut moved: Vec<(String, usize)> = Vec::new();
    let mut blocks = 0;
    for top in score.head.iter_mut().chain(score.tail.iter_mut()) {
        let owner = match top {
            Top::Assign(a) => Owner::Var(a.name.clone()),
            Top::Score(_) => Owner::Score,
            _ => continue,
        };
        let k = met.entry(owner.clone()).or_default();
        let nth = *k;
        *k += 1;
        let Some((_, range)) = ranges.iter().filter(|(o, _)| *o == owner).nth(nth) else {
            continue;
        };
        let slots = slots_of(range);
        if slots.iter().all(|s| s.line.is_none()) {
            continue;
        }
        let mut dry = Pass::new(names, &slots, false);
        pass_top(top, &mut dry);
        if dry.lost {
            continue;
        }
        let mut pass = Pass::new(names, &slots, true);
        pass_top(top, &mut pass);
        let place = match &owner {
            Owner::Var(name) => name.clone(),
            Owner::Score => "\\score".to_string(),
        };
        blocks += pass.blocks;
        moved.push((place, pass.moved));
    }
    // Bar variables, also of several measures: a comment that ends one of its lines stays in
    // that line's measure.
    for m in &mut score.measures {
        for (stream, bar) in &mut m.bars {
            let Bar::Structured(b) = bar else { continue };
            let owner = Owner::Var(format!("{stream}.{}", m.label));
            let Some((_, range)) = ranges.iter().find(|(o, _)| *o == owner) else {
                continue;
            };
            let slots = slots_of(range);
            if slots.iter().all(|s| s.line.is_none()) {
                continue;
            }
            let mut dry = Pass::new(names, &slots, false);
            pass_items(&mut b.items.clone(), &mut dry);
            if dry.lost {
                continue;
            }
            let mut pass = Pass::new(names, &slots, true);
            pass_items(&mut b.items, &mut pass);
            blocks += pass.blocks;
            moved.push((format!("{stream}.{}", m.label), pass.moved));
        }
    }
    for (place, n) in moved {
        for _ in 0..n {
            doc.report.add("ly.line_comment", None, identifier(&place));
        }
    }
    for _ in 0..blocks {
        doc.report.add("ly.block_comment", None, None);
    }
    Ok(())
}

/// The bars the model as read references anywhere (assemblies, helpers, `\score`).
fn bar_refs(score: &ariolos_score::Score) -> HashSet<(String, String)> {
    let mut out = HashSet::new();
    let mut add = |it: &Item| {
        walk(it, &mut |x| {
            if let Item::BarRef(r) = x {
                out.insert((r.stream.clone(), r.label.clone()));
            }
        });
    };
    for t in score.head.iter().chain(&score.tail) {
        match t {
            Top::Assign(a) => add(&a.value),
            Top::Score(s) => {
                for e in &s.items {
                    if let ScoreEntry::Item(it) = e {
                        add(it);
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// The bar variable `name` (`stream.label`) of the model as read.
fn bar_named<'s>(score: &'s mut ariolos_score::Score, name: &str) -> Option<&'s mut Bar> {
    let (stream, label) = name.split_once('.')?;
    score
        .measures
        .iter_mut()
        .find(|m| m.label == label)?
        .bars
        .get_mut(stream)
}

/// `%@` line comments after code on their line, as token indexes (malformed). The
/// printer writes a comment in music or between top-level statements on a line of its own,
/// where it would read as an annotation: such a comment is refused (`comment.place`). Only a
/// bar variable's trailing comment stays after its line, as it was.
fn annotations_after_code(
    toks: &[Token],
    defs: &[(Owner, usize, Range<usize>)],
    score: &ariolos_score::Score,
) -> Vec<usize> {
    let bar_value = |j: usize| {
        defs.iter().any(|(o, _, r)| {
            r.contains(&j)
                && matches!(o, Owner::Var(n) if n.split_once('.').is_some_and(|(s, l)| {
                    score.measures.iter().any(|m| m.label == l && m.bars.contains_key(s))
                }))
        })
    };
    let mut out = Vec::new();
    let mut depth = 0usize;
    for (c, t) in toks.iter().enumerate() {
        if opens(t.kind) {
            depth += 1;
        } else if closes(t.kind) {
            depth = depth.saturating_sub(1);
        }
        if t.kind != Kind::LineComment || t.nl || c == 0 || !comment_text(t).starts_with('@') {
            continue;
        }
        // Code before it on its line.
        let mut k = c - 1;
        let code = loop {
            if !is_comment(&toks[k]) {
                break true;
            }
            if toks[k].nl || k == 0 {
                break false;
            }
            k -= 1;
        };
        let trailing = depth == 0 && !is_comment(&toks[c - 1]) && bar_value(c - 1);
        if code && !trailing {
            out.push(c);
        }
    }
    out
}

/// The block comments of bar variables (strict notation puts each with its measure; the parser
/// keeps one above a bar variable as a line of its comments, its text without `%{ %}`): each
/// becomes line comments ([`block_text_lines`], `ly.block_comment`), and a one-line block that ends
/// a bar variable's line (`mel.1 = { c''1 } %{ held %}`, which the parser gives the next bar)
/// becomes that bar's trailing comment. A block with a line that would read as an annotation
/// (`%{ @allow … %}`) is refused (`comment.place`) on a bar the source references; on one it does
/// not, the line is named after the bar's stream when its comments go to a bar that stays
/// ([`rehome_comments`]).
fn bar_blocks(
    doc: &mut Doc<'_>,
    toks: &[Token],
    defs: &[(Owner, usize, Range<usize>)],
    lines: &crate::ir::LineIndex,
) -> Result<(), LyError> {
    let referenced = bar_refs(&doc.score);
    let used = |name: &str| {
        name.split_once('.')
            .is_some_and(|(s, l)| referenced.contains(&(s.to_string(), l.to_string())))
    };
    let mut issues = Vec::new();
    let mut blocks = 0;
    // The previous definition, when it is a bar variable: its name and value's token range.
    let mut prev: Option<(String, Range<usize>)> = None;
    for (owner, name_at, range) in defs {
        let this = match owner {
            Owner::Var(name) if bar_named(&mut doc.score, name).is_some() => Some(name.clone()),
            _ => None,
        };
        let Some(name) = this else {
            prev = None;
            continue;
        };
        let mut j = *name_at;
        while j > 0 && is_comment(&toks[j - 1]) {
            j -= 1;
        }
        let cands: Vec<usize> = (j..*name_at).collect();
        let bar = bar_named(&mut doc.score, &name).expect("found above");
        let entries = match bar {
            Bar::Structured(b) => b.comments.clone(),
            Bar::TextOnly(b) => b.comments.clone(),
        }
        .unwrap_or_default();
        // The model's comments are the last of the comment tokens above (a blank line in the
        // file head, or a trailing comment, ends them).
        let k = entries
            .iter()
            .rev()
            .zip(cands.iter().rev())
            .take_while(|(e, &c)| **e == comment_text(&toks[c]))
            .count();
        let (first_entry, first_cand) = (entries.len() - k, cands.len() - k);
        if !(0..k).any(|t| toks[cands[first_cand + t]].kind == Kind::BlockComment) {
            prev = Some((name, range.clone()));
            continue;
        }
        let mut kept: Vec<String> = entries[..first_entry].to_vec();
        let mut trailing: Option<(String, String)> = None;
        for t in 0..k {
            let c = cands[first_cand + t];
            let tok = &toks[c];
            let text = &entries[first_entry + t];
            if tok.kind != Kind::BlockComment {
                kept.push(text.clone());
                continue;
            }
            blocks += 1;
            let block = block_text_lines(text);
            let after_prev = prev.as_ref().filter(|(_, r)| {
                c == j
                    && j > 0
                    && r.contains(&(j - 1))
                    && !tok.nl
                    && !text.contains('\n')
                    && toks.get(c + 1).is_none_or(|n| n.nl)
            });
            let owner = after_prev.map_or(name.as_str(), |(p, _)| p.as_str());
            if block.iter().any(|l| reads_as_annotation(l)) && used(owner) {
                issues.push(
                    Issue::new("comment.place")
                        .line(lines.line(tok.start))
                        .at(owner),
                );
                continue;
            }
            match after_prev {
                Some((p, _)) => trailing = Some((p.clone(), block.concat())),
                None => kept.extend(block),
            }
        }
        let bar = bar_named(&mut doc.score, &name).expect("found above");
        let comments = match bar {
            Bar::Structured(b) => &mut b.comments,
            Bar::TextOnly(b) => &mut b.comments,
        };
        *comments = (!kept.is_empty()).then_some(kept);
        if let Some((p, text)) = trailing {
            if let Some(bar) = bar_named(&mut doc.score, &p) {
                let slot = match bar {
                    Bar::Structured(b) => &mut b.trailing_comment,
                    Bar::TextOnly(b) => &mut b.trailing_comment,
                };
                if slot.is_none() {
                    *slot = Some(text);
                }
            }
        }
        prev = Some((name, range.clone()));
    }
    if !issues.is_empty() {
        return Err(LyError::Refused(issues));
    }
    // A bar the source does not reference goes; the block comments inside its braces become
    // the lines of a bar that stays ([`rehome_comments`]).
    for m in &doc.score.measures {
        for (stream, bar) in &m.bars {
            let Bar::Structured(b) = bar else { continue };
            if referenced.contains(&(stream.clone(), m.label.clone())) {
                continue;
            }
            for it in &b.items {
                walk(it, &mut |x| {
                    if matches!(x, Item::Comment(c) if c.block.is_some()) {
                        blocks += 1;
                    }
                });
            }
        }
    }
    for _ in 0..blocks {
        doc.report.add("ly.block_comment", None, None);
    }
    Ok(())
}

/// Where the music of a file without `\score` starts: its first top-level token that is no
/// definition, no `\version`, `\language` or `\include` and their string, and no block.
fn implicit_music(toks: &[Token], ranges: &[(Owner, Range<usize>)]) -> Option<usize> {
    let mut i = 0;
    while i < toks.len() {
        if let Some((_, r)) = ranges.iter().find(|(_, r)| r.contains(&i)) {
            i = r.end.max(i + 1);
            continue;
        }
        let t = &toks[i];
        if is_comment(t) || definition_at(toks, i).is_some() || t.kind == Kind::Equals {
            i += 1;
            continue;
        }
        if matches!(t.text.as_str(), "\\version" | "\\language" | "\\include") {
            i += 2;
            continue;
        }
        if ["\\header", "\\paper", "\\layout", "\\midi"]
            .iter()
            .any(|w| is_command(t, w))
        {
            let mut depth = 0usize;
            let mut j = i + 1;
            while j < toks.len() {
                if opens(toks[j].kind) {
                    depth += 1;
                } else if closes(toks[j].kind) {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        break;
                    }
                }
                j += 1;
            }
            i = j + 1;
            continue;
        }
        return Some(i);
    }
    None
}

// ---- the run above a definition ----------------------------------------------------------------

/// How many of the comments that end `before` (the top-level items before definition `name`)
/// are the run directly above `name = …` in `source`: own-line `%` comments with no blank line
/// between them and it, which the parser gives a bar variable at that place. 0 when
/// the source has no such top-level definition or `before` does not end with that run.
pub(crate) fn run_above(source: &str, before: &[Top], name: &str) -> usize {
    let toks = ariolos_lex::tokenize(source);
    let mut depth = 0usize;
    let mut at = None;
    for (i, t) in toks.iter().enumerate() {
        if depth == 0 && definition_at(&toks, i).is_some_and(|(n, _)| n == name) {
            at = Some(i);
            break;
        }
        if opens(t.kind) {
            depth += 1;
        } else if closes(t.kind) {
            depth = depth.saturating_sub(1);
        }
    }
    let Some(mut j) = at else {
        return 0;
    };
    let mut run: Vec<String> = Vec::new();
    while j > 0 && toks[j - 1].kind == Kind::LineComment && toks[j - 1].nl && !toks[j].blank {
        j -= 1;
        run.push(comment_text(&toks[j]));
    }
    run.reverse();
    let n = run.len();
    let ends_with_run = n <= before.len()
        && before[before.len() - n..]
            .iter()
            .zip(&run)
            .all(|(t, text)| matches!(t, Top::Comment(c) if c.block.is_none() && &c.text == text));
    if ends_with_run {
        n
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The text a bar header keeps (`Some("")` for an empty one); `None` for any other comment.
    fn bar_header(text: &str) -> Option<String> {
        header_parts(text).map(|h| h.rest.to_string())
    }

    /// Labels after `unfold` gave the stream `s` bars `old` the labels `new`.
    fn labels(pairs: &[(u64, u64)]) -> Labels {
        let map = pairs
            .iter()
            .map(|(o, n)| (("s".to_string(), o.to_string()), n.to_string()))
            .collect();
        Labels::new(&map, &BTreeMap::new())
    }

    /// [`rewrite`] with the bar numbers of `labels`, the text only.
    fn top(text: &str, labels: &Labels) -> Option<Option<String>> {
        let nums = Numbers {
            labels,
            stream: None,
        };
        rewrite(text, &nums).map(|(t, _)| t)
    }

    #[test]
    fn bar_headers_keep_their_text() {
        assert_eq!(
            bar_header(" === BAR 5 === a minor: VI (F major)").as_deref(),
            Some("a minor: VI (F major)")
        );
        assert_eq!(bar_header(" === BAR 12 ===").as_deref(), Some(""));
        assert_eq!(
            bar_header(" === TAKT 3 === F-Dur: VI").as_deref(),
            Some("F-Dur: VI")
        );
        assert_eq!(
            bar_header(" ============ BAR 7 === D major: I ============").as_deref(),
            Some("D major: I")
        );
        assert_eq!(
            bar_header(" === BAR 1-4 === Intro").as_deref(),
            Some("Intro")
        );
        assert_eq!(
            bar_header(" === BAR 1–4 === Intro").as_deref(),
            Some("Intro")
        );
        assert_eq!(bar_header(" === INTRO 1 (bar 1) === C: V"), None);
        assert_eq!(bar_header(" === Full Score + MIDI ==="), None);
        assert_eq!(bar_header(" BAR 5: x"), None);
        // With every bar's label kept, the numbers stay, the dash as written.
        let kept = labels(&[]);
        assert_eq!(top("@allow piano.span", &kept), None);
        let kept = |t: &str| top(t, &kept).flatten();
        assert_eq!(kept(" === BAR 2 === x").as_deref(), Some(" Bar 2: x"));
        assert_eq!(
            kept(" === BAR 1-2 === Intro").as_deref(),
            Some(" Bars 1-2: Intro")
        );
        assert_eq!(kept(" === TAKT 3 === y").as_deref(), Some(" Takt 3: y"));
        assert_eq!(
            kept(" === TAKT 3–4 === y").as_deref(),
            Some(" Takte 3–4: y")
        );
        assert_eq!(kept(" === BAR 2 ===").as_deref(), Some(" Bar 2"));
        // Relabelled: the numbers in labels now; one without a label now takes them all.
        let moved = labels(&[(17, 1), (18, 2), (1, 3)]);
        assert_eq!(
            top(" === BAR 17-18 === Intro, see bar 1", &moved),
            Some(Some(" Bars 1-2: Intro, see bar 3".to_string()))
        );
        assert_eq!(
            top(" === BAR 2 === x", &moved),
            Some(Some(" x".to_string()))
        );
        assert_eq!(top(" === BAR 2 ===", &moved), Some(None));
        assert_eq!(
            top(" === BAR 17 === like bar 5", &moved),
            Some(Some(" like bar 5".to_string()))
        );
        // Every first use kept its label (bars used again are copies after them): the
        // numbers stay, also those of the copies.
        let reused = labels(&[(1, 1), (2, 2)]);
        assert_eq!(
            top(" === BAR 3 === Theme again (bar 1)", &reused),
            Some(Some(" Bar 3: Theme again (bar 1)".to_string()))
        );
    }

    fn header(text: &str, label: &str, labels: &Labels) -> Option<Option<String>> {
        let at = At {
            stream: "s",
            label,
            source: labels.source("s", label),
            labels,
        };
        header_line(text, &at).map(|(t, _)| t)
    }

    fn some(s: &str) -> Option<Option<String>> {
        Some(Some(s.to_string()))
    }

    #[test]
    fn a_header_keeps_its_range_in_labels_now() {
        let kept = labels(&[]);
        assert_eq!(
            header(" === BAR 5-8 === Theme", "5", &kept),
            some(" Bars 5-8: Theme")
        );
        assert_eq!(header(" === TAKT 5–6 ===", "5", &kept), some(" Takte 5–6"));
        assert_eq!(header(" === BAR 5 === x", "5", &kept), some(" x"));
        // A header of other bars keeps its numbers.
        assert_eq!(
            header(" === BAR 4-8 === Theme", "5", &kept),
            some(" Bars 4-8: Theme")
        );
        assert_eq!(
            header(" === BAR 2 === (bar 2 was cut)", "3", &kept),
            some(" Bar 2: (bar 2 was cut)")
        );
        assert_eq!(header("@allow piano.span", "5", &kept), None);
        let moved = labels(&[(17, 1), (18, 2), (19, 3)]);
        assert_eq!(
            header(" === BAR 17-19 === Intro", "1", &moved),
            some(" Bars 1-3: Intro")
        );
        // Each number is mapped once: the range is in labels now already.
        let twice = labels(&[(17, 1), (18, 2), (1, 3), (2, 4)]);
        assert_eq!(
            header(" === BAR 17-18 === Intro (bars 17-18)", "1", &twice),
            some(" Bars 1-2: Intro (bars 1-2)")
        );
        assert_eq!(
            header(" === BAR 1-2 === Verse", "3", &twice),
            some(" Bars 3-4: Verse")
        );
        // A header of another bar, in labels now; the rest names a bar without one: the
        // line keeps the source's numbering (this bar's range goes).
        assert_eq!(
            header(" === BAR 18 === like bar 17", "1", &twice),
            some(" Bar 2: like bar 1")
        );
        assert_eq!(
            header(" === BAR 17-18 === not bar 5", "1", &twice),
            some(" not bar 5")
        );
        // Bars that do not follow each other now.
        let apart = labels(&[(17, 1), (18, 5), (19, 6)]);
        assert_eq!(
            header(" === BAR 17-19 === Intro", "1", &apart),
            some(" Intro")
        );
    }

    #[test]
    fn pickup_and_named_headers_belong_to_their_bar() {
        let kept = labels(&[]);
        assert_eq!(
            header(" === PICKUP === (upbeat)", "0", &kept),
            some(" (upbeat)")
        );
        assert_eq!(header(" ==== auftakt ====", "0", &kept), Some(None));
        assert_eq!(header(" === PICKUP === (upbeat)", "1", &kept), None);
        let moved = labels(&[(17, 1), (18, 2)]);
        assert_eq!(
            header(" === INTRO 1 (bar 17) === F: I", "1", &moved),
            some(" INTRO 1: F: I")
        );
        assert_eq!(
            header(" === CODA (Takt 18) ===", "2", &moved),
            some(" CODA")
        );
        // It names another bar.
        assert_eq!(header(" === INTRO 1 (bar 18) === F: I", "1", &moved), None);
        assert_eq!(header(" === (bar 17) === F: I", "1", &moved), None);
    }

    #[test]
    fn bar_numbers_follow_the_new_labels() {
        let moved = labels(&[(17, 1), (18, 2), (19, 3), (20, 4)]);
        let renumbered = |text: &str, label: &str| {
            let at = At {
                stream: "s",
                label,
                source: moved.source("s", label),
                labels: &moved,
            };
            renumber(text, &at)
        };
        assert_eq!(
            renumbered(" Intro (bars 17-20)", "1").as_deref(),
            Some(" Intro (bars 1-4)")
        );
        // The dash as written.
        assert_eq!(
            renumbered(" bars 17–18 rise, bars 17 to 19", "1").as_deref(),
            Some(" bars 1–2 rise, bars 1 to 3")
        );
        assert_eq!(
            renumbered(" from bar 17 to bar 18, Takt 17.", "1").as_deref(),
            Some(" from bar 1 to bar 2, Takt 1.")
        );
        // Lists after a plural, measures and m.
        assert_eq!(
            renumbered(
                " see bars 17 and 18, Takte 19, 20 (measures 17-18), m. 19",
                "1"
            )
            .as_deref(),
            Some(" see bars 1 and 2, Takte 3, 4 (measures 1-2), m. 3")
        );
        // Another bar's number follows its label too; one without a label now keeps the
        // whole comment in the source's numbers.
        assert_eq!(
            renumbered(" like bar 19, see bar 17", "2").as_deref(),
            Some(" like bar 3, see bar 1")
        );
        assert_eq!(renumbered(" bar 18 then bar 5", "2"), None);
        assert_eq!(renumbered(" bars 17 and 5", "2"), None);
        assert_eq!(renumbered(" measures 17-18, m. 30", "2"), None);
        // A list after a singular: which numbers are bars is not known.
        assert_eq!(renumbered(" bar 17, 3 voices", "2"), None);
        assert_eq!(
            renumbered(" bar 18 again", "2").as_deref(),
            Some(" bar 2 again")
        );
        for unchanged in [
            " Crossbar 17",
            " bar 170",
            " bar 17a",
            " bars 17-25",
            "@x bar 17",
        ] {
            assert_eq!(renumbered(unchanged, "1"), None, "{unchanged}");
        }
        // A bar that kept its label.
        let kept = labels(&[(1, 1)]);
        let at = At {
            stream: "s",
            label: "1",
            source: "1",
            labels: &kept,
        };
        assert_eq!(renumber(" bar 1", &at), None);
    }

    #[test]
    fn a_bar_named_in_parentheses_follows_its_label() {
        let moved = labels(&[(3, 3), (4, 5), (5, 6)]);
        let at = |label: &'static str, labels: &'static str| At {
            stream: "s",
            label,
            source: labels,
            labels: &moved,
        };
        assert_eq!(
            paren_numbers("=== MODULATION (4) -> Ab ===", &at("5", "4")).as_deref(),
            Some("=== MODULATION (5) -> Ab ===")
        );
        assert_eq!(
            paren_numbers("=== BRIDGE (4–5) ===", &at("5", "4")).as_deref(),
            Some("=== BRIDGE (5–6) ===")
        );
        // Bars 3 and 4 no longer follow each other; another bar's number; no banner.
        assert_eq!(paren_numbers("=== VERSE (3-4) ===", &at("3", "3")), None);
        assert_eq!(paren_numbers("=== VERSE (3) ===", &at("5", "4")), None);
        assert_eq!(
            paren_numbers(" Bridge (4-5): brass tacet", &at("5", "4")).as_deref(),
            Some(" Bridge (5-6): brass tacet")
        );
        assert_eq!(paren_numbers(" (4 voices)", &at("5", "4")), None);
    }

    fn block(groups: &[(&str, &[&str])]) -> (Vec<String>, usize, usize) {
        let groups = groups
            .iter()
            .map(|(s, lines)| (s.to_string(), lines.iter().map(|l| l.to_string()).collect()))
            .collect();
        let mut n = Counts::default();
        let out = one_block(groups, "1", &mut n, 3, &|_| false, &|_| false);
        (out, n.merged.len(), n.tagged.len())
    }

    #[test]
    fn repeated_lines_merge_and_lines_of_one_stream_name_it() {
        let (out, merged, tagged) = block(&[
            ("mel", &[" C major: I (theme)", " G major: V7", "@allow x"]),
            (
                "vc",
                &[
                    " C major: I",
                    " G major: V",
                    "@allow x",
                    " ======",
                    " the root",
                ],
            ),
            (
                "bsn",
                &[
                    " C major: I (end)",
                    " bsn: doubles",
                    "% low",
                    "   still low",
                ],
            ),
        ]);
        assert_eq!(
            out,
            [
                " C major: I (theme)",
                " G major: V7",
                "@allow x",
                // only the same line merges: the start of one is not the same
                " [vc] C major: I",
                " [vc] G major: V",
                "@allow x",
                " ======",
                " [vc] the root",
                " [bsn] C major: I (end)",
                " bsn: doubles",
                "% [bsn] low",
                " [bsn]   still low",
            ]
        );
        assert_eq!((merged, tagged), (0, 6));
        // The same line in two streams stands for both: named after both, unless the first
        // stream is one of them in a source written measure by measure.
        let (out, merged, _) = block(&[("fl", &[" a"]), ("ob", &[" tacet"]), ("hn", &[" tacet"])]);
        assert_eq!(out, [" a", " [ob, hn] tacet"]);
        assert_eq!(merged, 1);
        let (out, ..) = block(&[("fl", &[" tacet"]), ("ob", &[" tacet"]), ("hn", &[" call"])]);
        assert_eq!(out, [" tacet", " [hn] call"]);
        // Streams listed in sections of their own: the first stream's lines are named too,
        // a line every stream had stays the measure's.
        let sectioned = |groups: Vec<(&str, Vec<&str>)>| {
            let present = groups.len();
            let groups = groups
                .into_iter()
                .map(|(s, l)| (s.to_string(), l.into_iter().map(String::from).collect()))
                .collect();
            one_block(
                groups,
                "1",
                &mut Counts::default(),
                present,
                &|_| true,
                &|_| false,
            )
        };
        assert_eq!(
            sectioned(vec![
                ("fl", vec![" tacet"]),
                ("ob", vec![" tacet"]),
                ("hn", vec![" call"])
            ]),
            [" [fl, ob] tacet", " [hn] call"]
        );
        assert_eq!(
            sectioned(vec![
                ("up", vec![" G: I", " rising"]),
                ("lo", vec![" G: I"])
            ]),
            [" G: I", " [up] rising"]
        );
        // Lines of one stream: none merged, none named.
        let (out, merged, tagged) = block(&[("mel", &[" x", " x"]), ("vc", &[])]);
        assert_eq!((out.len(), merged, tagged), (2, 0, 0));
        // The first stream with lines reads as the measure's own.
        let (out, ..) = block(&[("mel", &[]), ("vc", &[" one"]), ("bsn", &[" two"])]);
        assert_eq!(out, [" one", " [bsn] two"]);
        // A line some streams of the measure had (`present` counts them) is theirs; a stream
        // whose banner went above its assembly names its lines also when they are the only
        // ones. A line named already is not named again.
        let groups = |g: &[(&str, &[&str])]| -> Vec<(String, Vec<String>)> {
            g.iter()
                .map(|(s, l)| (s.to_string(), l.iter().map(|x| x.to_string()).collect()))
                .collect()
        };
        let three = |g: &[(&str, &[&str])], alone: &dyn Fn(&str) -> bool| {
            one_block(groups(g), "1", &mut Counts::default(), 3, &|_| true, alone)
        };
        assert_eq!(
            three(&[("fl", &[" tacet"]), ("ob", &[" tacet"])], &|_| false),
            [" [fl, ob] tacet"]
        );
        assert_eq!(three(&[("ob", &[" tacet"])], &|_| true), [" [ob] tacet"]);
        assert_eq!(three(&[("ob", &[" tacet"])], &|_| false), [" tacet"]);
        assert_eq!(
            three(&[("ob", &[" [alt] old take"]), ("fl", &[" x"])], &|_| false),
            [" [alt] old take", " [fl] x"]
        );
        let one = one_block(
            groups(&[("ob", &[" tacet"])]),
            "1",
            &mut Counts::default(),
            1,
            &|_| true,
            &|_| true,
        );
        assert_eq!(one, [" tacet"]);
    }

    #[test]
    fn banners_compare_by_title_and_rules_never_merge() {
        assert!(subsumed(" === VIOLA ===", " ---- VIOLA ----"));
        assert!(subsumed(" G major: I", " G major: I"));
        // the start of a line says less than the line
        assert!(!subsumed(" G major: I (walks)", " G major: I"));
        assert!(!subsumed(" D: V, then I", " D: V"));
        assert!(!subsumed(" G major: I", " G major: I (walks)"));
        assert!(!subsumed(" Themes", " Theme"));
        assert!(!subsumed(" ======", " ======"));
        assert!(!subsumed(" ", " "));
        assert_eq!(banner_title(" ==== CELLO ===="), Some("CELLO"));
        assert_eq!(banner_title("% ---- VARIATION ----"), Some("VARIATION"));
        assert_eq!(banner_title(" ==== CELLO"), None);
        assert_eq!(banner_title(" =========="), None);
        let lines = |v: &[&str]| v.iter().map(|l| l.to_string()).collect::<Vec<_>>();
        assert_eq!(leading_banner(&lines(&[" === CELLO ===", " x"]), "1"), 1);
        assert_eq!(leading_banner(&lines(&[" === BAR 1 ===", " x"]), "1"), 0);
        assert_eq!(leading_banner(&lines(&[" === PICKUP ==="]), "0"), 0);
        assert_eq!(
            leading_banner(&lines(&[" -----", " A", " B", " -----", " x"]), "1"),
            4
        );
        assert_eq!(leading_banner(&lines(&[" -----", " -----", " x"]), "1"), 0);
        assert_eq!(
            leading_banner(&lines(&[" -----", " A", " B", " C", " D", " -----"]), "1"),
            0
        );
    }

    /// The banners `stream_banners` takes from `src`, and the head's comments after it.
    fn banners(src: &str) -> (Vec<(String, Vec<String>)>, Vec<String>) {
        let mut doc = crate::read::read(src, &crate::Options::default()).unwrap();
        stream_banners(&mut doc).unwrap();
        let head = doc
            .score
            .head
            .iter()
            .filter_map(|t| match t {
                Top::Comment(c) => Some(c.text.clone()),
                _ => None,
            })
            .collect();
        (doc.stream_banners, head)
    }

    const ASSEMBLIES: &str = "flute = { \\fl.1 | \\fl.2 | }\ncello = { \\vc.1 | \\vc.2 | }\n\
        \\score { << \\new Staff \\flute \\new Staff \\cello >> }\n";

    #[test]
    fn banners_leave_the_bars_of_stream_ordered_sources() {
        let head = "\\version \"2.26.0\"\n\\language \"english\"\n\n% notes\n\n";
        let src = format!(
            "{head}% === FLUTE ===\n\nfl.1 = {{ c''1 }}\nfl.2 = {{ d''1 }}\n\
             % === CELLO ===\n% C: I\nvc.1 = {{ c1 }}\nvc.2 = {{ g,1 }}\n{ASSEMBLIES}"
        );
        let (taken, kept) = banners(&src);
        let want = |s: &str, l: &str| (s.to_string(), vec![l.to_string()]);
        assert_eq!(
            taken,
            [want("fl", " === FLUTE ==="), want("vc", " === CELLO ===")]
        );
        assert_eq!(kept, [" notes"]);
        // The head's last comment closes a block of comments: it stays.
        let src = format!(
            "{head}% intro\n% === FLUTE ===\n\nfl.1 = {{ c''1 }}\nfl.2 = {{ d''1 }}\n\
             % === CELLO ===\nvc.1 = {{ c1 }}\nvc.2 = {{ g,1 }}\n{ASSEMBLIES}"
        );
        let (taken, kept) = banners(&src);
        assert_eq!(taken, [want("vc", " === CELLO ===")]);
        assert_eq!(kept, [" notes", " intro", " === FLUTE ==="]);
        // Bars in measure order: every comment stays on its bar.
        let src = format!(
            "{head}% === FLUTE ===\n\nfl.1 = {{ c''1 }}\n% === CELLO ===\nvc.1 = {{ c1 }}\n\
             fl.2 = {{ d''1 }}\nvc.2 = {{ g,1 }}\n{ASSEMBLIES}"
        );
        assert_eq!(banners(&src).0, []);
        // A head banner that names no stream (a dedication) stays, also when another section
        // has a banner of its shape: that one does not name its stream either. A later
        // section's banner whose first word names its stream goes.
        let src = format!(
            "{head}% === For Anna ===\n\nfl.1 = {{ c''1 }}\nfl.2 = {{ d''1 }}\n\
             % === Cello enters ===\nvc.1 = {{ c1 }}\nvc.2 = {{ g,1 }}\n{ASSEMBLIES}"
        );
        let (taken, kept) = banners(&src);
        assert_eq!(taken, [want("vc", " === Cello enters ===")]);
        assert_eq!(kept, [" notes", " === For Anna ==="]);
        // Under a banner, a line shaped like a banner is the measure's form label: it stays.
        let src = format!(
            "{head}% === FLUTE ===\n% Flute: descant\n% --- Verse ---\n% === BAR 1 === C: I\n\
             fl.1 = {{ c''1 }}\nfl.2 = {{ d''1 }}\n\
             % === CELLO ===\nvc.1 = {{ c1 }}\nvc.2 = {{ g,1 }}\n{ASSEMBLIES}"
        );
        let (taken, _) = banners(&src);
        assert_eq!(
            taken[0],
            (
                "fl".to_string(),
                vec![" === FLUTE ===".to_string(), " Flute: descant".to_string()]
            )
        );
    }

    /// The comment lines of a text, trimmed: `%{ %}` gives one per line.
    fn comment_lines(src: &str) -> Vec<String> {
        let mut out = Vec::new();
        for t in ariolos_lex::tokenize(src) {
            match t.kind {
                Kind::LineComment => out.push(t.text[1..].trim().to_string()),
                Kind::BlockComment => {
                    let inner = t.text.trim_start_matches("%{").trim_end_matches("%}");
                    out.extend(
                        inner
                            .lines()
                            .map(str::trim)
                            .filter(|l| !l.is_empty())
                            .map(str::to_string),
                    );
                }
                _ => {}
            }
        }
        out
    }

    /// The words of a comment line that say something of its own: not the words and numbers
    /// a header or a new bar label brings or takes, not a stream's name in front.
    fn words(line: &str) -> Vec<&str> {
        const BAR: &[&str] = &[
            "BAR",
            "TAKT",
            "PICKUP",
            "AUFTAKT",
            "ANACRUSIS",
            "bar",
            "Bar",
            "bars",
            "Bars",
            "Takt",
            "Takte",
            "T",
        ];
        let line = line.trim_start_matches('%').trim_start();
        let line = match line.strip_prefix('[') {
            Some(r) if r.contains("] ") => &r[r.find("] ").expect("checked") + 2..],
            _ => line,
        };
        line.split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty() && !BAR.contains(w) && !w.bytes().all(|b| b.is_ascii_digit()))
            .collect()
    }

    fn within(part: &[&str], whole: &[&str]) -> bool {
        let mut rest = whole.iter();
        part.iter().all(|w| rest.any(|x| x == w))
    }

    /// No comment line is lost, none doubled, between `before` and `after`: every line says
    /// its words in a line of `after` (a merged line in the line it merged into), except a
    /// `%@` annotation (a removed bar's goes with it); a line of `after` stands no more often
    /// than lines that say it stand in `before`; rules are kept.
    fn kept_every_line(before: &str, after: &str) -> Result<(), String> {
        let (ins, outs) = (comment_lines(before), comment_lines(after));
        let notes: Vec<String> = ariolos_lex::tokenize(before)
            .into_iter()
            .filter(|t| t.kind == Kind::LineComment && t.text.starts_with("%@"))
            .map(|t| t.text[1..].trim().to_string())
            .collect();
        // A rule line (an empty `%`, which a block comment's empty line becomes, is none).
        let rules = |v: &[String]| {
            let mut r: Vec<String> = v
                .iter()
                .filter(|l| !l.is_empty() && !l.chars().any(char::is_alphanumeric))
                .cloned()
                .collect();
            r.sort();
            r
        };
        if rules(&ins) != rules(&outs) {
            return Err(format!("rules {:?} became {:?}", rules(&ins), rules(&outs)));
        }
        for l in ins.iter().filter(|l| !notes.contains(l)) {
            let w = words(l);
            if !w.is_empty() && !outs.iter().any(|o| within(&w, &words(o))) {
                return Err(format!("lost {l:?}"));
            }
        }
        for o in &outs {
            let w = words(o);
            let have = outs.iter().filter(|x| words(x) == w).count();
            let may = ins.iter().filter(|l| within(&w, &words(l))).count();
            if !w.is_empty() && have > may {
                return Err(format!("doubled {o:?}"));
            }
        }
        Ok(())
    }

    #[test]
    fn fixtures_keep_every_comment_line() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        let mut dirs: Vec<std::path::PathBuf> = std::fs::read_dir(root.join("comments"))
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.join("in.ly").exists())
            .collect();
        dirs.push(root.join("tree/pickup"));
        assert!(dirs.len() >= 7);
        for dir in dirs {
            let read = |f: &str| std::fs::read_to_string(dir.join(f)).unwrap();
            if let Err(e) = kept_every_line(&read("in.ly"), &read("out.ly")) {
                panic!("{}: {e}", dir.display());
            }
        }
        // The check itself: a lost line, a doubled one, a lost rule.
        let src = "% a b\n% === BAR 2 === c d\n% ----\n";
        assert!(kept_every_line(src, "% a b\n% c d\n% ----\n").is_ok());
        assert!(kept_every_line(src, "% a b\n% ----\n").is_err());
        assert!(kept_every_line(src, "% a b\n% c d\n% [vc] c d\n% ----\n").is_err());
        assert!(kept_every_line(src, "% a b\n% c d\n").is_err());
    }

    /// The refusals of `src` as (code, line, place).
    fn refusals(src: &str) -> Vec<(String, Option<u32>, Option<String>)> {
        match crate::import_ly(src, &crate::Options::default()) {
            Err(LyError::Refused(v)) => v.into_iter().map(|i| (i.code, i.line, i.at)).collect(),
            other => panic!("not refused: {:?}", other.map(|r| r.text)),
        }
    }

    fn place(line: u32, at: Option<&str>) -> (String, Option<u32>, Option<String>) {
        (
            "comment.place".to_string(),
            Some(line),
            at.map(str::to_string),
        )
    }

    #[test]
    fn comments_that_would_become_annotations_are_refused_at_their_line() {
        let head = "\\version \"2.26.0\"\n\\language \"english\"\n\\header { title = \"T\" tagline = ##f }\n";
        let tail = "melody = { \\clef treble \\key c \\major \\time 4/4 \\mel.1 | \\mel.2 | }\n\
                    \\score { \\new Staff \\with { midiInstrument = \"flute\" } \\melody \\layout {} \\midi {} }\n";
        // Above a bar, after it on its line, inside its braces.
        let src = format!(
            "{head}%{{ @allow piano.span %}}\nmel.1 = {{ c''1 }}\nmel.2 = {{ d''1 }}\n{tail}"
        );
        assert_eq!(refusals(&src), [place(4, Some("mel.1"))]);
        let src = format!("{head}mel.1 = {{ c''1 }} %{{ @x %}}\nmel.2 = {{ d''1 }}\n{tail}");
        assert_eq!(refusals(&src), [place(4, Some("mel.1"))]);
        let src = format!("{head}mel.1 = {{ c''1 }}\nmel.2 = {{ d''2 %{{ @x %}} d''2 }}\n{tail}");
        assert_eq!(refusals(&src), [place(5, Some("mel.2"))]);
        // In an assembly and in `\score`.
        let src = format!(
            "{head}mel.1 = {{ c''1 }}\nmel.2 = {{ d''1 }}\nmelody = {{ \\mel.1 | %{{ @x %}}\n \\mel.2 | }}\n\
             \\score {{ \\new Staff \\melody %{{ @y %}}\n \\layout {{}} \\midi {{}} }}\n"
        );
        assert_eq!(
            refusals(&src),
            [place(6, Some("melody")), place(8, Some("\\score"))]
        );
        // `%@` after code in music.
        let src = format!(
            "{head}melody = {{ c''1 | %@allow piano.span\n d''1 | }}\n\\score {{ \\new Staff \\melody }}\n"
        );
        assert_eq!(refusals(&src), [place(4, None)]);
    }

    /// The assembly `melody` of `asm` after `line_comments`, one string per item.
    fn moved(asm: &str) -> (Vec<String>, usize) {
        let src = format!(
            "\\version \"2.26.0\"\n\\language \"english\"\n\
             mel.1 = {{ c''1 }}\nmel.2 = {{ d''1 }}\nmel.3 = {{ e''1 }}\nmel.4 = {{ f''1 }}\n\
             melody = {asm}\n\\score {{ \\new Staff \\melody }}\n"
        );
        let mut doc = crate::read::read(&src, &crate::Options::default()).unwrap();
        line_comments(&mut doc).unwrap();
        let count = doc
            .report
            .entries()
            .iter()
            .find(|e| e.code == "ly.line_comment")
            .map_or(0, |e| e.count);
        let value = doc
            .score
            .head
            .iter()
            .chain(&doc.score.tail)
            .find_map(|t| match t {
                Top::Assign(a) if a.name == "melody" => Some(a.value.clone()),
                _ => None,
            })
            .unwrap();
        fn show(items: &[Item], out: &mut Vec<String>) {
            for it in items {
                match it {
                    Item::BarRef(r) => out.push(format!("{}.{}", r.stream, r.label)),
                    Item::Barcheck(_) => out.push("|".to_string()),
                    Item::Comment(c) => out.push(format!("%{}", c.text.trim())),
                    Item::Repeat(r) => {
                        out.push("repeat{".to_string());
                        if let Item::Seq(g) = &*r.music {
                            show(&g.items, out);
                        }
                        out.push("}".to_string());
                    }
                    _ => out.push("?".to_string()),
                }
            }
        }
        let mut out = Vec::new();
        if let Item::Seq(g) = &value {
            show(&g.items, &mut out);
        }
        (out, count)
    }

    #[test]
    fn a_line_comment_goes_before_its_line() {
        let (items, n) =
            moved("{\n  \\mel.1 | \\mel.2 |   % a\n  \\mel.3 |\n  % own line\n  \\mel.4 | % b\n}");
        assert_eq!(
            items,
            [
                "%a",
                "mel.1",
                "|",
                "mel.2",
                "|",
                "mel.3",
                "|",
                "%own line",
                "%b",
                "mel.4",
                "|"
            ]
        );
        assert_eq!(n, 2);
    }

    #[test]
    fn only_the_items_of_the_comments_level_and_line() {
        // After a group that opened on an earlier line: before what follows it. Inside a
        // group opened on the line: before the group's first item.
        let (items, n) = moved(
            "{ \\mel.1 | % a\n  \\repeat unfold 2 {\n    \\mel.2 |\n  } \\mel.3 | % b\n  \\repeat unfold 2 { \\mel.4 | % c\n  }\n}",
        );
        assert_eq!(
            items,
            [
                "%a", "mel.1", "|", "repeat{", "mel.2", "|", "}", "%b", "mel.3", "|", "repeat{",
                "%c", "mel.4", "|", "}"
            ]
        );
        assert_eq!(n, 3);
    }

    #[test]
    fn own_line_and_closing_comments_stay() {
        // A comment after a block comment, one after the closing brace (a top-level comment)
        // and one after a line that only closes a group: nothing to move.
        let (items, n) = moved(
            "{\n  \\mel.1 | %{ x %} % a\n  \\repeat unfold 2 {\n    \\mel.2 |\n  } % b\n  \\mel.3 | \\mel.4 |\n} % c",
        );
        assert_eq!(
            items,
            [
                "mel.1", "|", "%x", "%a", "repeat{", "mel.2", "|", "}", "%b", "mel.3", "|",
                "mel.4", "|"
            ]
        );
        assert_eq!(n, 0);
    }

    #[test]
    fn definitions_are_found_by_name() {
        let src =
            "x = { a } % t\nmel.1 = { c''1 }\n\"q\" = \\new Staff = \"s\" { b }\n\\score { \\x }";
        let toks = ariolos_lex::tokenize(src);
        let found: Vec<Owner> = definitions(&toks).into_iter().map(|(o, _)| o).collect();
        assert_eq!(
            found,
            [
                Owner::Var("x".to_string()),
                Owner::Var("mel.1".to_string()),
                Owner::Var("q".to_string()),
                Owner::Score
            ]
        );
    }

    #[test]
    fn the_run_above_a_definition_ends_at_a_blank_line() {
        let src = "\\version \"2.26.0\"\n\\language \"english\"\n\n% notes\n\n% first\n% second\n\
                   help = { c'4 } % after\nx = { \\help }\nmel.1 = { c''1 }\n";
        let head = parse_export(src).unwrap().parsed.score.head;
        let at = |name: &str| {
            head.iter()
                .position(|t| matches!(t, Top::Assign(a) if a.name == name))
                .unwrap()
        };
        let k = at("help");
        assert_eq!(k, 3);
        assert_eq!(run_above(src, &head[..k], "help"), 2);
        // A model that does not end with the run moves nothing.
        assert_eq!(run_above(src, &head[..k - 1], "help"), 0);
        // A comment after code on its line is no part of a run.
        assert!(matches!(&head[at("x") - 1], Top::Comment(c) if c.text == " after"));
        assert_eq!(run_above(src, &head[..at("x")], "x"), 0);
        assert_eq!(run_above(src, &head, "absent"), 0);
    }
}
