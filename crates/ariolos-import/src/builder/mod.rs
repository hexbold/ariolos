//! The builder: measure grid, streams, timelines, attributes, directions, spanners,
//! bar items, lyrics, chord symbols and repeats, written as `ariolos_score::model` values.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use ariolos_score::model::{Item, Tempo};

use crate::failure::{bail, FailureCode};
use crate::num::Q;
use crate::report::{BarLabel, Report};
use crate::reserved::is_reserved;
use crate::tables::NUM_WORDS;
use crate::text::{camel, int_or, lowercase};
use crate::types::{
    AttrValue, Ev, EvId, EvKind, Group, MeasureData, PartData, PartId, Stream, StreamId, TimeSig,
};
use crate::xml::Doc;

mod attributes;
mod directions;
mod items;
mod lyrics;
mod repeats;
mod spanners;
mod staves;

pub use attributes::WRITTEN_CLEFS;
pub use items::{add_post, dur_of};
pub use repeats::{Segment, WRITTEN_BARLINES};

pub struct Builder<'d> {
    /// The MusicXML document, read only for `md.dirs`, `md.sounds` and `md.barlines`
    /// entries; `None` for the MIDI import, which fills none of them.
    pub doc: Option<&'d Doc>,
    pub report: Report,
    /// The parts in score order (`PartId` = index).
    pub parts: Vec<PartData>,
    pub groups: Vec<Group>,
    pub source_label: String,
    pub streams: Vec<Stream>,
    pub used: HashSet<String>,
    pub bases: HashSet<String>,
    /// Number of measures.
    pub n: usize,
    /// Nominal time signature per measure.
    pub nominal: Vec<TimeSig>,
    pub time_changes: BTreeMap<usize, TimeSig>,
    pub lengths: Vec<Q>,
    pub pickup: bool,
    pub labels: Vec<String>,
    pub starts: Vec<Q>,
    pub end: Q,
    /// Effective `\time` per measure.
    pub eff: Vec<TimeSig>,
    pub segments: Vec<Segment>,
    /// A MIDI import's concert keys `(position, fifths, mode)`, set by
    /// `apply_attributes`.
    pub concert_keys: Option<Vec<(Q, i64, String)>>,
    /// The text of the rehearsal mark written at each bar line (`apply_directions`).
    marks_at: HashMap<Q, String>,
    /// The tempos of `apply_directions` by moment, with the stream of the part that gives
    /// each and whether its speed is printed (a metronome mark, not a `<sound>` alone), until
    /// `place_tempos` writes them.
    tempos: BTreeMap<Q, (Tempo, StreamId, bool)>,
    /// The segno and coda signs of `apply_directions` `(moment, name, how many the source
    /// draws there)` in source order, until [`Builder::bar_signs`] puts them between the bar
    /// references of the first assembly.
    signs: Vec<(Q, &'static str, u32)>,
    /// Whether a voice may move between two staves (`staves.rs`).
    pub staff_changes: bool,
}

impl<'d> Builder<'d> {
    pub fn new(
        doc: Option<&'d Doc>,
        report: Report,
        parts: Vec<PartData>,
        groups: Vec<Group>,
        source_label: String,
    ) -> Builder<'d> {
        Builder {
            doc,
            report,
            parts,
            groups,
            source_label,
            streams: Vec::new(),
            used: HashSet::new(),
            bases: HashSet::new(),
            n: 0,
            nominal: Vec::new(),
            time_changes: BTreeMap::new(),
            lengths: Vec::new(),
            pickup: false,
            labels: Vec::new(),
            starts: Vec::new(),
            end: Q::ZERO,
            eff: Vec::new(),
            segments: Vec::new(),
            concert_keys: None,
            marks_at: HashMap::new(),
            tempos: BTreeMap::new(),
            signs: Vec::new(),
            staff_changes: false,
        }
    }

    /// The document behind a `md.dirs`, `md.sounds` or `md.barlines` entry;
    /// only a MusicXML import has such entries, and it always passes its document.
    fn xml(&self) -> &'d Doc {
        self.doc
            .expect("directions, sounds and bar lines come with their document")
    }

    /// The bar label of measure `mi` for the report.
    fn bar(&self, mi: usize) -> Option<BarLabel> {
        Some(BarLabel::Label(self.labels[mi].clone()))
    }

    /// An event of the stream's part arena.
    fn ev(&self, st: StreamId, e: EvId) -> &Ev {
        &self.parts[self.streams[st].part].events[e]
    }

    fn ev_mut(&mut self, st: StreamId, e: EvId) -> &mut Ev {
        let p = self.streams[st].part;
        &mut self.parts[p].events[e]
    }

    /// `grid`: pads short parts, nominal and effective time per measure, lengths, pickup,
    /// labels, starts.
    pub fn grid(&mut self) {
        let n = self
            .parts
            .iter()
            .map(|p| p.measures.len())
            .max()
            .unwrap_or(0);
        for p in &mut self.parts {
            if p.measures.len() < n {
                let detail = if p.name.is_empty() { &p.pid } else { &p.name };
                self.report.add("part_length", None, Some(detail.as_str()));
                while p.measures.len() < n {
                    p.measures
                        .push(MeasureData::new((p.measures.len() + 1).to_string()));
                }
            }
        }
        self.n = n;
        // nominal time per measure (first time signature seen wins; parts should agree); one
        // inside a bar takes effect at the next bar line, where strict notation writes it
        let mut nominal = Vec::with_capacity(n);
        let mut cur = TimeSig {
            total: Q::ONE,
            spec: Some((vec![4], 4)),
            symbol: None,
        };
        let mut carried: Option<TimeSig> = None;
        for mi in 0..n {
            let at = |p: &PartData, start: bool| {
                p.measures[mi]
                    .attrs
                    .iter()
                    .filter_map(|a| match &a.value {
                        AttrValue::Time(t) if a.pos.is_zero() == start => Some(t.clone()),
                        _ => None,
                    })
                    .next_back()
            };
            let found = self.parts.iter().find_map(|p| at(p, true));
            if let Some(t) = found.or_else(|| carried.take()) {
                if t != cur {
                    self.time_changes.insert(mi, t.clone());
                }
                cur = t;
            }
            nominal.push(cur.clone());
            carried = self.parts.iter().find_map(|p| at(p, false));
            if carried.is_some() {
                self.report
                    .add("other", Some(BarLabel::Index(mi)), Some("time"));
            }
        }
        let lengths: Vec<Q> = (0..n)
            .map(|mi| {
                let l = self
                    .parts
                    .iter()
                    .map(|p| p.measures[mi].length)
                    .max()
                    .unwrap_or(Q::ZERO);
                if l.is_zero() {
                    nominal[mi].total
                } else {
                    l
                }
            })
            .collect();
        self.pickup = n > 1 && lengths[0] < nominal[0].total;
        self.labels = (0..n)
            .map(|mi| if self.pickup { mi } else { mi + 1 }.to_string())
            .collect();
        let mut starts = Vec::with_capacity(n);
        let mut t = Q::ZERO;
        for &l in &lengths {
            starts.push(t);
            t += l;
        }
        self.starts = starts;
        self.end = t;
        // effective \time per measure: irregular measures get their own signature, the last one
        // too (strict notation has no short last bar after a pickup)
        let mut eff = Vec::with_capacity(n);
        for mi in 0..n {
            let nom = &nominal[mi];
            let l = lengths[mi];
            if l == nom.total || (mi == 0 && self.pickup) {
                eff.push(nom.clone());
                continue;
            }
            let mut den: i128 = nom.spec.as_ref().map_or(4, |(_, d)| i128::from(*d));
            while (l * Q::int(den)).denom() != 1 && den < 128 {
                // bounded: a negative beat type would never end
                den = den.checked_mul(2).unwrap_or_else(|| {
                    bail(FailureCode::TooLarge, "a measure length is out of range")
                });
            }
            let whole = l * Q::int(den);
            if whole.denom() == 1 {
                let spec = (vec![to_i64(whole.numer())], to_i64(den));
                eff.push(TimeSig {
                    total: l,
                    spec: Some(spec),
                    symbol: None,
                });
                let bar = self.bar(mi);
                self.report.add("irregular_measure", bar, None);
            } else {
                eff.push(nom.clone());
                let bar = self.bar(mi);
                self.report.add("irregular_measure_unfixed", bar, None);
            }
        }
        self.nominal = nominal;
        self.lengths = lengths;
        self.eff = eff;
    }

    pub fn make_streams(&mut self) {
        for pi in 0..self.parts.len() {
            let percussion = self.parts[pi].percussion;
            let mut base = camel(&self.parts[pi].display);
            if base.is_empty() {
                base = if percussion { "drums" } else { "part" }.to_string();
            }
            if is_reserved(&base) || is_reserved(&lowercase(&base)) {
                base.push_str("Part");
            }
            let base = self.free(&base);
            self.bases.insert(base.clone());
            self.parts[pi].base = base.clone();
            // staff -> voice -> measures holding events
            let mut voices: BTreeMap<i64, BTreeMap<String, BTreeSet<usize>>> = BTreeMap::new();
            // a voice that moves between the staves -> the staff its stream belongs to
            let moving = self.moving_voices(pi);
            let mut count: HashMap<(i64, String), usize> = HashMap::new();
            {
                let p = &self.parts[pi];
                for (mi, md) in p.measures.iter().enumerate() {
                    for &e in &md.events {
                        let ev = &p.events[e];
                        let staff = moving.get(&ev.voice).copied().unwrap_or(ev.staff);
                        voices
                            .entry(staff)
                            .or_default()
                            .entry(ev.voice.clone())
                            .or_default()
                            .insert(mi);
                        *count.entry((staff, ev.voice.clone())).or_insert(0) += 1;
                    }
                }
            }
            let staves = voices.keys().copied().fold(self.parts[pi].staves, i64::max);
            self.parts[pi].staves = staves;
            self.parts[pi].stream_by = HashMap::new();
            self.parts[pi].staff_streams = BTreeMap::new();
            let lone: BTreeMap<String, BTreeSet<usize>> =
                BTreeMap::from([("1".to_string(), BTreeSet::new())]);
            for s in 1..=staves {
                let occupied = voices.get(&s).unwrap_or(&lone);
                let groups = voice_groups(occupied, |v| {
                    count.get(&(s, v.to_string())).copied().unwrap_or(0)
                });
                if groups.len() > 4 {
                    let name = self.parts[pi].name.clone();
                    self.report.add("voices_merged", None, Some(name.as_str()));
                }
                let mut sname = base.clone();
                if staves == 2 {
                    sname.push_str(if s == 1 { "Upper" } else { "Lower" });
                } else if staves > 2 {
                    sname.push_str("Staff");
                    sname.push_str(NUM_WORDS[s.min(16) as usize]);
                }
                let mut ids = Vec::new();
                for (i, vs) in groups.iter().take(4).enumerate() {
                    let wanted = if i == 0 {
                        sname.clone()
                    } else {
                        format!("{sname}Voice{}", NUM_WORDS[i + 1])
                    };
                    let name = self.unique(&wanted);
                    let id = self.streams.len();
                    self.streams.push(Stream {
                        name,
                        part: pi,
                        staff: s,
                        voice: vs[0].clone(),
                        primary: i == 0,
                        events: Vec::new(),
                        starts: BTreeMap::new(),
                        trailing: Vec::new(),
                        trailing_of: BTreeMap::new(),
                        lyrics: BTreeMap::new(),
                        drum: percussion,
                        onsets: Vec::new(),
                    });
                    ids.push(id);
                    for v in vs {
                        self.parts[pi].stream_by.insert((s, v.clone()), id);
                    }
                }
                if let Some(&last) = ids.last() {
                    for vs in groups.iter().skip(4) {
                        for v in vs {
                            self.parts[pi].stream_by.insert((s, v.clone()), last);
                        }
                    }
                }
                self.parts[pi].staff_streams.insert(s, ids);
            }
            for (v, home) in moving {
                let by = &mut self.parts[pi].stream_by;
                if let Some(&id) = by.get(&(home, v.clone())) {
                    by.insert((3 - home, v), id);
                }
            }
        }
    }

    /// A lower bound of the printed text's length, known once the streams exist: every
    /// stream prints `name.label = {  }` for every measure and refers to it once as
    /// `\name.label` in its assembly (the repeat plan covers each measure once); a drum voice
    /// after the first of its staff prints inside the first one's bars.
    pub fn printed_lower_bound(&self) -> usize {
        let labels = self
            .labels
            .iter()
            .map(String::len)
            .fold(0, usize::saturating_add);
        let printed = |st: &&Stream| {
            !st.drum
                || self.parts[st.part]
                    .staff_streams
                    .get(&st.staff)
                    .and_then(|sts| sts.first())
                    .is_none_or(|&first| self.streams[first].name == st.name)
        };
        self.streams.iter().filter(printed).fold(0, |total, st| {
            let bars = st
                .name
                .len()
                .saturating_add(5)
                .saturating_mul(2)
                .saturating_mul(self.n);
            total
                .saturating_add(bars)
                .saturating_add(labels.saturating_mul(2))
        })
    }

    /// `name`, else `name` with the first free number word appended (`nameTwo`, ...).
    fn free(&self, name: &str) -> String {
        let mut cand = name.to_string();
        let mut k = 2;
        while self.used.contains(&cand) || self.bases.contains(&cand) || is_reserved(&cand) {
            cand = if k < NUM_WORDS.len() {
                format!("{name}{}", NUM_WORDS[k])
            } else {
                format!("{name}{}", "X".repeat(k - 15))
            };
            k += 1;
        }
        cand
    }

    /// A name no other variable has (see `free`), marked as used.
    pub fn unique(&mut self, name: &str) -> String {
        let cand = if self.used.contains(name) || is_reserved(name) {
            self.free(name)
        } else {
            name.to_string()
        };
        self.used.insert(cand.clone());
        cand
    }

    pub fn fill_timelines(&mut self) {
        for pi in 0..self.parts.len() {
            for mi in 0..self.parts[pi].measures.len() {
                let p = &self.parts[pi];
                let mut per: HashMap<StreamId, Vec<EvId>> = HashMap::new();
                for &e in &p.measures[mi].events {
                    let ev = &p.events[e];
                    if let Some(&st) = p.stream_by.get(&(ev.staff, ev.voice.clone())) {
                        per.entry(st).or_default().push(e);
                    }
                }
                let staff_has: HashSet<i64> = per
                    .values()
                    .flatten()
                    .map(|&e| &p.events[e])
                    .filter(|ev| ev.kind != EvKind::Skip && !ev.hidden)
                    .map(|ev| ev.staff)
                    .collect();
                let order: Vec<(i64, Vec<StreamId>)> = p
                    .staff_streams
                    .iter()
                    .map(|(&s, sts)| (s, sts.clone()))
                    .collect();
                for (s, sts) in order {
                    for st in sts {
                        let evs = per.remove(&st).unwrap_or_default();
                        self.fill_measure(st, mi, evs, staff_has.contains(&s));
                    }
                }
            }
        }
    }

    /// Fills one measure of a stream with its events and skips.
    fn fill_measure(&mut self, st: StreamId, mi: usize, mut evs: Vec<EvId>, staff_busy: bool) {
        let l = self.lengths[mi];
        let start = self.starts[mi];
        let pi = self.streams[st].part;
        {
            let arena = &self.parts[pi].events;
            evs.sort_by_key(|&e| (arena[e].onset, arena[e].grace.is_none()));
        }
        let mut timed = Vec::new();
        let mut pending = Vec::new();
        for e in evs {
            if self.parts[pi].events[e].grace.is_some() {
                pending.push(e);
                continue;
            }
            self.parts[pi].events[e].graces = std::mem::take(&mut pending);
            timed.push(e);
        }
        let several = timed.len() > 1;
        let mut out = Vec::new();
        let mut t = Q::ZERO;
        for e in timed {
            let onset = self.parts[pi].events[e].onset;
            if onset < t {
                let bar = self.bar(mi);
                self.report.add("voice_overlap", bar, None);
                continue;
            }
            if onset > t {
                out.push(self.skip(mi, t, onset - t, st));
            }
            let ev = &mut self.parts[pi].events[e];
            if ev.cue || ev.hidden {
                // keeps its written value and tuplet membership: s8 inside \tuplet 3/2 { }
                ev.kind = EvKind::Skip;
                ev.heads.clear();
                ev.post.clear();
                ev.slurs.clear();
                ev.lyrics.clear();
                ev.beam = None;
                ev.tremolo = None;
            }
            if ev.kind == EvKind::Mrest && several {
                ev.kind = EvKind::Rest;
            }
            t = ev.onset + ev.dur;
            out.push(e);
        }
        if !pending.is_empty() {
            // grace notes at the end of a bar: lead into the next bar's first note
            let holder = self.skip(mi, t, Q::ZERO, st);
            let ev = &mut self.parts[pi].events[holder];
            ev.graces = pending;
            if t < l {
                ev.dur = l - t;
                t = l;
            }
            out.push(holder);
        }
        if out.is_empty() {
            let s = &self.streams[st];
            let kind = if s.primary && !staff_busy {
                EvKind::Mrest
            } else {
                EvKind::Skip
            };
            let ev = Ev::new(kind, s.staff, &s.voice, mi, Q::ZERO, l);
            self.parts[pi].events.push(ev);
            out.push(self.parts[pi].events.len() - 1);
        } else if t < l {
            out.push(self.skip(mi, t, l - t, st));
        }
        for &e in &out {
            let ev = &mut self.parts[pi].events[e];
            ev.gpos = start + ev.onset;
        }
        self.streams[st].events.extend(out);
    }

    /// A new skip event in the stream's part arena.
    fn skip(&mut self, mi: usize, onset: Q, dur: Q, st: StreamId) -> EvId {
        let s = &self.streams[st];
        let ev = Ev::new(EvKind::Skip, s.staff, &s.voice, mi, onset, dur);
        let arena = &mut self.parts[s.part].events;
        arena.push(ev);
        arena.len() - 1
    }

    /// The stream's event onsets (cached).
    fn index(&mut self, st: StreamId) -> &[Q] {
        let s = &self.streams[st];
        if s.onsets.len() != s.events.len() {
            let arena = &self.parts[s.part].events;
            let onsets = s.events.iter().map(|&e| arena[e].gpos).collect();
            self.streams[st].onsets = onsets;
        }
        &self.streams[st].onsets
    }

    /// `event_at`: the event carrying a post-event at `gpos`, and its position in the stream.
    pub fn event_at(&mut self, st: StreamId, gpos: Q) -> (EvId, usize) {
        let mut i = bisect_right(self.index(st), gpos).saturating_sub(1);
        let s = &self.streams[st];
        let ev = &self.parts[s.part].events[s.events[i]];
        if ev.gpos + ev.dur <= gpos && i + 1 < s.events.len() {
            i += 1;
        }
        (s.events[i], i)
    }

    /// `event_from`: the first event starting at or after `gpos`.
    pub fn event_from(&mut self, st: StreamId, gpos: Q) -> Option<EvId> {
        let i = bisect_left(self.index(st), gpos);
        self.streams[st].events.get(i).copied()
    }

    /// `insert_before`. An item with no event at or after it (a clef, key, mark or octave
    /// sign after the last note) is dropped: strict notation writes none there
    /// (`bar.placement`), and nothing follows for it to act on. A tempo never comes here
    /// without an event at its moment (`place_tempos`).
    pub fn insert_before(&mut self, st: StreamId, gpos: Q, item: Item) {
        let Some(e) = self.event_from(st, gpos) else {
            return;
        };
        let ev = self.ev(st, e);
        if ev.gpos == self.starts[ev.measure] && ev.onset.is_zero() && gpos <= ev.gpos {
            let m = ev.measure;
            self.streams[st].starts.entry(m).or_default().push(item);
        } else {
            self.ev_mut(st, e).pre.push(item);
        }
    }

    pub fn stream_for(&self, p: PartId, staff: i64, voice: &str) -> StreamId {
        let pd = &self.parts[p];
        if !voice.is_empty() {
            if let Some(&st) = pd.stream_by.get(&(staff, voice.to_string())) {
                return st;
            }
        }
        match pd.staff_streams.get(&staff) {
            Some(sts) if !sts.is_empty() => sts[0],
            _ => {
                let first = pd
                    .staff_streams
                    .values()
                    .next()
                    .expect("every part has a staff");
                first[0]
            }
        }
    }
}

/// A count or length the score's `\time` holds as i64; beyond: `too_large`.
fn to_i64(v: i128) -> i64 {
    i64::try_from(v)
        .unwrap_or_else(|_| bail(FailureCode::TooLarge, "a measure length is out of range"))
}

/// The index after the last element `<= x`, by binary search with the midpoints of
/// CPython's `bisect.bisect_right` (the onsets need not be sorted, so the probe order matters).
fn bisect_right(a: &[Q], x: Q) -> usize {
    let (mut lo, mut hi) = (0, a.len());
    while lo < hi {
        let mid = (lo + hi) / 2;
        if x < a[mid] {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    lo
}

/// The index of the first element `>= x`, probed as CPython's `bisect.bisect_left`.
fn bisect_left(a: &[Q], x: Q) -> usize {
    let (mut lo, mut hi) = (0, a.len());
    while lo < hi {
        let mid = (lo + hi) / 2;
        if a[mid] < x {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo
}

/// Voice numbers of one staff grouped into streams.
///
/// Voices that never share a measure share a stream: exporters number the voices of every
/// short polyphonic passage anew, so a staff can carry many more voice numbers than
/// simultaneous voices. Busiest voices are placed first; streams are ordered by their lowest
/// voice number (the first is the staff's primary voice).
pub fn voice_groups(
    occupied: &BTreeMap<String, BTreeSet<usize>>,
    weight: impl Fn(&str) -> usize,
) -> Vec<Vec<String>> {
    let number = |v: &str| int_or(Some(v), 99);
    let mut order: Vec<(std::cmp::Reverse<usize>, i64, &String)> = occupied
        .keys()
        .map(|v| (std::cmp::Reverse(weight(v.as_str())), number(v.as_str()), v))
        .collect();
    order.sort();
    let mut groups: Vec<(Vec<String>, BTreeSet<usize>)> = Vec::new();
    for (_, _, v) in order {
        let ms = &occupied[v];
        match groups.iter_mut().find(|g| g.1.is_disjoint(ms)) {
            None => groups.push((vec![v.clone()], ms.clone())),
            Some(g) => {
                g.0.push(v.clone());
                g.1.extend(ms.iter().copied());
            }
        }
    }
    let mut out: Vec<Vec<String>> = groups
        .into_iter()
        .map(|(mut vs, _)| {
            vs.sort_by_cached_key(|v| (number(v), v.clone()));
            vs
        })
        .collect();
    out.sort_by_cached_key(|vs| (number(&vs[0]), vs[0].clone()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use ariolos_score::model::{
        Alter, Base, BeamSide, Clef, Key, Pitch, Post, SlurSide, Step, Time, Top,
    };
    use ariolos_score::printer::{items_text, render};

    use crate::pitch::Spelled;
    use crate::types::{Attr, Dir, Head, Lyric, Slur, Written};
    use crate::xml::{parse_xml, ElId};

    fn q(n: i128, d: i128) -> Q {
        Q::new(n, d)
    }

    fn doc(text: &str) -> Doc {
        parse_xml(text).expect("test XML")
    }

    /// The root's children in order.
    fn children(doc: &Doc) -> Vec<ElId> {
        doc.el(doc.root()).children().map(|e| e.id()).collect()
    }

    fn part(pid: &str, display: &str, n: usize) -> PartData {
        let mut p = PartData::new(pid.to_string());
        p.name = display.to_string();
        p.display = display.to_string();
        p.instrument = "flute".to_string();
        for i in 0..n {
            p.measures.push(MeasureData::new((i + 1).to_string()));
        }
        p
    }

    /// A c' in measure `mi` of voice `voice`, written `base` when given.
    fn note(p: &mut PartData, mi: usize, onset: Q, dur: Q, voice: &str, base: Option<u8>) -> EvId {
        let mut ev = Ev::new(EvKind::Note, 1, voice, mi, onset, dur);
        ev.heads.push(Head {
            pitch: Some(Spelled {
                step: Step::C,
                halves: 0,
                octave: 4,
            }),
            key: 60,
            ..Head::default()
        });
        ev.written = base.map(|b| Written {
            base: Base::Fraction(b),
            dots: 0,
        });
        p.events.push(ev);
        let id = p.events.len() - 1;
        let m = &mut p.measures[mi];
        m.events.push(id);
        m.length = m.length.max(onset + dur);
        id
    }

    fn attr(pos: Q, staff: Option<i64>, value: AttrValue, transpose: Option<(i64, i64)>) -> Attr {
        Attr {
            pos,
            staff,
            value,
            transpose,
        }
    }

    fn time(total: Q, num: i64, den: i64) -> AttrValue {
        AttrValue::Time(TimeSig {
            total,
            spec: Some((vec![num], den)),
            symbol: None,
        })
    }

    fn built<'d>(doc: &'d Doc, parts: Vec<PartData>) -> Builder<'d> {
        let mut b = Builder::new(
            Some(doc),
            Report::new(),
            parts,
            Vec::new(),
            "MusicXML".into(),
        );
        b.grid();
        b.make_streams();
        b.fill_timelines();
        b
    }

    fn bar_text(b: &mut Builder<'_>, st: StreamId, mi: usize) -> String {
        let evs: Vec<EvId> = b.streams[st]
            .events
            .iter()
            .copied()
            .filter(|&e| b.ev(st, e).measure == mi)
            .collect();
        items_text(&b.bar_items(st, mi, &evs)).expect("printable")
    }

    fn timeline(b: &Builder<'_>, st: StreamId) -> Vec<(EvKind, String, String)> {
        b.streams[st]
            .events
            .iter()
            .map(|&e| {
                let ev = b.ev(st, e);
                (ev.kind, ev.gpos.to_string(), ev.dur.to_string())
            })
            .collect()
    }

    /// (code, bars, details) of the report.
    fn report(b: &Builder<'_>) -> Vec<(String, Vec<String>, Vec<String>)> {
        b.report
            .as_list()
            .into_iter()
            .map(|e| {
                let bars = e
                    .bars
                    .iter()
                    .map(|b| match b {
                        BarLabel::Label(l) => l.clone(),
                        BarLabel::Index(i) => i.to_string(),
                    })
                    .collect();
                (e.code, bars, e.details)
            })
            .collect()
    }

    fn entry(code: &str, bars: &[&str], details: &[&str]) -> (String, Vec<String>, Vec<String>) {
        let own = |v: &[&str]| v.iter().map(|s| s.to_string()).collect();
        (code.to_string(), own(bars), own(details))
    }

    #[test]
    fn grid_pickup_gaps_and_empty_measures() {
        let d = doc("<r/>");
        let mut p = part("P1", "Flute", 3);
        p.measures[0]
            .attrs
            .push(attr(Q::ZERO, None, time(Q::ONE, 4, 4), None));
        note(&mut p, 0, Q::ZERO, q(1, 4), "1", None);
        note(&mut p, 1, Q::ZERO, q(1, 2), "1", None);
        note(&mut p, 1, q(3, 4), q(1, 4), "1", None);
        let mut b = built(&d, vec![p]);
        assert!(b.pickup);
        assert_eq!(b.labels, ["0", "1", "2"]);
        assert_eq!(b.starts, [Q::ZERO, q(1, 4), q(5, 4)]);
        assert_eq!(b.end, q(9, 4));
        let row = |k, g: &str, d: &str| (k, g.to_string(), d.to_string());
        assert_eq!(
            timeline(&b, 0),
            [
                row(EvKind::Note, "0", "1/4"),
                row(EvKind::Note, "1/4", "1/2"),
                row(EvKind::Skip, "3/4", "1/4"),
                row(EvKind::Note, "1", "1/4"),
                row(EvKind::Mrest, "5/4", "1"),
            ]
        );
        b.apply_attributes();
        let bars: Vec<String> = (0..3).map(|mi| bar_text(&mut b, 0, mi)).collect();
        assert_eq!(bars, ["\\time 4/4 \\partial 4 c'4", "c'2 s4 c'4", "R1"]);
        assert!(report(&b).is_empty());
    }

    #[test]
    fn irregular_inner_measures_get_their_own_time() {
        let d = doc("<r/>");
        let mut p = part("P1", "Flute", 4);
        p.measures[0]
            .attrs
            .push(attr(Q::ZERO, None, time(q(3, 4), 3, 4), None));
        for (mi, l) in [q(3, 4), q(1, 2), q(5, 12), q(3, 4)]
            .into_iter()
            .enumerate()
        {
            note(&mut p, mi, Q::ZERO, l, "1", None);
        }
        let b = built(&d, vec![p]);
        assert_eq!(b.labels, ["1", "2", "3", "4"]);
        assert_eq!(
            b.eff[1],
            TimeSig {
                total: q(1, 2),
                spec: Some((vec![2], 4)),
                symbol: None
            }
        );
        assert_eq!(b.eff[2], b.nominal[2]);
        assert_eq!(
            report(&b),
            [
                entry("irregular_measure", &["2"], &[]),
                entry("irregular_measure_unfixed", &["3"], &[]),
            ]
        );
    }

    #[test]
    fn a_short_last_bar_gets_its_own_time_and_a_mid_bar_time_waits_for_the_bar_line() {
        // A quarter pickup, a full bar and a last bar of three quarters.
        let d = doc("<r/>");
        let mut p = part("P1", "Flute", 3);
        p.measures[0]
            .attrs
            .push(attr(Q::ZERO, None, time(Q::ONE, 4, 4), None));
        for (mi, l) in [q(1, 4), Q::ONE, q(3, 4)].into_iter().enumerate() {
            note(&mut p, mi, Q::ZERO, l, "1", None);
        }
        let b = built(&d, vec![p]);
        assert!(b.pickup);
        assert_eq!(b.eff[0], b.nominal[0]);
        assert_eq!(
            b.eff[2],
            TimeSig {
                total: q(3, 4),
                spec: Some((vec![3], 4)),
                symbol: None
            }
        );
        assert_eq!(report(&b), [entry("irregular_measure", &["2"], &[])]);
        // A 3/4 written at the third quarter of bar 1 rules from bar 2.
        let mut p = part("P1", "Flute", 2);
        p.measures[0]
            .attrs
            .push(attr(Q::ZERO, None, time(Q::ONE, 4, 4), None));
        p.measures[0]
            .attrs
            .push(attr(q(1, 2), None, time(q(3, 4), 3, 4), None));
        note(&mut p, 0, Q::ZERO, Q::ONE, "1", None);
        note(&mut p, 1, Q::ZERO, q(3, 4), "1", None);
        let mut b = built(&d, vec![p]);
        b.report = b.report.relabel(&b.labels);
        assert_eq!(b.nominal[1].total, q(3, 4));
        assert_eq!(b.eff[1], b.nominal[1]);
        assert_eq!(report(&b), [entry("other", &["1"], &["time"])]);
    }

    #[test]
    fn overlapping_voices_get_streams_and_reserved_names_a_suffix() {
        let d = doc("<r/>");
        let mut p = part("P1", "Flute", 1);
        note(&mut p, 0, Q::ZERO, q(1, 2), "1", None);
        note(&mut p, 0, Q::ZERO, Q::ONE, "2", None);
        let mut t = part("P2", "Tempo", 1);
        note(&mut t, 0, Q::ZERO, Q::ONE, "1", None);
        let b = built(&d, vec![p, t]);
        let names: Vec<&str> = b.streams.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["flute", "fluteVoiceTwo", "tempoPart"]);
        assert_eq!(b.parts[1].base, "tempoPart");
        let row = |k, g: &str, d: &str| (k, g.to_string(), d.to_string());
        assert_eq!(
            timeline(&b, 0),
            [
                row(EvKind::Note, "0", "1/2"),
                row(EvKind::Skip, "1/2", "1/2")
            ]
        );
        assert_eq!(timeline(&b, 1), [row(EvKind::Note, "0", "1")]);
    }

    #[test]
    fn keys_and_clefs_at_sounding_pitch() {
        let d = doc("<r/>");
        // a bass clarinet: written D major, a major ninth lower
        let tr = Some((-8, -14));
        let mut p = part("P1", "Bass Clarinet", 1);
        let key = AttrValue::Key {
            fifths: 2,
            mode: "major".into(),
        };
        let clef = AttrValue::Clef {
            sign: "G".into(),
            line: Some(2),
            octave_change: 0,
        };
        let transpose = AttrValue::Transpose {
            diatonic: -8,
            chromatic: -14,
        };
        p.measures[0].attrs = vec![
            attr(Q::ZERO, None, key, tr),
            attr(Q::ZERO, Some(1), clef, tr),
            attr(Q::ZERO, None, transpose, tr),
        ];
        note(&mut p, 0, Q::ZERO, Q::ONE, "1", None);
        // a contrabass without a clef, back to no transposition in bar 2; a clarinet in Bb
        // without a clef keeps LilyPond's treble
        let mut cb = part("P2", "Contrabass", 2);
        let octave = AttrValue::Transpose {
            diatonic: -7,
            chromatic: -12,
        };
        let back = AttrValue::Transpose {
            diatonic: 0,
            chromatic: 0,
        };
        cb.measures[0].attrs = vec![attr(Q::ZERO, None, octave, Some((-7, -12)))];
        cb.measures[1].attrs = vec![attr(Q::ZERO, None, back, Some((0, 0)))];
        note(&mut cb, 0, Q::ZERO, Q::ONE, "1", None);
        note(&mut cb, 1, Q::ZERO, Q::ONE, "1", None);
        let mut cl = part("P3", "Clarinet", 2);
        let bflat = AttrValue::Transpose {
            diatonic: -1,
            chromatic: -2,
        };
        cl.measures[0].attrs = vec![attr(Q::ZERO, None, bflat, Some((-1, -2)))];
        note(&mut cl, 0, Q::ZERO, Q::ONE, "1", None);
        note(&mut cl, 1, Q::ZERO, Q::ONE, "1", None);
        let mut b = built(&d, vec![p, cb, cl]);
        b.apply_attributes();
        let clef_item = |v: &str| Item::Clef(Clef { value: v.into() });
        let four = Item::Time(Time {
            value: "4/4".into(),
        });
        let c_major = Item::Key(Key {
            tonic: Pitch {
                step: Step::C,
                alter: Alter::from_halves(0).unwrap(),
                octave: None,
            },
            mode: "major".into(),
        });
        assert_eq!(
            b.streams[0].starts[&0],
            [four.clone(), c_major, clef_item("treble_8")]
        );
        assert_eq!(
            b.streams[1].starts[&0],
            [four.clone(), clef_item("treble_8")]
        );
        assert_eq!(b.streams[1].starts[&1], [clef_item("treble")]);
        assert_eq!(b.streams[2].starts[&0], [four]);
        assert!(!b.streams[2].starts.contains_key(&1));
    }

    #[test]
    fn a_transposition_in_a_later_attributes_element_applies_to_its_position() {
        let d = doc("<r/>");
        let key = |fifths| AttrValue::Key {
            fifths,
            mode: "major".into(),
        };
        let clef = |sign: &str| AttrValue::Clef {
            sign: sign.into(),
            line: None,
            octave_change: 0,
        };
        let transpose = |diatonic, chromatic| AttrValue::Transpose {
            diatonic,
            chromatic,
        };
        // key and clef in one <attributes>, the transposition in the next one
        let mut a = part("P1", "Bass Clarinet", 1);
        a.measures[0].attrs = vec![
            attr(Q::ZERO, None, key(2), None),
            attr(Q::ZERO, Some(1), clef("G"), None),
            attr(Q::ZERO, None, transpose(-8, -14), Some((-8, -14))),
        ];
        note(&mut a, 0, Q::ZERO, Q::ONE, "1", None);
        // the transposition first, the clef in the next <attributes>
        let mut c = part("P2", "Contrabass", 1);
        c.measures[0].attrs = vec![
            attr(Q::ZERO, None, transpose(-7, -12), Some((-7, -12))),
            attr(Q::ZERO, Some(1), clef("F"), Some((-7, -12))),
        ];
        note(&mut c, 0, Q::ZERO, Q::ONE, "1", None);
        let mut b = built(&d, vec![a, c]);
        b.apply_attributes();
        let clef_item = |v: &str| Item::Clef(Clef { value: v.into() });
        let four = Item::Time(Time {
            value: "4/4".into(),
        });
        let c_major = Item::Key(Key {
            tonic: Pitch {
                step: Step::C,
                alter: Alter::from_halves(0).unwrap(),
                octave: None,
            },
            mode: "major".into(),
        });
        assert_eq!(
            b.streams[0].starts[&0],
            [four.clone(), c_major, clef_item("treble_8")]
        );
        assert_eq!(b.streams[1].starts[&0], [four, clef_item("bass_8")]);
    }

    #[test]
    fn the_octave_rule_covers_every_staff_and_skips_percussion() {
        let d = doc("<r/>");
        let clef = |sign: &str| AttrValue::Clef {
            sign: sign.into(),
            line: None,
            octave_change: 0,
        };
        let transpose = |diatonic, chromatic| AttrValue::Transpose {
            diatonic,
            chromatic,
        };
        let mut drums = part("P1", "Drums", 1);
        drums.percussion = true;
        drums.measures[0].attrs = vec![
            attr(Q::ZERO, Some(1), clef("percussion"), Some((-7, -12))),
            attr(Q::ZERO, None, transpose(-7, -12), Some((-7, -12))),
        ];
        note(&mut drums, 0, Q::ZERO, Q::ONE, "1", None);
        // <double/> on a two-staff part, gone in bar 2
        let mut keys = part("P2", "Low Keys", 2);
        keys.staves = 2;
        keys.measures[0].attrs = vec![
            attr(Q::ZERO, Some(1), clef("G"), Some((-7, -12))),
            attr(Q::ZERO, Some(2), clef("F"), Some((-7, -12))),
            attr(Q::ZERO, None, transpose(-7, -12), Some((-7, -12))),
        ];
        keys.measures[1].attrs = vec![attr(Q::ZERO, None, transpose(0, 0), Some((0, 0)))];
        for mi in 0..2 {
            note(&mut keys, mi, Q::ZERO, Q::ONE, "1", None);
            let mut low = Ev::new(EvKind::Note, 2, "5", mi, Q::ZERO, Q::ONE);
            low.heads.push(Head {
                pitch: Some(Spelled {
                    step: Step::C,
                    halves: 0,
                    octave: 3,
                }),
                key: 48,
                ..Head::default()
            });
            keys.events.push(low);
            let id = keys.events.len() - 1;
            keys.measures[mi].events.push(id);
        }
        let mut b = built(&d, vec![drums, keys]);
        b.apply_attributes();
        let clef_item = |v: &str| Item::Clef(Clef { value: v.into() });
        let four = Item::Time(Time {
            value: "4/4".into(),
        });
        let names: Vec<&str> = b.streams.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["drumsPart", "lowKeysUpper", "lowKeysLower"]);
        assert_eq!(b.streams[0].starts[&0], std::slice::from_ref(&four));
        assert_eq!(
            b.streams[1].starts[&0],
            [four.clone(), clef_item("treble_8")]
        );
        assert_eq!(b.streams[2].starts[&0], [four, clef_item("bass_8")]);
        assert_eq!(b.streams[1].starts[&1], [clef_item("treble")]);
        assert_eq!(b.streams[2].starts[&1], [clef_item("bass")]);
    }

    #[test]
    fn slurs_beams_and_ties_are_resolved() {
        let d = doc("<r/>");
        let mut p = part("P1", "Flute", 1);
        let n1 = note(&mut p, 0, Q::ZERO, q(1, 8), "1", Some(8));
        let n2 = note(&mut p, 0, q(1, 8), q(1, 8), "1", Some(8));
        let n3 = note(&mut p, 0, q(1, 4), q(1, 4), "1", Some(4));
        let slur = |start, number: &str| Slur {
            start,
            number: number.into(),
        };
        p.events[n1].beam = Some("begin".into());
        p.events[n1].slurs = vec![slur(true, "1")];
        p.events[n1].heads[0].tie_start = true;
        p.events[n2].beam = Some("end".into());
        p.events[n2].slurs = vec![slur(false, "1")];
        p.events[n3].slurs = vec![slur(true, "2")];
        let mut b = built(&d, vec![p]);
        b.apply_attributes();
        b.resolve_spanners();
        let posts: Vec<Vec<Post>> = [n1, n2, n3]
            .iter()
            .map(|&e| b.ev(0, e).post.clone())
            .collect();
        let beam = |value| Post::Beam { value };
        let sl = |value| Post::Slur { value, dir: None };
        assert_eq!(
            posts,
            [
                vec![beam(BeamSide::Open), sl(SlurSide::Open)],
                vec![beam(BeamSide::Close), sl(SlurSide::Close)],
                vec![],
            ]
        );
        // the next note has the key but no tie stop: the tie is dropped
        assert!(!b.ev(0, n1).heads[0].tie_start);
        // the one bar, shorter than 4/4, gets its own time
        assert_eq!(bar_text(&mut b, 0, 0), "\\time 2/4 c'8[( c'8]) c'4");
        assert_eq!(
            report(&b),
            [
                entry("irregular_measure", &["1"], &[]),
                entry("slur_unmatched", &["1"], &[])
            ]
        );
    }

    #[test]
    fn tuplets_group_and_odd_lengths_split_with_ties() {
        let d = doc("<r/>");
        let mut p = part("P1", "Flute", 1);
        for i in 0..3 {
            let e = note(&mut p, 0, q(i, 12), q(1, 12), "1", Some(8));
            p.events[e].tm = Some((3, 2));
            p.events[e].tup_start = i == 0;
            p.events[e].tup_stop = i == 2;
        }
        note(&mut p, 0, q(1, 4), q(5, 8), "1", None);
        let mut b = built(&d, vec![p]);
        b.apply_attributes();
        assert_eq!(
            bar_text(&mut b, 0, 0),
            "\\time 7/8 \\tuplet 3/2 { c'8 c'8 c'8 } c'2~ c'8"
        );
        assert_eq!(report(&b), [entry("irregular_measure", &["1"], &[])]);
    }

    #[test]
    fn repeats_with_endings_and_bar_lines() {
        let d = doc(concat!(
            "<r>",
            "<barline location=\"left\"><repeat direction=\"forward\"/></barline>",
            "<barline location=\"left\"><ending number=\"1\" type=\"start\"/></barline>",
            "<barline location=\"right\"><ending number=\"1\" type=\"stop\"/>",
            "<repeat direction=\"backward\"/></barline>",
            "<barline location=\"left\"><ending number=\"2\" type=\"start\"/></barline>",
            "<barline location=\"right\"><bar-style>light-heavy</bar-style>",
            "<ending number=\"2\" type=\"discontinue\"/></barline>",
            "</r>"
        ));
        let bl = children(&d);
        let mut p = part("P1", "Flute", 4);
        for mi in 0..4 {
            note(&mut p, mi, Q::ZERO, Q::ONE, "1", None);
        }
        let side = |s: &str, e: ElId| (s.to_string(), e);
        p.measures[1].barlines = vec![side("left", bl[0])];
        p.measures[2].barlines = vec![side("left", bl[1]), side("right", bl[2])];
        p.measures[3].barlines = vec![side("left", bl[3]), side("right", bl[4])];
        let mut b = built(&d, vec![p]);
        b.repeat_plan();
        assert_eq!(
            b.segments,
            [
                Segment::Bars(vec![0]),
                Segment::Repeat {
                    count: 2,
                    body: vec![1],
                    alternatives: Some(vec![vec![2], vec![3]]),
                },
            ]
        );
        let Top::Assign(a) = b.assembly(0) else {
            panic!("an assign")
        };
        assert_eq!(a.name, "flute");
        // the final bar line follows the repeat: strict notation writes no `\bar` at the end
        // of an ending (`repeat.bounds`)
        assert_eq!(
            render(&a.value, 0).unwrap(),
            "{\n  \\flute.1 |\n  \\repeat volta 2 { \\flute.2 | } \\alternative { { \\flute.3 | } \
             { \\flute.4 | } }\n  \\bar \"|.\"\n}"
        );
    }

    #[test]
    fn lyrics_under_a_slur_ignore_melismata() {
        let d = doc("<r/>");
        let mut p = part("P1", "Flute", 1);
        let lyric = |t: &str, syl: &str| Lyric {
            texts: vec![t.into()],
            syllabic: syl.into(),
            extend: false,
            stanza: None,
            name_order: None,
        };
        let a = note(&mut p, 0, Q::ZERO, q(1, 4), "1", None);
        p.events[a].lyrics.insert("1".into(), lyric("Hel", "begin"));
        p.events[a].post = vec![Post::Slur {
            value: SlurSide::Open,
            dir: None,
        }];
        let c = note(&mut p, 0, q(1, 4), q(1, 4), "1", None);
        p.events[c].lyrics.insert("1".into(), lyric("lo", "end"));
        p.events[c].post = vec![Post::Slur {
            value: SlurSide::Close,
            dir: None,
        }];
        note(&mut p, 0, q(1, 2), q(1, 2), "1", None);
        let mut b = built(&d, vec![p]);
        let vars = b.lyrics();
        assert_eq!(vars.len(), 1);
        let Top::Assign(v) = &vars[0] else {
            panic!("an assign")
        };
        assert_eq!(v.name, "fluteVerseOne");
        assert_eq!(
            render(&v.value, 0).unwrap(),
            "\\lyricmode { \\set ignoreMelismata = ##t Hel -- lo }"
        );
        assert_eq!(b.streams[0].lyrics["1"], "fluteVerseOne");
    }

    #[test]
    fn directions_place_tempo_marks_and_post_events() {
        let d = doc(concat!(
            "<r><direction placement=\"above\">",
            "<direction-type><words>Allegro</words></direction-type>",
            "<direction-type><words>dolce</words></direction-type>",
            "<direction-type><metronome><beat-unit>quarter</beat-unit><beat-unit-dot/>",
            "<per-minute>72.5</per-minute></metronome></direction-type>",
            "<direction-type><wedge type=\"crescendo\"/></direction-type>",
            "<direction-type><rehearsal>A</rehearsal></direction-type>",
            "<direction-type><pedal type=\"change\"/></direction-type>",
            "<direction-type><octave-shift type=\"down\" size=\"15\"/></direction-type>",
            "<direction-type><harp-pedals/></direction-type>",
            "<direction-type><foo/></direction-type>",
            "<sound dacapo=\"yes\"/></direction>",
            "<direction><direction-type><wedge type=\"stop\"/></direction-type>",
            "<direction-type><segno/></direction-type></direction>",
            "<sound tempo=\"96\"/></r>"
        ));
        let els = children(&d);
        let mut p = part("P1", "Flute", 1);
        note(&mut p, 0, Q::ZERO, q(1, 2), "1", None);
        note(&mut p, 0, q(1, 2), q(1, 2), "1", None);
        let dir = |pos, placement: &str, el| Dir {
            pos,
            staff: 1,
            voice: String::new(),
            placement: placement.into(),
            el,
            measure: 0,
            after_grace: None,
        };
        p.measures[0].dirs = vec![dir(Q::ZERO, "above", els[0]), dir(q(1, 4), "", els[1])];
        p.measures[0].sounds = vec![(q(1, 2), els[2])];
        let mut b = built(&d, vec![p]);
        b.apply_attributes();
        b.apply_directions();
        // the rehearsal mark a section label at the bar's start; the segno one sign before the
        // bar's reference in the assembly (strict notation writes it only there)
        assert_eq!(
            bar_text(&mut b, 0, 0),
            "\\time 4/4 \\tempo \"Allegro\" 4. = 72 \\sectionLabel \"A\" \\ottava #2 \
             c'2\\<\\sustainOff\\sustainOn^\"dolce\" \\tempo 4 = 96 c'2\\!"
        );
        let signs = b.bar_signs();
        assert_eq!(signs.keys().collect::<Vec<_>>(), [&0]);
        assert!(
            matches!(&signs[&0][..], [Item::Verbatim(v)] if v.lily == "\\segnoMark 1"),
            "{signs:?}"
        );
        assert_eq!(
            report(&b),
            [
                entry("direction", &["1"], &["harp-pedals"]),
                entry("navigation", &["1"], &["dacapo"]),
                entry("other", &["1"], &["direction/foo"]),
            ]
        );
    }

    fn occ(entries: &[(&str, &[usize])]) -> BTreeMap<String, BTreeSet<usize>> {
        entries
            .iter()
            .map(|(v, ms)| (v.to_string(), ms.iter().copied().collect()))
            .collect()
    }

    #[test]
    fn voices_that_never_meet_share_a_stream() {
        // voice 3 and 5 never share a measure with voice 2; 1 is everywhere
        let o = occ(&[("1", &[0, 1, 2]), ("2", &[0]), ("3", &[1]), ("5", &[2])]);
        let w = |v: &str| match v {
            "1" => 9,
            "2" => 3,
            _ => 1,
        };
        assert_eq!(voice_groups(&o, w), vec![vec!["1"], vec!["2", "3", "5"]]);
    }

    #[test]
    fn busiest_voice_is_placed_first_and_groups_sort_by_lowest_number() {
        let o = occ(&[("1", &[0]), ("2", &[0, 1]), ("x", &[1])]);
        // "2" is the busiest and takes measures 0 and 1; "1" and "x" overlap it and form
        // their own group, ordered by number with the non-numeric voice as 99
        let w = |v: &str| if v == "2" { 5 } else { 1 };
        assert_eq!(voice_groups(&o, w), vec![vec!["1", "x"], vec!["2"]]);
        let lone = occ(&[("1", &[])]);
        assert_eq!(voice_groups(&lone, |_| 0), vec![vec!["1"]]);
    }

    #[test]
    fn bisect_left_and_right() {
        let a: Vec<Q> = [0, 1, 1, 3].iter().map(|&n| Q::int(n)).collect();
        assert_eq!(bisect_right(&a, Q::int(1)), 3);
        assert_eq!(bisect_left(&a, Q::int(1)), 1);
        assert_eq!(bisect_right(&a, Q::int(-1)), 0);
        assert_eq!(bisect_left(&a, Q::int(4)), 4);
        // unsorted input: [2, 0, 1] for x=1 -> right 3, left 2
        let u: Vec<Q> = [2, 0, 1].iter().map(|&n| Q::int(n)).collect();
        assert_eq!(bisect_right(&u, Q::int(1)), 3);
        assert_eq!(bisect_left(&u, Q::int(1)), 2);
    }
}
