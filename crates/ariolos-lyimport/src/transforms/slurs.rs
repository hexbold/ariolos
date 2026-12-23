//! T9b, slurs: the slurs of the bars written as LilyPond pairs them.
//!
//! LilyPond engraves one slur and one phrasing slur per Voice at a time, and at one moment it
//! takes a `)` before a `(`. What it ignores (with a warning) is removed:
//! - a. a `(` while a slur of its kind is open ("already have slur": the next `)` ends the open
//!   one), as in `g'2.( | b'8( d'' g')`, which LilyPond engraves as one slur;
//! - b. a `)` with none open ("cannot end slur");
//! - c. a `(` its voice never ends ("unterminated slur").
//!
//! And d. a `)` written after a `(` of its kind at one note goes before it (`d''4()` becomes
//! `d''4)(`): LilyPond reads them in that order either way, and strict notation opens and
//! closes slurs in order.
//!
//! What LilyPond engraves is read from our interpretation of the model
//! (`ariolos_musicxml::slur_reads`), the reading our MusicXML's slurs follow. A post-event is
//! removed only where it is read once, and it is the only one of its kind and side on its
//! note, chord (with its notes) or rest in a bar; else it stays and the strict check refuses
//! (`music.spanner`). A regular slur in a voice with lyrics holds a melisma, and our lyrics
//! count every `(` while LilyPond's count the engraved slurs: there a. and c. stay, and so does
//! b. in a voice that has either. The analysis runs only when the original's slurs are not
//! as LilyPond engraves them.
//!
//! Report: `ly.slur_removed` and `ly.slur_order` (bars, details `stream.label`). The meaning
//! check compares the slurs of those bars as LilyPond engraves them ([`SlurBar`]).
//! Refusals: none.

use std::collections::{HashMap, HashSet};

use ariolos_musicxml::timeline::{Mark, Side};
use ariolos_musicxml::{SlurDrop, SlurRead};
use ariolos_score::model::{Bar, Item, Post, SlurSide};

use crate::ir::Doc;
use crate::report::SlurBar;
use crate::transforms::visit;
use crate::LyError;

/// A post-event to remove: its node's address, phrasing, and whether it opens.
type Key = (usize, bool, bool);

fn addr<T>(x: &T) -> usize {
    std::ptr::from_ref(x) as usize
}

/// The kind and side of a slur post-event.
fn slur(p: &Post) -> Option<(bool, Side)> {
    let side = |v: &SlurSide| match v {
        SlurSide::Open => Side::Start,
        SlurSide::Close => Side::Stop,
    };
    match p {
        Post::Slur { value, .. } => Some((false, side(value))),
        Post::PhrasingSlur { value, .. } => Some((true, side(value))),
        _ => None,
    }
}

/// Whether our reading of the original has slurs LilyPond does not engrave as written: a mark
/// LilyPond ignores or renumbers (`slur_fixes`), or a start or stop without its other end in
/// its voice (what the strict check refuses as `music.spanner`).
fn original_needs_it(doc: &Doc<'_>) -> bool {
    let Ok(it) = doc.original() else {
        return false;
    };
    it.timeline.voices.iter().filter(|v| !v.null).any(|v| {
        let mut open: Vec<u32> = Vec::new();
        for ev in &v.events {
            if !ev.slur_fixes.is_empty() {
                return true;
            }
            for m in &ev.marks {
                match m {
                    Mark::Slur(Side::Start, n) => open.push(*n),
                    Mark::Slur(Side::Stop, n) => match open.iter().rposition(|o| o == n) {
                        Some(k) => {
                            open.remove(k);
                        }
                        None => return true,
                    },
                    _ => {}
                }
            }
        }
        !open.is_empty()
    })
}

/// The post-events to remove: read exactly once, and dropped by LilyPond (see the module
/// documentation for voices with lyrics).
fn removals(reads: &[SlurRead]) -> HashSet<Key> {
    let mut by_key: HashMap<Key, Vec<&SlurRead>> = HashMap::new();
    for r in reads {
        by_key
            .entry((r.node, r.phrasing, r.side == Side::Start))
            .or_default()
            .push(r);
    }
    // Voices with lyrics where LilyPond drops a regular `(`.
    let held: HashSet<usize> = reads
        .iter()
        .filter(|r| r.lyrics && !r.phrasing)
        .filter(|r| matches!(r.dropped, Some(SlurDrop::Already | SlurDrop::Unterminated)))
        .map(|r| r.voice)
        .collect();
    by_key
        .into_iter()
        .filter_map(|(key, list)| {
            let [r] = list.as_slice() else { return None };
            let dropped = r.dropped?;
            let melisma = r.lyrics && !r.phrasing;
            let keep = melisma && (dropped != SlurDrop::CannotEnd || held.contains(&r.voice));
            (!keep).then_some(key)
        })
        .collect()
}

/// The post lists of a node in a bar: its own, and on a chord its notes' too.
fn post_lists(it: &mut Item) -> Option<(usize, Vec<&mut Option<Vec<Post>>>)> {
    Some(match it {
        Item::Note(n) => (addr(&*n), vec![&mut n.post]),
        Item::Rest(r) => (addr(&*r), vec![&mut r.post]),
        Item::Mrest(s) | Item::Skip(s) => (addr(&*s), vec![&mut s.post]),
        Item::Chord(c) => {
            let at = addr(&*c);
            let mut lists = vec![&mut c.post];
            lists.extend(c.notes.iter_mut().map(|n| &mut n.post));
            (at, lists)
        }
        _ => return None,
    })
}

/// Removes the one post-event of `kind` and `side` from `lists`; `false` (nothing changed)
/// when there is not exactly one.
fn remove_one(lists: &mut [&mut Option<Vec<Post>>], kind: bool, side: Side) -> bool {
    let found: Vec<(usize, usize)> = lists
        .iter()
        .enumerate()
        .flat_map(|(l, list)| {
            list.iter()
                .flatten()
                .enumerate()
                .filter(|(_, p)| slur(p) == Some((kind, side)))
                .map(move |(i, _)| (l, i))
        })
        .collect();
    let [(l, i)] = found.as_slice() else {
        return false;
    };
    if let Some(v) = lists[*l].as_mut() {
        v.remove(*i);
        if v.is_empty() {
            *lists[*l] = None;
        }
    }
    true
}

/// Puts each `)` written after a `(` of its kind in one list before the first such `(`, as
/// LilyPond takes them; `true` when something moved.
fn lily_order(list: &mut [Post]) -> bool {
    let mut moved = false;
    for k in 0..list.len() {
        let Some((kind, Side::Stop)) = slur(&list[k]) else {
            continue;
        };
        if let Some(j) = list[..k]
            .iter()
            .position(|p| slur(p) == Some((kind, Side::Start)))
        {
            list[j..=k].rotate_right(1);
            moved = true;
        }
    }
    moved
}

/// See the module documentation.
pub fn apply(doc: &mut Doc<'_>) -> Result<(), LyError> {
    if !original_needs_it(doc) {
        return Ok(());
    }
    // A model our tools cannot read is left as it is; the checks refuse it.
    let remove = match ariolos_musicxml::slur_reads(&doc.score, doc.names) {
        Ok(reads) => removals(&reads),
        Err(_) => HashSet::new(),
    };
    let mut changes: Vec<(&'static str, String, String)> = Vec::new();
    for m in &mut doc.score.measures {
        for (stream, bar) in m.bars.iter_mut() {
            let Bar::Structured(b) = bar else { continue };
            let mut found: Vec<&'static str> = Vec::new();
            visit::lists(&mut b.items, &mut |items| {
                for it in items.iter_mut() {
                    let Some((at, mut lists)) = post_lists(it) else {
                        continue;
                    };
                    for kind in [false, true] {
                        for side in [Side::Start, Side::Stop] {
                            if remove.contains(&(at, kind, side == Side::Start))
                                && remove_one(&mut lists, kind, side)
                            {
                                found.push("ly.slur_removed");
                            }
                        }
                    }
                    for list in lists.iter_mut().filter_map(|l| l.as_mut()) {
                        if lily_order(list) {
                            found.push("ly.slur_order");
                        }
                    }
                }
            });
            for code in found {
                changes.push((code, stream.clone(), m.label.clone()));
            }
        }
    }
    for (code, stream, label) in changes {
        doc.report
            .add(code, Some(&label), Some(&format!("{stream}.{label}")));
        doc.report.slur_bar(SlurBar { stream, label });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(value: SlurSide) -> Post {
        Post::Slur { value, dir: None }
    }

    #[test]
    fn a_close_goes_before_the_open_of_its_kind() {
        let mut list = vec![
            s(SlurSide::Open),
            Post::Dynamic {
                value: "p".into(),
                dir: None,
            },
            s(SlurSide::Close),
        ];
        assert!(lily_order(&mut list));
        assert_eq!(slur(&list[0]), Some((false, Side::Stop)));
        assert_eq!(slur(&list[1]), Some((false, Side::Start)));
        assert!(!lily_order(&mut list));
        // A phrasing slur's end does not move before a slur's start.
        let mut mixed = vec![
            s(SlurSide::Open),
            Post::PhrasingSlur {
                value: SlurSide::Close,
                dir: None,
            },
        ];
        assert!(!lily_order(&mut mixed));
    }

    #[test]
    fn only_one_post_event_of_its_kind_is_removed() {
        let mut a = Some(vec![s(SlurSide::Open)]);
        let mut b = Some(vec![s(SlurSide::Open)]);
        assert!(!remove_one(&mut [&mut a, &mut b], false, Side::Start));
        assert!(remove_one(&mut [&mut a], false, Side::Start));
        assert_eq!(a, None);
    }
}
