//! S10, chords and voices.
//!
//! Input: the staffed [`QNote`]s (S9) and the bars. Output: [`QNote::voice`] on every note, the
//! spans where voice 2 writes rests ([`VoiceOut::spans`]), the notes cut at a later onset of
//! their key ([`VoiceOut::cut`], `overlapping_notes`) and the dropped duplicates
//! ([`VoiceOut::dropped`], `duplicate_notes`; the note map says `Dropped(Duplicate)`).
//!
//! Per staff, on the onset slices of its notes (the notes with one onset: after S8 the members
//! of an onset group share it in `click` and `free` files; equal onsets in `grid` files):
//!
//! 1. **Chords.** A slice stays a chord unless the search splits it. A member that lasts longer
//!    than the others ties into the voice's next event when that event starts where the shorter
//!    members end. A tie anywhere else costs more: into an event that starts while every
//!    member still sounds, a second tie of the same note, or into a lone continuation (members
//!    end and others sound on without a new event of the voice). So a held note under moving
//!    notes takes a voice of its own, and a chord whose members end apart splits across voices
//!    unless the voice moves on where the shorter ones end.
//! 2. **Assignment** by beam search ([`Params::voice_beam_width`] states) over the slices with
//!    at most two voices ([`MAX_VOICES`]), voice 1 the upper. A slice may split only into
//!    contiguous pitch ranges, the upper range to voice 1 (n + 1 splits). No two notes of one
//!    key sound in one voice: a same-key overlap takes the other voice, else the earlier note
//!    is cut at the later onset; a copy of a key at one onset that no voice can take is dropped
//!    (a slice keeps at most two copies of a key). Costs ([`VoiceCosts`], fitted): ties,
//!    rests in voice 1 and inside the phrases of voice 2, opening a phrase of voice 2 (more for
//!    a phrase of one event), a chord split, crossing, the pitch distance between a voice's
//!    events, voice 2 starting a note while voice 1 is silent, and each active voice beyond
//!    one. Three or four voices are not used: in the fitting corpus 0.4 % of the staff-bars
//!    hold more than two voices.
//! 3. **Rests.** Voice 1 writes rests wherever it is silent. Voice 2 writes rests inside its
//!    phrases, from the start of the bar of a phrase's first note to the end of the bar of its
//!    last note; a phrase ends after a whole bar without a note of the voice. Elsewhere the
//!    builder fills skips.
//!
//! Grace notes take the staff's voice of the main note nearest in pitch at their onset.
//! Percussion parts are left to S13 (a note without a voice gets voice 1).
//!
//! Every decision is integer arithmetic with fixed tie-breaks. Time: per slice
//! O(beam x (n + 1) x held) for its n notes; n is at most 256, and the beam keeps no state
//! costing more than [`VoiceCosts::margin`] above the cheapest (the same result as no margin on
//! the fitting corpus; 130,000 notes of dense two-hand piano in about a second).

use std::collections::BTreeMap;

use super::model::{Bar, Candidate, Decision, DropReason, NoteFate, Params, QNote, Stage};
use crate::num::Q;

/// Voices per staff the search uses.
pub const MAX_VOICES: usize = 2;

/// The costs of the voice search, in integer units, fitted with S9 and S10 fed the known
/// onsets and ends; `split` and `active` fit at 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VoiceCosts {
    /// A held note tied into the voice's next event where another of its notes ends.
    pub tie: i64,
    /// A held note tied where none of the voice's notes ends.
    pub tie_mid: i64,
    /// Each further tie of the same held note.
    pub tie_again: i64,
    /// A tie into a lone continuation: some of a voice's notes end while others keep sounding
    /// and the voice has no new event there.
    pub lone: i64,
    /// A rest in voice 1.
    pub rest1: i64,
    /// A rest inside a phrase of voice 2.
    pub rest2: i64,
    /// Opening a phrase of voice 2.
    pub open: i64,
    /// A phrase of voice 2 with one event (charged at the opening, refunded at the second).
    pub single: i64,
    /// A slice split across voices.
    pub split: i64,
    /// Voice 1 sounding below voice 2.
    pub cross: i64,
    /// Per semitone beyond `leap_free` between a voice's events (mean keys).
    pub leap: i64,
    pub leap_free: i64,
    /// Voice 2 starting a note while voice 1 is silent.
    pub alone: i64,
    /// Per slice, each sounding voice beyond the first.
    pub active: i64,
    /// A note cut at a later onset of its key.
    pub cut: i64,
    /// A dropped duplicate.
    pub drop: i64,
    /// The beam keeps no state costing more than this above the cheapest (bounded time).
    pub margin: i64,
}

impl VoiceCosts {
    pub const DEFAULT: VoiceCosts = VoiceCosts {
        tie: 800,
        tie_mid: 1_000,
        tie_again: 3_000,
        lone: 2_000,
        rest1: 600,
        rest2: 300,
        open: 600,
        single: 800,
        split: 0,
        cross: 1_500,
        leap: 30,
        leap_free: 5,
        alone: 400,
        active: 0,
        cut: 6_000,
        drop: 6_000,
        margin: 3_000,
    };
}

/// Where a voice beyond the first writes rests: `from` (a bar start) to `to` (a bar end).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VoiceSpan {
    pub part: u16,
    pub staff: u8,
    pub voice: u8,
    pub from: Q,
    pub to: Q,
}

/// What S10 decided.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VoiceOut {
    /// Rest spans of voices 2 and up, by (part, staff, voice, from).
    pub spans: Vec<VoiceSpan>,
    /// Source note ids (the first of each cut note) cut at a later onset of their key.
    pub cut: Vec<u32>,
    /// Source note ids of the dropped duplicates.
    pub dropped: Vec<u32>,
    pub decisions: Vec<Decision>,
}

// ---------------------------------------------------------------------------------------
// The search

/// A note sounding in a voice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Held {
    key: u8,
    off: u32,
    ties: u8,
    /// Index into the staff's note list.
    note: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Voice {
    held: Vec<Held>,
    /// Rank of the latest end of the voice's notes.
    last_off: u32,
    used: bool,
    /// Mean key of the last event, sixteenths of a semitone.
    mean: i32,
    /// Events in the current phrase of a lower voice (1, or 2 for more).
    phrase_events: u8,
}

impl Voice {
    /// `clone_from` without a new allocation (the derived one allocates).
    fn copy_from(&mut self, o: &Voice) {
        self.held.clear();
        self.held.extend_from_slice(&o.held);
        self.last_off = o.last_off;
        self.used = o.used;
        self.mean = o.mean;
        self.phrase_events = o.phrase_events;
    }
}

/// One slice: its notes (indices into the staff's list) by key, highest first.
struct Slice {
    on: u32,
    notes: Vec<u32>,
}

/// The staff's notes on integer ranks of their positions.
struct Staff<'a> {
    keys: Vec<u8>,
    offs: Vec<u32>,
    /// The bar of a rank's position, and of the instant before it.
    bar_on: &'a [u32],
    bar_end: &'a [u32],
    costs: &'a VoiceCosts,
}

/// What a transition did besides the new voices.
#[derive(Debug, Clone, Default)]
struct Effects {
    cut: Vec<u32>,
    dropped: Vec<u32>,
}

/// The transition of one voice receiving `group` (indices into the staff's notes, highest
/// key first) at rank `t`; returns the cost.
fn receive(
    st: &Staff,
    v: &mut Voice,
    voice: usize,
    group: &[u32],
    t: u32,
    mut fx: Option<&mut Effects>,
) -> i64 {
    let c = st.costs;
    let mut cost = 0i64;
    let natural = v.held.iter().any(|h| h.off == t);
    v.held.retain(|h| h.off > t);
    // the new notes (highest key first): a copy of the key before it is dropped; a same-key
    // note still sounding in this voice is cut here
    let (mut sum, mut count) = (0i32, 0i32);
    let mut prev_key: Option<u8> = None;
    for &n in group {
        let key = st.keys[n as usize];
        if prev_key == Some(key) {
            cost += c.drop;
            if let Some(f) = fx.as_deref_mut() {
                f.dropped.push(n);
            }
            continue;
        }
        prev_key = Some(key);
        if let Some(p) = v.held.iter().position(|h| h.key == key) {
            cost += c.cut;
            if let Some(f) = fx.as_deref_mut() {
                f.cut.push(v.held[p].note);
            }
            v.held.remove(p);
        }
        sum += i32::from(key);
        count += 1;
    }
    // ties of the notes that keep sounding
    let continuing = !v.held.is_empty();
    for h in v.held.iter_mut() {
        cost += match (h.ties, natural) {
            (0, true) => c.tie,
            (0, false) => c.tie_mid,
            _ => c.tie_again,
        };
        h.ties = h.ties.saturating_add(1);
    }
    // a rest before the new event, and phrases of the lower voice
    if voice == 0 {
        if v.used && !continuing && v.last_off < t {
            cost += c.rest1;
        }
    } else {
        let same_phrase = v.used && st.bar_on[t as usize] <= st.bar_end[v.last_off as usize] + 1;
        if same_phrase {
            if !continuing && v.last_off < t {
                cost += c.rest2;
            }
            if v.phrase_events == 1 {
                cost -= c.single;
            }
            v.phrase_events = 2;
        } else {
            cost += c.open + c.single;
            v.phrase_events = 1;
        }
    }
    // the pitch distance from the voice's previous event
    let mean = if count == 0 { v.mean } else { sum * 16 / count };
    if v.used && count > 0 {
        let d = i64::from((mean - v.mean).abs());
        cost += (d - c.leap_free * 16).max(0) * c.leap / 16;
    }
    let mut prev_key: Option<u8> = None;
    for &n in group {
        let key = st.keys[n as usize];
        if prev_key == Some(key) {
            continue;
        }
        prev_key = Some(key);
        v.held.push(Held {
            key,
            off: st.offs[n as usize],
            ties: 0,
            note: n,
        });
        v.last_off = v.last_off.max(st.offs[n as usize]);
    }
    v.held.sort_unstable();
    v.used = true;
    v.mean = mean;
    cost
}

/// Ends of held notes before `t` (or at `t` when the voice gets no new event there) after
/// which other held notes keep sounding: each needs a tie into a lone continuation, as the
/// voice has no event there.
fn lone_ends(v: &Voice, t: u32, receives: bool) -> i64 {
    if v.held.len() < 2 {
        return 0;
    }
    let Some(last) = v.held.iter().map(|h| h.off).max() else {
        return 0;
    };
    let lone = |o: u32| o < last && (o < t || (o == t && !receives));
    // distinct ends (the voice holds few notes)
    let mut n = 0i64;
    for (i, h) in v.held.iter().enumerate() {
        if lone(h.off) && !v.held[..i].iter().any(|g| g.off == h.off) {
            n += 1;
        }
    }
    n
}

/// The transition of a whole state at slice `s` with split `j` (the `j` highest notes to
/// voice 1, the rest to voice 2).
fn step(
    st: &Staff,
    voices: &mut [Voice; MAX_VOICES],
    s: &Slice,
    j: usize,
    mut fx: Option<&mut Effects>,
) -> i64 {
    let c = st.costs;
    let t = s.on;
    let groups = [&s.notes[..j], &s.notes[j..]];
    let mut cost = 0i64;
    for (vi, v) in voices.iter_mut().enumerate() {
        cost += lone_ends(v, t, !groups[vi].is_empty()) * c.lone;
        if groups[vi].is_empty() {
            v.held.retain(|h| h.off > t);
        } else {
            cost += receive(st, v, vi, groups[vi], t, fx.as_deref_mut());
        }
    }
    if !groups[0].is_empty() && !groups[1].is_empty() {
        cost += c.split;
    }
    let lo1 = voices[0].held.iter().map(|h| h.key).min();
    let hi2 = voices[1].held.iter().map(|h| h.key).max();
    if let (Some(a), Some(b)) = (lo1, hi2) {
        if a < b {
            cost += c.cross;
        }
    }
    if !groups[1].is_empty() && voices[0].held.is_empty() {
        cost += c.alone;
    }
    let sounding = voices.iter().filter(|v| !v.held.is_empty()).count() as i64;
    cost += (sounding - 1).max(0) * c.active;
    cost
}

/// The voice (0-based) of each note of one staff (the notes of `st`, in `slices`), with the
/// notes cut and dropped on the way (indices into the staff's notes).
fn search(st: &Staff, slices: &[Slice], beam: usize) -> (Vec<u8>, Effects) {
    let beam = beam.max(1);
    // the beam: (cost, voices, node); nodes record (parent, split)
    let mut nodes: Vec<(u32, u16)> = Vec::new();
    let mut states: Vec<(i64, [Voice; MAX_VOICES], u32)> = vec![(0, Default::default(), u32::MAX)];
    let mut scratch: [Voice; MAX_VOICES] = Default::default();
    let mut cands: Vec<(i64, usize, usize)> = Vec::new();
    for s in slices {
        // every (state, split) with its cost, cheapest first; ties by state, then split
        cands.clear();
        for (si, (cost, voices, _)) in states.iter().enumerate() {
            for j in 0..=s.notes.len() {
                for (a, b) in scratch.iter_mut().zip(voices) {
                    a.copy_from(b);
                }
                let d = step(st, &mut scratch, s, j, None);
                cands.push((cost + d, si, j));
            }
        }
        cands.sort_unstable();
        // the cheapest successors with distinct futures (the same future: keep the cheaper)
        let mut next: Vec<(i64, [Voice; MAX_VOICES], u32)> = Vec::with_capacity(beam);
        let worst = cands
            .first()
            .map_or(i64::MAX, |c| c.0.saturating_add(st.costs.margin));
        for &(cost, si, j) in &cands {
            if next.len() >= beam || cost > worst {
                break;
            }
            let mut vs = states[si].1.clone();
            step(st, &mut vs, s, j, None);
            if next.iter().any(|x| x.1 == vs) {
                continue;
            }
            nodes.push((states[si].2, j as u16));
            next.push((cost, vs, (nodes.len() - 1) as u32));
        }
        states = next;
    }
    // the cheapest end, with the lone continuations still open; replay its path
    let best = states
        .iter()
        .map(|(cost, vs, node)| {
            let open: i64 = vs.iter().map(|v| lone_ends(v, u32::MAX, false)).sum();
            (cost + open * st.costs.lone, *node)
        })
        .min()
        .map_or(u32::MAX, |s| s.1);
    let mut splits = vec![0usize; slices.len()];
    let mut node = best;
    for i in (0..slices.len()).rev() {
        let (parent, j) = nodes[node as usize];
        splits[i] = usize::from(j);
        node = parent;
    }
    let mut voice_of = vec![0u8; st.keys.len()];
    let mut fx = Effects::default();
    let mut vs: [Voice; MAX_VOICES] = Default::default();
    for (s, &j) in slices.iter().zip(&splits) {
        step(st, &mut vs, s, j, Some(&mut fx));
        for (k, &n) in s.notes.iter().enumerate() {
            voice_of[n as usize] = u8::from(k >= j);
        }
    }
    (voice_of, fx)
}

// ---------------------------------------------------------------------------------------
// The stage

/// S10: sets [`QNote::voice`] on every note (1-based), cuts same-key overlaps no voice can
/// take, drops duplicates (removed from `notes`; `note_map` says `Dropped(Duplicate)`) and sorts
/// `notes` by (part, staff, voice, onset, grace first, key). `percussion[part]`: the part is
/// left to S13.
pub fn run(
    notes: &mut Vec<QNote>,
    note_map: &mut [NoteFate],
    bars: &[Bar],
    percussion: &[bool],
    params: &Params,
) -> VoiceOut {
    run_with(
        notes,
        note_map,
        bars,
        percussion,
        params,
        &VoiceCosts::DEFAULT,
    )
}

/// [`run`] with explicit costs (for tuning).
pub fn run_with(
    notes: &mut Vec<QNote>,
    note_map: &mut [NoteFate],
    bars: &[Bar],
    percussion: &[bool],
    params: &Params,
    costs: &VoiceCosts,
) -> VoiceOut {
    let mut out = VoiceOut::default();
    let mut staves: BTreeMap<(u16, u8), Vec<usize>> = BTreeMap::new();
    for (i, n) in notes.iter().enumerate() {
        staves.entry((n.part, n.staff)).or_default().push(i);
    }
    let mut drop = vec![false; notes.len()];
    for (&(part, staff), idx) in &staves {
        if percussion.get(usize::from(part)).copied().unwrap_or(false) {
            for &i in idx {
                if notes[i].voice == 0 {
                    notes[i].voice = 1;
                }
            }
            continue;
        }
        let (main, graces): (Vec<usize>, Vec<usize>) =
            idx.iter().copied().partition(|&i| !notes[i].grace);
        // integer ranks of the onsets and ends (one sort of the positions), and their bars
        let mut ev: Vec<(Q, u32)> = Vec::with_capacity(2 * main.len());
        for (k, &i) in main.iter().enumerate() {
            ev.push((notes[i].on, 2 * k as u32));
            ev.push((notes[i].off, 2 * k as u32 + 1));
        }
        ev.sort_unstable_by_key(|a| a.0);
        let mut pos: Vec<Q> = Vec::new();
        let mut rank_of = vec![0u32; ev.len()];
        for &(q, slot) in &ev {
            if pos.last() != Some(&q) {
                pos.push(q);
            }
            rank_of[slot as usize] = (pos.len() - 1) as u32;
        }
        let (mut bar_on, mut bar_end) = (Vec::with_capacity(pos.len()), Vec::new());
        let mut b = 0usize;
        for &p in &pos {
            while b + 1 < bars.len() && bars[b + 1].start <= p {
                b += 1;
            }
            bar_on.push(b as u32);
            // a note ending at a bar line ends in the bar before it
            let at_start = bars.get(b).is_some_and(|x| x.start == p);
            bar_end.push(if at_start { b.saturating_sub(1) } else { b } as u32);
        }
        let ron = |k: usize| rank_of[2 * k];
        let roff = |k: usize| rank_of[2 * k + 1];
        // onset, then the highest key first, the longest first, then the input order
        let mut order: Vec<usize> = (0..main.len()).collect();
        order.sort_unstable_by_key(|&k| {
            (
                ron(k),
                std::cmp::Reverse(notes[main[k]].key),
                std::cmp::Reverse(roff(k)),
                main[k],
            )
        });
        // slices; a key at most twice per slice (further copies are duplicates)
        let mut slices: Vec<Slice> = Vec::new();
        let mut list: Vec<usize> = Vec::with_capacity(order.len());
        let mut list_k: Vec<usize> = Vec::with_capacity(order.len());
        for &k in &order {
            let i = main[k];
            let on = ron(k);
            if slices.last().is_none_or(|s| s.on != on) {
                slices.push(Slice {
                    on,
                    notes: Vec::new(),
                });
            }
            let s = slices.last_mut().expect("a slice");
            // copies of a key are next to each other in the slice (sorted by key)
            let copies = s
                .notes
                .iter()
                .rev()
                .take_while(|&&m| notes[list[m as usize]].key == notes[i].key)
                .count();
            if copies >= MAX_VOICES {
                drop[i] = true;
                continue;
            }
            s.notes.push(list.len() as u32);
            list.push(i);
            list_k.push(k);
        }
        let st = Staff {
            keys: list.iter().map(|&i| notes[i].key).collect(),
            offs: list_k.iter().map(|&k| roff(k)).collect(),
            bar_on: &bar_on,
            bar_end: &bar_end,
            costs,
        };
        let (voice_of, fx) = search(&st, &slices, params.voice_beam_width as usize);
        for (n, &i) in list.iter().enumerate() {
            notes[i].voice = voice_of[n] + 1;
        }
        for &n in &fx.dropped {
            drop[list[n as usize]] = true;
        }
        // cuts: the earlier note ends at the next onset of its key in its voice
        if !fx.cut.is_empty() {
            let mut by_key: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
            for (n, &i) in list.iter().enumerate() {
                if !drop[i] {
                    by_key.entry(notes[i].key).or_default().push(n);
                }
            }
            for &c in &fx.cut {
                let (i, k) = (list[c as usize], list_k[c as usize]);
                let later = by_key.get(&notes[i].key).and_then(|ns| {
                    ns.iter()
                        .map(|&n| (list[n], list_k[n]))
                        .filter(|&(j, kj)| {
                            j != i
                                && notes[j].voice == notes[i].voice
                                && ron(kj) > ron(k)
                                && ron(kj) < roff(k)
                        })
                        .map(|(_, kj)| ron(kj))
                        .min()
                });
                if let Some(r) = later {
                    let at = pos[r as usize];
                    notes[i].off = at;
                    if let Some(&id) = notes[i].src.first() {
                        out.cut.push(id);
                        if let Some(NoteFate::Kept { off, .. }) = note_map.get_mut(id as usize) {
                            *off = at;
                        }
                    }
                }
            }
        }
        // grace notes: the voice of the main note nearest in pitch at their onset
        for &g in &graces {
            let at = pos.binary_search(&notes[g].on).ok().map(|r| r as u32);
            let first = slices.partition_point(|s| Some(s.on) < at);
            let main_note = slices
                .get(first)
                .filter(|s| Some(s.on) == at)
                .and_then(|s| {
                    s.notes
                        .iter()
                        .map(|&n| list[n as usize])
                        .filter(|&j| !drop[j])
                        .min_by_key(|&j| (notes[j].key.abs_diff(notes[g].key), j))
                });
            notes[g].voice = main_note.map_or(1, |j| notes[j].voice);
        }
        // rest spans of voice 2
        let v2: Vec<(Q, Q)> = list
            .iter()
            .filter(|&&j| !drop[j] && notes[j].voice == 2)
            .map(|&j| (notes[j].on, notes[j].off))
            .collect();
        out.spans
            .extend(phrases(&v2, bars).into_iter().map(|(from, to)| VoiceSpan {
                part,
                staff,
                voice: 2,
                from,
                to,
            }));
        let used = list.iter().filter(|&&i| notes[i].voice == 2).count();
        out.decisions.push(Decision {
            stage: Stage::Voices,
            what: format!("voices part {} staff {staff}", part + 1),
            candidates: vec![
                Candidate {
                    label: "notes in voice 1".into(),
                    score: (list.len() - used) as i64,
                },
                Candidate {
                    label: "notes in voice 2".into(),
                    score: used as i64,
                },
            ],
            chosen: usize::from(used > 0),
        });
    }
    // drop the duplicates
    let mut kept = Vec::with_capacity(notes.len());
    for (i, n) in std::mem::take(notes).into_iter().enumerate() {
        if drop[i] {
            for &id in &n.src {
                out.dropped.push(id);
                if let Some(f) = note_map.get_mut(id as usize) {
                    *f = NoteFate::Dropped(DropReason::Duplicate);
                }
            }
        } else {
            kept.push(n);
        }
    }
    *notes = kept;
    notes.sort_by(|a, b| {
        (
            a.part,
            a.staff,
            a.voice,
            a.on,
            !a.grace,
            a.key,
            a.src.first(),
        )
            .cmp(&(
                b.part,
                b.staff,
                b.voice,
                b.on,
                !b.grace,
                b.key,
                b.src.first(),
            ))
    });
    out.cut.sort_unstable();
    out.dropped.sort_unstable();
    out
}

/// The bar of a position (0 before the first bar or without bars).
fn bar_of(bars: &[Bar], p: Q) -> u32 {
    bars.partition_point(|b| b.start <= p).saturating_sub(1) as u32
}

/// The phrases of a voice from its notes (on, off) in onset order: from the start of the bar
/// of a phrase's first note to the end of the bar of its last note; a new phrase starts after
/// a whole bar without a note.
fn phrases(notes: &[(Q, Q)], bars: &[Bar]) -> Vec<(Q, Q)> {
    let start_of = |b: u32| bars.get(b as usize).map_or(Q::ZERO, |x| x.start);
    let end_of = |b: u32| bars.get(b as usize).map(|x| x.start + x.len);
    // the bar in which a note ends (a note ending at a bar line ends in the bar before it)
    let end_bar = |off: Q| {
        let b = bar_of(bars, off);
        if bars.get(b as usize).is_some_and(|x| x.start == off) {
            b.saturating_sub(1)
        } else {
            b
        }
    };
    let mut out: Vec<(u32, u32)> = Vec::new();
    for &(on, off) in notes {
        let (b0, b1) = (bar_of(bars, on), end_bar(off).max(bar_of(bars, on)));
        match out.last_mut() {
            Some(last) if b0 <= last.1 + 1 => last.1 = last.1.max(b1),
            _ => out.push((b0, b1)),
        }
    }
    out.into_iter()
        .map(|(b0, b1)| {
            let to =
                end_of(b1).unwrap_or_else(|| notes.iter().map(|n| n.1).max().unwrap_or(Q::ZERO));
            (start_of(b0), to)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::midi::model::Meter;

    fn bars(n: usize) -> Vec<Bar> {
        let time = Meter::new(4, 4).unwrap();
        (0..n)
            .map(|i| Bar {
                start: Q::int(i as i128),
                len: Q::ONE,
                time,
                pickup: false,
            })
            .collect()
    }

    /// Notes of one staff from (onset in eighths, length in eighths, key); note `i` has source
    /// id `i`.
    fn notes(spec: &[(i128, i128, u8)]) -> Vec<QNote> {
        spec.iter()
            .enumerate()
            .map(|(i, &(on, len, key))| QNote {
                part: 0,
                src: vec![i as u32],
                key,
                on: Q::new(on, 8),
                off: Q::new(on + len, 8),
                group: i as u32,
                staff: 1,
                voice: 0,
                grace: false,
                ornament: None,
                staccato: false,
                spelled: None,
                drum: None,
                lyrics: Vec::new(),
                moved: false,
                completed: false,
            })
            .collect()
    }

    fn kept(ns: &[QNote]) -> Vec<NoteFate> {
        ns.iter()
            .map(|n| NoteFate::Kept {
                part: 0,
                on: n.on,
                off: n.off,
            })
            .collect()
    }

    /// Runs S10 on one staff; returns the voice of each source id (0: dropped) and the output.
    fn voices_of(spec: &[(i128, i128, u8)], n_bars: usize) -> (Vec<u8>, VoiceOut, Vec<QNote>) {
        let mut ns = notes(spec);
        let mut map = kept(&ns);
        let out = run(&mut ns, &mut map, &bars(n_bars), &[false], &Params::DEFAULT);
        let mut v = vec![0u8; spec.len()];
        for n in &ns {
            v[n.src[0] as usize] = n.voice;
        }
        (v, out, ns)
    }

    #[test]
    fn a_held_note_under_moving_notes_takes_voice_two() {
        // a whole-note C3 under four quarter notes
        let spec = [(0, 8, 48), (0, 2, 64), (2, 2, 65), (4, 2, 67), (6, 2, 69)];
        let (v, out, _) = voices_of(&spec, 1);
        assert_eq!(v, vec![2, 1, 1, 1, 1]);
        assert_eq!(out.spans.len(), 1);
        assert_eq!((out.spans[0].from, out.spans[0].to), (Q::ZERO, Q::ONE));
    }

    #[test]
    fn chords_with_different_tie_patterns_stay_chords() {
        // <c' e' g'~>4 <g' b'>4: g' ties into the next chord, which starts where c' and e' end
        let spec = [(0, 2, 60), (0, 2, 64), (0, 4, 67), (2, 2, 71)];
        let (v, out, _) = voices_of(&spec, 1);
        assert_eq!(v, vec![1; 4], "{out:?}");
        assert!(out.spans.is_empty());
        // equal chords one after another
        let spec = [
            (0, 2, 60),
            (0, 2, 64),
            (0, 2, 67),
            (2, 2, 62),
            (2, 2, 65),
            (2, 2, 69),
        ];
        assert_eq!(voices_of(&spec, 1).0, vec![1; 6]);
    }

    #[test]
    fn a_unison_of_two_voices_keeps_both_notes() {
        // two voices meet on E4: two notes of one key at one onset, the second voice moving on
        let spec = [
            (0, 2, 67),
            (0, 2, 60),
            (2, 4, 64),
            (2, 2, 64),
            (4, 2, 62),
            (6, 2, 65),
            (6, 2, 59),
        ];
        let (v, out, ns) = voices_of(&spec, 1);
        assert!(out.dropped.is_empty() && out.cut.is_empty(), "{out:?}");
        assert_eq!(ns.len(), 7);
        assert_ne!(v[2], v[3]);
        assert_eq!(v[0], 1);
        assert_eq!(v[1], 2);
    }

    #[test]
    fn same_key_overlaps_take_two_voices_and_duplicates_beyond_them_are_dropped() {
        // FIFO overlap of one key: the second onset sounds while the first still does
        let spec = [(0, 4, 60), (2, 4, 60)];
        let (v, out, _) = voices_of(&spec, 1);
        assert_ne!(v[0], v[1]);
        assert!(out.cut.is_empty());
        // three identical copies at one onset: two voices take two, the third is dropped
        let spec = [(0, 4, 60), (0, 4, 60), (0, 4, 60)];
        let mut ns = notes(&spec);
        let mut map = kept(&ns);
        let out = run(&mut ns, &mut map, &bars(1), &[false], &Params::DEFAULT);
        assert_eq!(ns.len(), 2);
        assert_eq!(out.dropped, vec![2]);
        assert_eq!(map[2], NoteFate::Dropped(DropReason::Duplicate));
        // a retriggered key inside a held chord in a two-voice texture: no voice is free, so
        // the earlier note is cut
        let spec = [(0, 8, 72), (0, 8, 60), (0, 8, 64), (2, 2, 60), (4, 4, 62)];
        let mut ns = notes(&spec);
        let mut map = kept(&ns);
        let costs = VoiceCosts {
            open: 50_000,
            ..VoiceCosts::DEFAULT
        };
        let out = run_with(
            &mut ns,
            &mut map,
            &bars(1),
            &[false],
            &Params::DEFAULT,
            &costs,
        );
        assert_eq!(out.cut, vec![1]);
        let c = ns.iter().find(|n| n.src[0] == 1).unwrap();
        assert_eq!(c.off, Q::new(2, 8));
        assert_eq!(
            map[1],
            NoteFate::Kept {
                part: 0,
                on: Q::ZERO,
                off: Q::new(2, 8)
            }
        );
    }

    #[test]
    fn the_edge_files_same_key_overlaps_are_two_voices() {
        // ppq 480, a quarter = two eighths here: FIFO overlap
        // [0, 480] + [240, 720] and a nested one [0, 480] + [240, 960] keep both notes in two
        // voices, nothing cut; a retrigger [0, 480] + [480, 960] is one voice
        for spec in [[(0, 2, 60), (1, 2, 60)], [(0, 2, 60), (1, 3, 60)]] {
            let (v, out, ns) = voices_of(&spec, 1);
            assert_eq!(v, vec![1, 2], "{spec:?}");
            assert!(out.cut.is_empty() && out.dropped.is_empty());
            assert_eq!(ns.iter().map(|n| n.off - n.on).collect::<Vec<_>>().len(), 2);
            assert_eq!(ns[0].off, Q::new(2, 8));
        }
        let (v, out, _) = voices_of(&[(0, 2, 60), (2, 2, 60)], 1);
        assert_eq!(v, vec![1, 1]);
        assert!(out.cut.is_empty() && out.spans.is_empty());
    }

    #[test]
    fn two_part_counterpoint_gets_two_voices() {
        // an upper line in quarters against a lower line in halves and eighths
        let spec = [
            (0, 2, 72),
            (2, 2, 74),
            (4, 2, 76),
            (6, 2, 77),
            (8, 2, 79),
            (10, 2, 77),
            (12, 2, 76),
            (14, 2, 74),
            (0, 4, 60),
            (4, 1, 62),
            (5, 1, 64),
            (6, 2, 65),
            (8, 4, 64),
            (12, 1, 62),
            (13, 1, 60),
            (14, 2, 59),
        ];
        let (v, _, _) = voices_of(&spec, 2);
        assert_eq!(&v[..8], &[1; 8]);
        assert_eq!(&v[8..], &[2; 8]);
    }

    #[test]
    fn an_arpeggiated_accompaniment_stays_one_voice() {
        // an Alberti bass in eighths
        let keys = [
            48u8, 55, 52, 55, 48, 55, 52, 55, 47, 55, 50, 55, 47, 55, 50, 55,
        ];
        let spec: Vec<(i128, i128, u8)> = keys
            .iter()
            .enumerate()
            .map(|(i, &k)| (i as i128, 1, k))
            .collect();
        let (v, out, _) = voices_of(&spec, 2);
        assert_eq!(v, vec![1; 16]);
        assert!(out.spans.is_empty());
    }

    #[test]
    fn voice_two_rests_inside_its_phrases_only() {
        // voice 2 in bars 1 and 2 (0-based 0 and 1), silent in bars 3 and 4, again in bar 5
        let mut spec = Vec::new();
        for b in 0..5i128 {
            spec.push((8 * b, 8, 72));
        }
        for b in [0i128, 1, 4] {
            spec.push((8 * b, 2, 60));
            spec.push((8 * b + 2, 2, 62));
            spec.push((8 * b + 4, 2, 64));
        }
        let (v, out, _) = voices_of(&spec, 5);
        assert_eq!(&v[..5], &[1; 5]);
        assert!(v[5..].iter().all(|&x| x == 2), "{v:?}");
        let spans: Vec<(Q, Q)> = out.spans.iter().map(|s| (s.from, s.to)).collect();
        assert_eq!(spans, vec![(Q::ZERO, Q::int(2)), (Q::int(4), Q::int(5))]);
    }

    #[test]
    fn grace_notes_take_the_voice_of_their_main_note() {
        let spec = [(0, 8, 48), (0, 2, 64), (2, 2, 65), (4, 2, 67), (6, 2, 69)];
        let mut ns = notes(&spec);
        let mut g = ns[2].clone();
        g.src = vec![5];
        g.key = 64;
        g.grace = true;
        g.off = g.on;
        ns.push(g);
        let mut map = kept(&ns);
        run(&mut ns, &mut map, &bars(1), &[false], &Params::DEFAULT);
        let grace = ns.iter().find(|n| n.grace).unwrap();
        assert_eq!(grace.voice, 1);
        // sorted by (part, staff, voice, onset, grace first, key)
        let order: Vec<u32> = ns.iter().map(|n| n.src[0]).collect();
        assert_eq!(order, vec![1, 5, 2, 3, 4, 0]);
    }

    #[test]
    fn percussion_is_left_to_the_drum_stage() {
        let mut ns = notes(&[(0, 1, 36), (0, 1, 42), (1, 1, 42)]);
        ns[0].voice = 2;
        let mut map = kept(&ns);
        let out = run(&mut ns, &mut map, &bars(1), &[true], &Params::DEFAULT);
        let v: Vec<u8> = ns.iter().map(|n| n.voice).collect();
        assert_eq!(v, vec![1, 1, 2]);
        assert!(out.spans.is_empty());
    }

    #[test]
    fn a_huge_chord_takes_bounded_time() {
        // 2000 notes at one onset: at most two copies of a key survive
        let spec: Vec<(i128, i128, u8)> = (0..2000).map(|i| (0, 8, 20 + (i % 88) as u8)).collect();
        let t0 = std::time::Instant::now();
        let mut ns = notes(&spec);
        let mut map = kept(&ns);
        let out = run(&mut ns, &mut map, &bars(1), &[false], &Params::DEFAULT);
        assert!(ns.len() <= 2 * 88);
        assert_eq!(ns.len() + out.dropped.len(), 2000);
        assert!(t0.elapsed().as_secs() < 10);
    }

    #[test]
    fn the_result_does_not_depend_on_the_input_order() {
        let spec = [
            (0, 8, 48),
            (0, 2, 64),
            (2, 2, 65),
            (4, 2, 67),
            (6, 2, 69),
            (8, 4, 60),
            (8, 4, 64),
        ];
        let mut a = notes(&spec);
        let mut b = a.clone();
        b.reverse();
        let mut ma = kept(&notes(&spec));
        let mut mb = ma.clone();
        run(&mut a, &mut ma, &bars(2), &[false], &Params::DEFAULT);
        run(&mut b, &mut mb, &bars(2), &[false], &Params::DEFAULT);
        assert_eq!(a, b);
    }
}
