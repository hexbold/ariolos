//! T7b, ties: a tie is written as LilyPond draws it.
//!
//! LilyPond pairs each tied head with an equal pitch in the next note or chord of its voice
//! and draws nothing for a head without one (checked with LilyPond 2.26: the same pages and
//! MIDI). The strict check refuses such a head (`music.tie`), so:
//! - a chord tie of which only some heads continue (`<b' f''>2~ <c'' f''>4`) becomes ties on
//!   those heads, the tie's direction with them (`<b' f''~>2`; `ly.ties_split`);
//! - a tie no head continues (into a rest, another pitch or the end of the music) goes, and so
//!   does the tie of a chord head that does not continue (`ly.tie_removed`).
//!
//! The next event is read in the bar's own voice: `{ }` groups and tuplets are sequential
//! music of that voice, commands are passed over, each `{ }` voice of a `<< >>` is a voice of its
//! own that ends at the `<< >>`. After a bar's last event comes the first event of the stream's
//! next bar when the assembly references the two bars one after the other; the last bar of an
//! assembly ends the music.
//!
//! Left as they are, for the strict check to judge: a head that continues only respelled
//! (`gs'~ af'`, which our interpretation ties and LilyPond might not), a chord with both a
//! chord tie and ties on its heads, a chord with the same pitch twice, drum notes, and a next
//! event this transform cannot read: a `<< >>`, a spacer, a context or a repeat in the way, a
//! repeat boundary between two bars, a text-only bar, grace notes in the way with a head of a
//! tied head's height (LilyPond ties a head to an equal pitch among the grace notes too, so
//! `c'2~ \grace c'8 d'2` is drawn and played tied into the grace note, while our
//! interpretation passes over it). Grace notes of other pitches are passed over: LilyPond keeps
//! the tie for the next event (`c'2~ \grace d'8 c'2` is tied through). The meaning check compares the resolved
//! ties of both sides, so a tie this transform read wrongly is refused there.
//!
//! Runs after `heads`: the assemblies are then plain lists of bar references, and every bar is
//! used once.

use std::collections::HashMap;

use ariolos_score::model::{Bar, Item, Pitch, Post, Step};

use crate::ir::Doc;
use crate::transforms::tree::{assigns, is_assembly};
use crate::LyError;

/// An entry of a voice's event list.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Slot {
    /// A note or chord with pitches, by its path of item indices in the bar.
    Event(Vec<usize>),
    /// A rest or a whole-bar rest: nothing to tie to.
    Silent,
    /// Grace notes with these heads: LilyPond ties a head into an equal one among them and
    /// keeps a tie of another pitch for the next event.
    Grace(Vec<Pitch>),
    /// Something whose events this transform does not read.
    Barrier,
}

/// What follows a bar's last event in its stream.
#[derive(Debug, Clone, PartialEq, Eq)]
enum After {
    /// The bar with this label.
    Bar(String),
    /// The end of the music.
    End,
    Unknown,
}

/// What a tied event is followed by.
enum Next {
    Heads(Vec<Pitch>),
    /// A rest or the end of the music.
    Nothing,
    Unknown,
}

/// The rewrite of one tied event.
#[derive(Debug)]
enum Fix {
    /// The chord tie goes to these heads.
    Split(Vec<usize>),
    /// The chord tie goes.
    ChordTie,
    /// The ties of these chord heads go.
    HeadTies(Vec<usize>),
    /// The note's tie goes.
    NoteTie,
}

pub fn apply(doc: &mut Doc<'_>) -> Result<(), LyError> {
    let after = following_bars(doc);
    let mut fixes: Vec<(String, String, Vec<usize>, Fix)> = Vec::new();
    for m in &doc.score.measures {
        for (stream, bar) in &m.bars {
            let Bar::Structured(b) = bar else { continue };
            let mut top = Vec::new();
            let mut voices = Vec::new();
            sequence(&b.items, &mut Vec::new(), &mut top, &mut voices);
            let follow = after
                .get(&(stream.clone(), m.label.clone()))
                .cloned()
                .unwrap_or(After::Unknown);
            let lists =
                std::iter::once((top, Some(follow))).chain(voices.into_iter().map(|v| (v, None)));
            for (list, follow) in lists {
                for (k, slot) in list.iter().enumerate() {
                    let Slot::Event(path) = slot else { continue };
                    let Some(item) = item_at(&b.items, path) else {
                        continue;
                    };
                    if !tied(item) {
                        continue;
                    }
                    let heads = pitches(item);
                    let next = next_after(
                        doc,
                        stream,
                        &b.items,
                        &list[k + 1..],
                        follow.as_ref(),
                        &heads,
                    );
                    if let Some(fix) = fix_for(item, &next) {
                        fixes.push((stream.clone(), m.label.clone(), path.clone(), fix));
                    }
                }
            }
        }
    }
    for (stream, label, path, fix) in fixes {
        let Some(m) = crate::transforms::tree::measure_index(&doc.score.measures, &label)
            .map(|k| &mut doc.score.measures[k])
        else {
            continue;
        };
        let Some(Bar::Structured(b)) = m.bars.get_mut(&stream) else {
            continue;
        };
        let Some(item) = item_at_mut(&mut b.items, &path) else {
            continue;
        };
        let code = if matches!(fix, Fix::Split(_)) {
            "ly.ties_split"
        } else {
            "ly.tie_removed"
        };
        rewrite(item, fix);
        doc.report.add(code, Some(&label), Some(&stream));
    }
    Ok(())
}

/// For every bar an assembly references: what follows it (the next reference when nothing but
/// bar checks, comments and commands stands between them).
fn following_bars(doc: &Doc<'_>) -> HashMap<(String, String), After> {
    #[derive(Clone)]
    enum Tok {
        Ref(String, String),
        Boundary,
    }
    fn flat(items: &[Item], out: &mut Vec<Tok>) {
        for it in items {
            match it {
                Item::BarRef(r) => out.push(Tok::Ref(r.stream.clone(), r.label.clone())),
                Item::Seq(g) => flat(&g.items, out),
                Item::Repeat(r) => {
                    out.push(Tok::Boundary);
                    flat(std::slice::from_ref(&*r.music), out);
                    for alt in r.alternatives.iter().flatten() {
                        out.push(Tok::Boundary);
                        flat(std::slice::from_ref(alt), out);
                    }
                    out.push(Tok::Boundary);
                }
                Item::Barcheck(_)
                | Item::Comment(_)
                | Item::Command(_)
                | Item::Clef(_)
                | Item::Key(_)
                | Item::Time(_)
                | Item::Tempo(_)
                | Item::Barline(_)
                | Item::Partial(_)
                | Item::Mark(_)
                | Item::Verbatim(_) => {}
                _ => out.push(Tok::Boundary),
            }
        }
    }
    let mut out: HashMap<(String, String), After> = HashMap::new();
    let mut seen: HashMap<(String, String), usize> = HashMap::new();
    for a in assigns(&doc.score).filter(|a| is_assembly(&a.value)) {
        let mut toks = Vec::new();
        flat(std::slice::from_ref(&a.value), &mut toks);
        for (k, t) in toks.iter().enumerate() {
            let Tok::Ref(stream, label) = t else { continue };
            let follow = match toks.get(k + 1) {
                None => After::End,
                Some(Tok::Ref(s, l)) if s == stream => After::Bar(l.clone()),
                Some(_) => After::Unknown,
            };
            let key = (stream.clone(), label.clone());
            *seen.entry(key.clone()).or_default() += 1;
            out.insert(key, follow);
        }
    }
    // A bar referenced twice has no single successor.
    for (key, n) in seen {
        if n > 1 {
            out.insert(key, After::Unknown);
        }
    }
    out
}

/// The events of `items` in the order one voice reads them (see the module documentation);
/// the `{ }` voices of a `<< >>` go to `voices`, each ending in a barrier.
fn sequence(
    items: &[Item],
    path: &mut Vec<usize>,
    out: &mut Vec<Slot>,
    voices: &mut Vec<Vec<Slot>>,
) {
    for (i, it) in items.iter().enumerate() {
        path.push(i);
        match it {
            Item::Note(n) if n.pitch.is_some() => out.push(Slot::Event(path.clone())),
            Item::Chord(c) if !c.notes.is_empty() && c.notes.iter().all(|n| n.pitch.is_some()) => {
                out.push(Slot::Event(path.clone()));
            }
            Item::Rest(_) | Item::Mrest(_) => out.push(Slot::Silent),
            Item::Seq(g) => sequence(&g.items, path, out, voices),
            Item::Tuplet(t) => sequence(&t.items, path, out, voices),
            Item::Sim(g) => {
                out.push(Slot::Barrier);
                for (k, x) in g.items.iter().enumerate() {
                    if let Item::Seq(v) = x {
                        path.push(k);
                        let mut voice = Vec::new();
                        sequence(&v.items, path, &mut voice, voices);
                        voice.push(Slot::Barrier);
                        voices.push(voice);
                        path.pop();
                    }
                }
            }
            Item::Grace(g) if g.items.iter().any(has_heads) => {
                let mut heads = Vec::new();
                for x in &g.items {
                    crate::transforms::tree::walk(x, &mut |y| heads.extend(pitches(y)));
                }
                out.push(Slot::Grace(heads));
            }
            Item::Grace(_)
            | Item::Comment(_)
            | Item::Barcheck(_)
            | Item::Command(_)
            | Item::Clef(_)
            | Item::Key(_)
            | Item::Time(_)
            | Item::Tempo(_)
            | Item::Barline(_)
            | Item::Partial(_)
            | Item::Mark(_)
            | Item::Ottava(_)
            | Item::Verbatim(_) => {}
            _ => out.push(Slot::Barrier),
        }
        path.pop();
    }
}

/// The event after a tied one in `items` (the bar being read): the first event or rest in
/// `rest`, else (for the bar's own voice, `follow`) the first one of the stream's next bar.
fn next_after(
    doc: &Doc<'_>,
    stream: &str,
    items: &[Item],
    rest: &[Slot],
    follow: Option<&After>,
    tied: &[Pitch],
) -> Next {
    // Grace notes of other pitches are passed over (the tie waits for the next event); one of
    // a tied head's height takes that tie, which this transform does not follow.
    let first = |slots: &[Slot], items: &[Item]| -> Option<Next> {
        for slot in slots {
            return Some(match slot {
                Slot::Event(p) => match item_at(items, p) {
                    Some(it) => Next::Heads(pitches(it)),
                    None => Next::Unknown,
                },
                Slot::Silent => Next::Nothing,
                Slot::Barrier => Next::Unknown,
                Slot::Grace(heads) => {
                    if heads
                        .iter()
                        .any(|g| tied.iter().any(|t| height(g) == height(t)))
                    {
                        Next::Unknown
                    } else {
                        continue;
                    }
                }
            });
        }
        None
    };
    if let Some(next) = first(rest, items) {
        return next;
    }
    match follow {
        Some(After::End) => Next::Nothing,
        Some(After::Bar(label)) => {
            let bar = crate::transforms::tree::bar(&doc.score, stream, label);
            let Some(Bar::Structured(b)) = bar else {
                return Next::Unknown;
            };
            let mut top = Vec::new();
            sequence(&b.items, &mut Vec::new(), &mut top, &mut Vec::new());
            first(&top, &b.items).unwrap_or(Next::Unknown)
        }
        Some(After::Unknown) | None => Next::Unknown,
    }
}

/// Whether `it` holds a note or chord with a pitch.
fn has_heads(it: &Item) -> bool {
    let mut found = false;
    crate::transforms::tree::walk(it, &mut |x| {
        found |= matches!(x, Item::Note(n) if n.pitch.is_some())
            || matches!(x, Item::Chord(c) if c.notes.iter().any(|n| n.pitch.is_some()));
    });
    found
}

fn tied(it: &Item) -> bool {
    match it {
        Item::Note(n) => has_tie(n.post.as_deref()),
        Item::Chord(c) => {
            has_tie(c.post.as_deref()) || c.notes.iter().any(|n| has_tie(n.post.as_deref()))
        }
        _ => false,
    }
}

fn has_tie(posts: Option<&[Post]>) -> bool {
    posts.is_some_and(|p| p.iter().any(|x| matches!(x, Post::Tie { .. })))
}

fn pitches(it: &Item) -> Vec<Pitch> {
    match it {
        Item::Note(n) => n.pitch.iter().copied().collect(),
        Item::Chord(c) => c.notes.iter().filter_map(|n| n.pitch).collect(),
        _ => Vec::new(),
    }
}

/// The step's semitones above C.
fn semitones(s: Step) -> i8 {
    match s {
        Step::C => 0,
        Step::D => 2,
        Step::E => 4,
        Step::F => 5,
        Step::G => 7,
        Step::A => 9,
        Step::B => 11,
    }
}

/// The pitch as written: step, alteration, octave.
fn spelled(p: &Pitch) -> (i8, i8, i8) {
    (semitones(p.step), p.alter.halves(), p.octave.unwrap_or(0))
}

/// The pitch in quarter tones (equal heights tie respelled in our interpretation).
fn height(p: &Pitch) -> i32 {
    let (step, alter, octave) = spelled(p);
    i32::from(octave) * 24 + i32::from(step) * 2 + i32::from(alter)
}

/// Whether a tied head of pitch `p` continues into `next`: `Some(true)` for an equal pitch,
/// `Some(false)` for none, `None` when only a respelled one follows.
fn continues(p: &Pitch, next: &[Pitch]) -> Option<bool> {
    if next.iter().any(|q| spelled(q) == spelled(p)) {
        Some(true)
    } else if next.iter().any(|q| height(q) == height(p)) {
        None
    } else {
        Some(false)
    }
}

/// The rewrite of a tied event, when it needs one and this transform knows it.
fn fix_for(it: &Item, next: &Next) -> Option<Fix> {
    let next: &[Pitch] = match next {
        Next::Heads(h) => h,
        Next::Nothing => &[],
        Next::Unknown => return None,
    };
    match it {
        Item::Note(n) => {
            let p = n.pitch.as_ref()?;
            (!continues(p, next)?).then_some(Fix::NoteTie)
        }
        Item::Chord(c) => {
            let chord_tie = has_tie(c.post.as_deref());
            let heads: Vec<usize> = (0..c.notes.len())
                .filter(|&i| chord_tie || has_tie(c.notes[i].post.as_deref()))
                .collect();
            let head_ties = c.notes.iter().any(|n| has_tie(n.post.as_deref()));
            if chord_tie && head_ties {
                return None;
            }
            let all: Vec<Pitch> = c.notes.iter().filter_map(|n| n.pitch).collect();
            let mut keys: Vec<_> = all.iter().map(spelled).collect();
            keys.sort_unstable();
            keys.dedup();
            if keys.len() != all.len() {
                return None;
            }
            let mut on = Vec::new();
            let mut off = Vec::new();
            for &i in &heads {
                let p = c.notes[i].pitch.as_ref()?;
                if continues(p, next)? {
                    on.push(i);
                } else {
                    off.push(i);
                }
            }
            match (chord_tie, on.is_empty(), off.is_empty()) {
                (_, _, true) => None,
                (true, true, false) => Some(Fix::ChordTie),
                (true, false, false) => Some(Fix::Split(on)),
                (false, _, false) => Some(Fix::HeadTies(off)),
            }
        }
        _ => None,
    }
}

fn take_tie(posts: &mut Option<Vec<Post>>) -> Option<Post> {
    let p = posts.as_mut()?;
    let k = p.iter().position(|x| matches!(x, Post::Tie { .. }))?;
    let tie = p.remove(k);
    if p.is_empty() {
        *posts = None;
    }
    Some(tie)
}

fn rewrite(it: &mut Item, fix: Fix) {
    match (it, fix) {
        (Item::Note(n), Fix::NoteTie) => {
            take_tie(&mut n.post);
        }
        (Item::Chord(c), Fix::ChordTie) => {
            take_tie(&mut c.post);
        }
        (Item::Chord(c), Fix::Split(on)) => {
            if let Some(tie) = take_tie(&mut c.post) {
                for i in on {
                    c.notes[i]
                        .post
                        .get_or_insert_with(Vec::new)
                        .push(tie.clone());
                }
            }
        }
        (Item::Chord(c), Fix::HeadTies(off)) => {
            for i in off {
                take_tie(&mut c.notes[i].post);
            }
        }
        _ => {}
    }
}

/// The item at `path` (indices into the lists of `{ }`, `<< >>` and tuplets).
fn item_at<'a>(items: &'a [Item], path: &[usize]) -> Option<&'a Item> {
    let (first, rest) = path.split_first()?;
    let mut it = items.get(*first)?;
    for &k in rest {
        it = match it {
            Item::Seq(g) | Item::Sim(g) => g.items.get(k)?,
            Item::Tuplet(t) => t.items.get(k)?,
            _ => return None,
        };
    }
    Some(it)
}

fn item_at_mut<'a>(items: &'a mut [Item], path: &[usize]) -> Option<&'a mut Item> {
    let (first, rest) = path.split_first()?;
    let mut it = items.get_mut(*first)?;
    for &k in rest {
        it = match it {
            Item::Seq(g) | Item::Sim(g) => g.items.get_mut(k)?,
            Item::Tuplet(t) => t.items.get_mut(k)?,
            _ => return None,
        };
    }
    Some(it)
}
