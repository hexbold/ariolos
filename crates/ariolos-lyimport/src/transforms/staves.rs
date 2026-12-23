//! T7c, staves: `\change Staff` written bar by bar.
//!
//! In LilyPond a `\change Staff` holds until the next one, across bar lines. In strict notation
//! every bar starts on the stream's own staff and ends there, so it reads alone. A bar that
//! starts on the other staff gets the change as its first item, one that ends there the change
//! back as its last (`ly.staff_change`); a change after the last note of a bar moves to the bars
//! it acts on, and so does one between the bar references of an assembly. The staves of the
//! part that have no name, or share one, are named after their stream, so the change back can
//! name them.
//!
//! A voice of `<< \\ >>` starts on the staff its group starts on, and a change in it ends with
//! it: LilyPond makes a voice of its own for it. Such changes stay as written.
//!
//! Left for the strict check: a change in a part without two staves, to an unknown name, in a
//! grace group or a tremolo, and a `\clef` or `\ottava` written on the other staff.
//!
//! Runs after `heads`: assemblies are plain lists of bar references, each bar used once.

use std::collections::BTreeMap;

use ariolos_score::model::{Bar, Change, Item, ScoreEntry, Top};

use crate::ir::Doc;
use crate::transforms::tree::{self, assigns, is_assembly, walk};
use crate::LyError;

pub fn apply(doc: &mut Doc<'_>) -> Result<(), LyError> {
    let mut used = false;
    for m in &doc.score.measures {
        for b in m.bars.values() {
            if let Bar::Structured(b) = b {
                used |= b.items.iter().any(holds_change);
            }
        }
    }
    used |= assigns(&doc.score).any(|a| is_assembly(&a.value) && holds_change(&a.value));
    if !used {
        return Ok(());
    }
    let own = own_staves(doc);
    let assemblies: Vec<String> = assigns(&doc.score)
        .filter(|a| is_assembly(&a.value))
        .map(|a| a.name.clone())
        .collect();
    for name in assemblies {
        let Some(own) = own.get(&name) else { continue };
        let mut value = match tree::assign_mut(&mut doc.score, &name) {
            Some(a) => std::mem::replace(&mut a.value, empty()),
            None => continue,
        };
        let mut on = own.clone();
        stream(doc, &mut value, own, &mut on);
        if let Some(a) = tree::assign_mut(&mut doc.score, &name) {
            a.value = value;
        }
    }
    Ok(())
}

fn empty() -> Item {
    Item::Seq(ariolos_score::model::Group { items: Vec::new() })
}

fn change(to: &str) -> Item {
    Item::Change(Change {
        context: "Staff".to_string(),
        to: to.to_string(),
    })
}

fn staff_change(it: &Item) -> Option<&str> {
    match it {
        Item::Change(c) if c.context == "Staff" => Some(&c.to),
        _ => None,
    }
}

fn holds_change(it: &Item) -> bool {
    let mut found = false;
    walk(it, &mut |x| found |= staff_change(x).is_some());
    found
}

/// The name of the staff that shows each assembly in a `PianoStaff` or `GrandStaff`. The staves
/// of a part get names of their own where they have none.
fn own_staves(doc: &mut Doc<'_>) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let known: Vec<String> = assigns(&doc.score)
        .filter(|a| is_assembly(&a.value))
        .map(|a| a.name.clone())
        .collect();
    let mut taken: Vec<String> = Vec::new();
    let mut named: Vec<String> = Vec::new();
    for t in doc.score.head.iter_mut().chain(&mut doc.score.tail) {
        let Top::Score(s) = t else { continue };
        for e in &mut s.items {
            if let ScoreEntry::Item(it) = e {
                walk(it, &mut |x| {
                    if let Item::Context(c) = x {
                        taken.extend(c.name.clone());
                    }
                });
                parts(it, &known, &taken, &mut named, &mut out);
            }
        }
    }
    for n in named {
        doc.report.add("ly.staff_change", None, Some(&n));
    }
    out
}

fn parts(
    it: &mut Item,
    known: &[String],
    taken: &[String],
    named: &mut Vec<String>,
    out: &mut BTreeMap<String, String>,
) {
    match it {
        Item::Seq(g) | Item::Sim(g) => {
            for x in &mut g.items {
                parts(x, known, taken, named, out);
            }
        }
        Item::Context(c) if matches!(c.context.as_str(), "PianoStaff" | "GrandStaff") => {
            staves(&mut c.music, known, taken, named, &mut Vec::new(), out);
        }
        Item::Context(c) => parts(&mut c.music, known, taken, named, out),
        _ => {}
    }
}

fn staves(
    it: &mut Item,
    known: &[String],
    taken: &[String],
    named: &mut Vec<String>,
    here: &mut Vec<String>,
    out: &mut BTreeMap<String, String>,
) {
    match it {
        Item::Seq(g) | Item::Sim(g) => {
            for x in &mut g.items {
                staves(x, known, taken, named, here, out);
            }
        }
        Item::Context(c) if c.context == "Staff" => {
            let mut shows = Vec::new();
            walk(&c.music, &mut |x| {
                if let Item::Ref(r) = x {
                    if known.contains(&r.name) {
                        shows.push(r.name.clone());
                    }
                }
            });
            let Some(first) = shows.first() else { return };
            let name = match &c.name {
                Some(n) if !n.is_empty() && !here.contains(n) => n.clone(),
                _ => {
                    let mut n = first.clone();
                    while taken.contains(&n) || named.contains(&n) {
                        n.push_str("Staff");
                    }
                    c.name = Some(n.clone());
                    named.push(n.clone());
                    n
                }
            };
            here.push(name.clone());
            for s in shows {
                out.insert(s, name.clone());
            }
        }
        _ => {}
    }
}

/// One stream in the order of its assembly; `on` is the staff it is on.
fn stream(doc: &mut Doc<'_>, it: &mut Item, own: &str, on: &mut String) {
    match it {
        Item::Seq(g) => {
            let mut keep = Vec::with_capacity(g.items.len());
            for mut x in g.items.drain(..) {
                if let Some(to) = staff_change(&x) {
                    *on = to.to_string();
                    continue;
                }
                stream(doc, &mut x, own, on);
                keep.push(x);
            }
            g.items = keep;
        }
        Item::Repeat(r) => {
            stream(doc, &mut r.music, own, on);
            for alt in r.alternatives.iter_mut().flatten() {
                stream(doc, alt, own, on);
            }
        }
        Item::BarRef(r) => {
            let Some(k) = tree::measure_index(&doc.score.measures, &r.label) else {
                return;
            };
            let Some(Bar::Structured(b)) = doc.score.measures[k].bars.get_mut(&r.stream) else {
                return;
            };
            if bar(&mut b.items, own, on) {
                doc.report.add("ly.staff_change", Some(&r.label), None);
            }
        }
        _ => {}
    }
}

/// Whether time passes in `it`, grace notes included.
fn sounds(it: &Item) -> bool {
    let mut found = false;
    walk(it, &mut |x| {
        found |= matches!(
            x,
            Item::Note(_) | Item::Chord(_) | Item::Rest(_) | Item::Mrest(_) | Item::Skip(_)
        );
    });
    found
}

/// The staff the voice is on after `items`, from `on`.
fn after(items: &[Item], on: &mut String) {
    for it in items {
        match it {
            Item::Seq(g) => after(&g.items, on),
            Item::Tuplet(t) => after(&t.items, on),
            Item::Grace(g) => after(&g.items, on),
            Item::Repeat(r) => after(std::slice::from_ref(&*r.music), on),
            _ => {
                if let Some(to) = staff_change(it) {
                    *on = to.to_string();
                }
            }
        }
    }
}

/// Rewrites one bar; whether it changed. `on` goes in as the staff the bar starts on and comes
/// out as the one the next bar starts on.
fn bar(items: &mut Vec<Item>, own: &str, on: &mut String) -> bool {
    let start = on.clone();
    after(items, on);
    if start == own && ends_at_home(items, own) {
        return false;
    }
    let before = items.clone();
    // Changes after the last event act on the next bar.
    let last = items.iter().rposition(sounds).map_or(0, |k| k + 1);
    let mut tail = items.split_off(last);
    tail.retain(|x| staff_change(x).is_none());
    // Of the changes before the first event the last one acts.
    let first = items.iter().position(sounds).unwrap_or(items.len());
    let mut lead: Vec<Item> = items.drain(..first).collect();
    let mut begin = start;
    after(&lead, &mut begin);
    lead.retain(|x| staff_change(x).is_none());
    if begin != own && !items.is_empty() {
        lead.insert(0, change(&begin));
    }
    let mut end = begin;
    after(items, &mut end);
    if end != own && !items.is_empty() {
        tail.push(change(own));
    }
    lead.append(items);
    lead.append(&mut tail);
    *items = lead;
    *items != before
}

/// Whether the stream, starting `items` on its own staff, is there again after them.
fn ends_at_home(items: &[Item], own: &str) -> bool {
    let mut on = own.to_string();
    after(items, &mut on);
    on == own
}
