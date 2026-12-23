//! T7, heads: `\clef \key \time \tempo \partial \bar` and marks into the assemblies, where
//! strict notation puts them.
//!
//! The commands come from the staff blocks in `\score` (`\new Staff = "upper" { \clef treble
//! \key f \major … << \new Voice \sop … >> }`, `{ \vlnImus \bar "|." }`, also what `tree`
//! wrote out of helpers there), from the assemblies themselves and from the start of bar
//! variables (`flute.21 = { \key ef \major … }`; a `\bar` that ends a bar counts for the next
//! bar line). Each is placed by its position, the bar line before reference `p` (`0` the
//! start, `N` after the last reference), and by what it applies to in LilyPond:
//! - `\time`, `\partial`, `\bar` are score-wide (Timing): every assembly gets them;
//! - `\tempo` and marks (`\mark`, `\sectionLabel`) are score-wide: the first stream gets them;
//! - `\key` belongs to its staff, and strict notation wants the same key in every pitched assembly:
//!   all pitched staves must have the same key changes (a timpani staff may have none, a drum
//!   staff and the pedal stream never get one);
//! - `\clef` belongs to its staff: at the start every stream of the staff gets the staff's
//!   clef (not a drum staff without one, never the pedal stream); later it stays in the stream
//!   it was written in.
//!
//! Every assembly is then written as strict notation has it: at each bar line `\bar \clef \key
//! \time \tempo \mark \partial` (the head is the one before the first reference), every bar
//! reference followed by `|`, the commands after the last reference at the end. Where the head has
//! no `\clef`, `\key` or `\time`, LilyPond's default is written (`\clef treble`, `\key c \major`,
//! `\time 4/4`): the music stays the same. Other items (comments, voice roles, commands the later
//! transforms remove) stay in their place; a staff block left with one item loses its braces.
//!
//! A voice role (`\voiceOne` … `\voiceFour`) in the `\score` music directly before an assembly
//! (only placed commands and comments between them, as in `\new Voice { \voiceOne \global \sop }`)
//! acts on the Voice that plays the assembly, so it moves to the assembly's start, where strict
//! notation puts it. It stays where it is before a `\new Voice` (it sets the staff's own voice
//! then) or when the assembly sets a role of its own before its first bar.
//!
//! Before anything counts bar lines, every repeat of a shown assembly is written as strict notation
//! has it, `\repeat volta n { … } \alternative { { … } { … } }`, which LilyPond reads the same as
//! its two other spellings: an `\alternative` that ends the repeat body (LilyPond 2.24) goes after
//! the body, and `\volta` numbers on the endings go when they are the ones LilyPond gives
//! unnumbered endings (the first ending takes the passes the others leave). A comment between
//! endings goes into the ending after it (after the last one: after the repeat).
//!
//! First, a clef written under one of LilyPond's other names (`violin`, `G`, `G2`, `F`, `C`,
//! `"G_8"`, `"F_8"`) gets the name strict notation writes (`treble`, `bass`, `alto`,
//! `"treble_8"`, `"bass_8"`; `ly.spelling`), wherever it stands: LilyPond and the Ariolos
//! engraver read both the same, strict notation has one spelling (`clef.unknown`).
//!
//! Report: `ly.heads_moved` (a command taken out of the `\score` music, a bar or an assembly
//! that does not keep it, a voice role moved; bars, details the command),
//! `ly.alternative_lifted` and `ly.volta_removed` (details the assembly), `ly.heads_added` (a command an assembly
//! gains), `ly.heads_default` (a default written), `ly.barchecks` (`|` added; details the
//! assembly), `ly.bar_barchecks` (a `|` at the start or end of a bar left out: the `|` after
//! the reference checks that bar line; details `stream.label`), `ly.heads_ordered` (an
//! assembly's items put in this order, nothing else changed).
//! A command (`\time`, `\partial`, `\bar`, `\tempo`, a mark, also a staff's `\key` or `\clef`
//! copied to its other voices) is not copied into a stream that did not write it at a bar line
//! where grace notes start that stream's bar or the bar of a stream that wrote it
//! (`bar.placement`, at that bar): LilyPond acts on a command written before grace notes at
//! their time and on one in another voice at the main moment after them, so the copy would be
//! drawn and played at another time (and a `\key` or `\clef` would change how the grace notes
//! read). LilyPond's defaults hold from the score's first moment: they are not written at a
//! bar line where some streams start with grace notes and others do not, or not with the same
//! grace time (`bar.placement`).
//!
//! Refusals: `key.differs` (pitched staves with different keys at one time), `time.differs`
//! (different `\time` or `\partial` at one time: polymeter), `clef.differs` (one staff, two
//! clefs at one time), `bar.differs`, `tempo.differs`, `mark.differs`, `score_music` (a staff
//! block that shows two assemblies one after the other), `asm.streams` (an assembly shown
//! twice), `asm.coverage` (assemblies with different numbers of bar references),
//! `repeat.bounds` (a command at the end of a repeat body or ending, which has no place
//! between bar references), `repeat.alternative` (an `\alternative` in a repeat body with music
//! after it, a repeat with two of them, or one that holds more than endings and comments),
//! `repeat.volta` (`\volta` numbers other than the defaults, on only some endings, or a
//! `\volta` that is no list of numbers), `asm.shape` (a shown assembly that is not a `{ }`),
//! `pitch_function` (a `\transpose` left in the `\score` music or an assembly: the transform
//! `pitch` rewrites them before this one).

use std::collections::{BTreeMap, HashSet};

use ariolos_score::model::{
    Alter, Bar, Bare, BlockItem, Clef, Group, Item, Key, Pitch, Repeat, Step, Time,
};

use crate::ir::Doc;
use crate::report::Issue;
use crate::transforms::tree::{
    assign, assign_mut, at_var, score_block_mut, score_music_mut, shown_assemblies, walk,
};
use crate::transforms::unfold::bar_refs;
use crate::transforms::visit;
use crate::LyError;

/// The kinds of command this transform places, in the order they are written at a bar line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Slot {
    Bar,
    Clef,
    Key,
    Time,
    Tempo,
    Mark,
    Partial,
}

fn slot(it: &Item) -> Option<Slot> {
    Some(match it {
        Item::Barline(_) => Slot::Bar,
        Item::Clef(_) => Slot::Clef,
        Item::Key(_) => Slot::Key,
        Item::Time(_) => Slot::Time,
        Item::Verbatim(v) if v.kind == "time" => Slot::Time,
        Item::Tempo(_) => Slot::Tempo,
        Item::Mark(_) => Slot::Mark,
        Item::Verbatim(v) if matches!(v.kind.as_str(), "mark" | "section_label") => Slot::Mark,
        Item::Partial(_) => Slot::Partial,
        _ => return None,
    })
}

/// The command as a report detail.
fn name(it: &Item) -> &'static str {
    match it {
        Item::Barline(_) => "\\bar",
        Item::Clef(_) => "\\clef",
        Item::Key(_) => "\\key",
        Item::Time(_) => "\\time",
        Item::Tempo(_) => "\\tempo",
        Item::Mark(_) => "\\mark",
        Item::Verbatim(v) if v.kind == "section_label" => "\\sectionLabel",
        Item::Verbatim(v) if v.kind == "mark" => "\\mark",
        Item::Verbatim(_) => "\\time",
        Item::Partial(_) => "\\partial",
        _ => "command",
    }
}

fn differs(s: Slot) -> &'static str {
    match s {
        Slot::Bar => "bar.differs",
        Slot::Clef => "clef.differs",
        Slot::Key => "key.differs",
        Slot::Time | Slot::Partial => "time.differs",
        Slot::Tempo => "tempo.differs",
        Slot::Mark => "mark.differs",
    }
}

/// One stream the `\score` shows.
struct Stream {
    /// The assembly's name.
    asm: String,
    staff: usize,
    /// In a Voice named `pedalControl`: no `\clef`, no `\key`.
    pedal: bool,
}

#[derive(Default)]
struct Staff {
    drum: bool,
    /// `midiInstrument = "timpani"`: may hold no `\key`.
    timpani: bool,
}

/// A command taken out of the `\score` music: its staff, after the assembly (`post`) or
/// before it.
struct ScoreCommand {
    item: Item,
    staff: usize,
    post: bool,
}

/// What the walk of the `\score` music finds.
#[derive(Default)]
struct Shown {
    streams: Vec<Stream>,
    staves: Vec<Staff>,
    taken: Vec<ScoreCommand>,
    /// Voice roles taken out of the `\score` music, by the assembly they now start.
    roles: Vec<(String, Item)>,
    /// Assemblies that set a voice role themselves before their first bar: a role written
    /// before them in the `\score` stays there.
    own_role: HashSet<String>,
    refused: Vec<Issue>,
}

/// `\voiceOne` … `\voiceFour`, the voice roles strict notation puts first in an assembly.
fn voice_role(it: &Item) -> bool {
    matches!(it, Item::Command(c) if matches!(c.name.as_str(), "voiceOne" | "voiceTwo" | "voiceThree" | "voiceFour"))
}

/// The assembly sets a voice role before its first bar reference.
fn has_head_role(value: &Item) -> bool {
    let Item::Seq(g) = value else {
        return false;
    };
    g.items
        .iter()
        .take_while(|x| !matches!(x, Item::BarRef(_) | Item::Repeat(_) | Item::Seq(_)))
        .any(voice_role)
}

fn with_says_timpani(with: &Option<Vec<BlockItem>>) -> bool {
    with.iter().flatten().any(|b| {
        matches!(b, BlockItem::Assign(a) if a.name == "midiInstrument" && a.value.trim() == "\"timpani\"")
    })
}

impl Shown {
    fn bears(asms: &HashSet<String>, it: &Item) -> bool {
        let mut found = false;
        walk(it, &mut |x| {
            found |= matches!(x, Item::Ref(r) if asms.contains(&r.name));
        });
        found
    }

    /// Takes the commands this transform places out of `it` (a command, or a group of
    /// them); `true` when nothing is left of `it`.
    fn take(it: &mut Item, out: &mut Vec<Item>) -> bool {
        if slot(it).is_some() {
            out.push(std::mem::replace(it, Item::Seq(Group { items: vec![] })));
            return true;
        }
        match it {
            Item::Seq(g) | Item::Sim(g) => {
                let mut keep = Vec::with_capacity(g.items.len());
                for mut x in g.items.drain(..) {
                    if !Self::take(&mut x, out) {
                        keep.push(x);
                    }
                }
                g.items = keep;
                g.items.is_empty()
            }
            _ => false,
        }
    }

    fn group(&mut self, it: &mut Item, asms: &HashSet<String>) {
        match it {
            Item::Seq(g) | Item::Sim(g) => g.items.iter_mut().for_each(|x| self.group(x, asms)),
            Item::Context(c) => match c.context.as_str() {
                "Staff" | "DrumStaff" | "RhythmicStaff" | "TabStaff" => {
                    let staff = self.staves.len();
                    self.staves.push(Staff {
                        drum: c.context == "DrumStaff",
                        timpani: with_says_timpani(&c.with),
                    });
                    self.staff(&mut c.music, staff, None, asms);
                }
                "Lyrics" => {}
                _ => self.group(&mut c.music, asms),
            },
            _ => {}
        }
    }

    fn staff(&mut self, it: &mut Item, staff: usize, voice: Option<&str>, asms: &HashSet<String>) {
        match it {
            Item::Ref(r) if asms.contains(&r.name) => {
                if self.streams.iter().any(|s| s.asm == r.name) {
                    self.refused.push(Issue::new("asm.streams").at(&r.name));
                    return;
                }
                self.streams.push(Stream {
                    asm: r.name.clone(),
                    staff,
                    pedal: voice == Some("pedalControl"),
                });
            }
            Item::Context(c) if matches!(c.context.as_str(), "Voice" | "DrumVoice") => {
                let name = c.name.clone();
                self.staff(&mut c.music, staff, name.as_deref(), asms);
            }
            Item::Seq(g) => {
                let bearing: Vec<usize> = g
                    .items
                    .iter()
                    .enumerate()
                    .filter(|(_, x)| Self::bears(asms, x))
                    .map(|(i, _)| i)
                    .collect();
                let [b] = bearing.as_slice() else {
                    if bearing.len() > 1 {
                        self.refused.push(Issue::new("score_music").at("\\score"));
                    }
                    return;
                };
                let b = *b;
                let before = self.taken.len();
                // `{ \voiceOne \mel }`: the role acts on the Voice that plays `\mel`, so it
                // can start the assembly. Only across placed commands and comments, which
                // touch nothing a voice role sets.
                let mut roles = HashSet::new();
                if matches!(&g.items[b], Item::Ref(r) if asms.contains(&r.name) && !self.own_role.contains(&r.name))
                {
                    for (i, x) in g.items[..b].iter().enumerate().rev() {
                        if voice_role(x) {
                            roles.insert(i);
                        } else if slot(x).is_none() && !matches!(x, Item::Comment(_)) {
                            break;
                        }
                    }
                }
                let target = match &g.items[b] {
                    Item::Ref(r) => r.name.clone(),
                    _ => String::new(),
                };
                let moved = !roles.is_empty();
                let mut keep = Vec::with_capacity(g.items.len());
                for (i, mut x) in g.items.drain(..).enumerate() {
                    if roles.contains(&i) {
                        self.roles.push((target.clone(), x));
                        continue;
                    }
                    if i != b {
                        let mut found = Vec::new();
                        let empty = Self::take(&mut x, &mut found);
                        self.taken
                            .extend(found.into_iter().map(|item| ScoreCommand {
                                item,
                                staff,
                                post: i > b,
                            }));
                        if empty {
                            continue;
                        }
                    }
                    keep.push(x);
                }
                g.items = keep;
                for x in g.items.iter_mut() {
                    if Self::bears(asms, x) {
                        self.staff(x, staff, voice, asms);
                    }
                }
                if (self.taken.len() > before || moved) && g.items.len() == 1 {
                    *it = g.items.pop().expect("one item");
                }
            }
            Item::Sim(g) => {
                let before = self.taken.len();
                let mut keep = Vec::with_capacity(g.items.len());
                for mut x in g.items.drain(..) {
                    if Self::bears(asms, &x) {
                        self.staff(&mut x, staff, voice, asms);
                    } else {
                        let mut found = Vec::new();
                        let empty = Self::take(&mut x, &mut found);
                        self.taken
                            .extend(found.into_iter().map(|item| ScoreCommand {
                                item,
                                staff,
                                post: false,
                            }));
                        if empty {
                            continue;
                        }
                    }
                    keep.push(x);
                }
                g.items = keep;
                // `<< \global \mel >>` becomes `\mel`; `<< \new Voice = "mel" \mel >>` stays.
                if self.taken.len() > before
                    && g.items.len() == 1
                    && !matches!(g.items[0], Item::Context(_))
                {
                    *it = g.items.pop().expect("one item");
                }
            }
            _ => {}
        }
    }
}

/// The items of a repeat body or ending.
fn body_items(it: &Item) -> &[Item] {
    match it {
        Item::Seq(g) => &g.items,
        other => std::slice::from_ref(other),
    }
}

/// What [`canonical_repeats`] changed in an assembly.
#[derive(Default)]
struct RepeatForm {
    /// `\alternative` blocks taken out of a repeat body.
    lifted: usize,
    /// Endings that lost their `\volta` numbers.
    numbered: usize,
    /// Comments between endings moved into the ending after them.
    comments: usize,
}

/// Puts every repeat of an assembly in the spelling strict notation has, `\repeat volta n { … }
/// \alternative { { … } { … } }`, which LilyPond reads the same as its other two:
/// - LilyPond 2.24's `\alternative` inside the repeat body, as its last music: it goes after
///   the body (comments after it inside the body follow the repeat);
/// - endings numbered `\volta 1 { … } \volta 2 { … }`: the numbers go when they are the ones
///   LilyPond gives unnumbered endings (the first ending takes the passes the others leave);
/// - a comment between endings goes into the ending after it (after the last one: after the
///   repeat), where the strict check and the engraver do not take it for an ending.
///
/// Refused: `repeat.alternative` (an `\alternative` in a body with music after it, a repeat
/// with two of them, or a list that holds more than endings and comments), `repeat.volta`
/// (other numbers, numbers on only some endings, or `\volta` that says when an ending plays).
fn canonical_repeats(items: &mut Vec<Item>, form: &mut RepeatForm) -> Result<(), &'static str> {
    let mut out = Vec::with_capacity(items.len());
    for mut x in items.drain(..) {
        let mut after = Vec::new();
        match &mut x {
            Item::Seq(g) => canonical_repeats(&mut g.items, form)?,
            Item::Repeat(r) => {
                if let Item::Seq(body) = &mut *r.music {
                    let nested = body
                        .items
                        .iter()
                        .position(|y| matches!(y, Item::Command(c) if c.name == "alternative"));
                    if let Some(i) = nested {
                        let rest_ok = body.items[i + 2..]
                            .iter()
                            .all(|y| matches!(y, Item::Comment(_) | Item::Barcheck(_)));
                        if r.alternatives.is_some()
                            || !matches!(body.items.get(i + 1), Some(Item::Seq(_)))
                            || !rest_ok
                        {
                            return Err("repeat.alternative");
                        }
                        let tail: Vec<Item> = body.items.drain(i..).collect();
                        let mut tail = tail.into_iter();
                        tail.next();
                        let Some(Item::Seq(alts)) = tail.next() else {
                            unreachable!("checked above");
                        };
                        after.extend(tail.filter(|y| matches!(y, Item::Comment(_))));
                        r.alternatives = Some(alts.items);
                        form.lifted += 1;
                    }
                    canonical_repeats(&mut body.items, form)?;
                }
                if let Some(alts) = &mut r.alternatives {
                    if plain_endings(alts, r.count)? {
                        form.numbered += 1;
                    }
                    let (moved, trailing) = comments_into_endings(alts);
                    form.comments += moved;
                    // Before the body's own trailing comments, which stood after the endings.
                    after.splice(0..0, trailing);
                    for a in alts.iter_mut() {
                        if let Item::Seq(g) = a {
                            canonical_repeats(&mut g.items, form)?;
                        }
                    }
                }
            }
            _ => {}
        }
        out.push(x);
        out.extend(after);
    }
    *items = out;
    Ok(())
}

/// Moves each comment of an `\alternative` list into the ending after it; returns how many
/// moved and the comments after the last ending.
fn comments_into_endings(alts: &mut Vec<Item>) -> (usize, Vec<Item>) {
    let mut out = Vec::with_capacity(alts.len());
    let mut pending: Vec<Item> = Vec::new();
    let mut moved = 0;
    for a in alts.drain(..) {
        match a {
            Item::Comment(_) => pending.push(a),
            Item::Seq(mut g) if !pending.is_empty() => {
                moved += pending.len();
                pending.append(&mut g.items);
                g.items = std::mem::take(&mut pending);
                out.push(Item::Seq(g));
            }
            other if !pending.is_empty() => {
                moved += pending.len();
                pending.push(other);
                out.push(Item::Seq(Group {
                    items: std::mem::take(&mut pending),
                }));
            }
            other => out.push(other),
        }
    }
    *alts = out;
    let trailing = pending;
    (moved + trailing.len(), trailing)
}

/// The pass numbers of a `\volta` item (`\volta 1`, `\volta 1,2` with the `,2` read as a
/// separate item), or `None` for anything else such as `\volta #'()`.
fn volta_numbers(lily: &str) -> Option<Vec<i64>> {
    let args = lily.strip_prefix("\\volta")?;
    let nums: Option<Vec<i64>> = args
        .split([',', ' '])
        .filter(|t| !t.trim().is_empty())
        .map(|t| t.trim().parse().ok())
        .collect();
    nums.filter(|n| !n.is_empty())
}

/// Takes the `\volta` numbers off a repeat's endings when they are LilyPond's defaults: with
/// `count` passes and `k` endings, the first ending plays passes `1..=count-k+1`, each other
/// ending the next pass. `true` when numbers went. Comments between endings stay.
fn plain_endings(alts: &mut Vec<Item>, count: Option<i64>) -> Result<bool, &'static str> {
    let mut endings: Vec<(Option<Vec<i64>>, Item)> = Vec::new();
    let mut comments: Vec<(usize, Item)> = Vec::new();
    let mut i = 0;
    while i < alts.len() {
        match &alts[i] {
            Item::Comment(_) => comments.push((endings.len(), alts[i].clone())),
            Item::Barcheck(_) => return Err("repeat.alternative"),
            Item::Verbatim(v) if v.kind == "command:volta" => {
                let mut text = v.lily.clone();
                while let Some(Item::Verbatim(w)) = alts.get(i + 1) {
                    if w.kind == "other" && w.lily.starts_with(',') {
                        text.push_str(&w.lily);
                        i += 1;
                    } else {
                        break;
                    }
                }
                let nums = volta_numbers(&text).ok_or("repeat.volta")?;
                match alts.get(i + 1) {
                    Some(m)
                        if !matches!(
                            m,
                            Item::Comment(_) | Item::Barcheck(_) | Item::Verbatim(_)
                        ) =>
                    {
                        endings.push((Some(nums), m.clone()));
                        i += 1;
                    }
                    _ => return Err("repeat.volta"),
                }
            }
            Item::Verbatim(v) if v.kind == "other" && v.lily.starts_with(',') => {
                return Err("repeat.volta")
            }
            m => endings.push((None, m.clone())),
        }
        i += 1;
    }
    let numbered = endings.iter().filter(|(n, _)| n.is_some()).count();
    if numbered == 0 {
        return Ok(false);
    }
    let n = count.unwrap_or(0);
    let k = i64::try_from(endings.len()).unwrap_or(i64::MAX);
    if numbered != endings.len() || k > n {
        return Err("repeat.volta");
    }
    let first = n - k + 1;
    for (j, (nums, _)) in endings.iter().enumerate() {
        let j = i64::try_from(j).unwrap_or(i64::MAX);
        let want: Vec<i64> = if j == 0 {
            (1..=first).collect()
        } else {
            vec![first + j]
        };
        if nums.as_deref() != Some(want.as_slice()) {
            return Err("repeat.volta");
        }
    }
    let mut out = Vec::with_capacity(alts.len());
    let mut comments = comments.into_iter().peekable();
    for (j, (_, m)) in endings.into_iter().enumerate() {
        while let Some((_, c)) = comments.next_if(|(at, _)| *at <= j) {
            out.push(c);
        }
        out.push(m);
    }
    out.extend(comments.map(|(_, c)| c));
    *alts = out;
    Ok(true)
}

/// The placed commands of an assembly, by position. A command at the end of a repeat body or
/// ending is refused: it has no place between bar references.
fn collect(
    items: &[Item],
    p: &mut usize,
    pending: &mut Vec<Item>,
    out: &mut Vec<(usize, Item)>,
) -> Result<(), &'static str> {
    for x in items {
        match x {
            Item::BarRef(_) => {
                out.extend(pending.drain(..).map(|c| (*p, c)));
                *p += 1;
            }
            Item::Seq(g) => collect(&g.items, p, pending, out)?,
            Item::Repeat(r) => {
                out.extend(pending.drain(..).map(|c| (*p, c)));
                for b in std::iter::once(&*r.music).chain(r.alternatives.iter().flatten()) {
                    let mut inner = Vec::new();
                    collect(body_items(b), p, &mut inner, out)?;
                    if !inner.is_empty() {
                        return Err("repeat.bounds");
                    }
                }
            }
            x if slot(x).is_some() => pending.push(x.clone()),
            _ => {}
        }
    }
    Ok(())
}

/// The assembly's items rebuilt: placed commands left out, `emit(p)` before the first item
/// at bar line `p`, `|` after every reference.
fn rebuild(items: &[Item], p: &mut usize, emit: &mut dyn FnMut(usize) -> Vec<Item>) -> Vec<Item> {
    let mut out = Vec::with_capacity(items.len() * 2);
    for x in items {
        match x {
            Item::BarRef(_) => {
                out.extend(emit(*p));
                out.push(x.clone());
                out.push(Item::Barcheck(Bare {}));
                *p += 1;
            }
            Item::Barcheck(_) => {}
            Item::Seq(g) => out.extend(rebuild(&g.items, p, emit)),
            Item::Repeat(r) => {
                out.extend(emit(*p));
                let music = Item::Seq(Group {
                    items: rebuild(body_items(&r.music), p, emit),
                });
                // One `{ }` per ending; comments between the endings stay as they are.
                let alternatives = r.alternatives.as_ref().map(|alts| {
                    alts.iter()
                        .map(|a| match a {
                            Item::Comment(_) => a.clone(),
                            _ => Item::Seq(Group {
                                items: rebuild(body_items(a), p, emit),
                            }),
                        })
                        .collect()
                });
                out.push(Item::Repeat(Repeat {
                    kind: r.kind.clone(),
                    count: r.count,
                    music: Box::new(music),
                    alternatives,
                }));
            }
            x if slot(x).is_some() => {}
            other => out.push(other.clone()),
        }
    }
    out
}

/// Puts `item` at `key`; a different item already there is the refusal `code`.
fn put<K: Ord>(
    map: &mut BTreeMap<K, Item>,
    key: K,
    item: Item,
    code: &'static str,
    at: &str,
) -> Result<(), Issue> {
    match map.get(&key) {
        Some(old) if *old != item => Err(Issue::new(code).at(at)),
        Some(_) => Ok(()),
        None => {
            map.insert(key, item);
            Ok(())
        }
    }
}

fn default_clef() -> Item {
    Item::Clef(Clef {
        value: "treble".to_string(),
    })
}

fn default_key() -> Item {
    Item::Key(Key {
        tonic: Pitch {
            step: Step::C,
            alter: Alter::from_halves(0).expect("0 is in range"),
            octave: None,
        },
        mode: "major".to_string(),
    })
}

fn default_time() -> Item {
    Item::Time(Time {
        value: "4/4".to_string(),
    })
}

/// The placed commands of every position, as the assemblies get them.
#[derive(Default)]
struct Plan {
    /// Score-wide: `\bar \time \partial \tempo` and marks, by (position, slot).
    global: BTreeMap<(usize, Slot), Item>,
    /// The clef each staff starts with.
    head_clef: BTreeMap<usize, Item>,
    /// Later clefs, by (stream, position).
    clefs: BTreeMap<(usize, usize), Item>,
    /// Key changes by staff and position.
    keys: Vec<BTreeMap<usize, Item>>,
    /// The key changes every key-holding assembly gets (the default at 0 added).
    common_keys: BTreeMap<usize, Item>,
    /// Staves that hold no key (drums, and timpani without one).
    keyless: Vec<bool>,
    /// No staff states a key at the start: the head key is LilyPond's default.
    key_default: bool,
    /// Where each command was written: (stream, position, slot); a staff block's for every
    /// stream of its staff.
    written: HashSet<(usize, usize, Slot)>,
}

impl Plan {
    fn place(
        &mut self,
        shown: &Shown,
        stream: Option<usize>,
        staff: usize,
        p: usize,
        item: Item,
    ) -> Result<(), Issue> {
        let s = slot(&item).expect("only placed commands");
        let at = stream.map_or("\\score", |k| shown.streams[k].asm.as_str());
        match stream {
            Some(k) => {
                self.written.insert((k, p, s));
            }
            None => {
                for (k, st) in shown.streams.iter().enumerate() {
                    if st.staff == staff {
                        self.written.insert((k, p, s));
                    }
                }
            }
        }
        match s {
            Slot::Clef if p == 0 => put(&mut self.head_clef, staff, item, differs(s), at),
            Slot::Clef => match stream {
                Some(k) => put(&mut self.clefs, (k, p), item, differs(s), at),
                // After the assembly in a staff block: every stream of that staff.
                None => {
                    for (k, st) in shown.streams.iter().enumerate() {
                        if st.staff == staff {
                            put(&mut self.clefs, (k, p), item.clone(), differs(s), at)?;
                        }
                    }
                    Ok(())
                }
            },
            Slot::Key => put(&mut self.keys[staff], p, item, differs(s), at),
            // `\mark \default` and `\sectionLabel` at one bar line: one or the other, wherever
            // they are written.
            Slot::Mark => match self.global.get(&(p, s)) {
                Some(old) if name(old) != name(&item) => {
                    Err(Issue::new(differs(s)).what("mark:one").at(at))
                }
                _ => put(&mut self.global, (p, s), item, differs(s), at),
            },
            _ => put(&mut self.global, (p, s), item, differs(s), at),
        }
    }

    /// The commands stream `k` gets at bar line `p`, and which of them are defaults.
    fn emit(&self, shown: &Shown, k: usize, p: usize) -> Vec<(Item, bool)> {
        let st = &shown.streams[k];
        let staff = &shown.staves[st.staff];
        let mut out = Vec::new();
        let global = |s: Slot| self.global.get(&(p, s)).cloned();
        if let Some(b) = global(Slot::Bar) {
            out.push((b, false));
        }
        if p == 0 {
            if !st.pedal {
                match self.head_clef.get(&st.staff) {
                    Some(c) => out.push((c.clone(), false)),
                    None if !staff.drum => out.push((default_clef(), true)),
                    None => {}
                }
            }
        } else if let Some(c) = self.clefs.get(&(k, p)) {
            out.push((c.clone(), false));
        }
        if !st.pedal && !self.keyless[st.staff] {
            if let Some(key) = self.common_keys.get(&p) {
                out.push((key.clone(), p == 0 && self.key_default));
            }
        }
        match global(Slot::Time) {
            Some(t) => out.push((t, false)),
            None if p == 0 => out.push((default_time(), true)),
            None => {}
        }
        if k == 0 {
            for s in [Slot::Tempo, Slot::Mark] {
                if let Some(x) = global(s) {
                    out.push((x, false));
                }
            }
        }
        if let Some(x) = global(Slot::Partial) {
            out.push((x, false));
        }
        out
    }
}

/// What `take_from_bar` takes out of a bar.
#[derive(Default)]
struct Taken {
    /// Placed commands at its start: they stand at the bar line before it.
    head: Vec<Item>,
    /// A `\bar` at its end: it stands at the bar line after it.
    tail: Option<Item>,
    /// `|` at its start or end, left out: the `|` after the reference checks that bar line.
    checks: usize,
}

/// Takes the placed commands at the start of a bar, a `\bar` at its end and `|` at either
/// end out of it. A bar that holds nothing else is left alone.
fn take_from_bar(b: &mut Bar) -> Taken {
    let mut out = Taken::default();
    let Bar::Structured(b) = b else {
        return out;
    };
    let edge = |x: &Item| slot(x).is_some() || matches!(x, Item::Barcheck(_));
    let content = |x: &Item| !matches!(x, Item::Comment(_)) && !edge(x);
    if !b.items.iter().any(content) {
        return out;
    }
    let lead = b.items.iter().position(content).expect("checked above");
    let mut keep = Vec::with_capacity(b.items.len());
    for (i, x) in b.items.drain(..).enumerate() {
        match x {
            Item::Barcheck(_) if i < lead => out.checks += 1,
            x if i < lead && slot(&x).is_some() => out.head.push(x),
            x => keep.push(x),
        }
    }
    // From the end: `|` and one `\bar`, in either order.
    while let Some(i) = keep.iter().rposition(|x| !matches!(x, Item::Comment(_))) {
        match keep[i] {
            Item::Barcheck(_) => {
                keep.remove(i);
                out.checks += 1;
            }
            Item::Barline(_) if out.tail.is_none() => out.tail = Some(keep.remove(i)),
            _ => break,
        }
    }
    b.items = keep;
    out
}

/// The strict name of a clef written under one of LilyPond's other names (the names of
/// `strict::CLEF_SPELLINGS`); the printer quotes a name with an octave mark.
fn clef_spelling(value: &str) -> Option<&'static str> {
    Some(match value.trim_matches('"') {
        "violin" | "G" | "G2" => "treble",
        "F" => "bass",
        "C" => "alto",
        "G_8" => "treble_8",
        "F_8" => "bass_8",
        _ => return None,
    })
}

/// Every clef under another name gets its strict one (`ly.spelling`, by bar, detail `\clef`).
fn clef_spellings(doc: &mut Doc<'_>) {
    let mut bars: Vec<Option<String>> = Vec::new();
    visit::all_lists(&mut doc.score, &mut |place, items| {
        for it in items.iter_mut() {
            if let Item::Clef(c) = it {
                if let Some(name) = clef_spelling(&c.value) {
                    c.value = name.to_string();
                    bars.push(place.bar().map(str::to_string));
                }
            }
        }
    });
    for bar in bars {
        doc.report
            .add("ly.spelling", bar.as_deref(), Some("\\clef"));
    }
}

/// See the module documentation.
pub fn apply(doc: &mut Doc<'_>) -> Result<(), LyError> {
    clef_spellings(doc);
    let names = shown_assemblies(&doc.score);
    if names.is_empty() {
        return Ok(());
    }
    let asms: HashSet<String> = names.iter().cloned().collect();
    no_pitch_function(doc, &names)?;

    // Repeats in the one spelling, before anything counts bar lines in them.
    for name in &names {
        let Some(a) = assign_mut(&mut doc.score, name) else {
            continue;
        };
        let Item::Seq(g) = &mut a.value else {
            continue;
        };
        let mut form = RepeatForm::default();
        if let Err(code) = canonical_repeats(&mut g.items, &mut form) {
            return Err(at_var(doc, code, name).into());
        }
        for _ in 0..form.lifted {
            doc.report.add("ly.alternative_lifted", None, Some(name));
        }
        for _ in 0..form.numbered {
            doc.report.add("ly.volta_removed", None, Some(name));
        }
        if form.comments > 0 {
            doc.report.add("ly.heads_ordered", None, Some(name));
        }
    }

    // The streams, their staves and the commands of the staff blocks.
    let mut shown = Shown {
        own_role: names
            .iter()
            .filter(|n| assign(&doc.score, n).is_some_and(|a| has_head_role(&a.value)))
            .cloned()
            .collect(),
        ..Shown::default()
    };
    let Some(block) = score_block_mut(&mut doc.score) else {
        return Ok(());
    };
    for music in score_music_mut(block) {
        shown.group(music, &asms);
    }
    if !shown.refused.is_empty() {
        return Err(std::mem::take(&mut shown.refused).into());
    }
    if shown.streams.is_empty() {
        return Ok(());
    }

    // Positions: every assembly has the same number of bar references.
    let refs: Vec<Vec<ariolos_score::model::BarRef>> = shown
        .streams
        .iter()
        .map(|s| bar_refs(&assign(&doc.score, &s.asm).expect("shown").value))
        .collect();
    let n = refs[0].len();
    if let Some(k) = refs.iter().position(|r| r.len() != n) {
        return Err(at_var(doc, "asm.coverage", &shown.streams[k].asm).into());
    }
    let labels: Vec<String> = refs[0].iter().map(|r| r.label.clone()).collect();
    let bar_at = |p: usize| labels.get(p.min(n.saturating_sub(1))).cloned();

    let mut plan = Plan {
        keys: vec![BTreeMap::new(); shown.staves.len()],
        ..Plan::default()
    };
    let refuse = |i: Issue| -> LyError { i.into() };

    // From the staff blocks.
    for c in std::mem::take(&mut shown.taken) {
        let p = if c.post { n } else { 0 };
        doc.report
            .add("ly.heads_moved", bar_at(p).as_deref(), Some(name(&c.item)));
        plan.place(&shown, None, c.staff, p, c.item)
            .map_err(refuse)?;
    }
    // From the assemblies, keeping what each held.
    let mut held: Vec<Vec<(usize, Item)>> = Vec::with_capacity(shown.streams.len());
    for (k, s) in shown.streams.iter().enumerate() {
        let a = assign(&doc.score, &s.asm).expect("shown");
        let Item::Seq(g) = &a.value else {
            return Err(at_var(doc, "asm.shape", &s.asm).into());
        };
        let mut p = 0;
        let mut pending = Vec::new();
        let mut found = Vec::new();
        collect(&g.items, &mut p, &mut pending, &mut found)
            .map_err(|code| at_var(doc, code, &s.asm))?;
        found.extend(pending.into_iter().map(|c| (n, c)));
        for (p, item) in &found {
            plan.place(&shown, Some(k), s.staff, *p, item.clone())
                .map_err(refuse)?;
        }
        held.push(found);
    }
    // From the bars.
    let mut index: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for (i, m) in doc.score.measures.iter().enumerate() {
        index.entry(m.label.clone()).or_insert(i);
    }
    for (k, s) in shown.streams.iter().enumerate() {
        for (p, r) in refs[k].iter().enumerate() {
            let Some(m) = index.get(&r.label).map(|&i| &mut doc.score.measures[i]) else {
                continue;
            };
            let Some(b) = m.bars.get_mut(&r.stream) else {
                continue;
            };
            let Taken { head, tail, checks } = take_from_bar(b);
            for _ in 0..checks {
                doc.report.add(
                    "ly.bar_barchecks",
                    Some(&r.label),
                    Some(&format!("{}.{}", r.stream, r.label)),
                );
            }
            for item in head {
                doc.report
                    .add("ly.heads_moved", Some(&r.label), Some(name(&item)));
                plan.place(&shown, Some(k), s.staff, p, item)
                    .map_err(refuse)?;
            }
            if let Some(item) = tail {
                doc.report
                    .add("ly.heads_moved", Some(&r.label), Some(name(&item)));
                plan.place(&shown, Some(k), s.staff, p + 1, item)
                    .map_err(refuse)?;
            }
        }
    }

    // Keys: the same changes on every pitched staff.
    plan.keyless = shown
        .staves
        .iter()
        .zip(&plan.keys)
        .map(|(st, keys)| st.drum || (st.timpani && keys.is_empty()))
        .collect();
    let normal = |keys: &BTreeMap<usize, Item>| {
        let mut m = keys.clone();
        m.entry(0).or_insert_with(default_key);
        m
    };
    let holders: Vec<usize> = (0..shown.staves.len())
        .filter(|&i| !plan.keyless[i] && shown.streams.iter().any(|s| s.staff == i && !s.pedal))
        .collect();
    if let Some(&first) = holders.first() {
        let common = normal(&plan.keys[first]);
        for &i in &holders {
            if normal(&plan.keys[i]) != common {
                let asm = shown
                    .streams
                    .iter()
                    .find(|s| s.staff == i)
                    .map_or("\\score", |s| s.asm.as_str());
                return Err(at_var(doc, "key.differs", asm).into());
            }
        }
        plan.common_keys = common;
        plan.key_default = plan.keys.iter().all(|m| !m.contains_key(&0));
    }

    // A command written where grace notes start a bar acts at their time, one written in
    // another stream at the main moment after them: a copy in a stream that did not write it
    // would act at the other time (LilyPond would draw and play it twice, or before the grace
    // notes; a `\key` or `\clef` copied to a voice of the same staff would also change how
    // its grace notes read). Strict notation has no place after a bar's grace notes. LilyPond's
    // defaults hold from the score's first moment: written at a bar line where only some
    // streams start with grace notes (or not all with the same grace time), they would act at
    // two times.
    let mut by_label: std::collections::HashMap<&str, &ariolos_score::model::Measure> =
        std::collections::HashMap::new();
    for m in &doc.score.measures {
        by_label.entry(m.label.as_str()).or_insert(m);
    }
    let lead: Vec<Vec<Option<Option<ariolos_musicxml::q::Q>>>> = refs
        .iter()
        .map(|rs| {
            rs.iter()
                .map(|r| {
                    let items = by_label
                        .get(r.label.as_str())
                        .and_then(|m| m.bars.get(&r.stream))
                        .and_then(|b| match b {
                            Bar::Structured(b) => Some(&b.items),
                            Bar::TextOnly(_) => None,
                        })?;
                    crate::transforms::tree::starts_with_grace(items)
                        .then(|| crate::transforms::tree::lead_grace_len(items))
                })
                .collect()
        })
        .collect();
    let grace = |j: usize, p: usize| lead[j].get(p).is_some_and(Option::is_some);
    let streams = shown.streams.len();
    for (k, s) in shown.streams.iter().enumerate() {
        for p in 0..lead[k].len() {
            for (item, default) in plan.emit(&shown, k, p) {
                let Some(sl) = slot(&item) else {
                    continue;
                };
                let refused = if default {
                    let first = lead[0].get(p).cloned().flatten();
                    let alike = first.flatten().is_some()
                        && (0..streams).all(|j| lead[j].get(p).cloned().flatten() == first);
                    (0..streams).any(|j| grace(j, p)) && !alike
                } else if plan.written.contains(&(k, p, sl)) {
                    false
                } else {
                    grace(k, p)
                        || (0..streams).any(|j| plan.written.contains(&(j, p, sl)) && grace(j, p))
                };
                if refused {
                    // At the bar whose bar line it is, else (after the last) the assembly.
                    return Err(match refs[k].get(p) {
                        Some(r) => {
                            Issue::new("bar.placement").at(&format!("{}.{}", r.stream, r.label))
                        }
                        None => at_var(doc, "bar.placement", &s.asm),
                    }
                    .into());
                }
            }
        }
    }

    // The assemblies, rebuilt.
    for (k, s) in shown.streams.iter().enumerate() {
        let mut gained: Vec<(usize, Item, bool)> = Vec::new();
        let mut emitted: HashSet<usize> = HashSet::new();
        let mut emit = |p: usize| -> Vec<Item> {
            if !emitted.insert(p) {
                return Vec::new();
            }
            plan.emit(&shown, k, p)
                .into_iter()
                .map(|(item, default)| {
                    gained.push((p, item.clone(), default));
                    item
                })
                .collect()
        };
        let a = assign(&doc.score, &s.asm).expect("shown");
        let Item::Seq(g) = &a.value else {
            return Err(at_var(doc, "asm.shape", &s.asm).into());
        };
        let mut p = 0;
        let mut items = rebuild(&g.items, &mut p, &mut emit);
        items.extend(emit(n));
        let before_checks = count_barchecks(&g.items);
        let original = g.items.clone();

        // Report: what the assembly gained and lost.
        let mut kept = held[k].clone();
        let mut changed = false;
        // Voice roles from the `\score` music start the assembly (after its first comments).
        let roles: Vec<Item> = shown
            .roles
            .iter()
            .filter(|(asm, _)| *asm == s.asm)
            .map(|(_, role)| role.clone())
            .collect();
        if !roles.is_empty() {
            let at = items
                .iter()
                .position(|x| !matches!(x, Item::Comment(_)))
                .unwrap_or(items.len());
            for role in roles.into_iter().rev() {
                if let Item::Command(c) = &role {
                    let detail = format!("\\{}", c.name);
                    doc.report
                        .add("ly.heads_moved", bar_at(0).as_deref(), Some(&detail));
                }
                items.insert(at, role);
            }
            changed = true;
        }
        for (p, item, default) in gained {
            if let Some(i) = kept.iter().position(|(q, x)| *q == p && *x == item) {
                kept.swap_remove(i);
                continue;
            }
            changed = true;
            let code = if default {
                "ly.heads_default"
            } else {
                "ly.heads_added"
            };
            doc.report
                .add(code, bar_at(p).as_deref(), Some(name(&item)));
        }
        for (p, item) in kept {
            changed = true;
            doc.report
                .add("ly.heads_moved", bar_at(p).as_deref(), Some(name(&item)));
        }
        let checks = count_barchecks(&items);
        for _ in before_checks..checks {
            changed = true;
            doc.report.add("ly.barchecks", None, Some(&s.asm));
        }
        if !changed && items != original {
            doc.report.add("ly.heads_ordered", None, Some(&s.asm));
        }
        let a = assign_mut(&mut doc.score, &s.asm).expect("shown");
        a.value = Item::Seq(Group { items });
    }
    Ok(())
}

/// Refuses a `\transpose` (a pitch function the transform `pitch` left) in the `\score` music
/// or a shown assembly: moving a `\key` into or out of its music, or taking its `{ }` apart,
/// would change pitches.
fn no_pitch_function(doc: &Doc<'_>, names: &[String]) -> Result<(), LyError> {
    let pitch_function = |it: &Item| {
        let mut found = false;
        walk(it, &mut |x| {
            found |= matches!(x, Item::Verbatim(v) if v.kind == "pitch_function");
        });
        found
    };
    for name in names {
        if assign(&doc.score, name).is_some_and(|a| pitch_function(&a.value)) {
            return Err(at_var(doc, "pitch_function", name).into());
        }
    }
    let in_score = crate::transforms::tree::score_block(&doc.score)
        .is_some_and(|b| crate::transforms::tree::score_music(b).any(pitch_function));
    if in_score {
        return Err(Issue::new("pitch_function").at("\\score").into());
    }
    Ok(())
}

fn count_barchecks(items: &[Item]) -> usize {
    let mut n = 0;
    for x in items {
        walk(x, &mut |y| n += usize::from(matches!(y, Item::Barcheck(_))));
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Options;

    /// The structure stage of `src` printed, or the first refusal's code.
    fn heads(src: &str) -> Result<String, String> {
        let mut doc = crate::read::read(src, &Options::default()).map_err(|e| e.to_string())?;
        for (name, transform) in crate::transforms::ORDER {
            if let Err(LyError::Refused(v)) = transform(&mut doc) {
                return Err(v[0].code.clone());
            }
            if *name == "heads" {
                break;
            }
        }
        Ok(ariolos_score::print_score(&doc.score).expect("prints"))
    }

    #[test]
    fn clefs_under_other_names_get_their_strict_name() {
        use crate::strict::{CLEF_SPELLINGS, ENGRAVED_CLEFS};
        // Exactly the other spellings the front reads, each to a clef strict notation writes,
        // and the front draws both as the same clef.
        let piece = |clef: &str| {
            format!(
                "\\version \"2.26.0\"\n\\language \"english\"\n\\header {{ tagline = ##f }}\nmel.1 = {{ c'1 }}\n\
                 mel = {{ \\clef {clef} \\key c \\major \\time 4/4 \\mel.1 | }}\n\
                 \\score {{ \\new Staff \\with {{ midiInstrument = \"cello\" }} \\mel \\layout {{}} \\midi {{}} }}\n"
            )
        };
        let clef_of = |clef: &str| {
            let (p, _) = ariolos_engrave::front::build(&piece(clef)).expect("front reads it");
            p.measures[0].staves[0].clef
        };
        for alias in CLEF_SPELLINGS {
            let strict =
                clef_spelling(alias).unwrap_or_else(|| panic!("no strict name for {alias}"));
            assert!(ENGRAVED_CLEFS.contains(&strict), "{alias}");
            let quoted = |n: &str| format!("\"{n}\"");
            assert_eq!(clef_of(&quoted(alias)), clef_of(&quoted(strict)), "{alias}");
            let out = heads(&piece(&quoted(alias))).unwrap();
            let written = if strict.contains('_') {
                quoted(strict)
            } else {
                strict.to_string()
            };
            assert!(
                out.contains(&format!("\\clef {written} ")),
                "{alias}: {out}"
            );
            // The whole import: the meaning check reads both names the same.
            let imported = crate::import_ly(&piece(&quoted(alias)), &Options::default())
                .unwrap_or_else(|e| panic!("{alias}: {e}"));
            assert!(
                imported.text.contains(&format!("\\clef {written}\n"))
                    || imported.text.contains(&format!("\\clef {written} ")),
                "{alias}"
            );
            assert!(
                imported.report.iter().any(|e| e.code == "ly.spelling"),
                "{alias}"
            );
        }
        for name in ENGRAVED_CLEFS {
            assert_eq!(clef_spelling(name), None, "{name}");
        }
    }

    fn file(defs: &str, staff: &str) -> String {
        format!(
            "\\version \"2.26.0\"\n\\language \"english\"\nmel.1 = {{ c''1 }}\nmel.2 = {{ d''1 }}\n\
             mel.3 = {{ e''1 }}\nmel.4 = {{ f''1 }}\nmel.5 = {{ g''1 }}\n{defs}\n\
             \\score {{ \\new Staff {staff} \\layout {{}} \\midi {{}} }}\n"
        )
    }

    #[test]
    fn a_voice_role_moves_only_where_nothing_it_sets_stands_between() {
        let mel = "mel = { \\mel.1 | }";
        let moved = heads(&file(mel, "{ \\stemUp \\voiceOne \\clef bass \\mel }")).unwrap();
        assert!(moved.contains("mel = { \\voiceOne \\clef bass"), "{moved}");
        assert!(moved.contains("\\new Staff { \\stemUp \\mel }"), "{moved}");
        // a command between the role and the music keeps both where they are
        let kept = heads(&file(mel, "{ \\voiceOne \\stemUp \\mel }")).unwrap();
        assert!(kept.contains("\\voiceOne \\stemUp"), "{kept}");
        assert!(kept.contains("mel = { \\clef treble"), "{kept}");
        // a role of the assembly's own wins: the one before it stays
        let own = "mel = { \\voiceTwo \\mel.1 | }";
        let kept = heads(&file(own, "{ \\voiceOne \\mel }")).unwrap();
        assert!(kept.contains("\\new Staff { \\voiceOne \\mel }"), "{kept}");
        assert!(kept.contains("mel = { \\voiceTwo \\clef treble"), "{kept}");
        // before a Voice the role sets the staff's own voice, not this one
        let kept = heads(&file(mel, "{ \\voiceOne \\new Voice \\mel }")).unwrap();
        assert!(kept.contains("\\voiceOne"), "{kept}");
        assert!(kept.contains("mel = { \\clef treble"), "{kept}");
    }

    fn alternatives(endings: &str, count: u32) -> Result<String, String> {
        let defs = format!(
            "mel = {{ \\repeat volta {count} {{ \\mel.1 | }} \\alternative {{ {endings} }} \\mel.5 | }}"
        );
        heads(&file(&defs, "\\mel"))
    }

    #[test]
    fn volta_numbers_go_only_when_they_are_the_defaults() {
        for (endings, count) in [
            ("\\volta 1 { \\mel.2 | } \\volta 2 { \\mel.3 | }", 2),
            ("\\volta 1,2 { \\mel.2 | } \\volta 3 { \\mel.3 | }", 3),
            (
                "\\volta 1 { \\mel.2 | } \\volta 2 { \\mel.3 | } \\volta 3 { \\mel.4 | }",
                3,
            ),
            ("\\volta 1,2,3 { \\mel.2 | } \\volta 4 { \\mel.3 | }", 4),
        ] {
            let out = alternatives(endings, count).unwrap();
            assert!(!out.contains("\\volta"), "{endings}: {out}");
            assert!(
                out.contains("\\alternative { { \\mel.2 | } { \\mel.3 | }"),
                "{out}"
            );
        }
        for (endings, count) in [
            // other numbers, numbers on one ending only, more endings than passes
            ("\\volta 2 { \\mel.2 | } \\volta 1 { \\mel.3 | }", 2),
            ("\\volta 1 { \\mel.2 | } \\volta 2,3 { \\mel.3 | }", 3),
            ("{ \\mel.2 | } \\volta 2 { \\mel.3 | }", 2),
            (
                "\\volta 1 { \\mel.2 | } \\volta 2 { \\mel.3 | } \\volta 3 { \\mel.4 | }",
                2,
            ),
            // `\volta` saying when an ending plays
            (
                "\\volta 1 \\volta #'() { \\mel.2 | } \\volta 2 { \\mel.3 | }",
                2,
            ),
        ] {
            assert_eq!(
                alternatives(endings, count),
                Err("repeat.volta".to_string()),
                "{endings}"
            );
        }
    }

    #[test]
    fn comments_between_endings_stay_once_in_order() {
        let defs = "mel = {\n  \\repeat volta 2 {\n    \\mel.1 |\n    % a\n    \\alternative {\n      % b\n      { \\mel.2 | }\n      % c\n      { \\mel.3 | }\n      % d\n    }\n    % e\n  }\n  \\mel.4 |\n}";
        let out = heads(&file(defs, "\\mel")).unwrap();
        let comments: Vec<&str> = out
            .lines()
            .map(str::trim)
            .filter(|l| l.starts_with('%'))
            .collect();
        assert_eq!(comments, ["% a", "% b", "% c", "% d", "% e"], "{out}");
        assert!(!out.contains("\\alternative {\n    % "), "{out}");
    }

    #[test]
    fn an_alternative_with_music_after_it_is_refused() {
        let defs = "mel = { \\repeat volta 2 { \\mel.1 | \\alternative { { \\mel.2 | } { \\mel.3 | } } \\mel.4 | } \\mel.5 | }";
        assert_eq!(
            heads(&file(defs, "\\mel")),
            Err("repeat.alternative".to_string())
        );
        let defs = "mel = { \\repeat volta 2 { \\mel.1 | \\alternative { { \\mel.2 | } { \\mel.3 | } } } \\alternative { { \\mel.4 | } } \\mel.5 | }";
        assert_eq!(
            heads(&file(defs, "\\mel")),
            Err("repeat.alternative".to_string())
        );
    }
}
