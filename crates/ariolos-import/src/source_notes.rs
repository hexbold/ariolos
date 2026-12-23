//! Per part the sounding notes the source states, for the note
//! check.

use std::collections::HashSet;

use crate::builder::Builder;
use crate::num::Q;
use crate::result::SourceNote;
use crate::types::{Ev, EvKind};

/// Part id -> notes, in part order; reads the events as the builder left them (cue and
/// hidden events are skips by then, tie starts another voice ends are dropped).
///
/// Per timed note head (one per key): onset, key, duration, `short` when LilyPond may play
/// it shorter (articulation, a grace note taking its time, a zero-length item after it).
/// Grace heads sit at the onset of their main note (the next timed event of the voice).
pub fn source_notes(b: &Builder<'_>) -> Vec<(String, Vec<SourceNote>)> {
    let mut out = Vec::with_capacity(b.parts.len());
    for p in &b.parts {
        let ev = |e: &usize| -> &Ev { &p.events[*e] };
        let mut notes = Vec::new();
        let mut grace_at: HashSet<(i64, &str, Q)> = HashSet::new();
        for (mi, md) in p.measures.iter().enumerate() {
            for e in md.events.iter().map(ev) {
                if e.grace.is_some() {
                    grace_at.insert((e.staff, e.voice.as_str(), b.starts[mi] + e.onset));
                }
            }
        }
        for (mi, md) in p.measures.iter().enumerate() {
            let start = b.starts[mi];
            let label = &b.labels[mi];
            let mut timed: Vec<&Ev> = md
                .events
                .iter()
                .map(ev)
                .filter(|e| e.grace.is_none())
                .collect();
            timed.sort_by_key(|e| e.onset);
            for e in md.events.iter().map(ev) {
                if e.kind != EvKind::Note || e.cue {
                    continue;
                }
                if e.grace.is_some() {
                    let main = timed
                        .iter()
                        .find(|t| t.onset >= e.onset && t.staff == e.staff && t.voice == e.voice);
                    let on = start + main.map_or(e.onset, |t| t.onset);
                    for h in &e.heads {
                        notes.push(SourceNote {
                            on,
                            key: h.key,
                            dur: None,
                            grace: true,
                            short: true,
                            graced: None,
                            staff: None,
                            bar: label.clone(),
                            tie_start: None,
                            tie_stop: None,
                        });
                    }
                    continue;
                }
                let follow_grace =
                    grace_at.contains(&(e.staff, e.voice.as_str(), start + e.onset + e.dur));
                let graced = md.events.iter().map(ev).any(|g| {
                    g.grace.is_some()
                        && g.onset == e.onset
                        && g.staff == e.staff
                        && g.voice == e.voice
                });
                let mut seen = HashSet::new();
                for h in &e.heads {
                    if !seen.insert(h.key) {
                        continue;
                    }
                    notes.push(SourceNote {
                        on: start + e.onset,
                        key: h.key,
                        dur: Some(e.dur),
                        grace: false,
                        short: e.short_ok || follow_grace || graced || !e.after.is_empty(),
                        graced: Some(graced),
                        staff: Some(e.staff),
                        bar: label.clone(),
                        tie_start: Some(h.tie_start),
                        tie_stop: Some(h.tie_stop),
                    });
                }
            }
        }
        out.push((p.pid.clone(), notes));
    }
    out
}
