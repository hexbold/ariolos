//! T3, bars (called by `tree`): music written outside bar variables is cut into bars.
//!
//! A stream is a variable the `\score` shows that holds music, or music written directly in a
//! staff or voice context of the `\score`. The variable becomes the stream's assembly; music
//! written in a context becomes a new assembly the context shows, named after the context id,
//! else the instrument name, else `staffA`, `voiceA` … (ASCII letters, never a keyword or a
//! name in use; `ly.assembly_named`). Music in `\score` outside any context gets a
//! `\new Staff` (`ly.staff_added`): LilyPond makes that staff itself, and so it does for each
//! `\new Voice` outside any staff (a `\new DrumVoice` there is refused, `drums.voice`: strict
//! notation has none, and our tools do not read it as LilyPond's DrumStaff). A variable that holds
//! contexts (`<< \new Voice … \new Voice … >>`) is written into the `\score`, so each voice is
//! a stream of its own. Bar references written in a context (`\new Staff { \clef bass \vc.1 |
//! \vc.2 | }`) are no stream: they become a new assembly named after their stream (when no
//! variable has that name), which the context shows (`ly.assembly_named`).
//!
//! The stream's music is written out first: nested `{ }` are flattened (not the music of a
//! function before it: a function that takes music, `MUSIC_FUNCTIONS`, before `{ }`, `<< >>`,
//! a repeat or a variable is refused, `inline`, and so is `\pitchedTrill`, whose second note
//! takes no time), music variables used in it are substituted (`ly.inlined`; the copies
//! leave out comments, which stay at the definition), `\repeat unfold` is written out
//! (`ly.unfolded`; comments only in the first copy, also those between a repeat's endings), an
//! `\alternative` that ends a `\repeat volta` body goes after it (`ly.alternative_lifted`). `<< \global \melody >>`, a group without
//! `\\` of one music member and members of only commands and plain spacers, becomes the music
//! with those commands at their moments (`ly.commands_merged`): the members share one Voice,
//! so a command at moment `t` of one acts as at `t` of the other. A moment inside a note
//! refuses (`bar.placement`), and so does a moment where the music starts with grace notes
//! (also inside a tuplet) or a `\time` or `\partial` that would stand in an ending other than
//! the last (LilyPond starts each later ending with the timing of the first one's start); a
//! spacer with a dynamic is music, so such a group stays.
//!
//! The bar lines are the original's measure grid as our tools interpret it
//! ([`Doc::original`], the grid the meaning check compares): it is score-wide, so `\partial`
//! or `\time` written in one staff counts for all. The music is cut there with
//! [`unfold::cut`]: items that take no time go with the next timed item (`\breathe`, `\caesura`
//! and `\textEndMark` stay in the bar they end), whole-bar rests and
//! spacers are split, a voice group `<< { } \\ { } >>` across bar lines becomes one group per
//! bar (`ly.voices_split`). Bar checks are left out, the `|` after each reference takes their
//! place; LilyPond checks them against the same grid, so one off it is refused. Labels count
//! the grid: `0` for a pickup, then `1`, `2` …
//!
//! The assembly holds what stands before the first note (`\clef \key \time`, voice roles,
//! comments; a function of `MUSIC_FUNCTIONS` ends it, it stays with its note), the bar references each followed by `|`, `\repeat volta` and `\alternative`
//! lifted out of the music around them (they must start and end on bar lines), and what
//! stands after the last note (`\bar "|."`); `heads` then puts the commands in their places.
//! Commands that stand in a staff block next to the variable it shows stay for `heads`, other
//! commands there (`\voiceOne`) open the assembly. A comment line directly before a bar's
//! first note becomes that bar's comment (up to a `%{ %}` among them, which stays with what
//! follows it); other comments in the music stay in its bar, where `comments` finds them.
//! Each cut bar's source line (where the source marks its bar lines) is kept in
//! `Doc::made_lines` for refusals the later checks find there.
//!
//! Meaning: the cut is made on the original's own grid; events, onsets, ties, slurs, tuplets
//! and grace notes are unchanged, only the voice ids of split groups differ, which the meaning
//! check ignores.
//!
//! Report: `ly.barified` (bars the new labels, details the streams), `ly.voices_split` (bars,
//! details the streams), `ly.assembly_named` (details the new assemblies), `ly.staff_added`,
//! `ly.inlined` (details the variables), `ly.unfolded` (details the streams),
//! `ly.commands_merged` (details the streams).
//! Refusals: `cross_bar` (a note, chord or tuplet across a bar line, a voice group that cannot
//! be cut there, `<< >>` without `\\` across one), `bar_length` (a stream ending inside a
//! bar), `barcheck` (a bar check off the grid), `bar.placement` (`\time`, `\key`, `\bar` or a
//! mark inside a bar, a merged command inside a note), `pickup`
//! (`\partial` after the start), `repeat.kind` (percent, segno, unfold with endings),
//! `repeat.bounds` (a repeat or ending off the bar lines, a command at the end of a repeat
//! body or of an ending that more music follows, a repeat inside a voice group), `asm.coverage`
//! (streams ending at different bar lines), `asm.streams` (a variable shown twice, bar
//! references of several streams in one context), `inline`
//! (what stays out: `\cadenzaOn`, `\set Timing…`, `\autoChange`, `\partCombine`, `\tag`,
//! contexts or modes inside a stream's music, bar references mixed with music, a function
//! applied to `{ }` music, music in contexts other than staves and voices).

use std::collections::{BTreeMap, HashMap, HashSet};

use ariolos_lex::Kind;
use ariolos_musicxml::q::Q;
use ariolos_score::model::{
    Bar, BarRef, BlockItem, Context, ContextKeyword, DrumMode, Group, Item, Measure, ModeKind, Ref,
    Repeat, StructuredBar, Top, TopAssign,
};

use crate::ir::Doc;
use crate::read::{chord_open, is_command, music_brace};
use crate::report::Issue;
use crate::transforms::tree::{
    def_line, has_bar_refs, is_assembly, is_music, len, score_block, score_block_mut,
};
use crate::transforms::unfold::cut;
use crate::LyError;

/// How deep variables may refer to variables before the import gives up.
const MAX_DEPTH: usize = 16;
/// Most times a `\repeat unfold` is written out.
const MAX_UNFOLD: i64 = 999;

/// Contexts whose music is one stream.
const STREAM_CONTEXTS: &[&str] = &[
    "Staff",
    "DrumStaff",
    "RhythmicStaff",
    "TabStaff",
    "Voice",
    "DrumVoice",
];

/// Groups of staves: their music is structure.
const GROUP_CONTEXTS: &[&str] = &[
    "PianoStaff",
    "GrandStaff",
    "StaffGroup",
    "ChoirStaff",
    "Score",
];

/// Commands this transform leaves out: the grid would no longer be the bars' (cadenzas,
/// `\set Timing`), or the music is not one stream (`\autoChange`, `\partCombine`).
const REFUSED_COMMANDS: &[&str] = &[
    "cadenzaOn",
    "cadenzaOff",
    "autoChange",
    "partCombine",
    "partcombine",
    "partCombineUp",
    "partCombineDown",
    "unfoldRepeats",
];

/// See the module documentation.
pub(crate) fn apply(doc: &mut Doc<'_>) -> Result<(), LyError> {
    let Some(block) = score_block(&doc.score) else {
        return Ok(());
    };
    let defs = definitions(&doc.score);
    let mut finder = Finder {
        defs: &defs,
        taken: names_in_use(&doc.score),
        vars: crate::transforms::tree::assigns(&doc.score)
            .map(|a| a.name.clone())
            .collect(),
        streams: Vec::new(),
        assemblies: Vec::new(),
        order: Vec::new(),
        shown: HashMap::new(),
        refused: Vec::new(),
        inlined: Vec::new(),
        named: Vec::new(),
        staffed: Vec::new(),
        fallback: HashMap::new(),
    };
    let mut music: Vec<Item> = Vec::new();
    for e in &block.items {
        if let ariolos_score::model::ScoreEntry::Item(it) = e {
            music.push(it.clone());
        }
    }
    let before = music.clone();
    for it in &mut music {
        finder.top(it);
    }
    if !finder.refused.is_empty() {
        let mut v = std::mem::take(&mut finder.refused);
        v.dedup();
        return Err(v.into());
    }
    if finder.streams.is_empty() && finder.assemblies.is_empty() && finder.inlined.is_empty() {
        if finder.staffed.is_empty() {
            debug_assert_eq!(music, before, "no stream, no change");
            return Ok(());
        }
        // Only staves added around voices that show assemblies.
        let block = score_block_mut(&mut doc.score).expect("found above");
        let mut music = music.into_iter();
        for e in &mut block.items {
            if let ariolos_score::model::ScoreEntry::Item(it) = e {
                *it = music.next().expect("one per entry");
            }
        }
        for name in &finder.staffed {
            doc.report.add("ly.staff_added", None, Some(name));
        }
        return Ok(());
    }
    let Finder {
        streams,
        assemblies,
        order,
        inlined,
        named,
        staffed,
        ..
    } = finder;

    // The grid of the original (only streams need it).
    let mut grid: Vec<(Q, Q)> = Vec::new();
    let mut lines: Vec<Q> = Vec::new();
    let mut odd = None;
    let mut base = 1;
    if !streams.is_empty() {
        let original = doc.original()?;
        grid = original.measures.iter().map(|m| (m.start, m.end)).collect();
        if grid.is_empty() {
            return Err(Issue::new("bar_length").into());
        }
        // Cadenzas and pickups after the start make measures the bars cannot have (strict
        // notation has neither); the streams that hold them refuse first, with their place.
        odd = original.measures.iter().enumerate().find_map(|(i, m)| {
            if !m.cadenzas.is_empty() {
                Some("inline")
            } else if i > 0 && (m.implicit || !m.pos_offset.is_zero()) {
                Some("pickup")
            } else {
                None
            }
        });
        base = usize::from(!original.measures[0].implicit);
        lines = grid.iter().map(|(s, _)| *s).collect();
        lines.push(grid[grid.len() - 1].1);
    }

    // Cut every stream. Refusals name the variable's line, else the `\score`'s.
    let score_line = score_line(doc);
    let mut cutters = Vec::with_capacity(streams.len());
    let compressed = crate::transforms::unfold::compresses(doc.source);
    for s in &streams {
        let line = match &s.origin {
            Origin::Var(v) => def_line(doc, v),
            Origin::Inline => score_line,
        };
        let inline_streams = streams
            .iter()
            .filter(|x| x.origin == Origin::Inline)
            .count();
        let span = match &s.origin {
            Origin::Var(v) => def_span(doc.source, Some(v)),
            // Inline streams in score order: the `{ }` after each `\new` context in the score.
            Origin::Inline => {
                let k = streams
                    .iter()
                    .take_while(|x| x.name != s.name)
                    .filter(|x| x.origin == Origin::Inline)
                    .count();
                let spans = context_music_spans(doc.source);
                if spans.len() == inline_streams {
                    Some(spans[k])
                } else if inline_streams == 1 {
                    def_span(doc.source, None)
                } else {
                    None
                }
            }
        };
        let bar_lines = span.map_or_else(Vec::new, |sp| written_bar_lines(doc, sp, grid.len()));
        // The cut bars do not exist in the source: refusals the checks find there name the
        // line their music was written on, else the stream's.
        for i in 0..grid.len() {
            if let Some(l) = bar_lines.get(i).copied().flatten().or(line) {
                doc.made_lines.insert(format!("{}.{}", s.name, i + base), l);
            }
        }
        if let (Origin::Inline, Some(l)) = (&s.origin, line) {
            doc.made_lines.entry(s.name.clone()).or_insert(l);
        }
        let mut c = Cutter {
            defs: &defs,
            stream: &s.name,
            line,
            bar_lines,
            grid: &grid,
            lines: &lines,
            base,
            bars: Vec::new(),
            unfolded: 0,
            merged: 0,
            lifted: 0,
            inlined: Vec::new(),
            split: Vec::new(),
            compressed,
        };
        let assembly = c.stream(s)?;
        let Cutter {
            bars,
            unfolded,
            merged,
            lifted,
            inlined,
            split,
            ..
        } = c;
        cutters.push((assembly, bars, (unfolded, merged, lifted), inlined, split));
    }
    if let Some(code) = odd {
        let issue = Issue::new(code).at(&streams[0].name);
        return Err(match def_line(doc, &streams[0].name).or(score_line) {
            Some(l) => issue.line(l),
            None => issue,
        }
        .into());
    }

    // Install: the score music, the assemblies, the bars.
    let had_measures = !doc.score.measures.is_empty();
    let block = score_block_mut(&mut doc.score).expect("found above");
    let mut k = 0;
    for e in &mut block.items {
        if let ariolos_score::model::ScoreEntry::Item(it) = e {
            *it = music[k].clone();
            k += 1;
        }
    }
    for name in &inlined {
        doc.report.add("ly.inlined", None, Some(name));
    }
    for name in &staffed {
        doc.report.add("ly.staff_added", None, Some(name));
    }
    for name in &named {
        doc.report.add("ly.assembly_named", None, Some(name));
    }
    let mut new_assemblies: HashMap<String, TopAssign> = assemblies
        .into_iter()
        .map(|a| (a.name.clone(), a))
        .collect();
    for (s, (assembly, bars, (unfolded, merged, lifted), inlined, split)) in
        streams.iter().zip(cutters)
    {
        for name in &inlined {
            doc.report.add("ly.inlined", None, Some(name));
        }
        for _ in 0..unfolded {
            doc.report.add("ly.unfolded", None, Some(&s.name));
        }
        for _ in 0..merged {
            doc.report.add("ly.commands_merged", None, Some(&s.name));
        }
        for _ in 0..lifted {
            doc.report.add("ly.alternative_lifted", None, Some(&s.name));
        }
        for label in &split {
            doc.report
                .add("ly.voices_split", Some(label), Some(&s.name));
        }
        let value = Item::Seq(Group { items: assembly });
        match &s.origin {
            Origin::Var(var) => {
                let a = crate::transforms::tree::assign_mut(&mut doc.score, var)
                    .expect("shown variables are defined");
                a.name = s.name.clone();
                a.value = value;
            }
            Origin::Inline => {
                new_assemblies.insert(
                    s.name.clone(),
                    TopAssign {
                        name: s.name.clone(),
                        value,
                    },
                );
            }
        }
        for (index, bar) in bars {
            let label = (index + base).to_string();
            doc.report.add("ly.barified", Some(&label), Some(&s.name));
            put_bar(&mut doc.score.measures, &label, &s.name, bar);
        }
        if !doc.score.streams.contains(&s.name) {
            doc.score.streams.push(s.name.clone());
        }
    }
    // The new assemblies in score order.
    let new_assemblies = order
        .iter()
        .filter_map(|name| new_assemblies.remove(name))
        .collect();
    place_definitions(doc, &streams, new_assemblies, had_measures);
    Ok(())
}

// ---- finding the streams -------------------------------------------------------------------

/// Where a stream's music came from.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Origin {
    /// A variable: it becomes the assembly.
    Var(String),
    /// Music written in a context: a new assembly.
    Inline,
}

#[derive(Debug, Clone)]
struct Stream {
    /// The stream and its assembly.
    name: String,
    origin: Origin,
    /// The music, as written (variables not yet substituted).
    music: Item,
}

/// The variables defined once: name -> value.
fn definitions(score: &ariolos_score::Score) -> HashMap<String, Item> {
    let mut count: HashMap<&str, usize> = HashMap::new();
    for a in crate::transforms::tree::assigns(score) {
        *count.entry(a.name.as_str()).or_default() += 1;
    }
    crate::transforms::tree::assigns(score)
        .filter(|a| count[a.name.as_str()] == 1)
        .map(|a| (a.name.clone(), a.value.clone()))
        .collect()
}

/// Names a new assembly must not take: variables and streams.
fn names_in_use(score: &ariolos_score::Score) -> HashSet<String> {
    crate::transforms::tree::assigns(score)
        .map(|a| a.name.clone())
        .chain(score.streams.iter().cloned())
        .collect()
}

/// A name the strict notation takes for a stream: ASCII letters that LilyPond reads as a
/// variable (not a keyword, command, note name or other word of its own: `s.1 = { }` and
/// `a = { }` do not compile).
fn usable(name: &str) -> bool {
    if name.is_empty()
        || !name.bytes().all(|b| b.is_ascii_alphabetic())
        || crate::strict::note_word(name)
    {
        return false;
    }
    let toks = ariolos_lex::tokenize(&format!("\\{name}"));
    matches!(toks.as_slice(), [t] if t.kind == Kind::Reference)
}

/// The ASCII letters of `text`, the first one lower case (`"Violin I"` -> `violinI`).
fn letters(text: &str) -> String {
    let mut out: String = text.chars().filter(char::is_ascii_alphabetic).collect();
    if let Some(first) = out.get(0..1) {
        let lower = first.to_ascii_lowercase();
        out.replace_range(0..1, &lower);
    }
    out
}

/// The plain string of a `\with` assignment's value (`"Violin"` with its quotes).
fn plain_string(value: &str) -> Option<&str> {
    let v = value.trim();
    let inner = v.strip_prefix('"')?.strip_suffix('"')?;
    (!inner.contains(['"', '\\'])).then_some(inner)
}

struct Finder<'a> {
    defs: &'a HashMap<String, Item>,
    /// Names a new stream must not take: variables, streams, new names.
    taken: HashSet<String>,
    /// Names a new assembly of bar references must not take: variables, new names.
    vars: HashSet<String>,
    streams: Vec<Stream>,
    /// New assemblies of bar references written in a context.
    assemblies: Vec<TopAssign>,
    /// The new assemblies (of streams written in a context and of bar references), in score
    /// order.
    order: Vec<String>,
    /// Variables shown, and how often.
    shown: HashMap<String, usize>,
    refused: Vec<Issue>,
    /// Variables written into the `\score` (they hold contexts).
    inlined: Vec<String>,
    /// New assemblies.
    named: Vec<String>,
    /// Assemblies of music the `\score` held outside any staff.
    staffed: Vec<String>,
    /// The next fallback suffix per prefix.
    fallback: HashMap<String, usize>,
}

impl Finder<'_> {
    /// Whether `name` is a variable holding music (directly or through variables it uses).
    fn music_var(&self, name: &str, depth: usize) -> bool {
        let Some(v) = self.defs.get(name) else {
            return false;
        };
        if depth > MAX_DEPTH || is_assembly(v) || matches!(v, Item::Lyrics(_)) {
            return false;
        }
        let mut found = false;
        crate::transforms::tree::walk(v, &mut |x| {
            found |= is_music(x)
                || matches!(x, Item::Ref(r) if r.name != name && self.music_var(&r.name, depth + 1));
        });
        found
    }

    /// Whether `it` holds a context (also through the variables it uses).
    fn has_context(&self, it: &Item, depth: usize) -> bool {
        let mut found = false;
        crate::transforms::tree::walk(it, &mut |x| match x {
            Item::Context(_) => found = true,
            Item::Ref(r) if depth < MAX_DEPTH => {
                if let Some(v) = self.defs.get(&r.name) {
                    if !is_assembly(v) {
                        found |= self.has_context(v, depth + 1);
                    }
                }
            }
            _ => {}
        });
        found
    }

    /// Whether `it` holds music (also through the variables it uses).
    fn has_music(&self, it: &Item) -> bool {
        let mut found = false;
        crate::transforms::tree::walk(it, &mut |x| {
            found |= is_music(x) || matches!(x, Item::Ref(r) if self.music_var(&r.name, 0));
        });
        found
    }

    /// A free name from `wanted` (when usable; taken: with `B`, `C` …), else `prefix` with
    /// `A`, `B` …
    fn name(&mut self, wanted: Option<String>, prefix: &str) -> String {
        if let Some(w) = wanted.filter(|w| usable(w)) {
            for k in 0.. {
                let n = if k == 0 {
                    w.clone()
                } else {
                    format!("{w}{}", suffix(k))
                };
                if !self.taken.contains(&n) && usable(&n) {
                    self.take(&n);
                    return n;
                }
            }
        }
        loop {
            let next = self.fallback.entry(prefix.to_string()).or_default();
            let n = format!("{prefix}{}", suffix(*next));
            *next += 1;
            if !self.taken.contains(&n) && usable(&n) {
                self.take(&n);
                return n;
            }
        }
    }

    fn take(&mut self, name: &str) {
        self.taken.insert(name.to_string());
        self.vars.insert(name.to_string());
    }

    /// A score music entry.
    fn top(&mut self, it: &mut Item) {
        if !self.has_context(it, 0) && (self.has_music(it) || has_bar_refs(it)) {
            // Music outside any staff: LilyPond makes one staff for it.
            let music = std::mem::replace(it, Item::Seq(Group { items: Vec::new() }));
            let mut c = Context {
                keyword: ContextKeyword::New,
                context: "Staff".to_string(),
                name: None,
                with: None,
                music: Box::new(music),
            };
            let (streams, assemblies) = (self.streams.len(), self.assemblies.len());
            self.staff(&mut c);
            let shown = self
                .streams
                .get(streams)
                .map(|s| s.name.clone())
                .or_else(|| self.assemblies.get(assemblies).map(|a| a.name.clone()));
            if let Some(name) = shown {
                self.staffed.push(name);
            }
            *it = Item::Context(c);
            return;
        }
        self.structure(it, 0);
    }

    /// Bar references written in a context, with commands around them: a new assembly named
    /// after their stream (when no variable has that name), which the context shows. `None`
    /// (refused) when they are of several streams.
    fn refs_assembly(&mut self, music: &mut Item) -> Option<String> {
        let mut streams: Vec<String> = Vec::new();
        crate::transforms::tree::walk(music, &mut |x| {
            if let Item::BarRef(r) = x {
                if !streams.contains(&r.stream) {
                    streams.push(r.stream.clone());
                }
            }
        });
        let [stream] = streams.as_slice() else {
            self.refused.push(Issue::new("asm.streams").at("\\score"));
            return None;
        };
        let name = if usable(stream) && !self.vars.contains(stream) {
            let name = stream.clone();
            self.vars.insert(name.clone());
            name
        } else {
            self.name(Some(stream.clone()), stream)
        };
        self.named.push(name.clone());
        self.order.push(name.clone());
        let value = match std::mem::replace(music, Item::Ref(Ref { name: name.clone() })) {
            Item::Seq(g) => Item::Seq(g),
            other => Item::Seq(Group { items: vec![other] }),
        };
        self.assemblies.push(TopAssign {
            name: name.clone(),
            value,
        });
        Some(name)
    }

    /// Structure: groups, contexts, `<< >>` and `{ }` of them. `depth` counts the variables
    /// written in.
    fn structure(&mut self, it: &mut Item, depth: usize) {
        if depth > MAX_DEPTH {
            self.refused.push(Issue::new("helper").at("\\score"));
            return;
        }
        match it {
            // A voice outside any staff: LilyPond makes a staff for it (one per voice).
            Item::Context(c) if matches!(c.context.as_str(), "Voice" | "DrumVoice") => {
                let kind = "Staff";
                // Strict notation has no `\new DrumVoice`, and our tools do not read one
                // outside a staff as the DrumStaff LilyPond makes for it.
                if c.context == "DrumVoice" {
                    self.refused.push(Issue::new("drums.voice").at("\\score"));
                    return;
                }
                let voice = std::mem::replace(it, Item::Seq(Group { items: Vec::new() }));
                let mut staff = Context {
                    keyword: ContextKeyword::New,
                    context: kind.to_string(),
                    name: None,
                    with: None,
                    music: Box::new(voice),
                };
                let streams = self.streams.len();
                let assemblies = self.assemblies.len();
                self.staff(&mut staff);
                let shown = self
                    .streams
                    .get(streams)
                    .map(|s| s.name.clone())
                    .or_else(|| self.assemblies.get(assemblies).map(|a| a.name.clone()))
                    .or_else(|| first_ref(&staff.music));
                if let Some(name) = shown {
                    self.staffed.push(name);
                }
                *it = Item::Context(staff);
            }
            Item::Context(c) if STREAM_CONTEXTS.contains(&c.context.as_str()) => self.staff(c),
            Item::Context(c) if GROUP_CONTEXTS.contains(&c.context.as_str()) => {
                self.structure(&mut c.music, depth)
            }
            // Lyrics are the transform `parts`'s; other contexts with music stay refused.
            Item::Context(c) if c.context != "Lyrics" && self.has_music(&c.music) => {
                self.refused.push(Issue::new("inline").at("\\score"));
            }
            Item::Seq(g) | Item::Sim(g) => {
                for x in &mut g.items {
                    self.structure(x, depth);
                }
            }
            Item::Ref(r) => {
                let name = r.name.clone();
                match self.defs.get(&name) {
                    Some(v) if !is_assembly(v) && self.has_context(v, 0) => {
                        // A variable of contexts: written into the `\score`.
                        let mut v = v.clone();
                        strip_comments(&mut v);
                        self.inlined.push(name);
                        *it = v;
                        self.structure(it, depth + 1);
                    }
                    Some(_) if self.music_var(&name, 0) => {
                        self.refused.push(Issue::new("inline").at(&name));
                    }
                    _ => {}
                }
            }
            Item::Lyricsto(_) | Item::Addlyrics(_) | Item::Lyrics(_) => {}
            x if is_music(x) || matches!(x, Item::Repeat(_) | Item::Mode(_)) => {
                self.refused.push(Issue::new("inline").at("\\score"));
            }
            _ => {}
        }
    }

    /// A staff or voice context.
    fn staff(&mut self, c: &mut Context) {
        if self.has_context(&c.music, 0) {
            self.voices(&mut c.music, 0);
            return;
        }
        if !self.has_music(&c.music) {
            if has_bar_refs(&c.music) {
                self.refs_assembly(&mut c.music);
            }
            return;
        }
        // One variable, with commands around it (also `<< \global \melody >>`, the commands
        // of `\global` then go into the music): the variable is the stream.
        let merged = self.merged_variable(&mut c.music);
        if let Some(name) = merged
            .as_ref()
            .map(|(n, _)| n.clone())
            .or_else(|| self.single_variable(&c.music))
        {
            let n = self.shown.entry(name.clone()).or_default();
            *n += 1;
            if *n > 1 {
                self.refused.push(Issue::new("asm.streams").at(&name));
                return;
            }
            let stream = if usable(&name) {
                name.clone()
            } else {
                let new = self.name(Some(letters(&name)), &prefix_of(&c.context));
                self.named.push(new.clone());
                rename_ref(&mut c.music, &name, &new);
                new
            };
            let music = match merged {
                Some((_, sim)) => sim,
                None => self.defs[&name].clone(),
            };
            self.streams.push(Stream {
                name: stream,
                origin: Origin::Var(name.clone()),
                music,
            });
            return;
        }
        // Music written in the context.
        let wanted = c
            .name
            .as_deref()
            .filter(|n| usable(n))
            .map(str::to_string)
            .or_else(|| {
                c.with.iter().flatten().find_map(|b| match b {
                    BlockItem::Assign(a) if a.name == "instrumentName" => {
                        plain_string(&a.value).map(letters)
                    }
                    _ => None,
                })
            });
        let name = self.name(wanted, &prefix_of(&c.context));
        self.named.push(name.clone());
        self.order.push(name.clone());
        let music = std::mem::replace(&mut *c.music, Item::Ref(Ref { name: name.clone() }));
        self.streams.push(Stream {
            name,
            origin: Origin::Inline,
            music,
        });
    }

    /// The music of a staff that holds contexts: voices, and commands for `heads`.
    fn voices(&mut self, it: &mut Item, depth: usize) {
        if depth > MAX_DEPTH {
            self.refused.push(Issue::new("helper").at("\\score"));
            return;
        }
        match it {
            Item::Context(c) if STREAM_CONTEXTS.contains(&c.context.as_str()) => self.staff(c),
            Item::Context(c) if c.context != "Lyrics" && self.has_music(&c.music) => {
                self.refused.push(Issue::new("inline").at("\\score"));
            }
            Item::Seq(g) | Item::Sim(g) => {
                for x in &mut g.items {
                    self.voices(x, depth);
                }
            }
            Item::Ref(r) => {
                let name = r.name.clone();
                match self.defs.get(&name) {
                    Some(v) if !is_assembly(v) && self.has_context(v, 0) => {
                        let mut v = v.clone();
                        strip_comments(&mut v);
                        self.inlined.push(name);
                        *it = v;
                        self.voices(it, depth + 1);
                    }
                    Some(_) if self.music_var(&name, 0) => {
                        self.refused.push(Issue::new("inline").at(&name));
                    }
                    _ => {}
                }
            }
            Item::Lyricsto(_) | Item::Addlyrics(_) | Item::Lyrics(_) => {}
            x if is_music(x) || matches!(x, Item::Repeat(_) | Item::Mode(_)) => {
                self.refused.push(Issue::new("inline").at("\\score"));
            }
            _ => {}
        }
    }

    /// The context music is one music variable, alone or in a `{ }` with commands that take
    /// no time (they stay in the staff block, as for an assembly: `heads` and `parts` take
    /// them from there).
    fn single_variable(&self, music: &Item) -> Option<String> {
        match music {
            Item::Ref(r) if self.music_var(&r.name, 0) => Some(r.name.clone()),
            Item::Seq(g) => {
                let bearing: Vec<&Item> = g.items.iter().filter(|x| self.has_music(x)).collect();
                let [Item::Ref(r)] = bearing.as_slice() else {
                    return None;
                };
                let plain = g
                    .items
                    .iter()
                    .all(|x| matches!(x, Item::Ref(o) if o.name == r.name) || command(x));
                (plain && self.music_var(&r.name, 0)).then(|| r.name.clone())
            }
            _ => None,
        }
    }

    /// `<< \global \melody >>` (alone, or in a `{ }` with commands that take no time): the
    /// group is replaced by `\melody` there; returns the variable and the group with the
    /// variable's music in its place, for [`Expand`] to merge.
    fn merged_variable(&self, music: &mut Item) -> Option<(String, Item)> {
        let sim = match music {
            Item::Sim(_) => music,
            Item::Seq(g) => {
                let bearing: Vec<usize> = (0..g.items.len())
                    .filter(|&j| self.has_music(&g.items[j]))
                    .collect();
                let [k] = bearing.as_slice() else {
                    return None;
                };
                let k = *k;
                if !g
                    .items
                    .iter()
                    .enumerate()
                    .all(|(j, x)| j == k || command(x))
                {
                    return None;
                }
                &mut g.items[k]
            }
            _ => return None,
        };
        let Item::Sim(g) = &*sim else {
            return None;
        };
        let k = merge_member(self.defs, g)?;
        let Item::Ref(r) = &g.items[k] else {
            return None;
        };
        if !self.music_var(&r.name, 0) {
            return None;
        }
        let name = r.name.clone();
        let mut group = g.clone();
        group.items[k] = self.defs[&name].clone();
        *sim = Item::Ref(Ref { name: name.clone() });
        Some((name, Item::Sim(group)))
    }
}

/// `<< \global \melody >>`: a simultaneous group without `\\` of one member with music and
/// members that hold only commands and plain spacers (a helper of `\key`, `\time` and marks,
/// at their moments). Returns the index of the member with music.
fn merge_member(defs: &HashMap<String, Item>, g: &Group) -> Option<usize> {
    if g.items.len() < 2 || g.items.iter().any(|x| matches!(x, Item::VoiceSep(_))) {
        return None;
    }
    let mut music = None;
    for (i, x) in g.items.iter().enumerate() {
        if !command_voice(defs, x, 0) && music.replace(i).is_some() {
            return None;
        }
    }
    music
}

/// Whether `it` holds only commands, comments, bar checks and spacers without post-events
/// (also through the variables it uses).
fn command_voice(defs: &HashMap<String, Item>, it: &Item, depth: usize) -> bool {
    if depth > MAX_DEPTH {
        return false;
    }
    match it {
        Item::Seq(g) => g.items.iter().all(|x| command_voice(defs, x, depth)),
        Item::Ref(r) => match defs.get(&r.name) {
            Some(v) if !is_assembly(v) && !matches!(v, Item::Lyrics(_)) => {
                command_voice(defs, v, depth + 1)
            }
            _ => false,
        },
        Item::Skip(s) => s.post.is_none(),
        Item::Repeat(r) if r.kind == "unfold" && r.alternatives.is_none() => {
            command_voice(defs, &r.music, depth)
        }
        x => command(x),
    }
}

/// Inserts `y`, which takes no time, into `items` at moment `t` from their start: before what
/// stands at `t`, into a volta repeat's body or ending where `t` falls in one. A comment that
/// falls inside an item goes after it; anything else there is refused (`bar.placement`, a bar
/// check `barcheck`), and so is a moment after the end (`asm.coverage`). A command at a moment
/// whose music starts with grace notes is refused too (`bar.placement`): LilyPond acts on it
/// in the other member at the main moment, after the grace notes, but written before them it
/// acts at their time, and strict notation cannot write it after them.
fn insert_at(items: &mut Vec<Item>, t: Q, y: Item) -> Result<(), &'static str> {
    let mut cur = Q::ZERO;
    for i in 0..items.len() {
        if cur == t {
            if !matches!(y, Item::Comment(_))
                && crate::transforms::tree::starts_with_grace(&items[i..])
            {
                return Err("bar.placement");
            }
            items.insert(i, y);
            return Ok(());
        }
        let end = cur
            .add(printed_len(&items[i]).ok_or("bar_length")?)
            .map_err(|_| "bar_length")?;
        if t < end {
            let inner = t.sub(cur).map_err(|_| "bar_length")?;
            return match &mut items[i] {
                Item::Repeat(r) if r.kind == "volta" => insert_in_repeat(r, inner, y),
                _ if matches!(y, Item::Comment(_)) => {
                    items.insert(i + 1, y);
                    Ok(())
                }
                _ if matches!(y, Item::Barcheck(_)) => Err("barcheck"),
                _ => Err("bar.placement"),
            };
        }
        cur = end;
    }
    if cur == t {
        items.push(y);
        Ok(())
    } else {
        Err("asm.coverage")
    }
}

/// [`insert_at`] inside a volta repeat, `t` from its start (inside it). A `\time` or `\partial`
/// that would stand in an ending other than the last is refused (`bar.placement`): LilyPond
/// starts every later ending with the timing the first one started with, so the change would
/// not reach them (checked with LilyPond 2.26), while in the other member it did.
fn insert_in_repeat(r: &mut Repeat, mut t: Q, y: Item) -> Result<(), &'static str> {
    let endings = r.alternatives.as_ref().map_or(0, Vec::len);
    let timing = match &y {
        Item::Time(_) | Item::Partial(_) => true,
        Item::Verbatim(v) => v.kind == "time",
        _ => false,
    };
    let parts = std::iter::once(&mut *r.music).chain(r.alternatives.iter_mut().flatten());
    for (k, part) in parts.enumerate() {
        let l = printed_len(part).ok_or("bar_length")?;
        if t < l {
            if timing && k >= 1 && k < endings {
                return Err("bar.placement");
            }
            if !matches!(part, Item::Seq(_)) {
                let one = std::mem::replace(part, Item::Seq(Group { items: Vec::new() }));
                *part = Item::Seq(Group { items: vec![one] });
            }
            let Item::Seq(g) = part else {
                unreachable!("made a sequence above");
            };
            return insert_at(&mut g.items, t, y);
        }
        t = t.sub(l).map_err(|_| "bar_length")?;
    }
    Err("bar.placement")
}

/// The length of `it` as printed: a volta repeat's body once and each ending once.
fn printed_len(it: &Item) -> Option<Q> {
    match it {
        Item::Repeat(r) if r.kind == "volta" => {
            let mut t = printed_len(&r.music)?;
            for a in r.alternatives.iter().flatten() {
                t = t.add(printed_len(a)?).ok()?;
            }
            Some(t)
        }
        Item::Seq(g) => g
            .items
            .iter()
            .try_fold(Q::ZERO, |t, x| t.add(printed_len(x)?).ok()),
        other => len(other),
    }
}

/// Letters counting from 0: `A` … `Z`, `AA` …
fn suffix(mut k: usize) -> String {
    let mut out = Vec::new();
    loop {
        out.push(b'A' + u8::try_from(k % 26).expect("below 26"));
        if k < 26 {
            break;
        }
        k = k / 26 - 1;
    }
    out.reverse();
    String::from_utf8(out).expect("ASCII")
}

/// The fallback prefix of a context's new assembly (`Staff` -> `staff`).
fn prefix_of(context: &str) -> String {
    letters(context)
}

/// Renames the reference `\old` in `it` to `\new`.
fn rename_ref(it: &mut Item, old: &str, new: &str) {
    if let Item::Ref(r) = it {
        if r.name == old {
            r.name = new.to_string();
        }
        return;
    }
    if let Item::Seq(g) | Item::Sim(g) = it {
        for x in &mut g.items {
            rename_ref(x, old, new);
        }
    }
}

/// Removes every comment inside `it` (a copy whose original keeps them).
fn strip_comments(it: &mut Item) {
    crate::transforms::visit::lists_in(it, &mut |l| {
        l.retain(|x| !matches!(x, Item::Comment(_)));
    });
}

/// Removes every comment in `items`, at any depth, also those between a repeat's endings.
fn strip_all_comments(items: &mut Vec<Item>) {
    crate::transforms::visit::lists(items, &mut |l| {
        l.retain(|x| !matches!(x, Item::Comment(_)));
        for x in l.iter_mut() {
            if let Item::Repeat(r) = x {
                if let Some(alts) = &mut r.alternatives {
                    alts.retain(|a| !matches!(a, Item::Comment(_)));
                }
            }
        }
    });
}

/// The commands `heads` places by bar line.
fn placed(it: &Item) -> bool {
    match it {
        Item::Clef(_)
        | Item::Key(_)
        | Item::Time(_)
        | Item::Tempo(_)
        | Item::Partial(_)
        | Item::Barline(_)
        | Item::Mark(_) => true,
        Item::Verbatim(v) => matches!(v.kind.as_str(), "time" | "mark" | "section_label"),
        _ => false,
    }
}

/// The commands that apply at a bar line, which a bar may hold only at its start (`heads`
/// moves them into the assembly): `\time \key \bar \partial` and marks.
fn bar_line_command(it: &Item) -> bool {
    placed(it) && !matches!(it, Item::Clef(_) | Item::Tempo(_))
}

/// An item that takes no time and is no music: it may stand in an assembly.
fn command(it: &Item) -> bool {
    match it {
        Item::Clef(_)
        | Item::Key(_)
        | Item::Time(_)
        | Item::Tempo(_)
        | Item::Partial(_)
        | Item::Barline(_)
        | Item::Barcheck(_)
        | Item::Mark(_)
        | Item::Command(_)
        | Item::Transposition(_)
        | Item::Ottava(_)
        | Item::Change(_)
        | Item::Comment(_) => true,
        // A pitch function and `\after` belong to the music after them.
        Item::Verbatim(v) => !matches!(v.kind.as_str(), "pitch_function" | "after" | "other"),
        _ => false,
    }
}

// ---- writing a stream out ------------------------------------------------------------------

/// One stream being cut.
struct Cutter<'d> {
    defs: &'d HashMap<String, Item>,
    stream: &'d str,
    line: Option<u32>,
    /// The source line each measure of the stream starts on, where [`written_bar_lines`]
    /// finds it.
    bar_lines: Vec<Option<u32>>,
    grid: &'d [(Q, Q)],
    /// Every measure start and the end of the last measure.
    lines: &'d [Q],
    base: usize,
    /// (grid index, bar), in order.
    bars: Vec<(usize, StructuredBar)>,
    unfolded: usize,
    /// Groups `<< \global \melody >>` merged.
    merged: usize,
    /// `\alternative` lists taken out of a repeat body.
    lifted: usize,
    inlined: Vec<String>,
    /// The labels where a voice group split across bar lines starts, once per group.
    split: Vec<String>,
    /// The file compresses empty measures: a whole-bar rest is not cut.
    compressed: bool,
}

/// The music of a stream between repeats.
#[derive(Debug)]
enum Part {
    /// Music to cut: timed items with what takes no time between them.
    Run(Vec<Item>),
    /// A command or comment that stays in the assembly at this place.
    Keep(Item),
    Volta {
        count: Option<i64>,
        body: Vec<Part>,
        alternatives: Option<Vec<Vec<Part>>>,
    },
}

impl Cutter<'_> {
    /// The grid index of the measure that holds moment `m`, else `fallback`.
    fn index_of(&self, m: Q, fallback: usize) -> usize {
        self.grid
            .iter()
            .position(|(s, e)| *s <= m && m < *e)
            .unwrap_or(fallback)
    }

    fn issue(&self, code: &str, index: Option<usize>) -> Issue {
        let at = match index {
            Some(i) => format!("{}.{}", self.stream, i + self.base),
            None => self.stream.to_string(),
        };
        let issue = Issue::new(code).at(&at);
        // The failing bar's own line when the source writes its bar lines, else the stream's.
        let bar = index.and_then(|i| self.bar_lines.get(i).copied().flatten());
        match bar.or(self.line) {
            Some(l) => issue.line(l),
            None => issue,
        }
    }

    /// Cuts the stream; returns its assembly's items.
    fn stream(&mut self, s: &Stream) -> Result<Vec<Item>, LyError> {
        let drummode = |x: &Item| matches!(x, Item::Mode(m) if m.mode == ModeKind::Drummode);
        let (music, drum) = match &s.music {
            Item::Mode(m) if m.mode == ModeKind::Drummode => (&*m.music, true),
            // `<< \global \drummode { … } >>`
            Item::Sim(g) => {
                let k = merge_member(self.defs, g);
                (&s.music, k.is_some_and(|k| drummode(&g.items[k])))
            }
            other => (other, false),
        };
        let mut items = Vec::new();
        let mut ex = Expand {
            defs: self.defs,
            drum,
            inlined: Vec::new(),
            unfolded: 0,
            merged: 0,
            lifted: 0,
        };
        ex.item(music, &mut items, 0, true, true)
            .map_err(|code| self.issue(code, None))?;
        self.unfolded = ex.unfolded;
        self.merged = ex.merged;
        self.lifted = ex.lifted;
        self.inlined = ex.inlined;

        // The head: commands before the first note. The comment lines directly before the
        // first note stay with it: they become the first bar's comments.
        // A function that takes the music after it ends the head: it stays with that music.
        let mut first = items
            .iter()
            .position(|x| !command(x) || takes_music(x))
            .unwrap_or(items.len());
        while first > 0 && matches!(&items[first - 1], Item::Comment(c) if c.block.is_none()) {
            first -= 1;
        }
        let rest = items.split_off(first);
        let mut head = items;
        if head.iter().any(|x| matches!(x, Item::Partial(_))) && self.base != 0 {
            // A `\partial` as long as a whole bar: no pickup in the grid.
            return Err(self.issue("pickup", None).into());
        }
        head.retain(|x| !matches!(x, Item::Barcheck(_)));
        let (parts, tail) = self.parts(rest, true)?;
        let mut asm = head;
        let mut t = Q::ZERO;
        let n = parts.len();
        for (i, p) in parts.into_iter().enumerate() {
            self.place(p, &mut t, &mut asm, i + 1 == n)?;
        }
        let end = self.lines[self.lines.len() - 1];
        if t != end {
            let code = if self.lines.binary_search(&t).is_ok() {
                "asm.coverage"
            } else {
                "bar_length"
            };
            return Err(self.issue(code, None).into());
        }
        asm.extend(tail.into_iter().filter(|x| !matches!(x, Item::Barcheck(_))));
        if drum {
            for (_, b) in &mut self.bars {
                b.mode = Some(DrumMode);
            }
        }
        Ok(asm)
    }

    /// The parts of a list of written-out items; also the commands after its last music (the
    /// caller places them).
    fn parts(&self, items: Vec<Item>, top: bool) -> Result<(Vec<Part>, Vec<Item>), LyError> {
        let mut parts = Vec::new();
        let mut run: Vec<Item> = Vec::new();
        let mut pending: Vec<Item> = Vec::new();
        for x in items {
            match x {
                Item::Repeat(r) if r.kind == "volta" => {
                    if !run.is_empty() {
                        parts.push(Part::Run(std::mem::take(&mut run)));
                    }
                    // What stands before the repeat opens its first bar.
                    let mut body = std::mem::take(&mut pending);
                    body.extend(seq_items(*r.music));
                    let (mut body, body_tail) = self.parts(body, false)?;
                    let alternatives = match r.alternatives {
                        None => {
                            self.close(&mut body, body_tail)?;
                            None
                        }
                        Some(alts) => {
                            self.close(&mut body, body_tail)?;
                            // Comments and `\volta` numbers between the endings stay in the
                            // list as they are (`heads` puts them in their places); the
                            // endings are the rest.
                            let between = between_endings;
                            let count = alts.iter().filter(|x| !between(x)).count();
                            let mut out = Vec::with_capacity(alts.len());
                            let mut j = 0;
                            for alt in alts {
                                if between(&alt) {
                                    out.push(vec![Part::Keep(alt)]);
                                    continue;
                                }
                                j += 1;
                                let (mut a, a_tail) = self.parts(seq_items(alt), false)?;
                                if j == count {
                                    // After the last ending the music goes on as after the
                                    // repeat: its commands stand after the repeat.
                                    let (keep, carry) = split_tail(a_tail);
                                    keep.into_iter().for_each(|c| a.push(Part::Keep(c)));
                                    pending = carry;
                                } else {
                                    self.close(&mut a, a_tail)?;
                                }
                                out.push(a);
                            }
                            Some(out)
                        }
                    };
                    let ending = |a: &&Vec<Part>| !a.iter().all(|p| matches!(p, Part::Keep(_)));
                    let empty = !has_run(&body)
                        || alternatives
                            .iter()
                            .flatten()
                            .filter(ending)
                            .any(|a| !has_run(a));
                    if empty {
                        return Err(self.issue("repeat.bounds", None).into());
                    }
                    parts.push(Part::Volta {
                        count: r.count,
                        body,
                        alternatives,
                    });
                }
                x if len(&x).is_some_and(|l| l.is_zero()) => pending.push(x),
                x => {
                    run.append(&mut pending);
                    run.push(x);
                }
            }
        }
        // Grace notes and other music that takes no time stay in the last bar; the commands
        // after them go to the caller.
        let cut_at = pending
            .iter()
            .rposition(|x| !command(x))
            .map_or(0, |i| i + 1);
        let tail = pending.split_off(cut_at);
        if !pending.is_empty() {
            if run.is_empty() {
                return Err(self
                    .issue(if top { "bar_length" } else { "repeat.bounds" }, None)
                    .into());
            }
            run.append(&mut pending);
        }
        if !run.is_empty() {
            parts.push(Part::Run(run));
        }
        Ok((parts, tail))
    }

    /// The commands at the end of a repeat body or of an ending that is not the last: comments
    /// stay there, anything else is refused (in playback other music follows than in print).
    fn close(&self, parts: &mut Vec<Part>, tail: Vec<Item>) -> Result<(), LyError> {
        for x in tail {
            match x {
                Item::Comment(_) => parts.push(Part::Keep(x)),
                Item::Barcheck(_) => {}
                _ => return Err(self.issue("repeat.bounds", None).into()),
            }
        }
        Ok(())
    }

    /// The grid index of the measure starting at `t`.
    fn index_at(&self, t: Q) -> Option<usize> {
        self.grid.iter().position(|(s, _)| *s == t)
    }

    fn place(
        &mut self,
        part: Part,
        t: &mut Q,
        asm: &mut Vec<Item>,
        last: bool,
    ) -> Result<(), LyError> {
        match part {
            Part::Keep(x) => asm.push(x),
            Part::Run(mut items) => {
                let start = *t;
                let Some(i) = self.index_at(start) else {
                    return Err(self.issue("repeat.bounds", None).into());
                };
                let length = items
                    .iter()
                    .try_fold(Q::ZERO, |acc, x| acc.add(len(x)?).ok())
                    .ok_or_else(|| self.issue("bar_length", Some(i)))?;
                let end = start
                    .add(length)
                    .map_err(|_| self.issue("bar_length", Some(i)))?;
                let Some(j) = self.grid.iter().position(|(_, e)| *e == end) else {
                    let code = if last { "bar_length" } else { "repeat.bounds" };
                    let k = self
                        .grid
                        .iter()
                        .position(|(s, e)| *s < end && end < *e)
                        .unwrap_or(i);
                    return Err(self.issue(code, Some(k)).into());
                };
                if let Some(m) = bad_barcheck(&items, start, self.lines) {
                    return Err(self.issue("barcheck", Some(self.index_of(m, i))).into());
                }
                strip_barchecks(&mut items);
                let mut cuts = Vec::with_capacity(j - i);
                for (s, _) in &self.grid[i + 1..=j] {
                    cuts.push(
                        s.sub(start)
                            .map_err(|_| self.issue("bar_length", Some(i)))?,
                    );
                }
                let mut split = Vec::new();
                let pieces = cut(&items, &cuts, &mut split).map_err(|code| {
                    // The bar the crossing item starts in.
                    let at = match code {
                        "cross_bar" => {
                            crossing(&items, start, self.lines).map_or(i, |m| self.index_of(m, i))
                        }
                        _ => i,
                    };
                    self.issue(code, Some(at))
                })?;
                // Under `\compressEmptyMeasures` a whole-bar rest of several measures prints
                // as one numbered rest; cut into one per bar it would not.
                if self.compressed && crate::transforms::unfold::rests_split(&items, &pieces) {
                    return Err(self.issue("cross_bar", Some(i)).into());
                }
                for piece in split {
                    self.split.push((i + piece + self.base).to_string());
                }
                for (n, piece) in pieces.into_iter().enumerate() {
                    let index = i + n;
                    let bar = self.bar(piece, index)?;
                    self.bars.push((index, bar));
                    asm.push(Item::BarRef(BarRef {
                        stream: self.stream.to_string(),
                        label: (index + self.base).to_string(),
                    }));
                    asm.push(Item::Barcheck(ariolos_score::model::Bare {}));
                }
                *t = end;
            }
            Part::Volta {
                count,
                body,
                alternatives,
            } => {
                if self.index_at(*t).is_none() {
                    return Err(self.issue("repeat.bounds", None).into());
                }
                let mut music = Vec::new();
                for p in body {
                    self.place(p, t, &mut music, false)?;
                }
                let alternatives = match alternatives {
                    None => None,
                    Some(alts) => {
                        let mut out = Vec::with_capacity(alts.len());
                        for alt in alts {
                            let between = alt.iter().all(|p| matches!(p, Part::Keep(_)));
                            let mut a = Vec::new();
                            for p in alt {
                                self.place(p, t, &mut a, false)?;
                            }
                            if between {
                                out.extend(a);
                            } else {
                                out.push(Item::Seq(Group { items: a }));
                            }
                        }
                        Some(out)
                    }
                };
                asm.push(Item::Repeat(Repeat {
                    kind: "volta".to_string(),
                    count,
                    music: Box::new(Item::Seq(Group { items: music })),
                    alternatives,
                }));
            }
        }
        Ok(())
    }

    /// One bar from its piece: its leading line comments become the bar's comments; a
    /// bar-line command after its first note is refused.
    fn bar(&self, mut items: Vec<Item>, index: usize) -> Result<StructuredBar, LyError> {
        let first = items
            .iter()
            .position(|x| !command(x))
            .unwrap_or(items.len());
        for (k, x) in items.iter().enumerate() {
            if matches!(x, Item::Partial(_)) {
                return Err(self.issue("pickup", Some(index)).into());
            }
            let mut inside = k >= first && bar_line_command(x);
            if k >= first {
                crate::transforms::tree::walk(x, &mut |y| {
                    inside |= !std::ptr::eq(x, y) && bar_line_command(y);
                });
            }
            if inside {
                return Err(self.issue("bar.placement", Some(index)).into());
            }
        }
        // The line comments before the music become the bar's comments, up to a `%{ %}`
        // among them: it and what follows stay in the bar, in order (`comments` moves them).
        let block_at = items[..first]
            .iter()
            .position(|x| matches!(x, Item::Comment(c) if c.block.is_some()))
            .unwrap_or(first);
        let mut comments = Vec::new();
        let mut kept = Vec::with_capacity(items.len());
        for (k, x) in items.drain(..).enumerate() {
            match x {
                Item::Comment(c) if k < block_at && c.block.is_none() => comments.push(c.text),
                x => kept.push(x),
            }
        }
        Ok(StructuredBar {
            comments: (!comments.is_empty()).then_some(comments),
            trailing_comment: None,
            mode: None,
            items: kept,
        })
    }
}

/// The first variable `it` refers to (the assembly a voice shows).
fn first_ref(it: &Item) -> Option<String> {
    let mut found = None;
    crate::transforms::tree::walk(it, &mut |x| {
        if let Item::Ref(r) = x {
            found.get_or_insert_with(|| r.name.clone());
        }
    });
    found
}

/// A comment or `\volta` numbers (`\volta 1` and its `,2`) in an `\alternative` list: no
/// ending of its own.
fn between_endings(x: &Item) -> bool {
    match x {
        Item::Comment(_) => true,
        Item::Verbatim(v) => {
            v.kind == "command:volta" || (v.kind == "other" && v.lily.starts_with(','))
        }
        _ => false,
    }
}

/// Whether `parts` hold music to cut.
fn has_run(parts: &[Part]) -> bool {
    parts.iter().any(|p| match p {
        Part::Run(_) => true,
        Part::Keep(_) => false,
        Part::Volta { body, .. } => has_run(body),
    })
}

/// The line of the `\score` keyword.
/// The code-point span of the definition of `name` (its name to the end of its first group),
/// or of the `\score` block for `None`.
fn def_span(source: &str, name: Option<&str>) -> Option<(usize, usize)> {
    let toks = crate::read::code_tokens(&ariolos_lex::tokenize(source));
    let (start, from) = match name {
        Some(name) => {
            let mut depth = 0usize;
            let mut found = None;
            for (i, t) in toks.iter().enumerate() {
                if crate::read::opens(t.kind) {
                    depth += 1;
                } else if crate::read::closes(t.kind) {
                    depth = depth.saturating_sub(1);
                } else if depth == 0
                    && t.text == name
                    && toks.get(i + 1).is_some_and(|x| x.kind == Kind::Equals)
                {
                    found = Some((t.start, i + 2));
                    break;
                }
            }
            found?
        }
        None => {
            let i = toks.iter().position(|t| is_command(t, "\\score"))?;
            (toks[i].start, i + 1)
        }
    };
    let open = (from..toks.len()).find(|&k| crate::read::opens(toks[k].kind))?;
    let end = crate::read::group_end(&toks, open)?;
    Some((start, toks[end - 1].end))
}

/// The code-point spans of the `{ }` music directly after each `\new` context in the `\score`
/// (`\new Staff { … }`, `\new Voice = "v" \with { … } { … }`), in source order; contexts
/// inside such music are not looked into.
fn context_music_spans(source: &str) -> Vec<(usize, usize)> {
    let toks = crate::read::code_tokens(&ariolos_lex::tokenize(source));
    let Some(score) = toks.iter().position(|t| is_command(t, "\\score")) else {
        return Vec::new();
    };
    let Some(end) = toks
        .get(score + 1)
        .and_then(|_| crate::read::group_end(&toks, score + 1))
    else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut k = score + 2;
    while k < end {
        if !is_command(&toks[k], "\\new") {
            k += 1;
            continue;
        }
        let mut j = k + 2;
        if toks.get(j).is_some_and(|t| t.kind == Kind::Equals) {
            j += 2;
        }
        if toks.get(j).is_some_and(|t| is_command(t, "\\with")) {
            match crate::read::group_end(&toks, j + 1) {
                Some(e) => j = e,
                None => return Vec::new(),
            }
        }
        if toks.get(j).is_some_and(music_brace) {
            let Some(e) = crate::read::group_end(&toks, j) else {
                return Vec::new();
            };
            out.push((toks[j].start, toks[e - 1].end));
            k = e;
        } else {
            k = j.max(k + 1);
        }
    }
    out
}

/// Where each of `n` measures starts in the source span, when the music there marks its bar
/// lines: a `|`, `\bar "…"` or `\section` at each one (several with no note between them mark
/// one), `n - 1` of them or `n` with one after the last bar, and no `\repeat` or variable
/// reference that would make other bars. The line of the first token after each mark (after
/// the span's first `{` for the first measure).
fn written_bar_lines(doc: &Doc<'_>, (from, to): (usize, usize), n: usize) -> Vec<Option<u32>> {
    let toks: Vec<ariolos_lex::Token> =
        crate::read::code_tokens(&ariolos_lex::tokenize(doc.source))
            .into_iter()
            .filter(|t| t.start >= from && t.end <= to)
            .collect();
    let unknown = toks
        .iter()
        .any(|t| is_command(t, "\\repeat") || t.kind == Kind::Reference);
    let Some(first) = toks.iter().position(music_brace) else {
        return Vec::new();
    };
    if unknown || n == 0 {
        return Vec::new();
    }
    let timed = |t: &ariolos_lex::Token| {
        matches!(t.kind, Kind::Note | Kind::Rest | Kind::ChordRepeat) || chord_open(t)
    };
    // The token each measure after the first starts at.
    let mut starts: Vec<usize> = Vec::new();
    let mut open_mark = false;
    let mut k = first + 1;
    while k < toks.len() {
        let t = &toks[k];
        let mark = t.kind == Kind::BarCheck || matches!(t.text.as_str(), "\\bar" | "\\section");
        if mark {
            let mut next = k + 1;
            if t.text == "\\bar" && toks.get(next).is_some_and(|x| x.kind == Kind::String) {
                next += 1;
            }
            if open_mark {
                if let Some(last) = starts.last_mut() {
                    *last = next;
                }
            } else {
                starts.push(next);
            }
            open_mark = true;
            k = next;
            continue;
        }
        if timed(t) {
            open_mark = false;
        }
        k += 1;
    }
    if !(starts.len() == n - 1 || starts.len() == n) {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(n);
    out.push(toks.get(first + 1).map(|t| doc.line_at(t.start)));
    for &k in starts.iter().take(n - 1) {
        out.push(toks.get(k).map(|t| doc.line_at(t.start)));
    }
    out
}

fn score_line(doc: &Doc<'_>) -> Option<u32> {
    ariolos_lex::tokenize(doc.source)
        .iter()
        .find(|t| is_command(t, "\\score"))
        .map(|t| doc.line_at(t.start))
}

/// The items of a `{ }` (or the one item).
fn seq_items(it: Item) -> Vec<Item> {
    match it {
        Item::Seq(g) => g.items,
        other => vec![other],
    }
}

/// The commands after the last ending: comments stay in it, the rest goes on after the
/// repeat.
fn split_tail(tail: Vec<Item>) -> (Vec<Item>, Vec<Item>) {
    tail.into_iter()
        .filter(|x| !matches!(x, Item::Barcheck(_)))
        .partition(|x| matches!(x, Item::Comment(_)))
}

/// Writes a stream's music out.
struct Expand<'a> {
    defs: &'a HashMap<String, Item>,
    /// The stream is drum music: `\drummode` inside it changes nothing.
    drum: bool,
    inlined: Vec<String>,
    unfolded: usize,
    merged: usize,
    /// `\alternative` lists taken out of a repeat body.
    lifted: usize,
}

impl Expand<'_> {
    /// Writes `it` out into `out`. `top`: the stream's own list, where `\repeat volta` may
    /// stand; `comments`: comments are kept (not in copies).
    fn item(
        &mut self,
        it: &Item,
        out: &mut Vec<Item>,
        depth: usize,
        top: bool,
        comments: bool,
    ) -> Result<(), &'static str> {
        if depth > MAX_DEPTH {
            return Err("inline");
        }
        // The item before: a function whose argument this item may be.
        let function = function_before(out.last());
        match it {
            Item::Seq(g) => match function {
                // The music of a `\transpose` stays one `{ }`.
                Arg::Transpose => {
                    let mut inner = Vec::new();
                    self.list(&g.items, &mut inner, depth, false, comments)?;
                    out.push(Item::Seq(Group { items: inner }));
                }
                Arg::Music => return Err("inline"),
                Arg::None => self.list(&g.items, out, depth, top, comments)?,
            },
            Item::Ref(r) => match self.defs.get(&r.name) {
                None => out.push(it.clone()),
                Some(v) if is_assembly(v) || matches!(v, Item::Lyrics(_)) => return Err("inline"),
                Some(v) => {
                    let v = v.clone();
                    self.inlined.push(r.name.clone());
                    match function {
                        Arg::Transpose => {
                            let mut inner = Vec::new();
                            self.item(&v, &mut inner, depth + 1, false, false)?;
                            out.push(Item::Seq(Group { items: inner }));
                        }
                        Arg::Music => return Err("inline"),
                        Arg::None => self.item(&v, out, depth + 1, top, false)?,
                    }
                }
            },
            Item::Sim(_) | Item::Repeat(_) if function == Arg::Music => return Err("inline"),
            Item::Sim(g) if merge_member(self.defs, g).is_some() => {
                let k = merge_member(self.defs, g).expect("checked above");
                if function == Arg::Transpose {
                    let mut inner = Vec::new();
                    self.merge(g, k, &mut inner, depth, false, comments)?;
                    out.push(Item::Seq(Group { items: inner }));
                } else {
                    self.merge(g, k, out, depth, top, comments)?;
                }
            }
            Item::Repeat(r) => match r.kind.as_str() {
                "unfold" => {
                    let n = r.count.unwrap_or(0);
                    if !(1..=MAX_UNFOLD).contains(&n) || r.alternatives.is_some() {
                        return Err("repeat.kind");
                    }
                    let mut body = Vec::new();
                    self.list(&seq_slice(&r.music), &mut body, depth, top, comments)?;
                    self.unfolded += 1;
                    // Comments stay at the first copy only, also those inside a repeat's
                    // body or endings.
                    let mut copy = body.clone();
                    strip_all_comments(&mut copy);
                    for i in 0..n {
                        out.extend(if i == 0 { body.iter() } else { copy.iter() }.cloned());
                    }
                }
                "volta" => {
                    if !top {
                        return Err("repeat.bounds");
                    }
                    // An `\alternative` that ends the body (LilyPond 2.24's spelling) goes
                    // after it, as `heads` does for bar variables; the comments after it
                    // follow the repeat.
                    let (inner, lifted, after) = lift_alternative(r)?;
                    self.lifted += usize::from(lifted.is_some());
                    let r = &Repeat {
                        alternatives: lifted.or_else(|| r.alternatives.clone()),
                        ..r.clone()
                    };
                    let mut body = Vec::new();
                    self.list(&inner, &mut body, depth, true, comments)?;
                    let alternatives = match &r.alternatives {
                        None => None,
                        Some(alts) => {
                            let mut v = Vec::with_capacity(alts.len());
                            for a in alts {
                                // Comments and `\volta` numbers between the endings are no
                                // endings: they stay as they are.
                                if between_endings(a) {
                                    if comments || !matches!(a, Item::Comment(_)) {
                                        v.push(a.clone());
                                    }
                                    continue;
                                }
                                let mut items = Vec::new();
                                self.list(&seq_slice(a), &mut items, depth, true, comments)?;
                                v.push(Item::Seq(Group { items }));
                            }
                            Some(v)
                        }
                    };
                    out.push(Item::Repeat(Repeat {
                        kind: r.kind.clone(),
                        count: r.count,
                        music: Box::new(Item::Seq(Group { items: body })),
                        alternatives,
                    }));
                    if comments {
                        out.extend(after);
                    }
                }
                "tremolo" => out.push(it.clone()),
                _ => return Err("repeat.kind"),
            },
            Item::Sim(g) => {
                let mut items = Vec::with_capacity(g.items.len());
                for x in &g.items {
                    match x {
                        Item::VoiceSep(_) => items.push(x.clone()),
                        _ => {
                            let mut v = Vec::new();
                            self.item(x, &mut v, depth, false, comments)?;
                            if !matches!(x, Item::Seq(_)) && v.len() == 1 {
                                items.push(v.pop().expect("one item"));
                            } else {
                                items.push(Item::Seq(Group { items: v }));
                            }
                        }
                    }
                }
                out.push(Item::Sim(Group { items }));
            }
            Item::Tuplet(t) => {
                let mut items = Vec::new();
                self.list(&t.items, &mut items, depth, false, comments)?;
                out.push(Item::Tuplet(ariolos_score::model::Tuplet {
                    items,
                    ..t.clone()
                }));
            }
            Item::Grace(g) => {
                let mut items = Vec::new();
                self.list(&g.items, &mut items, depth, false, comments)?;
                out.push(Item::Grace(ariolos_score::model::Grace {
                    items,
                    ..g.clone()
                }));
            }
            Item::AfterGrace(a) => {
                let mut main = Vec::new();
                self.item(&a.main, &mut main, depth, false, comments)?;
                let [main] = <[Item; 1]>::try_from(main).map_err(|_| "inline")?;
                let mut items = Vec::new();
                self.list(&a.items, &mut items, depth, false, comments)?;
                out.push(Item::AfterGrace(ariolos_score::model::AfterGrace {
                    main: Box::new(main),
                    items,
                    ..a.clone()
                }));
            }
            Item::Mode(m) if self.drum && m.mode == ModeKind::Drummode => {
                self.item(&m.music, out, depth, top, comments)?;
            }
            Item::Context(_)
            | Item::Mode(_)
            | Item::Lyrics(_)
            | Item::Lyricsto(_)
            | Item::Addlyrics(_)
            | Item::BarRef(_) => return Err("inline"),
            Item::Comment(_) => {
                if comments {
                    out.push(it.clone());
                }
            }
            Item::Command(c) if REFUSED_COMMANDS.contains(&c.name.as_str()) => {
                return Err("inline")
            }
            // Its second note only names the trill pitch and takes no time, but the model
            // reads it as a note of its own: cut, it would become one.
            Item::Command(c) if c.name == "pitchedTrill" => return Err("inline"),
            Item::Verbatim(v) if refused_verbatim(&v.lily) => return Err("inline"),
            _ => out.push(it.clone()),
        }
        Ok(())
    }

    /// `<< \global \melody >>`: the music of member `k`, with the commands of the other
    /// members at their moments (spacers only count time).
    fn merge(
        &mut self,
        g: &Group,
        k: usize,
        out: &mut Vec<Item>,
        depth: usize,
        top: bool,
        comments: bool,
    ) -> Result<(), &'static str> {
        let mut music = Vec::new();
        self.item(&g.items[k], &mut music, depth, top, comments)?;
        let mut timed: Vec<(Q, Item)> = Vec::new();
        for (j, x) in g.items.iter().enumerate() {
            if j == k {
                continue;
            }
            let mut v = Vec::new();
            self.item(x, &mut v, depth, false, comments)?;
            let mut t = Q::ZERO;
            for y in v {
                match y {
                    Item::Skip(s) if s.post.is_none() => {
                        let l = crate::transforms::tree::dur_len(&s.dur).ok_or("bar_length")?;
                        t = t.add(l).map_err(|_| "bar_length")?;
                    }
                    y => timed.push((t, y)),
                }
            }
        }
        // Inserted last first: what stands at one moment keeps its order, members in order.
        for (t, y) in timed.into_iter().rev() {
            insert_at(&mut music, t, y)?;
        }
        self.merged += 1;
        out.extend(music);
        Ok(())
    }

    fn list(
        &mut self,
        items: &[Item],
        out: &mut Vec<Item>,
        depth: usize,
        top: bool,
        comments: bool,
    ) -> Result<(), &'static str> {
        for x in items {
            self.item(x, out, depth, top, comments)?;
        }
        Ok(())
    }
}

/// What the item before a music expression makes of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Arg {
    None,
    /// `\transpose a b`: the music stays one `{ }`.
    Transpose,
    /// A function that may take the music as its argument: flattening would move the music
    /// out of it.
    Music,
}

/// Built-in commands that take the music after them as their argument (all their arguments
/// are music, or optional before it; LilyPond 2.26's `ly/*.ly`): the model keeps the music
/// as the next item, so flattening a `{ }` there, or putting the command in an assembly head
/// apart from its music, would give the function other music.
const MUSIC_FUNCTIONS: &[&str] = &[
    "approximatePitch",
    "articulate",
    "atLeft",
    "atRight",
    "augmentum",
    "autoChange",
    "beamExceptions",
    "bendHold",
    "compressMMRests",
    "crossStaff",
    "deadNote",
    "displayLilyMusic",
    "displayMusic",
    "displayScheme",
    "endSpanners",
    "eventChords",
    "harmonicNote",
    "incipit",
    "initialContextFrom",
    "killCues",
    "ligature",
    "makeClusters",
    "musicLength",
    "palmMute",
    "parenthesize",
    "pitchedTrill",
    "polymetric",
    "preBend",
    "preBendHold",
    "reduceChords",
    "retrograde",
    "stringTuning",
    "unfolded",
    "unfoldRepeats",
    "xNote",
];

/// Whether `it` is a function of [`MUSIC_FUNCTIONS`]: it belongs with the music after it.
fn takes_music(it: &Item) -> bool {
    match it {
        Item::Command(c) => MUSIC_FUNCTIONS.contains(&c.name.as_str()),
        Item::Verbatim(v) => {
            let word = v.lily.split_whitespace().next().unwrap_or("");
            MUSIC_FUNCTIONS.contains(&word.trim_start_matches('\\'))
        }
        _ => false,
    }
}

/// Verbatim commands that stand alone (their arguments are in the verbatim text).
const STANDALONE: &[&str] = &[
    "\\set",
    "\\unset",
    "\\override",
    "\\revert",
    "\\once",
    "\\temporary",
    "\\mark",
    "\\tempo",
    "\\time",
    "\\sectionLabel",
    "\\textMark",
    "\\textEndMark",
    "\\jump",
    "\\segnoMark",
    "\\codaMark",
    "\\ottava",
    "\\bar",
    "\\key",
    "\\clef",
];

fn function_before(prev: Option<&Item>) -> Arg {
    match prev {
        Some(Item::Verbatim(v)) if v.kind == "pitch_function" => Arg::Transpose,
        Some(x @ Item::Command(_)) if takes_music(x) => Arg::Music,
        Some(Item::Verbatim(v)) => {
            let word = v.lily.trim_start_matches(['^', '_', '-']);
            let word = word.split_whitespace().next().unwrap_or("");
            if STANDALONE.contains(&word) {
                Arg::None
            } else {
                Arg::Music
            }
        }
        _ => Arg::None,
    }
}

/// A volta repeat's body items, with an `\alternative { … }` that ends the body taken out:
/// (body, its endings, the comments after it). Refused (`repeat.alternative`) as `heads`
/// refuses it: music after it in the body, a second list, or endings after the body as well.
type Lifted = (Vec<Item>, Option<Vec<Item>>, Vec<Item>);

fn lift_alternative(r: &Repeat) -> Result<Lifted, &'static str> {
    let mut body = seq_slice(&r.music);
    let Some(i) = body
        .iter()
        .position(|y| matches!(y, Item::Command(c) if c.name == "alternative"))
    else {
        return Ok((body, None, Vec::new()));
    };
    let rest_ok = body.get(i + 2..).is_some_and(|rest| {
        rest.iter()
            .all(|y| matches!(y, Item::Comment(_) | Item::Barcheck(_)))
    });
    if r.alternatives.is_some() || !matches!(body.get(i + 1), Some(Item::Seq(_))) || !rest_ok {
        return Err("repeat.alternative");
    }
    let mut tail = body.split_off(i).into_iter().skip(1);
    let Some(Item::Seq(alts)) = tail.next() else {
        unreachable!("checked above");
    };
    let after = tail.filter(|y| matches!(y, Item::Comment(_))).collect();
    Ok((body, Some(alts.items), after))
}

/// The items of a repeat body or ending.
fn seq_slice(it: &Item) -> Vec<Item> {
    match it {
        Item::Seq(g) => g.items.clone(),
        other => vec![other.clone()],
    }
}

/// A verbatim command this transform leaves out: timing set by hand, tags, the part
/// combiner.
fn refused_verbatim(lily: &str) -> bool {
    let word = lily
        .trim_start_matches(['^', '_', '-'])
        .split_whitespace()
        .next()
        .unwrap_or("");
    let command = word.trim_start_matches('\\');
    REFUSED_COMMANDS.contains(&command)
        || matches!(
            command,
            "tag" | "keepWithTag" | "removeWithTag" | "pushToTag" | "appendToTag"
        )
        || (matches!(command, "set" | "unset" | "once")
            && (lily.contains("Timing.")
                || ["measurePosition", "measureLength", "timing"]
                    .iter()
                    .any(|p| lily.contains(p))))
}

/// Whether every bar check in `items`, which start at moment `start`, stands on one of
/// `lines` (sorted moments): inside a voice group each voice counts from the group's start,
/// inside a tuplet in sounding time. LilyPond checks bar checks against the same grid.
pub(crate) fn barchecks_on_lines(items: &[Item], start: Q, lines: &[Q]) -> bool {
    bad_barcheck(items, start, lines).is_none()
}

/// The moment of the first bar check in `items` (which start at `start`) off `lines`, or of
/// the item whose length cannot be read; `None` when every check is on a line.
fn bad_barcheck(items: &[Item], start: Q, lines: &[Q]) -> Option<Q> {
    fn list(items: &[Item], t: &mut Q, scale: Q, lines: &[Q]) -> Result<(), Q> {
        for x in items {
            one(x, t, scale, lines)?;
        }
        Ok(())
    }
    fn one(x: &Item, t: &mut Q, scale: Q, lines: &[Q]) -> Result<(), Q> {
        let at = *t;
        match x {
            Item::Barcheck(_) => {
                return if lines.binary_search(t).is_ok() {
                    Ok(())
                } else {
                    Err(at)
                };
            }
            Item::Seq(g) => return list(&g.items, t, scale, lines),
            Item::Sim(g) => {
                for v in &g.items {
                    let mut tv = *t;
                    one(v, &mut tv, scale, lines)?;
                }
            }
            Item::Tuplet(tu) => {
                let inner = Q::new(i128::from(tu.ratio[1].get()), i128::from(tu.ratio[0].get()))
                    .ok()
                    .and_then(|r| scale.mul(r).ok())
                    .ok_or(at)?;
                let mut tv = *t;
                list(&tu.items, &mut tv, inner, lines)?;
            }
            _ => {}
        }
        *t = len(x)
            .and_then(|l| l.mul(scale).ok())
            .and_then(|l| t.add(l).ok())
            .ok_or(at)?;
        Ok(())
    }
    let mut t = start;
    list(items, &mut t, Q::ONE, lines).err()
}

/// The moment the first item of `items` (which start at `start`) that crosses one of `lines`
/// and cannot be cut there starts at (with the item that takes no time before it: a
/// `\transpose` whose music it is).
fn crossing(items: &[Item], start: Q, lines: &[Q]) -> Option<Q> {
    let mut t = start;
    for (j, x) in items.iter().enumerate() {
        let end = t.add(len(x)?).ok()?;
        let inner: Vec<Q> = lines
            .iter()
            .filter(|l| t < **l && **l < end)
            .filter_map(|l| l.sub(t).ok())
            .collect();
        if !inner.is_empty() {
            let from = if j > 0 && len(&items[j - 1]).is_some_and(|l| l.is_zero()) {
                j - 1
            } else {
                j
            };
            if cut(&items[from..=j], &inner, &mut Vec::new()).is_err() {
                return Some(t);
            }
        }
        t = end;
    }
    None
}

/// Removes the bar checks in `items`, at any depth.
fn strip_barchecks(items: &mut Vec<Item>) {
    crate::transforms::visit::lists(items, &mut |l| {
        l.retain(|x| !matches!(x, Item::Barcheck(_)));
    });
}

/// Puts `bar` of `stream` into the measure `label`, adding the measure in label order.
fn put_bar(measures: &mut Vec<Measure>, label: &str, stream: &str, bar: StructuredBar) {
    let value = label.parse::<u64>().ok();
    // Bars come in label order: most go into the last measure or a new one after it.
    let last = measures
        .last()
        .map(|m| (m.label == label, m.label.parse::<u64>().ok()));
    let after_last = matches!(last, Some((false, Some(a))) if value.is_some_and(|b| b > a));
    let found = match last {
        Some((true, _)) => Some(measures.len() - 1),
        _ if after_last => None,
        _ => measures.iter().position(|m| m.label == label),
    };
    let at = match found {
        Some(k) => k,
        None => {
            let k = if after_last {
                measures.len()
            } else {
                measures
                    .iter()
                    .position(|m| {
                        matches!((m.label.parse::<u64>().ok(), value), (Some(a), Some(b)) if a > b)
                    })
                    .unwrap_or(measures.len())
            };
            measures.insert(
                k,
                Measure {
                    label: label.to_string(),
                    bars: BTreeMap::new(),
                },
            );
            k
        }
    };
    measures[at]
        .bars
        .insert(stream.to_string(), Bar::Structured(bar));
}

/// New assemblies go before the `\score` (and the comment lines directly above it). A file
/// that had no bar variables kept everything in the model's head: what follows the bars now
/// (the first assembly, with the comment lines directly above it, and all after it) moves to
/// the tail, so the bars print between the file head and the assemblies.
fn place_definitions(
    doc: &mut Doc<'_>,
    streams: &[Stream],
    new: Vec<TopAssign>,
    had_measures: bool,
) {
    let in_head = doc.score.head.iter().any(|t| matches!(t, Top::Score(_)));
    let list = if in_head {
        &mut doc.score.head
    } else {
        &mut doc.score.tail
    };
    let score_at = list
        .iter()
        .position(|t| matches!(t, Top::Score(_)))
        .expect("the score is in this list");
    let mut at = score_at;
    while at > 0 && matches!(&list[at - 1], Top::Comment(c) if c.blank_after.is_none()) {
        at -= 1;
    }
    let first_new = at;
    for (k, a) in new.into_iter().enumerate() {
        list.insert(first_new + k, Top::Assign(a));
    }
    if had_measures || !in_head {
        return;
    }
    let names: HashSet<&str> = streams.iter().map(|s| s.name.as_str()).collect();
    let head = &doc.score.head;
    let k = head
        .iter()
        .position(|t| match t {
            Top::Assign(a) => names.contains(a.name.as_str()),
            Top::Score(_) => true,
            _ => false,
        })
        .expect("the score is in the head");
    let split = match &head[k] {
        Top::Assign(a) if k < first_new => {
            k - crate::transforms::comments::run_above(doc.source, &head[..k], &a.name)
        }
        _ => k,
    };
    let moved: Vec<Top> = doc.score.head.drain(split..).collect();
    doc.score.tail.splice(0..0, moved);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_letters_and_no_keywords() {
        assert!(usable("violin"));
        assert!(usable("upper"));
        assert!(usable("sopranoTwo"));
        for bad in [
            "",
            "violin1",
            "two words",
            "rest",
            "tempo",
            "drums",
            "score",
            "new",
            // note, rest, spacer and chord-repeat words
            "s",
            "a",
            "b",
            "c",
            "es",
            "bf",
            "q",
            "r",
            "R",
        ] {
            assert!(!usable(bad), "{bad}");
        }
        assert!(usable("t") && usable("staffA") && usable("soprano"));
        assert_eq!(letters("Violin I"), "violinI");
        assert_eq!(letters("2. Flöte"), "flte");
    }

    /// The items of `music = { body }` as the reader gives them.
    fn items(body: &str) -> Vec<Item> {
        let src = format!(
            "\\version \"2.26.0\"\n\\language \"english\"\nmusic = {{ {body} }}\n\\score {{ \\music }}\n"
        );
        let doc = crate::read::read(&src, &crate::Options::default()).expect("reads");
        match crate::transforms::tree::assign(&doc.score, "music").map(|a| &a.value) {
            Some(Item::Seq(g)) => g.items.clone(),
            other => panic!("no music: {other:?}"),
        }
    }

    fn q(n: i128, d: i128) -> Q {
        Q::new(n, d).unwrap()
    }

    #[test]
    fn bar_checks_count_voices_and_tuplets() {
        let halves = [q(0, 1), q(1, 2), q(1, 1)];
        let whole = [q(0, 1), q(1, 1)];
        assert!(barchecks_on_lines(&items("c'2 | c'2 |"), Q::ZERO, &halves));
        assert!(!barchecks_on_lines(&items("c'4 | c'4"), Q::ZERO, &halves));
        // From a start of 1/4, one quarter reaches the line at 1/2.
        assert!(barchecks_on_lines(&items("c'4 |"), q(1, 4), &halves));
        // Inside a voice group each voice counts from the group's start.
        let group = items("<< { c'2 | c'2 } \\\\ { c'1 } >> |");
        assert!(barchecks_on_lines(&group, Q::ZERO, &halves));
        assert!(!barchecks_on_lines(&group, Q::ZERO, &whole));
        // Inside a tuplet in sounding time: three triplet quarters are a half.
        let triplets = items("\\tuplet 3/2 { c'4 c'4 c'4 | } c'2 |");
        assert!(barchecks_on_lines(&triplets, Q::ZERO, &halves));
        assert!(!barchecks_on_lines(&triplets, Q::ZERO, &whole));
    }

    /// `body` (one group) written out as a stream's music.
    fn expand(body: &str, defs: &HashMap<String, Item>) -> Result<Vec<Item>, &'static str> {
        let mut ex = Expand {
            defs,
            drum: false,
            inlined: Vec::new(),
            unfolded: 0,
            merged: 0,
            lifted: 0,
        };
        let mut out = Vec::new();
        for x in items(body) {
            ex.item(&x, &mut out, 0, true, true)?;
        }
        Ok(out)
    }

    fn kinds(items: &[Item]) -> Vec<&'static str> {
        items
            .iter()
            .map(|x| match x {
                Item::Key(_) => "key",
                Item::Time(_) => "time",
                Item::Note(_) => "note",
                Item::Comment(_) => "comment",
                Item::Barcheck(_) => "|",
                Item::Sim(_) => "sim",
                Item::Repeat(_) => "repeat",
                _ => "other",
            })
            .collect()
    }

    #[test]
    fn commands_in_parallel_merge_at_their_moments() {
        let defs = HashMap::new();
        let merged = expand(
            "<< { \\key g \\major s1 \\time 3/4 } { c'1 c'2. } >>",
            &defs,
        );
        assert_eq!(kinds(&merged.unwrap()), ["key", "note", "time", "note"]);
        // Commands at one moment keep their order; the music's own come after them.
        let merged = expand(
            "<< { \\key g \\major \\time 3/4 } { \\time 2/4 c'2 } >>",
            &defs,
        );
        assert_eq!(kinds(&merged.unwrap()), ["key", "time", "time", "note"]);
        // At a repeat's start before it, inside it into its body.
        let merged = expand(
            "<< { s1 \\key g \\major s2. \\time 3/4 } { c'1 \\repeat volta 2 { c'2. c'2. } } >>",
            &defs,
        )
        .unwrap();
        assert_eq!(kinds(&merged), ["note", "key", "repeat"]);
        let Item::Repeat(r) = &merged[2] else {
            panic!("{merged:?}");
        };
        let Item::Seq(body) = &*r.music else {
            panic!("{r:?}");
        };
        assert_eq!(kinds(&body.items), ["note", "time", "note"]);
        // A comment inside a note goes after it.
        let merged = expand("<< { s2 % here\n } { c'1 } >>", &defs);
        assert_eq!(kinds(&merged.unwrap()), ["note", "comment"]);
    }

    #[test]
    fn what_cannot_merge_stays_or_refuses() {
        let defs = HashMap::new();
        // A command inside a note, a bar check inside a note, a moment after the end.
        assert_eq!(
            expand("<< { s2 \\key g \\major } { c'1 } >>", &defs),
            Err("bar.placement")
        );
        assert_eq!(expand("<< { s2 | } { c'1 } >>", &defs), Err("barcheck"));
        assert_eq!(
            expand("<< { s1 s1 \\time 3/4 } { c'1 } >>", &defs),
            Err("asm.coverage")
        );
        // A dynamic on a spacer is music; `\\\\` makes voices; two members with music.
        for kept in [
            "<< { s1\\p } { c'1 } >>",
            "<< { \\key g \\major } \\\\ { c'1 } >>",
            "<< { c'1 } { e'1 } >>",
        ] {
            assert_eq!(kinds(&expand(kept, &defs).unwrap()), ["sim"], "{kept}");
        }
    }
}
