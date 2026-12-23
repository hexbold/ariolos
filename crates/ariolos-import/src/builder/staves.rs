//! Voices that move between the two staves of a part: a MusicXML voice whose notes name now one
//! `<staff>`, now the other, is one stream with `\change Staff` in its bars.
//!
//! A file may also number the voices of each staff by themselves, so that voice 1 of one staff
//! has nothing to do with voice 1 of the other. These sound together; a voice that moves never
//! does ([`Builder::moving_voices`]).

use std::collections::BTreeMap;

use ariolos_score::model::{Change, Item};

use super::Builder;
use crate::text::int_or;
use crate::types::{Ev, EvId, EvKind, PartId, StreamId};

/// Whether `it` acts on the staff it stands on: strict notation writes it on the stream's own.
fn acts_on_staff(it: &Item) -> bool {
    matches!(it, Item::Clef(_) | Item::Ottava(_))
}

/// The signs of `at`, which stand at one place of a stream, without a clef that a later one
/// replaces at once: a grace note of a voice that visits the staff can stand between the two in
/// the file, but not in this stream.
pub(super) fn in_force(at: &[Item]) -> impl Iterator<Item = &Item> {
    let last = at.iter().rposition(|it| matches!(it, Item::Clef(_)));
    at.iter()
        .enumerate()
        .filter(move |(i, it)| !matches!(it, Item::Clef(_)) || Some(*i) == last)
        .map(|(_, it)| it)
}

impl Builder<'_> {
    /// The voices of part `p` that move between its two staves, each with the staff its stream
    /// belongs to. A voice moves when some bar holds events of it on both staves and no bar
    /// holds two at once. Its other bars go with it, those on one staff alone too.
    ///
    /// Own staff: voices 1 to 4 are the upper staff's and 5 to 8 the lower's where the part
    /// has both kinds, as notation programs number them, else the staff with more events.
    ///
    /// None in a part with lyrics: strict notation has no `\change Staff` in a sung stream.
    pub(super) fn moving_voices(&self, p: PartId) -> BTreeMap<String, i64> {
        let part = &self.parts[p];
        let mut out = BTreeMap::new();
        if !self.staff_changes
            || self.doc.is_none()
            || part.percussion
            || part.events.iter().any(|e| !e.lyrics.is_empty())
            || part.staves > 2
            || part.events.iter().any(|e| !(1..=2).contains(&e.staff))
        {
            return out;
        }
        // voice -> (events on the upper staff, on the lower, a bar with both, never two at once)
        let mut seen: BTreeMap<&str, (usize, usize, bool, bool)> = BTreeMap::new();
        for md in &part.measures {
            let mut bar: BTreeMap<&str, Vec<&Ev>> = BTreeMap::new();
            for &e in &md.events {
                let ev = &part.events[e];
                bar.entry(&ev.voice).or_default().push(ev);
            }
            for (voice, mut evs) in bar {
                let upper = evs.iter().filter(|e| e.staff == 1).count();
                let lower = evs.len() - upper;
                evs.sort_by_key(|e| (e.onset, e.grace.is_none()));
                let single = evs.windows(2).all(|w| {
                    let [a, b] = w else { return true };
                    a.staff == b.staff || a.grace.is_some() || a.onset + a.dur <= b.onset
                });
                let v = seen.entry(voice).or_insert((0, 0, false, true));
                v.0 += upper;
                v.1 += lower;
                v.2 |= upper > 0 && lower > 0;
                v.3 &= single;
            }
        }
        let number = |v: &str| int_or(Some(v), 0);
        let by_fours =
            seen.keys().any(|v| (1..=4).contains(&number(v))) && seen.keys().any(|v| number(v) > 4);
        for (voice, (upper, lower, both, single)) in seen {
            if both && single {
                let home = match number(voice) {
                    1..=4 if by_fours => 1,
                    5..=8 if by_fours => 2,
                    _ => 1 + i64::from(lower > upper),
                };
                out.insert(voice.to_string(), home);
            }
        }
        out
    }

    /// The stream of staff `staff` for a sign that acts on the staff (a clef, an octave sign):
    /// the voice's own, unless the voice only visits the staff.
    pub(super) fn stream_on(&self, p: PartId, staff: i64, voice: &str) -> StreamId {
        let st = self.stream_for(p, staff, voice);
        if self.streams[st].staff == staff {
            st
        } else {
            self.stream_for(p, staff, "")
        }
    }

    /// Whether event `e` of part `p` stands on the other staff of its stream.
    pub(super) fn visits(&self, p: PartId, e: EvId) -> bool {
        let ev = &self.parts[p].events[e];
        let st = self.stream_for(p, ev.staff, &ev.voice);
        self.streams[st].staff != ev.staff
    }

    /// Writes the items `pre` of an event or of the end of a bar into `out`; `on` is the staff
    /// the stream is on. A sign that acts on the staff stands on the stream's own.
    pub(super) fn lead(&self, st: StreamId, on: &mut i64, pre: &[Item], out: &mut Vec<Item>) {
        for it in in_force(pre) {
            if acts_on_staff(it) {
                self.go_home(st, on, out);
            }
            out.push(it.clone());
        }
    }

    /// The change to the staff of event `e`, if the stream is on the other one. A spacer stands
    /// where the voice is, a whole-bar rest on the stream's own staff.
    pub(super) fn arrive(&self, st: StreamId, on: &mut i64, e: EvId, out: &mut Vec<Item>) {
        let ev = self.ev(st, e);
        match ev.kind {
            EvKind::Note | EvKind::Rest => self.go(st, ev.staff, on, out),
            EvKind::Mrest => self.go_home(st, on, out),
            EvKind::Skip => {}
        }
    }

    /// The change back to the stream's own staff, if it is on the other one.
    pub(super) fn go_home(&self, st: StreamId, on: &mut i64, out: &mut Vec<Item>) {
        self.go(st, self.streams[st].staff, on, out);
    }

    pub(super) fn go(&self, st: StreamId, staff: i64, on: &mut i64, out: &mut Vec<Item>) {
        if *on == staff {
            return;
        }
        *on = staff;
        let first = self.parts[self.streams[st].part].staff_streams[&staff][0];
        out.push(Item::Change(Change {
            context: "Staff".to_string(),
            to: self.streams[first].name.clone(),
        }));
    }
}
