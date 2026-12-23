//! T10, layout: layout-only content is removed and reported.
//!
//! Removed:
//! - `\paper` and `\layout` blocks (top level or in the `\score`) whose settings all only size
//!   and space the page ([`PAGE_VARIABLES`]: margins, indents, line width, ragged fill, the
//!   flexible vertical spacings, page and system counts, page numbers); the `\score`'s `\midi`
//!   when it holds at most a `\tempo` with a number, which the sound check compares (a
//!   top-level `\midi` only when empty: our tools do not read one). Comments stay.
//! - Direction commands (`\dynamicDown`, `\stemUp`, `\slurNeutral` …), `\mergeDifferently…`,
//!   `\shiftOn`…, `\break`, `\noBreak`, `\pageBreak`; `\override` / `\revert` / `\once
//!   \override` of placement properties (`direction`, `padding`, offsets, `positions`,
//!   spacing); `\set Score.currentBarNumber`.
//! - The MIDI channel mapping: `midiChannelMapping = #'staff | #'instrument | #'voice` in a
//!   `\midi` block's `\context { \Score … }` (the `\context` goes when nothing else is in it),
//!   and `\set Score.midiChannelMapping = …` before the first note (the `\score` music, an
//!   assembly head, a stream's first bar; elsewhere it stays and the strict check refuses it).
//!   It only chooses LilyPond's MIDI channels: our player gives every part its own channel,
//!   and so does LilyPond's default, which also stops two staves sharing a channel from
//!   cutting each other's unison notes. With more than 15 contexts LilyPond gives a channel
//!   (all below `\Score` but voices and staff groups) its default wraps around, so a staff
//!   would play another one's instrument: refused (`midi.channels`) unless the mapping was
//!   `'staff`.
//!
//! The meaning check is the gate: what a removal changes in the notation or the sound is
//! refused there, except the stem and placement differences of a removed direction command
//! (in the staves and from the bar where it acted, [`Removed`]) and the bar-number offset.
//! Initial voice roles stay in the assembly. Local role switches may lose
//! stem placement. A changed fermata side still fails the meaning check.
//! `\autoBeamOff` and `\autoBeamOn` also stay: they control printed beams and lyric melismas.
//!
//! The report lists each removed layout command or block under ly.layout_removed.
//! Removed voice switches and stem, dynamic or text-spanner directions also record
//! their scope through [crate::report::Report::direction_removed]. MIDI channel
//! mappings removed from a file appear under ly.midi_channels.
//! Refusals: `layout.override` (an `\override` or `\revert` of a property this transform does
//! not know to be placement only: it may change the notation), `layout.block` (a `\paper`,
//! `\layout` or `\midi` setting not known to be layout-only, such as a `\context` block, an
//! engraver or performer removed, a channel mapping beside other `\Score` settings or
//! `midiMinimumVolume`: the meaning check cannot see what it does, so removing it is no known
//! rewrite), `midi.channels` (see above). Other `\set` and `\tweak` items stay, and the strict
//! check refuses them (`L2.verbatim`).

use std::collections::HashMap;

use ariolos_score::model::{Bar, BlockItem, Item, ScoreEntry, ScoreHead, Top, TopHead};
use ariolos_score::Score;

use crate::ir::Doc;
use crate::report::{Issue, Removed};
use crate::transforms::tree::{assigns, score_block, score_music, walk};
use crate::transforms::visit;
use crate::LyError;

/// Direction commands and other commands that only place things.
fn direction_command(name: &str) -> bool {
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
        || matches!(name, "shiftOn" | "shiftOnn" | "shiftOnnn" | "shiftOff")
}

fn voice_role(name: &str) -> bool {
    matches!(name, "voiceOne" | "voiceTwo" | "voiceThree" | "voiceFour")
}

/// Heads has already moved initial voice roles to the assembly. Keep those, and
/// report layout switches inside individual bars like any other local placement.
fn remove_command(name: &str, in_bar: bool) -> bool {
    if voice_role(name) {
        return in_bar;
    }
    crate::strict::LAYOUT_COMMANDS.contains(&name) || direction_command(name)
}

/// Grob properties that only place a grob (no other look, no sound).
const PLACEMENT: &[&str] = &[
    "direction",
    "padding",
    "staff-padding",
    "extra-offset",
    "X-offset",
    "Y-offset",
    "positions",
    "outside-staff-priority",
    "outside-staff-padding",
    "self-alignment-X",
    "self-alignment-Y",
    "shorten-pair",
    "minimum-distance",
    "minimum-length",
    "extra-spacing-width",
    "extra-spacing-height",
    "avoid-slur",
    "staff-staff-spacing",
    "default-staff-staff-spacing",
    "base-shortest-duration",
    "common-shortest-duration",
    "line-break-system-details",
];

/// `\paper` and `\layout` variables that only size and space the page: no printed content (no
/// header or footer markup, no fonts), no sound. A spacing variable may name one key
/// (`system-system-spacing.basic-distance`).
pub const PAGE_VARIABLES: &[&str] = &[
    "paper-width",
    "paper-height",
    "line-width",
    "indent",
    "short-indent",
    "top-margin",
    "bottom-margin",
    "left-margin",
    "right-margin",
    "inner-margin",
    "outer-margin",
    "binding-offset",
    "two-sided",
    "horizontal-shift",
    "ragged-right",
    "ragged-last",
    "ragged-bottom",
    "ragged-last-bottom",
    "system-system-spacing",
    "score-system-spacing",
    "markup-system-spacing",
    "score-markup-spacing",
    "markup-markup-spacing",
    "top-system-spacing",
    "top-markup-spacing",
    "last-bottom-spacing",
    "page-count",
    "system-count",
    "systems-per-page",
    "min-systems-per-page",
    "max-systems-per-page",
    "page-spacing-weight",
    "print-page-number",
    "print-first-page-number",
    "first-page-number",
];

/// A `\midi` tempo our sound check reads as LilyPond does: `\tempo 4 = 76`, `\tempo 4. = 108`,
/// `\tempo 4 = 70-80` (`ariolos_musicxml::playback`). A tempo with text is not one.
fn midi_tempo(lily: &str) -> bool {
    let Some((unit, bpm)) = lily
        .trim()
        .strip_prefix("\\tempo")
        .and_then(|r| r.split_once('='))
    else {
        return false;
    };
    let unit = unit.trim().trim_end_matches('.');
    let number = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let bpm = bpm.trim();
    number(unit)
        && match bpm.split_once('-') {
            Some((a, b)) => number(a.trim()) && number(b.trim()),
            None => number(bpm),
        }
}

/// Whether the original music sets a tempo with a number at its first moment (in any staff
/// or voice): then that tempo is LilyPond's and our player's start, not the `\midi` one.
fn music_tempo_at_start(doc: &Doc<'_>) -> bool {
    use ariolos_musicxml::timeline::{Anchor, DirKind};
    let Ok(original) = doc.original() else {
        return false;
    };
    let tl = &original.timeline;
    let numeric = |k: &DirKind| matches!(k, DirKind::Tempo { bpm: Some(_), .. });
    let start = tl
        .voices
        .iter()
        .flat_map(|v| v.events.iter())
        .filter(|e| e.onset.is_zero())
        .any(|e| e.dirs.iter().any(|d| numeric(&d.kind)));
    start
        || tl.parts.iter().flat_map(|p| p.dirs.iter()).any(|d| {
            let Anchor::Time { at, .. } = &d.anchor;
            at.is_zero() && numeric(&d.dir.kind)
        })
}

/// Whether every setting of a block is layout-only: comments, page variables, and in the
/// `\score`'s `\midi` (`score_midi`) a numeric `\tempo`.
fn layout_only(items: &[BlockItem], midi: bool, score_midi: bool) -> bool {
    items.iter().all(|i| match i {
        BlockItem::Comment(_) => true,
        BlockItem::Assign(a) => {
            !midi && PAGE_VARIABLES.contains(&a.name.split('.').next().unwrap_or(""))
        }
        BlockItem::Verbatim(v) => score_midi && midi_tempo(&v.lily),
        BlockItem::Block(_) => false,
    })
}

/// What an `\override` / `\revert` / `\once` verbatim item does: `Some(detail)` when it only
/// places a grob.
fn placement_override(lily: &str) -> Option<String> {
    let mut words = lily.split_whitespace().peekable();
    if words.peek() == Some(&"\\once") {
        words.next();
    }
    let head = words.next()?;
    if !matches!(head, "\\override" | "\\revert") {
        return None;
    }
    let target = words.next()?;
    let target = target.split('=').next()?.trim();
    // `Staff.Stem.direction`, `Stem.direction`, `Stem.details.beamed-lengths` -> the property.
    let prop = target.split('.').find(|p| PLACEMENT.contains(p))?;
    Some(format!("\\override.{prop}"))
}

// ---- MIDI channel mapping ----------------------------------------------------------------------

/// The values of `midiChannelMapping` LilyPond knows.
const CHANNEL_MAPPINGS: &[&str] = &["staff", "instrument", "voice"];

/// The mapping of `#'instrument`, when it is one LilyPond knows.
fn channel_mapping(value: &str) -> Option<&'static str> {
    let v = value.trim().strip_prefix("#'")?;
    CHANNEL_MAPPINGS.iter().find(|m| **m == v).copied()
}

/// Contexts that get no MIDI channel of their own: voices and staff groups.
const NO_CHANNEL: &[&str] = &[
    "Score",
    "Voice",
    "DrumVoice",
    "CueVoice",
    "NullVoice",
    "TabVoice",
    "StaffGroup",
    "PianoStaff",
    "GrandStaff",
    "ChoirStaff",
];

/// LilyPond's default mapping gives each staff-level context below `\Score` its own channel,
/// skipping the drum channel: more than this and the channels wrap, so a staff may play
/// another staff's instrument.
const MAX_CHANNEL_CONTEXTS: usize = 15;

/// The contexts in the `\score` music that LilyPond gives a MIDI channel with its default
/// mapping (every context but voices and groups; Lyrics, DrumStaff, ChordNames, FiguredBass
/// and Dynamics count, the last three to be safe), through variable references.
fn channel_contexts(score: &Score) -> usize {
    let vars: HashMap<&str, &Item> = assigns(score)
        .map(|a| (a.name.as_str(), &a.value))
        .collect();
    fn count(it: &Item, vars: &HashMap<&str, &Item>, depth: usize) -> usize {
        if depth > MAX_DEPTH {
            return 0;
        }
        let mut n = 0;
        walk(it, &mut |x| match x {
            Item::Context(c) if !NO_CHANNEL.contains(&c.context.as_str()) => n += 1,
            Item::Addlyrics(_) => n += 1,
            Item::Ref(r) => {
                if let Some(v) = vars.get(r.name.as_str()) {
                    n += count(v, vars, depth + 1);
                }
            }
            _ => {}
        });
        n
    }
    score_block(score)
        .map(|s| score_music(s).map(|it| count(it, &vars, 0)).sum())
        .unwrap_or(0)
}

/// Removes a `\context { \Score midiChannelMapping = #'… }` from a `\midi` block's items
/// (the whole `\context` when nothing else is in it; its comments stay in the block) and
/// returns the mapping. A `\context` with other settings stays (refused as `layout.block`).
fn strip_channel_mapping(items: &mut Vec<BlockItem>) -> Vec<&'static str> {
    let mut found = Vec::new();
    let mut out = Vec::with_capacity(items.len());
    for it in items.drain(..) {
        let BlockItem::Block(b) = &it else {
            out.push(it);
            continue;
        };
        let score = b.head == "\\context"
            && b.items
                .iter()
                .any(|i| matches!(i, BlockItem::Verbatim(v) if v.lily.trim() == "\\Score"));
        let mapping: Vec<&'static str> = b
            .items
            .iter()
            .filter_map(|i| match i {
                BlockItem::Assign(a) if a.name == "midiChannelMapping" => channel_mapping(&a.value),
                _ => None,
            })
            .collect();
        if !score || mapping.is_empty() {
            out.push(it);
            continue;
        }
        let BlockItem::Block(mut b) = it else {
            unreachable!("matched above")
        };
        b.items
            .retain(|i| !matches!(i, BlockItem::Assign(a) if a.name == "midiChannelMapping"));
        found.extend(mapping);
        let only_score = b.items.iter().all(|i| match i {
            BlockItem::Verbatim(v) => v.lily.trim() == "\\Score",
            BlockItem::Comment(_) => true,
            _ => false,
        });
        if only_score {
            out.extend(
                b.items
                    .into_iter()
                    .filter(|i| matches!(i, BlockItem::Comment(_))),
            );
        } else {
            out.push(BlockItem::Block(b));
        }
    }
    *items = out;
    found
}

/// The mapping of a `\set Score.midiChannelMapping = #'…` item.
fn set_mapping(it: &Item) -> Option<&'static str> {
    let Item::Verbatim(v) = it else { return None };
    if v.kind != "set:midiChannelMapping" {
        return None;
    }
    let rest = v.lily.trim().strip_prefix("\\set")?.trim();
    let (target, value) = rest.split_once('=')?;
    (target.trim() == "Score.midiChannelMapping").then_some(())?;
    channel_mapping(value)
}

/// Whether `it` takes time or holds music (a set after it no longer acts at the start).
fn music(it: &Item) -> bool {
    !matches!(
        it,
        Item::Comment(_)
            | Item::Clef(_)
            | Item::Key(_)
            | Item::Time(_)
            | Item::Tempo(_)
            | Item::Partial(_)
            | Item::Barline(_)
            | Item::Mark(_)
            | Item::Command(_)
            | Item::Verbatim(_)
    )
}

/// Removes the `\set Score.midiChannelMapping` items of `items` that come before its first
/// music (all of them when `parallel`: the parts of `<< >>` all start there), looking with
/// `nested` into the `<< >>`, `{ }` and contexts the list starts with (the `\score` music);
/// returns their mappings.
fn strip_initial_sets(
    items: &mut Vec<Item>,
    nested: bool,
    parallel: bool,
    found: &mut Vec<&'static str>,
) {
    let mut k = 0;
    while k < items.len() {
        if let Some(m) = set_mapping(&items[k]) {
            found.push(m);
            items.remove(k);
            continue;
        }
        if nested {
            match &mut items[k] {
                Item::Sim(g) => strip_initial_sets(&mut g.items, true, true, found),
                Item::Seq(g) => strip_initial_sets(&mut g.items, true, false, found),
                Item::Context(c) => match &mut *c.music {
                    Item::Sim(g) => strip_initial_sets(&mut g.items, true, true, found),
                    Item::Seq(g) => strip_initial_sets(&mut g.items, true, false, found),
                    _ => {}
                },
                _ => {}
            }
        }
        if !parallel && music(&items[k]) {
            return;
        }
        k += 1;
    }
}

/// The channel mapping (`midiChannelMapping`) goes from the `\midi` blocks and from a
/// `\set Score.midiChannelMapping` at the start of the music: our player gives every part its
/// own channel anyway, and so does LilyPond's default, unless the score has more channel
/// contexts than channels (`midi.channels`). Returns the mappings removed.
fn channel_mappings(doc: &mut Doc<'_>) -> Result<Vec<&'static str>, LyError> {
    let mut found = Vec::new();
    for list in [&mut doc.score.head, &mut doc.score.tail] {
        for t in list.iter_mut() {
            match t {
                Top::Block(b) if b.head == TopHead::Midi => {
                    found.extend(strip_channel_mapping(&mut b.items));
                }
                Top::Score(s) => {
                    for e in &mut s.items {
                        if let ScoreEntry::Block(b) = e {
                            if b.head == ScoreHead::Midi {
                                found.extend(strip_channel_mapping(&mut b.items));
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }
    // `\set Score.midiChannelMapping` before the first note: a bar of the first measure (a
    // stream's first bar later in the piece is not the start), an assembly head, the `\score`
    // music.
    let first = doc.score.measures.first().map(|m| m.label.clone());
    visit::places(&mut doc.score, &mut |place, items| match place {
        visit::Place::Bar { label, .. } => {
            if first.as_deref() == Some(label.as_str()) {
                strip_initial_sets(items, false, false, &mut found);
            }
        }
        visit::Place::Var(_) => {
            if let Some(Item::Seq(g)) = items.first_mut() {
                strip_initial_sets(&mut g.items, false, false, &mut found);
            }
        }
        visit::Place::Score => strip_initial_sets(items, true, false, &mut found),
    });
    if found.iter().any(|m| *m != "staff") && channel_contexts(&doc.score) > MAX_CHANNEL_CONTEXTS {
        return Err(Issue::new("midi.channels").at("\\midi").into());
    }
    Ok(found)
}

/// See the module documentation.
pub fn apply(doc: &mut Doc<'_>) -> Result<(), LyError> {
    let mut removed: Vec<(Option<String>, String)> = Vec::new();
    let mut refused: Vec<Issue> = Vec::new();
    let mappings = channel_mappings(doc)?;
    // A `\midi` tempo goes only where the music sets a tempo at its start: else it is the
    // piece's tempo, which LilyPond and our player would lose with it.
    let has_midi_tempo = doc.score.head.iter().chain(&doc.score.tail).any(|t| {
        matches!(t, Top::Score(s) if s.items.iter().any(|e| matches!(e,
            ScoreEntry::Block(b) if b.head == ScoreHead::Midi
                && b.items.iter().any(|i| matches!(i, BlockItem::Verbatim(v) if midi_tempo(&v.lily))))))
    });
    let start_tempo = has_midi_tempo && music_tempo_at_start(doc);
    // Top-level blocks; their comments stay where the block was, as top-level comments.
    for list in [&mut doc.score.head, &mut doc.score.tail] {
        let old = std::mem::take(list);
        for t in old {
            match t {
                Top::Block(b) if b.head != TopHead::Header => {
                    let midi = b.head == TopHead::Midi;
                    if !layout_only(&b.items, midi, false) {
                        refused.push(Issue::new("layout.block").at(b.head.text()));
                        list.push(Top::Block(b));
                        continue;
                    }
                    removed.push((None, b.head.text().to_string()));
                    list.extend(b.items.into_iter().filter_map(|i| match i {
                        BlockItem::Comment(c) => Some(Top::Comment(c)),
                        _ => None,
                    }));
                }
                t => list.push(t),
            }
        }
    }
    // The `\score`'s `\layout` and `\midi`.
    for t in doc.score.head.iter_mut().chain(doc.score.tail.iter_mut()) {
        let Top::Score(s) = t else { continue };
        for e in &mut s.items {
            let ScoreEntry::Block(b) = e else { continue };
            if b.head == ScoreHead::Header {
                continue;
            }
            let midi = b.head == ScoreHead::Midi;
            if !layout_only(&b.items, midi, midi && (start_tempo || !has_midi_tempo)) {
                refused.push(Issue::new("layout.block").at(b.head.text()));
                continue;
            }
            let before = b.items.len();
            b.items.retain(|i| matches!(i, BlockItem::Comment(_)));
            if b.items.len() != before {
                removed.push((None, b.head.text().to_string()));
            }
        }
    }
    if !refused.is_empty() {
        return Err(refused.into());
    }
    // Where the direction commands our interpretation reads acted, before they go.
    for r in direction_scopes(&doc.score) {
        doc.report.direction_removed(r);
    }
    // Commands in bars, assemblies and the `\score` music.
    visit::all_lists(&mut doc.score, &mut |place, items| {
        items.retain(|it| {
            let detail = match it {
                Item::Command(c) if remove_command(&c.name, place.bar().is_some()) => {
                    Some(format!("\\{}", c.name))
                }
                Item::Verbatim(v) if v.kind == "set:currentBarNumber" => {
                    Some("currentBarNumber".to_string())
                }
                Item::Verbatim(v) if v.kind == "override" => match placement_override(&v.lily) {
                    Some(d) => Some(d),
                    None => {
                        refused.push(Issue::new("layout.override").at(&place.at()));
                        None
                    }
                },
                _ => None,
            };
            match detail {
                Some(d) => {
                    removed.push((place.bar().map(str::to_string), d));
                    false
                }
                None => true,
            }
        });
    });
    if !refused.is_empty() {
        refused.dedup();
        return Err(refused.into());
    }
    // Direction commands first: they say most about what changes in the print.
    removed.sort_by_key(|(_, d)| {
        let name = d.trim_start_matches('\\');
        !(direction_command(name) || d.ends_with("direction"))
    });
    for (bar, detail) in removed {
        doc.report
            .add("ly.layout_removed", bar.as_deref(), Some(&detail));
    }
    for m in mappings {
        doc.report.add("ly.midi_channels", None, Some(m));
    }
    Ok(())
}

// ---- where a direction command acted -------------------------------------------------------

/// Commands that change the interpreted stem direction. Record their scope only
/// if removed. The meaning check still compares the side of individual marks.
pub(crate) fn sets_stem(name: &str) -> bool {
    voice_role(name) || matches!(name, "stemUp" | "stemDown" | "stemNeutral" | "oneVoice")
}

fn read_by_interpretation(name: &str) -> bool {
    sets_stem(name)
        || ["dynamic", "textSpanner"].iter().any(|g| {
            name.strip_prefix(g)
                .is_some_and(|rest| matches!(rest, "Up" | "Down" | "Neutral"))
        })
}

/// Deepest variable nesting followed (assemblies of assemblies are refused by `tree`).
const MAX_DEPTH: usize = 16;

/// The streams whose bars `it` shows, through variable references, in written order.
fn streams_in(it: &Item, vars: &HashMap<&str, &Item>, depth: usize, out: &mut Vec<String>) {
    if depth > MAX_DEPTH {
        return;
    }
    walk(it, &mut |x| match x {
        Item::BarRef(r) if !out.contains(&r.stream) => out.push(r.stream.clone()),
        Item::Ref(r) => {
            if let Some(v) = vars.get(r.name.as_str()) {
                streams_in(v, vars, depth + 1, out);
            }
        }
        _ => {}
    });
}

/// The label of the first bar `items` show, through variable references.
fn first_label(items: &[Item], vars: &HashMap<&str, &Item>, depth: usize) -> Option<String> {
    if depth > MAX_DEPTH {
        return None;
    }
    let mut found: Option<String> = None;
    for it in items {
        walk(it, &mut |x| {
            if found.is_some() {
                return;
            }
            match x {
                Item::BarRef(r) => found = Some(r.label.clone()),
                Item::Ref(r) => {
                    if let Some(v) = vars.get(r.name.as_str()) {
                        found = first_label(std::slice::from_ref(*v), vars, depth + 1);
                    }
                }
                _ => {}
            }
        });
        if found.is_some() {
            break;
        }
    }
    found
}

/// Every direction command our interpretation reads, with where it acts: in a bar, that bar's
/// stream from the bar on; in a variable, the streams it shows from the first bar after the
/// command; in the `\score` music, the streams of the innermost context around it, likewise.
fn direction_scopes(score: &Score) -> Vec<Removed> {
    let vars: HashMap<&str, &Item> = assigns(score)
        .map(|a| (a.name.as_str(), &a.value))
        .collect();
    let mut out = Vec::new();
    for m in &score.measures {
        for (stream, b) in &m.bars {
            if let Bar::Structured(b) = b {
                let at = Scan {
                    streams: std::slice::from_ref(stream),
                    bar: Some(&m.label),
                };
                scan_list(&b.items, &at, &vars, &mut out);
            }
        }
    }
    for a in assigns(score) {
        let mut streams = Vec::new();
        streams_in(&a.value, &vars, 0, &mut streams);
        let at = Scan {
            streams: &streams,
            bar: None,
        };
        scan_item(&a.value, &at, &vars, &mut out);
    }
    if let Some(s) = score_block(score) {
        for it in score_music(s) {
            let mut streams = Vec::new();
            streams_in(it, &vars, 0, &mut streams);
            let at = Scan {
                streams: &streams,
                bar: None,
            };
            scan_item(it, &at, &vars, &mut out);
        }
    }
    out
}

/// Where a scanned list stands.
struct Scan<'a> {
    streams: &'a [String],
    /// The bar label, inside a bar.
    bar: Option<&'a str>,
}

fn scan_item(it: &Item, at: &Scan<'_>, vars: &HashMap<&str, &Item>, out: &mut Vec<Removed>) {
    match it {
        Item::Seq(g) | Item::Sim(g) => scan_list(&g.items, at, vars, out),
        Item::Tuplet(t) => scan_list(&t.items, at, vars, out),
        Item::Grace(g) => scan_list(&g.items, at, vars, out),
        Item::AfterGrace(a) => {
            scan_item(&a.main, at, vars, out);
            scan_list(&a.items, at, vars, out);
        }
        Item::Context(c) => {
            // The context's own streams, when it shows bars.
            let mut inner = Vec::new();
            streams_in(&c.music, vars, 0, &mut inner);
            let narrow = Scan {
                streams: if inner.is_empty() { at.streams } else { &inner },
                bar: at.bar,
            };
            scan_item(&c.music, &narrow, vars, out);
        }
        Item::Repeat(r) => {
            scan_item(&r.music, at, vars, out);
            for alt in r.alternatives.iter().flatten() {
                scan_item(alt, at, vars, out);
            }
        }
        Item::Lyricsto(l) => scan_item(&l.music, at, vars, out),
        Item::Addlyrics(l) => scan_item(&l.music, at, vars, out),
        Item::Mode(m) => scan_item(&m.music, at, vars, out),
        _ => {}
    }
}

fn scan_list(items: &[Item], at: &Scan<'_>, vars: &HashMap<&str, &Item>, out: &mut Vec<Removed>) {
    for (i, it) in items.iter().enumerate() {
        if let Item::Command(c) = it {
            if remove_command(&c.name, at.bar.is_some()) && read_by_interpretation(&c.name) {
                let from = match at.bar {
                    Some(label) => Some(label.to_string()),
                    None => first_label(&items[i + 1..], vars, 0),
                };
                out.push(Removed {
                    command: format!("\\{}", c.name),
                    streams: at.streams.to_vec(),
                    from,
                });
            }
        }
        scan_item(it, at, vars, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Options;

    #[test]
    fn layout_commands_are_known() {
        assert!(direction_command("dynamicDown"));
        assert!(direction_command("mergeDifferentlyDottedOn"));
        assert!(!direction_command("voiceOne"));
        assert!(!direction_command("stemming"));
        assert_eq!(
            placement_override("\\once \\override Stem.direction = #UP").as_deref(),
            Some("\\override.direction")
        );
        assert_eq!(
            placement_override("\\override NoteHead.style = #'cross"),
            None
        );
        assert!(midi_tempo("\\tempo 4 = 76"));
        assert!(midi_tempo("\\tempo 4. = 108"));
        assert!(midi_tempo("\\tempo 4 = 70-80"));
        assert!(!midi_tempo("\\tempo \"Allegro\" 4 = 120"));
        assert!(!midi_tempo("\\tempo 4 = #(* 2 40)"));
    }

    /// A small strict-shaped file with `paper` at the top and `layout` and `midi` as the
    /// `\score`'s blocks.
    fn file(paper: &str, layout: &str, midi: &str) -> String {
        format!(
            "\\version \"2.26.0\"\n\\language \"english\"\n\\header {{ title = \"L\" tagline = ##f }}\n\
             {paper}\nmel.1 = {{ c''1 }}\nmel = {{ \\clef treble \\key c \\major \\time 4/4 \\mel.1 | \\bar \"|.\" }}\n\
             \\score {{\n  \\new Staff \\with {{ midiInstrument = \"flute\" }} \\mel\n  \\layout {{ {layout} }}\n  \\midi {{ {midi} }}\n}}\n"
        )
    }

    fn run(src: &str) -> Result<Doc<'_>, Vec<String>> {
        let mut doc = crate::read::read(src, &Options::default()).expect("reads");
        match apply(&mut doc) {
            Ok(()) => Ok(doc),
            Err(LyError::Refused(v)) => Err(v.into_iter().map(|i| i.code).collect()),
            Err(e) => panic!("{e:?}"),
        }
    }

    #[test]
    fn only_page_settings_and_a_midi_tempo_are_removed() {
        for (paper, layout, midi) in [
            (
                "\\paper { binding-offset = 5\\mm short-indent = 5\\mm print-page-number = ##f }",
                "",
                "\\tempo 4. = 108",
            ),
            (
                "\\paper { ragged-bottom = ##t system-system-spacing.basic-distance = #12 }",
                "indent = 0 line-width = 150\\mm",
                "",
            ),
        ] {
            // a `\midi` tempo goes where the music starts with that tempo
            let src = file(paper, layout, midi)
                .replace("\\clef treble", "\\tempo 4. = 108 \\clef treble");
            let doc = run(&src).unwrap_or_else(|e| panic!("{paper}: {e:?}"));
            assert!(doc.report.has("ly.layout_removed"), "{paper}");
        }
        // the piece's only tempo stays a refusal: LilyPond and our player would lose it
        let only = file("", "", "\\tempo 4 = 90");
        assert_eq!(run(&only).err(), Some(vec!["layout.block".to_string()]));
        // Settings whose effect the meaning check cannot see.
        for (what, paper, layout, midi) in [
            (
                "a performer removed",
                "",
                "",
                "\\context { \\Voice \\remove \"Dynamic_performer\" }",
            ),
            ("a MIDI volume", "", "", "midiMinimumVolume = #0.2"),
            (
                "the channel mapping beside another setting",
                "",
                "",
                "\\context { \\Score midiChannelMapping = #'instrument midiMinimumVolume = #0.2 }",
            ),
            (
                "an unknown channel mapping",
                "",
                "",
                "\\context { \\Score midiChannelMapping = #'track }",
            ),
            ("a tempo with text", "", "", "\\tempo \"Allegro\" 4 = 120"),
            (
                "an engraver removed",
                "",
                "\\context { \\Staff \\remove \"Time_signature_engraver\" }",
                "",
            ),
            (
                "page markup",
                "\\paper { oddHeaderMarkup = \\markup { \"x\" } }",
                "",
                "",
            ),
            (
                "a top-level context",
                "\\layout { \\context { \\Staff \\consists \"Ambitus_engraver\" } }",
                "",
                "",
            ),
        ] {
            let src = file(paper, layout, midi);
            assert_eq!(
                run(&src).err(),
                Some(vec!["layout.block".to_string()]),
                "{what}"
            );
        }
    }

    #[test]
    fn the_channel_mapping_goes_from_midi_blocks_and_initial_sets() {
        for (what, layout, midi) in [
            (
                "in the score's \\midi",
                "",
                "\\context { \\Score midiChannelMapping = #'instrument }",
            ),
            (
                "with a comment",
                "",
                "\\context { \\Score % channels\n midiChannelMapping = #'voice }",
            ),
            (
                "staff",
                "",
                "\\context { \\Score midiChannelMapping = #'staff }",
            ),
        ] {
            let src = file("", layout, midi);
            let doc = run(&src).unwrap_or_else(|e| panic!("{what}: {e:?}"));
            assert!(doc.report.has("ly.midi_channels"), "{what}");
            let printed = ariolos_score::print_score(&doc.score).unwrap();
            assert!(!printed.contains("midiChannelMapping"), "{what}: {printed}");
            assert!(!printed.contains("\\context"), "{what}: {printed}");
            assert_eq!(
                printed.matches("% channels").count(),
                src.matches("% channels").count(),
                "{what}: comments kept once"
            );
        }
        // At the start of a bar, of an assembly and of the `\score` music.
        for (old, new) in [
            (
                "mel.1 = { c''1 }",
                "mel.1 = { \\set Score.midiChannelMapping = #'instrument c''1 }",
            ),
            (
                "mel = { \\clef",
                "mel = { \\set Score.midiChannelMapping = #'instrument \\clef",
            ),
            (
                "\\score {\n  \\new Staff",
                "\\score {\n  << \\set Score.midiChannelMapping = #'instrument \\new Staff",
            ),
        ] {
            let mut src = file("", "", "").replacen(old, new, 1);
            if new.contains("<<") {
                src = src.replacen("\\mel\n", "\\mel >>\n", 1);
            }
            let doc = run(&src).unwrap_or_else(|e| panic!("{new}: {e:?}"));
            assert_eq!(
                doc.report
                    .entries()
                    .iter()
                    .find(|e| e.code == "ly.midi_channels")
                    .map(|e| e.details.clone()),
                Some(vec!["instrument".to_string()]),
                "{new}"
            );
            let printed = ariolos_score::print_score(&doc.score).unwrap();
            assert!(!printed.contains("midiChannelMapping"), "{printed}");
        }
        // After the first note it stays (the strict check refuses it).
        let late = file("", "", "").replacen(
            "mel.1 = { c''1 }",
            "mel.1 = { c''2 \\set Score.midiChannelMapping = #'instrument c''2 }",
            1,
        );
        let doc = run(&late).expect("left alone");
        assert!(!doc.report.has("ly.midi_channels"));
    }

    #[test]
    fn a_mapping_is_refused_where_lilypond_runs_out_of_channels() {
        let staves = |n: usize, lyrics: usize| {
            let mut s = String::from(
                "\\version \"2.26.0\"\n\\language \"english\"\n\\header { title = \"L\" tagline = ##f }\nmel.1 = { c''1 }\nwords = \\lyricmode { a }\nmel = { \\clef treble \\key c \\major \\time 4/4 \\mel.1 | \\bar \"|.\" }\n\\score {\n  <<\n",
            );
            for _ in 0..n {
                s.push_str("    \\new Staff \\with { midiInstrument = \"flute\" } \\mel\n");
            }
            for _ in 0..lyrics {
                s.push_str("    \\new Lyrics \\lyricsto \"x\" \\words\n");
            }
            s.push_str("  >>\n  \\layout {}\n  \\midi { \\context { \\Score midiChannelMapping = #'instrument } }\n}\n");
            s
        };
        assert!(run(&staves(15, 0)).is_ok());
        assert_eq!(
            run(&staves(16, 0)).err(),
            Some(vec!["midi.channels".to_string()])
        );
        assert_eq!(
            run(&staves(14, 2)).err(),
            Some(vec!["midi.channels".to_string()])
        );
        // `'staff` is LilyPond's default: nothing changes, nothing is refused.
        let plain = staves(16, 0).replace("#'instrument", "#'staff");
        assert!(run(&plain).is_ok());
    }

    #[test]
    fn a_refused_block_is_placed_at_its_line() {
        let src = include_str!("../../tests/fixtures/layout/refuse/layout.block.ly");
        match crate::import_ly(src, &Options::default()) {
            Err(LyError::Refused(v)) => {
                assert_eq!(v[0].code, "layout.block");
                assert_eq!((v[0].at.as_deref(), v[0].line), (Some("\\midi"), Some(18)));
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn only_a_removed_local_role_excuses_a_stem_change() {
        let src = file("", "", "")
            .replace(r"mel = { \clef", r"mel = { \voiceOne \clef")
            .replace("c''1", r"c''2 \voiceFour d''2");
        let doc = run(&src).unwrap();
        let removed = doc.report.removed_directions();
        assert_eq!(removed.len(), 1);
        assert_eq!(removed[0].command, r"\voiceFour");
        assert_eq!(removed[0].streams, ["mel"]);
        assert_eq!(removed[0].from.as_deref(), Some("1"));
    }

    #[test]
    fn a_removed_direction_command_records_where_it_acted() {
        let src = "\\version \"2.26.0\"\n\\language \"english\"\n\
                   up.1 = { c''1 }\nup.2 = { c''2 \\stemUp c''2 }\nup.3 = { c''1 }\n\
                   low.1 = { c1 }\nlow.2 = { c1 }\nlow.3 = { c1 }\n\
                   up = { \\clef treble \\time 4/4 \\dynamicDown \\up.1 | \\up.2 | \\textSpannerUp \\up.3 | }\n\
                   low = { \\clef bass \\time 4/4 \\slurUp \\low.1 | \\low.2 | \\low.3 | }\n\
                   \\score { << \\new Staff { \\stemDown \\up } \\new Staff \\low >> }\n";
        let doc = run(src).expect("removes");
        let mut got: Vec<(String, Vec<String>, Option<String>)> = doc
            .report
            .removed_directions()
            .iter()
            .map(|r| (r.command.clone(), r.streams.clone(), r.from.clone()))
            .collect();
        got.sort();
        let want =
            |c: &str, s: &str, f: &str| (c.to_string(), vec![s.to_string()], Some(f.to_string()));
        assert_eq!(
            got,
            vec![
                want("\\dynamicDown", "up", "1"),
                want("\\stemDown", "up", "1"),
                want("\\stemUp", "up", "2"),
                want("\\textSpannerUp", "up", "3"),
            ]
        );
    }
}
