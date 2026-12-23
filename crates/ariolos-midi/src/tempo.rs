//! The tempo curve in score time: `\tempo` marks (a range plays at its mean, the middle of
//! what the composer allows; a text alone keeps the tempo unless it is a word below), the `\midi { \tempo .. }` block as the starting tempo, gradual changes written as words
//! (`rit.`, `rall.`, `accel.`, `stringendo` ..., in `\tempo` texts, text directions or text
//! spans) as smooth ramps, `a tempo` and `Tempo I` as returns, and fermatas as held time.
//!
//! A gradual change runs to the next tempo indication or the end of the music, but
//! at most to the end of the fourth measure from its start (second when it names a metronome
//! value, which it then reaches; a text span `rit. - - -` to where the span ends) and holds
//! its final tempo until the next indication. A
//! ritardando slows evenly at first and more towards its end (tempo along the square root of a
//! line), an accelerando speeds up evenly. Ramps are written as a tempo change every sixteenth
//! (at most 96 per ramp).

use ariolos_musicxml::measures::{self, Measure};
use ariolos_musicxml::playback::{self, DEFAULT_USPQ};
use ariolos_musicxml::q::Q;
use ariolos_musicxml::timeline::{Anchor, DirEv, DirKind, EvKind, Mark, Side, Timeline, Written};
use ariolos_musicxml::ExportError;
use ariolos_score::Score;

use crate::options::Performance;
use crate::unfold::Span;
use crate::words::{self, TempoWord};

/// A fermata lasts this much longer ...
const FERMATA_STRETCH: f64 = 0.75;
/// ... but at most this many seconds longer (both scaled by the fermata strength).
const FERMATA_MAX_EXTRA: f64 = 2.0;
/// A fermata that ends the music is held twice as long, at most this much longer.
const FINAL_FERMATA_STRETCH: f64 = 1.0;
const FINAL_FERMATA_MAX_EXTRA: f64 = 4.0;
/// Measures a gradual change spans at most: words alone, words with a metronome value.
const RAMP_MEASURES: usize = 4;
const RAMP_MEASURES_MARKED: usize = 2;
/// Tempo steps of a ramp: one per this length (whole notes), at most `MAX_RAMP_STEPS`.
const RAMP_STEP: (i128, i128) = (1, 16);
const MAX_RAMP_STEPS: i128 = 96;

/// Whole notes for `secs` seconds at `us` microseconds per quarter, on a 1/3840 grid.
pub fn whole_notes(secs: f64, us: u32) -> Result<Q, ExportError> {
    let spw = 4.0 * f64::from(us) / 1e6;
    let units = (secs / spw * 3840.0).round().max(1.0);
    Q::new(units as i128, 3840)
}

fn unit_quarters(w: Written) -> f64 {
    let base = w.ty.length();
    let mut len = base.num() as f64 / base.den() as f64 * 4.0;
    let mut add = len;
    for _ in 0..w.dots.min(8) {
        add /= 2.0;
        len += add;
    }
    len
}

/// Microseconds per quarter for `bpm` beats of `unit` (truncated, as LilyPond writes it).
fn uspq(unit_q: f64, bpm: f64) -> Option<u32> {
    let qpm = bpm * unit_q;
    if !qpm.is_finite() || qpm <= 0.0 {
        return None;
    }
    let us = (60_000_000.0 / qpm).floor();
    Some(us.clamp(1.0, 16_777_215.0) as u32)
}

/// The beats a minute a `\tempo` plays: its number, or the mean of a range.
fn bpm_value((lo, hi): (i64, Option<i64>)) -> f64 {
    match hi {
        Some(h) => (lo as f64 + h as f64) / 2.0,
        None => lo as f64,
    }
}

/// The starting tempo of the `\midi` block of the score the MIDI plays (the first score with
/// a `\midi` block), read as the MusicXML reads it (`ariolos_musicxml::playback`).
pub fn midi_block_tempo(score: &Score) -> Option<u32> {
    playback::midi_block_tempo(score).and_then(|qpm| uspq(1.0, qpm))
}

/// Tempo changes in score time: (moment, microseconds per quarter), sorted, starting at 0.
#[derive(Debug, Clone)]
pub struct Folded {
    pub changes: Vec<(Q, u32)>,
}

impl Folded {
    pub fn at(&self, t: Q) -> u32 {
        let i = self.changes.partition_point(|c| c.0 <= t);
        i.checked_sub(1).map_or(DEFAULT_USPQ, |i| self.changes[i].1)
    }

    /// Seconds from score moment `a` to `b` (`a <= b`).
    pub fn seconds(&self, a: Q, b: Q) -> f64 {
        let mut us = self.at(a);
        let mut t = a;
        let mut total = 0.0;
        let i = self.changes.partition_point(|c| c.0 <= a);
        for &(at, next) in self.changes[i..].iter().take_while(|c| c.0 < b) {
            total += at.sub(t).map_or(0.0, |d| whole_seconds(d, us));
            t = at;
            us = next;
        }
        total + b.sub(t).map_or(0.0, |d| whole_seconds(d, us))
    }
}

fn whole_seconds(len: Q, us: u32) -> f64 {
    len.num() as f64 / len.den() as f64 * 4.0 * f64::from(us) / 1e6
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum TempoEv {
    Set(u32),
    /// A gradual change to a written tempo.
    RampTo(u32),
    /// A gradual change by a factor (words only).
    Auto(f64),
    /// The same, written as a text span ending at the given moment.
    AutoUntil(f64, Q),
    ATempo,
    Primo,
}

fn text_of(runs: &[ariolos_musicxml::timeline::TextRun]) -> Vec<String> {
    let text: String = runs.iter().map(|r| format!("{} ", r.text)).collect();
    words::tokens(&text)
}

fn word_ev(w: Option<TempoWord>) -> Option<TempoEv> {
    Some(match w? {
        TempoWord::Gradual(f) => TempoEv::Auto(f),
        TempoWord::ATempo => TempoEv::ATempo,
        TempoWord::Primo => TempoEv::Primo,
    })
}

fn tempo_ev(d: &DirEv, expressive: bool) -> Option<TempoEv> {
    match &d.kind {
        DirKind::Tempo { words, unit, bpm } => {
            let w = if expressive {
                words::tempo_word(&text_of(words))
            } else {
                None
            };
            let us = match (unit, bpm) {
                (Some(unit), Some(bpm)) => uspq(unit_quarters(*unit), bpm_value(*bpm)),
                _ => None,
            };
            match (us, w) {
                (Some(us), Some(TempoWord::Gradual(_))) => Some(TempoEv::RampTo(us)),
                (Some(us), _) => Some(TempoEv::Set(us)),
                (None, w) => word_ev(w),
            }
        }
        DirKind::Words(runs) if expressive => word_ev(words::tempo_word(&text_of(runs))),
        _ => None,
    }
}

struct Builder {
    changes: Vec<(Q, u32)>,
}

impl Builder {
    fn push(&mut self, t: Q, us: u32) {
        match self.changes.last_mut() {
            Some(last) if last.0 == t => last.1 = us,
            _ => self.changes.push((t, us)),
        }
    }

    /// From `us0` at `t0` to `us1` at `t1`.
    fn ramp(&mut self, t0: Q, t1: Q, us0: u32, us1: u32) -> Result<(), ExportError> {
        let len = t1.sub(t0)?;
        let step = Q::new(RAMP_STEP.0, RAMP_STEP.1)?;
        let whole = len.floor_div(step)?;
        let n = if step.mul(Q::new(whole, 1)?)? == len {
            whole
        } else {
            whole + 1
        }
        .clamp(1, MAX_RAMP_STEPS);
        // Tempo ratio at the end; a ritardando along the square root of a line.
        let f = f64::from(us0) / f64::from(us1);
        let q = if f < 1.0 { 2.0 } else { 1.0 };
        for k in 0..n {
            let at = t0.add(len.mul(Q::new(k, n)?)?)?;
            let x = (k as f64 + 0.5) / n as f64;
            let r = (1.0 + (f.powf(q) - 1.0) * x).max(1e-6).powf(1.0 / q);
            let us = (f64::from(us0) / r).round().clamp(1.0, 16_777_215.0) as u32;
            self.push(at, us);
        }
        self.push(t1, us1);
        Ok(())
    }
}

pub fn folded(
    tl: &Timeline,
    ms: &[Measure],
    start: Option<u32>,
    expressive: bool,
    perf: &Performance,
) -> Result<Folded, ExportError> {
    // (moment, class: written values first, order, event)
    let mut evs: Vec<(Q, u8, usize, TempoEv)> = Vec::new();
    let mut add = |t: Q, seq: usize, e: TempoEv| {
        let class = u8::from(!matches!(e, TempoEv::Set(_) | TempoEv::RampTo(_)));
        evs.push((t, class, seq, e));
    };
    for part in &tl.parts {
        for d in &part.dirs {
            if let Some(e) = tempo_ev(&d.dir, expressive) {
                let Anchor::Time { at, .. } = d.anchor;
                add(at, d.seq, e);
            }
        }
    }
    if expressive {
        let mut seq = usize::MAX / 2;
        for v in &tl.voices {
            // An open `rit. - - -` text span: (start, order, factor).
            let mut open: Option<(Q, usize, f64)> = None;
            for e in &v.events {
                for d in e.dirs.iter().chain(e.dirs_after.iter()) {
                    match &d.kind {
                        DirKind::Words(_) => {
                            if let Some(te) = tempo_ev(d, true) {
                                seq += 1;
                                add(e.onset, seq, te);
                            }
                        }
                        DirKind::TextSpan { side, words } => {
                            let ev = word_ev(words::tempo_word(&text_of(words)));
                            match (side, ev) {
                                (Side::Start, Some(TempoEv::Auto(f))) => {
                                    if let Some((t, s, f)) = open.take() {
                                        add(t, s, TempoEv::Auto(f));
                                    }
                                    seq += 1;
                                    open = Some((e.onset, seq, f));
                                }
                                (Side::Start, Some(te)) => {
                                    seq += 1;
                                    add(e.onset, seq, te);
                                }
                                (Side::Stop, Some(TempoEv::Auto(_))) => {
                                    if let Some((t, s, f)) = open.take() {
                                        let ev = if e.onset > t {
                                            TempoEv::AutoUntil(f, e.onset)
                                        } else {
                                            TempoEv::Auto(f)
                                        };
                                        add(t, s, ev);
                                    }
                                }
                                _ => {}
                            }
                        }
                        _ => {}
                    }
                }
            }
            if let Some((t, s, f)) = open {
                add(t, s, TempoEv::Auto(f));
            }
        }
    }
    evs.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    // The first indication of each class at a moment wins (staves repeating a global \tempo
    // or a `rit.`).
    evs.dedup_by(|b, a| a.0 == b.0 && a.1 == b.1);
    let music_end = tl
        .voices
        .iter()
        .flat_map(|v| v.events.iter())
        .filter_map(|e| e.onset.add(e.dur).ok())
        .fold(Q::ZERO, Q::max);

    let first = start.unwrap_or(DEFAULT_USPQ);
    let primo = evs
        .iter()
        .find_map(|e| match e.3 {
            TempoEv::Set(us) => Some(us),
            _ => None,
        })
        .unwrap_or(first);
    let amount = perf.tempo_amount();
    let mut b = Builder {
        changes: vec![(Q::ZERO, first)],
    };
    let (mut cur, mut written) = (first, first);
    for (i, &(t, _, _, e)) in evs.iter().enumerate() {
        let ramp_end = |k: usize| {
            let next = evs[i + 1..]
                .iter()
                .map(|x| x.0)
                .find(|u| *u > t)
                .unwrap_or(music_end);
            let cap = if ms.is_empty() {
                music_end
            } else {
                let m = measures::find(ms, t);
                ms[m.saturating_add(k - 1).min(ms.len() - 1)].end
            };
            next.min(music_end).min(cap)
        };
        match e {
            TempoEv::Set(us) => {
                b.push(t, us);
                cur = us;
                written = us;
            }
            TempoEv::RampTo(us) => {
                let end = ramp_end(RAMP_MEASURES_MARKED);
                if end > t {
                    b.ramp(t, end, cur, us)?;
                } else {
                    b.push(t, us);
                }
                cur = us;
            }
            TempoEv::Auto(f) | TempoEv::AutoUntil(f, _) => {
                let f = f.powf(amount);
                let end = match e {
                    TempoEv::AutoUntil(_, until) => ramp_end(usize::MAX).min(until),
                    _ => ramp_end(RAMP_MEASURES),
                };
                let target = (f64::from(cur) / f).round().clamp(1.0, 16_777_215.0) as u32;
                if end > t && target != cur {
                    b.ramp(t, end, cur, target)?;
                    cur = target;
                }
            }
            TempoEv::ATempo => {
                b.push(t, written);
                cur = written;
            }
            TempoEv::Primo => {
                b.push(t, primo);
                cur = primo;
                written = primo;
            }
        }
    }
    let base = Folded { changes: b.changes };
    let hold = perf.fermata_amount();
    if !expressive || hold <= 0.0 {
        return Ok(base);
    }
    // Fermata regions: the longest held event starting at a moment.
    let mut regions: Vec<(Q, Q)> = Vec::new();
    for v in &tl.voices {
        for e in &v.events {
            if e.grace.is_some() || e.dur.is_zero() || matches!(e.kind, EvKind::Skip) {
                continue;
            }
            if e.marks.iter().any(|m| matches!(m, Mark::Fermata(..))) {
                regions.push((e.onset, e.dur));
            }
        }
    }
    regions.sort();
    let mut merged: Vec<(Q, Q)> = Vec::new();
    for (t, d) in regions {
        match merged.last_mut() {
            Some(last) if last.0 == t => last.1 = last.1.max(d),
            Some(last) if t < last.0.add(last.1)? => {}
            _ => merged.push((t, d)),
        }
    }
    let mut changes = base.changes.clone();
    for (t, d) in merged {
        let end = t.add(d)?;
        let us = base.at(t);
        let secs = whole_seconds(d, us);
        if secs <= 0.0 {
            continue;
        }
        let (stretch, cap) = if end >= music_end {
            (FINAL_FERMATA_STRETCH, FINAL_FERMATA_MAX_EXTRA)
        } else {
            (FERMATA_STRETCH, FERMATA_MAX_EXTRA)
        };
        let held = secs + (secs * stretch * hold).min(cap * hold);
        let slow = (f64::from(us) * held / secs)
            .round()
            .clamp(1.0, 16_777_215.0) as u32;
        // Inside the region the slower tempo replaces the marks; after it the tempo in force
        // at its end returns.
        let after = base.at(end);
        changes.retain(|c| !(c.0 >= t && c.0 <= end));
        changes.push((t, slow));
        changes.push((end, after));
        changes.sort_by_key(|c| c.0);
    }
    Ok(Folded { changes })
}

/// Tempo changes in performance time (spans played in order), consecutive duplicates removed.
pub fn performed(f: &Folded, spans: &[Span]) -> Result<Vec<(Q, u32)>, ExportError> {
    let mut out: Vec<(Q, u32)> = Vec::new();
    let mut push = |at: Q, us: u32| {
        if let Some(last) = out.last_mut() {
            if last.0 == at {
                last.1 = us;
                return;
            }
            if last.1 == us {
                return;
            }
        }
        out.push((at, us));
    };
    for s in spans {
        push(s.at, f.at(s.from));
        for &(t, us) in &f.changes {
            if t > s.from && t < s.to {
                push(s.at.add(t.sub(s.from)?)?, us);
            }
        }
    }
    if out.is_empty() {
        out.push((Q::ZERO, f.at(Q::ZERO)));
    }
    Ok(out)
}

/// Seconds at each tick of a performance tempo map given in ticks.
pub struct Clock {
    /// (tick, seconds at that tick, microseconds per quarter from there)
    points: Vec<(u64, f64, u32)>,
    ppq: f64,
}

impl Clock {
    pub fn new(changes: &[(u64, u32)], ppq: u16) -> Clock {
        let ppq = f64::from(ppq);
        let mut points: Vec<(u64, f64, u32)> = Vec::new();
        for &(tick, us) in changes {
            let secs = match points.last() {
                Some(&(t0, s0, u0)) => s0 + (tick - t0) as f64 / ppq * f64::from(u0) / 1e6,
                None => tick as f64 / ppq * f64::from(DEFAULT_USPQ) / 1e6,
            };
            points.push((tick, secs, us));
        }
        Clock { points, ppq }
    }

    pub fn seconds(&self, tick: u64) -> f64 {
        let i = self.points.partition_point(|p| p.0 <= tick);
        match i.checked_sub(1).map(|i| self.points[i]) {
            Some((t0, s0, u0)) => s0 + (tick - t0) as f64 / self.ppq * f64::from(u0) / 1e6,
            None => tick as f64 / self.ppq * f64::from(DEFAULT_USPQ) / 1e6,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn midi_block_tempo_in_microseconds() {
        // Truncated, as LilyPond writes it: `\tempo 4 = 120`, `4. = 108`, `4 = 100-120`.
        assert_eq!(uspq(1.0, 120.0), Some(500_000));
        assert_eq!(uspq(1.0, 162.0), Some(370_370));
        assert_eq!(uspq(1.0, 110.0), Some(545_454));
    }

    #[test]
    fn clock_follows_changes() {
        let c = Clock::new(&[(0, 1_000_000), (960, 500_000)], 960);
        assert_eq!(c.seconds(960), 1.0);
        assert_eq!(c.seconds(1920), 1.5);
    }
}
