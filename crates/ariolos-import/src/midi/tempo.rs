//! S4, tempo and the musical axis: the tick axis, the offset of `click` files, beat tracking
//! for `free` files, fermata dips, ramps, tempo marks.
//!
//! Input: source, parts, situation. Output: [`TempoOut`]: the [`Axis`], the tempo marks and
//! fermatas of [`super::model::Timing`], and the facts the report needs. After S5,
//! [`finish_units`] writes the marks of compound meters with a dotted-quarter unit.
//!
//! - `grid`: the tick axis.
//! - `click`: the tick axis plus an offset; bar lines do not move, and conductor events
//!   (tempo, meter, key) stay on the plain tick grid, where a DAW keeps them. First one
//!   constant offset, a recording's latency: the median signed residual of the played onsets
//!   against a provisional quantization, three rounds; none below a 24th of a quarter or when
//!   it does not put the long notes on the beats better. A smooth local offset (a median over
//!   `Params::tempo_window_ms` at every quarter) replaces it only when it fits the beats 20 %
//!   better: used on every click file, it locks onto a sixteenth in sixteenth-note textures
//!   and places notes worse than the plain tick axis.
//! - `free`: beat tracking by dynamic programming over onset groups and tempo states (after
//!   Ellis 2007, extended by tempo states): one quarter (a dotted quarter
//!   in compound meter) per tracked beat, one printed tempo (the median; the file's own tempo
//!   when the median is within [`FILE_TEMPO_SNAP_MICRO`] of it), `tempo_estimated`.
//! - Marks (grid and click files, from the merged tempo events): fermata dips first, then
//!   ramps (`rit.` / `accel.` as words, [`TempoOut::words`], for `Plain::Words`: a metronome
//!   value there would be one the score never had), then steps.
//!
//! Every comparison that decides is on integers; positions are exact rationals.

use std::collections::BTreeMap;

use super::grid::log2_q32;
use super::model::{
    Axis, Bar, Candidate, Conductor, Decision, FileSituation, Meter, Params, Profiles, Situation,
    Source, SourcePart, SrcNote, Stage, TempoAt, TempoMark,
};
use super::situation::{median, percussion_sources};
use crate::num::Q;

/// Microseconds per quarter before the first tempo event (120 per minute).
pub(crate) const DEFAULT_US_PER_QUARTER: u32 = 500_000;
/// A free file's printed tempo is the file's own tempo when the tracked median is this close
/// to it (millionths): the file's tempo is the player's setting.
pub(crate) const FILE_TEMPO_SNAP_MICRO: u64 = 80_000;
/// Ramps span at most this many bars.
const RAMP_MAX_BARS: u64 = 4;
/// A return to the level before a dip is within this share (millionths).
const RETURN_SHARE_MICRO: u64 = 20_000;
/// Iterations of the click offset: quantize, re-estimate.
const OFFSET_ROUNDS: usize = 3;
/// A click offset below a quarter divided by this is none: the drift of a player around the
/// click averages out, a latency does not.
const MIN_OFFSET_QUARTER_DIV: i64 = 24;
/// A local click offset must fit the beats this many tenths as well as the constant one (or
/// none) to replace it (fitted: 1.2 placed notes better than 1.5 and 2.0).
const LOCAL_FIT_GAIN_TENTHS: u128 = 12;
/// The provisional quantization of the click offset: eighths on the first round (isolated
/// onsets), then the simple beat divisions.
const OFFSET_FIRST_DIVISIONS: [u32; 2] = [1, 2];
const OFFSET_DIVISIONS: [u32; 5] = [1, 2, 4, 3, 6];

const MICRO: u64 = 1_000_000;

// ---------------------------------------------------------------------------------------
// The clock: ticks and microseconds through the tempo map

/// Ticks to microseconds through the merged tempo map (integer).
#[derive(Debug, Clone)]
pub(crate) struct Clock {
    ppq: u64,
    /// (tick, microseconds at the tick, microseconds per quarter from it); the first at 0.
    segs: Vec<(u64, u64, u64)>,
}

impl Clock {
    pub(crate) fn new(c: &Conductor) -> Clock {
        let ppq = u64::from(c.ppq.max(1));
        let mut segs: Vec<(u64, u64, u64)> = vec![(0, 0, u64::from(DEFAULT_US_PER_QUARTER))];
        for e in &c.tempo {
            let upq = u64::from(e.us_per_quarter.max(1));
            let (t0, u0, q0) = *segs.last().unwrap_or(&(0, 0, 0));
            if e.tick <= t0 {
                // a later event at the same tick wins
                if let Some(last) = segs.last_mut() {
                    last.2 = upq;
                }
                continue;
            }
            let us = u0.saturating_add(mul_div(e.tick - t0, q0, ppq));
            segs.push((e.tick, us, upq));
        }
        Clock { ppq, segs }
    }

    fn seg(&self, tick: u64) -> (u64, u64, u64) {
        let i = self.segs.partition_point(|s| s.0 <= tick);
        self.segs[i.saturating_sub(1)]
    }

    /// Microseconds at a tick.
    pub(crate) fn us(&self, tick: u64) -> u64 {
        let (t0, u0, q) = self.seg(tick);
        u0.saturating_add(mul_div(tick - t0, q, self.ppq))
    }

    /// The tick at a time (rounded down).
    pub(crate) fn tick_at(&self, us: u64) -> u64 {
        let i = self.segs.partition_point(|s| s.1 <= us);
        let (t0, u0, q) = self.segs[i.saturating_sub(1)];
        t0.saturating_add(mul_div(us.saturating_sub(u0), self.ppq, q.max(1)))
    }

    /// Microseconds per quarter in force at a tick.
    pub(crate) fn us_per_quarter(&self, tick: u64) -> u64 {
        self.seg(tick).2
    }
}

/// `a * b / c` on 128 bits, saturating.
fn mul_div(a: u64, b: u64, c: u64) -> u64 {
    let v = u128::from(a) * u128::from(b) / u128::from(c.max(1));
    u64::try_from(v).unwrap_or(u64::MAX)
}

// ---------------------------------------------------------------------------------------
// Positions on the axis

/// The position of a tick on the plain tick axis, whole notes from the origin (0 before it).
pub(crate) fn tick_position(c: &Conductor, tick: u64) -> Q {
    let ppq = i128::from(c.ppq.max(1));
    Q::new(i128::from(tick.saturating_sub(c.origin)), 4 * ppq)
}

/// The position of a tick on `axis`, whole notes from the origin. Conductor events of `grid`
/// and `click` files use [`tick_position`] instead (they stay on the tick grid).
pub(crate) fn position(axis: &Axis, c: &Conductor, tick: u64) -> Q {
    let ppq = i128::from(c.ppq.max(1));
    match axis {
        Axis::Ticks => tick_position(c, tick),
        Axis::TicksWithOffset(knots) => {
            let off = offset_at(knots, tick);
            let rel = i128::from(tick) - i128::from(c.origin);
            Q::new(
                rel * MICRO as i128 + i128::from(off),
                4 * ppq * MICRO as i128,
            )
        }
        Axis::Beats(knots) => beats_position(knots, c, tick),
    }
}

/// The offset (millionths of a tick) at a tick: linear between the knots, held outside.
fn offset_at(knots: &[(u64, i64)], tick: u64) -> i64 {
    let i = knots.partition_point(|k| k.0 <= tick);
    match (i.checked_sub(1).map(|j| knots[j]), knots.get(i)) {
        (None, None) => 0,
        (None, Some(b)) => b.1,
        (Some(a), None) => a.1,
        (Some(a), Some(b)) => {
            let span = i128::from(b.0 - a.0).max(1);
            let x = i128::from(tick - a.0);
            let v = i128::from(a.1) + (i128::from(b.1) - i128::from(a.1)) * x / span;
            v as i64
        }
    }
}

/// Piecewise linear between the beat knots, extrapolated with the nearest segment's slope.
fn beats_position(knots: &[(u64, Q)], c: &Conductor, tick: u64) -> Q {
    match knots.len() {
        0 => tick_position(c, tick),
        1 => knots[0].1 + (tick_position(c, tick) - tick_position(c, knots[0].0)),
        _ => {
            let i = knots
                .partition_point(|k| k.0 <= tick)
                .clamp(1, knots.len() - 1);
            let (a, b) = (knots[i - 1], knots[i]);
            let span = i128::from(b.0) - i128::from(a.0);
            let x = i128::from(tick) - i128::from(a.0);
            a.1 + (b.1 - a.1) * Q::new(x, span.max(1))
        }
    }
}

// ---------------------------------------------------------------------------------------
// The stage

/// What S4 decided.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TempoOut {
    pub axis: Axis,
    /// Tempo marks, quarter unit (see [`finish_units`]).
    pub tempo: Vec<TempoAt>,
    /// `rit.` / `accel.` at the start of a ramp (emitted as `Plain::Words` on the first staff).
    pub words: Vec<(Q, &'static str)>,
    /// Fermatas read from tempo dips (`fermata_from_tempo`).
    pub fermatas: Vec<Q>,
    /// `free`: the printed tempo (`tempo_estimated`).
    pub estimated_bpm: Option<u32>,
    /// Positions of tempo events written as `rit.` / `accel.` or left out (`tempo_simplified`).
    pub simplified: Vec<Q>,
    pub decisions: Vec<Decision>,
}

/// S4.
pub(crate) fn run(
    source: &Source,
    parts: &[SourcePart],
    situation: &Situation,
    profiles: &Profiles,
) -> TempoOut {
    let p = &profiles.params;
    let c = &source.conductor;
    let clock = Clock::new(c);
    match situation.file {
        FileSituation::Grid => {
            let mut out = marks(source, p);
            out.axis = Axis::Ticks;
            out
        }
        FileSituation::Click => {
            let mut out = marks(source, p);
            out.axis = click_axis(source, parts, situation, &clock, p);
            out
        }
        FileSituation::Free => free(source, parts, &clock, p),
    }
}

/// After S5: marks before the first bar (a padded pickup starts the score later, S5 iv) move to
/// its start, the last of them in force there; the marks of compound meters (6, 9, 12 eighths
/// or sixteenths) get a dotted unit when the value stays an integer, so the score says "dotted
/// quarter = 80" for 120 quarters.
pub(crate) fn finish_units(tempo: &mut Vec<TempoAt>, bars: &[Bar]) {
    if let Some(start) = bars.first().map(|b| b.start).filter(|s| *s > Q::ZERO) {
        let mut kept: Vec<TempoAt> = Vec::with_capacity(tempo.len());
        for mut t in tempo.drain(..) {
            t.pos = t.pos.max(start);
            match kept.last_mut() {
                Some(last) if last.pos == t.pos => *last = t,
                _ => kept.push(t),
            }
        }
        *tempo = kept;
    }
    for t in tempo.iter_mut() {
        let i = bars.partition_point(|b| b.start <= t.pos).saturating_sub(1);
        let Some(bar) = bars.get(i) else { continue };
        let m = bar.time;
        let compound = matches!(m.num, 6 | 9 | 12) && matches!(m.den, 8 | 16);
        let quarter = t.mark.unit == (Q::new(1, 4), 0);
        if !compound || !quarter {
            continue;
        }
        let den = u32::from(m.den);
        // dotted unit 3/den whole notes: per minute = qpm * den / 12
        if (t.mark.per_minute * den) % 12 == 0 {
            t.mark.unit = (Q::new(2, i128::from(m.den)), 1);
            t.mark.per_minute = t.mark.per_minute * den / 12;
        }
    }
}

fn quarter_mark(per_minute: u32, text: Option<&str>) -> TempoMark {
    TempoMark {
        unit: (Q::new(1, 4), 0),
        per_minute,
        text: text.map(str::to_string),
    }
}

/// Quarter notes per minute of microseconds per quarter, rounded (half up).
pub(crate) fn qpm(us_per_quarter: u64) -> u32 {
    let u = us_per_quarter.max(1);
    ((60 * MICRO + u / 2) / u).min(u64::from(u32::MAX)) as u32
}

/// Ticks of the bar in force at a tick, from the file's time signatures (4/4 without one).
fn bar_ticks(c: &Conductor, tick: u64) -> u64 {
    let i = c.time.partition_point(|t| t.tick <= tick);
    let m = i
        .checked_sub(1)
        .map(|j| c.time[j].time)
        .unwrap_or(Meter { num: 4, den: 4 });
    u64::from(m.num) * 4 * u64::from(c.ppq) / u64::from(m.den).max(1)
}

/// The end of the music: the last note end (ticks).
fn music_end(source: &Source) -> u64 {
    source.notes.iter().map(|n| n.off).max().unwrap_or(0)
}

// ---------------------------------------------------------------------------------------
// Marks of grid and click files

/// Tempo events (tick, microseconds per quarter) from the origin on: one per tick, events
/// before the origin at the origin, consecutive equal values joined.
fn tempo_events(c: &Conductor) -> Vec<(u64, u64)> {
    let mut ev: Vec<(u64, u64)> = Vec::new();
    let mut push = |tick: u64, upq: u64| {
        if let Some(last) = ev.last_mut() {
            if last.0 == tick {
                last.1 = upq;
                return;
            }
        }
        ev.push((tick, upq));
    };
    push(c.origin, u64::from(DEFAULT_US_PER_QUARTER));
    for e in &c.tempo {
        push(e.tick.max(c.origin), u64::from(e.us_per_quarter.max(1)));
    }
    ev.dedup_by(|b, a| a.1 == b.1);
    ev
}

/// Fermata dips, ramps and steps (module comment).
fn marks(source: &Source, p: &Params) -> TempoOut {
    let c = &source.conductor;
    let ev = tempo_events(c);
    let end = music_end(source).max(c.origin);
    let onsets: BTreeMap<u64, u64> = {
        // onset tick -> the longest note starting there (ticks)
        let mut m: BTreeMap<u64, u64> = BTreeMap::new();
        for n in &source.notes {
            let e = m.entry(n.on).or_insert(0);
            *e = (*e).max(n.off - n.on);
        }
        m
    };
    let lasts = |i: usize, ev: &[(u64, u64)]| -> u64 {
        ev.get(i + 1).map_or(end, |n| n.0).saturating_sub(ev[i].0)
    };
    // 1. dips
    let ratio = u128::from(p.fermata_ratio_micro);
    let mut dip = vec![false; ev.len()];
    for i in 1..ev.len() {
        let (t, us) = ev[i];
        let before = ev[i - 1].1;
        // a slowdown to at most `ratio` of the level before: us >= before / ratio
        if u128::from(us) * ratio < u128::from(before) * u128::from(MICRO) {
            continue;
        }
        let span_end = ev.get(i + 1).map_or(end, |n| n.0);
        let span = span_end.saturating_sub(t);
        // it covers one note value starting at the dip
        let tol = (span / 10).max(2);
        let covers = onsets
            .range(t.saturating_sub(2)..=t + 2)
            .any(|(_, len)| *len + tol >= span && *len <= 2 * span + tol);
        if !covers {
            continue;
        }
        let ends_inside = i + 1 == ev.len() || span_end >= end;
        let follows = |j: usize| -> bool {
            let Some(&(tn, un)) = ev.get(j) else {
                return false;
            };
            let returns = un.abs_diff(before) * MICRO <= before * RETURN_SHARE_MICRO;
            returns || lasts(j, &ev) >= bar_ticks(c, tn)
        };
        if ends_inside || follows(i + 1) {
            dip[i] = true;
        }
    }
    let fermatas: Vec<Q> = (0..ev.len())
        .filter(|&i| dip[i])
        .map(|i| tick_position(c, ev[i].0))
        .collect();
    let rest: Vec<(u64, u64)> = (0..ev.len())
        .filter(|&i| !dip[i])
        .map(|i| ev[i])
        .collect::<Vec<_>>();
    let mut rest = rest;
    rest.dedup_by(|b, a| a.1 == b.1);
    // 2. ramps: three or more monotone events, each but the last shorter than a bar, within
    // four bars
    let mut tempo: Vec<TempoAt> = Vec::new();
    let mut words: Vec<(Q, &'static str)> = Vec::new();
    let mut simplified: Vec<Q> = Vec::new();
    let mut printed: Option<u32> = None;
    let mut i = 0;
    while i < rest.len() {
        let (t, us) = rest[i];
        let bar = bar_ticks(c, t);
        let mut j = i;
        if i > 0 && lasts(i, &rest) < bar {
            let down = us > rest[i - 1].1;
            while j + 1 < rest.len()
                && (rest[j + 1].1 > rest[j].1) == down
                && rest[j + 1].1 != rest[j].1
                && rest[j + 1].0 - t <= RAMP_MAX_BARS * bar
                && lasts(j, &rest) < bar
            {
                j += 1;
            }
        }
        if j >= i + 2 {
            let down = us > rest[i - 1].1;
            let word = if down { "rit." } else { "accel." };
            words.push((tick_position(c, t), word));
            simplified.extend((i..j).map(|k| tick_position(c, rest[k].0)));
            let (ta, ua) = rest[j];
            if lasts(j, &rest) >= bar_ticks(c, ta) {
                let q = qpm(ua);
                tempo.push(TempoAt {
                    pos: tick_position(c, ta),
                    mark: quarter_mark(q, None),
                });
                printed = Some(q);
            } else {
                simplified.push(tick_position(c, ta));
            }
            i = j + 1;
            continue;
        }
        // 3. a step
        let q = qpm(us);
        if printed != Some(q) {
            tempo.push(TempoAt {
                pos: tick_position(c, t),
                mark: quarter_mark(q, None),
            });
            printed = Some(q);
        }
        i += 1;
    }
    TempoOut {
        axis: Axis::Ticks,
        tempo,
        words,
        fermatas,
        estimated_bpm: None,
        simplified,
        decisions: Vec::new(),
    }
}

// ---------------------------------------------------------------------------------------
// The local offset of click files

/// Onsets (ticks) of the notes that follow the player: not of an exact part, after the origin;
/// pitched notes of at least a 32nd and percussion, all of them when that leaves fewer than 8.
fn played_onsets(source: &Source, parts: &[SourcePart], situation: &Situation) -> Vec<u64> {
    let c = &source.conductor;
    let perc = percussion_sources(parts);
    let exact: Vec<_> = parts
        .iter()
        .filter(|p| situation.exact_parts.contains(&p.pid))
        .flat_map(|p| p.staves.iter().flat_map(|s| s.sources.iter().copied()))
        .collect();
    let notes: Vec<&SrcNote> = source
        .notes
        .iter()
        .filter(|n| n.on >= c.origin && !exact.contains(&n.source()))
        .collect();
    let long: Vec<u64> = notes
        .iter()
        .filter(|n| perc.contains(&n.source()) || 8 * (n.off - n.on) >= u64::from(c.ppq))
        .map(|n| n.on)
        .collect();
    let mut o = if long.len() >= 8 {
        long
    } else {
        notes.iter().map(|n| n.on).collect()
    };
    o.sort_unstable();
    o.dedup();
    o
}

/// The nearest point (ticks, relative to the origin) of the divisions.
fn snap(rel: i128, ppq: i128, divisions: &[u32]) -> i128 {
    divisions
        .iter()
        .map(|&d| {
            let d = i128::from(d);
            let k = (2 * rel * d + ppq).div_euclid(2 * ppq);
            // the point k * ppq / d in millionths of a tick, to compare exactly
            k * ppq * MICRO as i128 / d
        })
        .min_by_key(|pt| ((rel * MICRO as i128 - pt).abs(), *pt))
        .unwrap_or(0)
}

/// The residuals of round `round` of the click offset: (onset tick, the offset that puts it
/// on its provisional point, millionths of a tick), given the current offset at each tick.
/// Round 0 takes the isolated onsets on eighths, leaving out those near the middle between two
/// eighths (an odd sixteenth says nothing of the offset and would bias the median);
/// later rounds all onsets on the simple beat divisions.
fn offset_residuals(
    ons: &[u64],
    c: &Conductor,
    round: usize,
    current: &dyn Fn(u64) -> i128,
) -> Vec<(u64, i64)> {
    let ppq = i128::from(c.ppq.max(1));
    let m = MICRO as i128;
    let mut raw = Vec::with_capacity(ons.len());
    for (i, &t) in ons.iter().enumerate() {
        let next = ons.get(i + 1).copied().unwrap_or(u64::MAX);
        if round == 0 && next.saturating_sub(t).saturating_mul(2) < u64::from(c.ppq) {
            continue;
        }
        let tick = (i128::from(t) - i128::from(c.origin)) * m;
        let off = current(t);
        let divisions: &[u32] = if round == 0 {
            &OFFSET_FIRST_DIVISIONS
        } else {
            &OFFSET_DIVISIONS
        };
        let pt = snap((tick + off).div_euclid(m), ppq, divisions);
        if round == 0 && (pt - (tick + off)).abs() * 16 >= 3 * ppq * m {
            continue;
        }
        raw.push((t, (pt - tick) as i64));
    }
    raw
}

/// The click offset (module comment): one constant offset, the median residual over
/// [`OFFSET_ROUNDS`] rounds ([`offset_residuals`]); none below [`MIN_OFFSET_QUARTER_DIV`] of a
/// quarter, or when it does not put the long notes on the beats better ([`beat_fit`]). A local
/// offset (the median within `Params::tempo_window_ms` at every quarter, from the constant one)
/// replaces it only when it fits the beats [`LOCAL_FIT_GAIN_TENTHS`] tenths as well or better:
/// a player who really drifts, or a free performance S3 had too few isolated onsets to tell.
fn click_axis(
    source: &Source,
    parts: &[SourcePart],
    situation: &Situation,
    clock: &Clock,
    p: &Params,
) -> Axis {
    let c = &source.conductor;
    let ppq = i128::from(c.ppq.max(1));
    let m = MICRO as i128;
    let ons = played_onsets(source, parts, situation);
    let mut offset: i128 = 0;
    for round in 0..OFFSET_ROUNDS {
        let mut raw: Vec<i64> = offset_residuals(&ons, c, round, &|_| offset)
            .into_iter()
            .map(|r| r.1)
            .collect();
        if raw.is_empty() {
            break;
        }
        offset = i128::from(median(&mut raw));
    }
    let fit = |f: &dyn Fn(u64) -> i128| -> u128 { beat_fit(source, parts, situation, f) };
    let fit0 = fit(&|_| 0);
    // a latency puts the long notes on the beats; an offset that does not (a lock onto a
    // sixteenth or a triplet of a dense texture) is none
    let constant = offset.abs() * i128::from(MIN_OFFSET_QUARTER_DIV) >= ppq * m
        && fit(&|_| offset) * 10 > fit0 * 11;
    let base = if constant { offset } else { 0 };
    let fit_base = if constant { fit(&|_| offset) } else { fit0 };
    let knots = local_offset(&ons, c, clock, p, base);
    let fit_local = fit(&|t| i128::from(offset_at(&knots, t)));
    if fit_local * 10 > fit_base * LOCAL_FIT_GAIN_TENTHS {
        return Axis::TicksWithOffset(knots);
    }
    if constant {
        Axis::TicksWithOffset(vec![(c.origin, offset as i64)])
    } else {
        Axis::Ticks
    }
}

/// The local offset: knots at every quarter from the origin, each the median residual of the
/// onsets within `Params::tempo_window_ms`, over [`OFFSET_ROUNDS`] rounds from `start`.
fn local_offset(
    ons: &[u64],
    c: &Conductor,
    clock: &Clock,
    p: &Params,
    start: i128,
) -> Vec<(u64, i64)> {
    let window = u64::from(p.tempo_window_ms) * 1000;
    let last = *ons.last().unwrap_or(&c.origin);
    let quarters = (last - c.origin) / u64::from(c.ppq.max(1)) + 2;
    let mut knots: Vec<(u64, i64)> = (0..=quarters)
        .map(|k| (c.origin + k * u64::from(c.ppq), start as i64))
        .collect();
    for round in 0..OFFSET_ROUNDS {
        let cur = knots.clone();
        let raw: Vec<(u64, u64, i64)> =
            offset_residuals(ons, c, round, &|t| i128::from(offset_at(&cur, t)))
                .into_iter()
                .map(|(t, r)| (clock.us(t), t, r))
                .collect();
        if raw.is_empty() {
            break;
        }
        let (mut lo, mut hi) = (0usize, 0usize);
        let mut prev: Option<i64> = None;
        for k in knots.iter_mut() {
            let at = clock.us(k.0);
            while lo < raw.len() && raw[lo].0 + window < at {
                lo += 1;
            }
            while hi < raw.len() && raw[hi].0 <= at + window {
                hi += 1;
            }
            let v = if hi > lo {
                let mut w: Vec<i64> = raw[lo..hi].iter().map(|r| r.2).collect();
                median(&mut w)
            } else {
                prev.unwrap_or(start as i64)
            };
            prev = Some(v);
            k.1 = v;
        }
    }
    knots
}

/// How well the played notes sit on the beats after an offset (millionths of a tick, per
/// tick): their sounding lengths (at most a half note) summed over the notes within a 64th of
/// a quarter point.
fn beat_fit(
    source: &Source,
    parts: &[SourcePart],
    situation: &Situation,
    offset: &dyn Fn(u64) -> i128,
) -> u128 {
    let c = &source.conductor;
    let ppq = i128::from(c.ppq.max(1));
    let m = MICRO as i128;
    let exact: Vec<_> = parts
        .iter()
        .filter(|p| situation.exact_parts.contains(&p.pid))
        .flat_map(|p| p.staves.iter().flat_map(|s| s.sources.iter().copied()))
        .collect();
    let tol = ppq * m / 16;
    let mut fit: u128 = 0;
    for n in source
        .notes
        .iter()
        .filter(|n| n.on >= c.origin && !exact.contains(&n.source()))
    {
        let x = (i128::from(n.on) - i128::from(c.origin)) * m + offset(n.on);
        let d = x.rem_euclid(ppq * m);
        if d.min(ppq * m - d) <= tol {
            fit += u128::from((n.off - n.on).min(2 * u64::from(c.ppq)));
        }
    }
    fit
}

// ---------------------------------------------------------------------------------------
// Beat tracking of free files

/// An onset group of the beat tracker.
#[derive(Debug, Clone, Copy)]
struct Group {
    /// Median onset, microseconds.
    us: u64,
    /// Reward of a beat here (Q32 log2 units).
    reward: i64,
}

/// Weights of the tracker's score (Q32 units; one median onset group rewards 1.0 = 1 << 32).
const W_DEV: i64 = 48;
const W_TEMPO_STEP: i64 = 1 << 29; // 0.125 per squared bin
const W_EMPTY: i64 = 3 << 31; // 1.5 per interpolated beat
/// Tempo bins either side of the start period may change per beat.
const MAX_BIN_STEP: i64 = 2;
/// Beats a transition may span (gaps of 1 to this many beats; the empty beats interpolated).
const MAX_GAP_BEATS: u64 = 3;
/// Predecessors looked at per (tempo state, gap): the groups nearest the expected time.
const NEAREST: usize = 2;
/// A predecessor is at most this share of the period (millionths) from the expected time.
const PRED_WINDOW_MICRO: u64 = 250_000;
/// Autocorrelation lag range for the start period (40 to 200 per minute), 10 ms bins.
const AC_BIN_US: u64 = 10_000;
const AC_MIN_LAG: u64 = 30;
const AC_MAX_LAG: u64 = 150;

fn onset_groups(source: &Source, clock: &Clock, p: &Params) -> Vec<Group> {
    let c = &source.conductor;
    let mut notes: Vec<(u64, &SrcNote)> = source
        .notes
        .iter()
        .filter(|n| n.on >= c.origin)
        .map(|n| (clock.us(n.on), n))
        .collect();
    notes.sort_by_key(|(us, n)| (*us, n.id));
    let window = u64::from(p.group_window_ms) * 1000;
    let mut raw: Vec<(u64, u64)> = Vec::new(); // (median us, strength)
    let mut i = 0;
    while i < notes.len() {
        let start = notes[i].0;
        let mut j = i;
        while j < notes.len() && notes[j].0 <= start + window {
            j += 1;
        }
        let members = &notes[i..j];
        let mid = members[(members.len() - 1) / 2].0;
        let mut s: u64 = 0;
        let mut low = u8::MAX;
        for (us, n) in members {
            let dur_ms = (clock.us(n.off).saturating_sub(*us) / 1000).min(2000);
            s += u64::from(n.vel.max(1)) * (4 + dur_ms / 125);
            low = low.min(n.key);
        }
        if low < 52 {
            s += s / 2;
        }
        raw.push((mid, s.max(1)));
        i = j;
    }
    let mut ss: Vec<i64> = raw.iter().map(|r| r.1 as i64).collect();
    let med = median(&mut ss).max(1) as u128;
    raw.iter()
        .map(|&(us, s)| Group {
            us,
            // log2(1 + s / median)
            reward: log2_q32(u128::from(s) * 1024 / med + 1024) - (10 << 32),
        })
        .collect()
}

/// The strongest autocorrelation lag of the onset envelope, with a log-normal prior around
/// `prior_bpm` (microseconds of the period).
fn ac_period(groups: &[Group], prior_bpm: u32) -> Option<u64> {
    let last = groups.last()?.us / AC_BIN_US + 1;
    if last < 2 * AC_MIN_LAG {
        return None;
    }
    let len = last as usize + 2;
    let mut env = vec![0u64; len];
    for g in groups {
        env[(g.us / AC_BIN_US) as usize] += (g.reward.max(0) >> 24) as u64 + 1;
    }
    let prior_lag = (60 * MICRO / u64::from(prior_bpm.max(1))) / AC_BIN_US;
    let mut best: Option<(i64, u64)> = None;
    for lag in AC_MIN_LAG..=AC_MAX_LAG {
        let l = lag as usize;
        let mut a: u128 = 0;
        for b in 0..len.saturating_sub(l + 1) {
            if env[b] == 0 {
                continue;
            }
            let near = env[b + l - 1] + env[b + l] + env.get(b + l + 1).copied().unwrap_or(0);
            a += u128::from(env[b]) * u128::from(near);
        }
        if a == 0 {
            continue;
        }
        let d = log2_q32(u128::from(lag)) - log2_q32(u128::from(prior_lag.max(1)));
        // prior: one octave from the centre costs 1.0
        let prior = ((i128::from(d) * i128::from(d)) >> 32) as i64;
        let score = log2_q32(a) - prior;
        if best.is_none_or(|(s, _)| score > s) {
            best = Some((score, lag));
        }
    }
    best.map(|(_, lag)| lag * AC_BIN_US)
}

/// Quarters per tracked beat in the file's first meter (a dotted quarter in compound meter),
/// as (numerator, denominator).
fn beat_unit(c: &Conductor) -> (u64, u64) {
    match c.time.first().map(|t| t.time) {
        Some(m) if matches!(m.num, 6 | 9 | 12) && m.den == 8 => (3, 2),
        Some(m) if matches!(m.num, 6 | 9 | 12) && m.den == 16 => (3, 4),
        _ => (1, 1),
    }
}

/// The tracked beats (microseconds), or `None` when no chain covers the music.
fn track(groups: &[Group], start_period: u64, p: &Params) -> Option<Vec<u64>> {
    let n = groups.len();
    if n < 2 || start_period == 0 {
        return None;
    }
    let bins = p.tempo_bins.clamp(1, 64) as usize;
    let centre = bins / 2;
    let step = u64::from(p.tempo_bin_step_micro);
    let mut period = vec![0u64; bins];
    period[centre] = start_period;
    for b in centre + 1..bins {
        period[b] = mul_div(period[b - 1], MICRO + step, MICRO);
    }
    for b in (0..centre).rev() {
        period[b] = mul_div(period[b + 1], MICRO, MICRO + step);
    }
    let log_period: Vec<i64> = period.iter().map(|&x| log2_q32(u128::from(x))).collect();
    const NEG: i64 = i64::MIN / 4;
    let mut score = vec![NEG; n * bins];
    let mut back: Vec<(u32, u8, u8)> = vec![(u32::MAX, 0, 0); n * bins];
    let first = groups[0].us;
    let times: Vec<u64> = groups.iter().map(|g| g.us).collect();
    for j in 0..n {
        let g = groups[j];
        for b in 0..bins {
            let mut best = NEG;
            let mut arg = (u32::MAX, 0u8, 0u8);
            if g.us <= first + 2 * start_period {
                best = g.reward;
            }
            for k in 1..=MAX_GAP_BEATS {
                let span = k * period[b];
                let Some(expect) = g.us.checked_sub(span) else {
                    break;
                };
                let tol = mul_div(period[b], PRED_WINDOW_MICRO, MICRO);
                // the groups before j nearest the expected time
                let at = times[..j].partition_point(|&t| t < expect);
                let mut cands: Vec<usize> = Vec::with_capacity(2 * NEAREST);
                for d in 0..NEAREST {
                    if let Some(i) = at.checked_sub(d + 1) {
                        cands.push(i);
                    }
                    if at + d < j {
                        cands.push(at + d);
                    }
                }
                cands.sort_by_key(|&i| (times[i].abs_diff(expect), i));
                cands.truncate(NEAREST);
                let lk = log2_q32(u128::from(k));
                for i in cands {
                    let gap = g.us - times[i];
                    if gap.abs_diff(span) > tol * k {
                        continue;
                    }
                    let dev = log2_q32(u128::from(gap.max(1))) - log_period[b] - lk;
                    let dev_cost = ((i128::from(dev) * i128::from(dev)) >> 32) as i64 * W_DEV;
                    let lo = b.saturating_sub(MAX_BIN_STEP as usize);
                    let hi = (b + MAX_BIN_STEP as usize).min(bins - 1);
                    for pb in lo..=hi {
                        let prev = score[i * bins + pb];
                        if prev <= NEG {
                            continue;
                        }
                        let db = pb as i64 - b as i64;
                        let v = prev + g.reward
                            - dev_cost
                            - W_TEMPO_STEP * db * db
                            - W_EMPTY * (k as i64 - 1);
                        if v > best {
                            best = v;
                            arg = (i as u32, pb as u8, k as u8);
                        }
                    }
                }
            }
            score[j * bins + b] = best;
            back[j * bins + b] = arg;
        }
    }
    // the best chain ending near the last group
    let last = groups[n - 1].us;
    let mut end: Option<(i64, usize)> = None;
    for j in (0..n).rev() {
        if groups[j].us + 2 * start_period < last {
            break;
        }
        for b in 0..bins {
            let s = score[j * bins + b];
            if s > NEG && end.is_none_or(|(e, _)| s > e) {
                end = Some((s, j * bins + b));
            }
        }
    }
    let (_, mut state) = end?;
    let mut chain: Vec<(u64, u8)> = Vec::new();
    loop {
        let j = state / bins;
        let (i, pb, k) = back[state];
        chain.push((groups[j].us, k));
        if i == u32::MAX {
            break;
        }
        state = i as usize * bins + pb as usize;
    }
    chain.reverse();
    // interpolate the empty beats of the gaps
    let mut beats: Vec<u64> = Vec::with_capacity(chain.len() * 2);
    for w in 0..chain.len() {
        let (t, k) = chain[w];
        if w > 0 && k > 1 {
            let t0 = chain[w - 1].0;
            for m in 1..u64::from(k) {
                beats.push(t0 + (t - t0) * m / u64::from(k));
            }
        }
        beats.push(t);
    }
    Some(beats)
}

/// The free situation: tracked beats as the axis, one tempo mark.
fn free(source: &Source, _parts: &[SourcePart], clock: &Clock, p: &Params) -> TempoOut {
    let c = &source.conductor;
    let groups = onset_groups(source, clock, p);
    let (un, ud) = beat_unit(c);
    let file_upq = c.tempo.first().map(|t| u64::from(t.us_per_quarter.max(1)));
    let ac = ac_period(&groups, p.tempo_prior_bpm);
    let start = match (file_upq, ac) {
        (Some(u), _) => Some(u * un / ud),
        (None, Some(a)) => Some(a),
        (None, None) => None,
    };
    let mut decisions = Vec::new();
    let beats = start.and_then(|s| track(&groups, s, p));
    let mut out = TempoOut {
        axis: Axis::Ticks,
        tempo: Vec::new(),
        words: Vec::new(),
        fermatas: Vec::new(),
        estimated_bpm: None,
        simplified: Vec::new(),
        decisions: Vec::new(),
    };
    let Some(mut beats) = beats.filter(|b| b.len() >= 2) else {
        // no chain: the tick axis and the file's tempo
        let q = qpm(file_upq.unwrap_or(u64::from(DEFAULT_US_PER_QUARTER)));
        out.tempo.push(TempoAt {
            pos: Q::ZERO,
            mark: quarter_mark(q, None),
        });
        out.estimated_bpm = Some(q);
        return out;
    };
    // extend the beats to cover the music: back to the first onset, on past the last end
    let first_on = groups.first().map_or(0, |g| g.us);
    let last_end = clock.us(music_end(source));
    let p0 = beats[1] - beats[0];
    while beats[0] > first_on {
        let b = beats[0].saturating_sub(p0.max(1));
        beats.insert(0, b);
    }
    let n = beats.len();
    let pl = (beats[n - 1] - beats[n - 2]).max(1);
    while *beats.last().unwrap_or(&0) < last_end + pl {
        let b = beats.last().copied().unwrap_or(0) + pl;
        beats.push(b);
    }
    // phase: the first onset sits at position 0; the beats around it at the nearest simple
    // fraction of a beat
    let span = (beats[1] - beats[0]).max(1);
    let into = first_on - beats[0];
    let frac = nearest_fraction(into, span);
    let unit = Q::new(i128::from(un), 4 * i128::from(ud));
    let knots: Vec<(u64, Q)> = beats
        .iter()
        .enumerate()
        .map(|(k, &us)| {
            let pos = (Q::int(k as i128) - frac) * unit;
            (clock.tick_at(us), pos)
        })
        .collect();
    let mut knots = knots;
    knots.dedup_by_key(|k| k.0);
    // the printed tempo: the median beat period
    let mut periods: Vec<i64> = beats.windows(2).map(|w| (w[1] - w[0]) as i64).collect();
    let med = median(&mut periods).max(1) as u64;
    let tracked_upq = med * ud / un;
    let shown = match file_upq {
        Some(f) if tracked_upq.abs_diff(f) * MICRO <= f * FILE_TEMPO_SNAP_MICRO => f,
        _ => tracked_upq,
    };
    let q = qpm(shown);
    decisions.push(Decision {
        stage: Stage::Tempo,
        what: "tempo".into(),
        candidates: vec![
            Candidate {
                label: format!("tracked {}", qpm(tracked_upq)),
                score: i64::try_from(tracked_upq).unwrap_or(i64::MAX),
            },
            Candidate {
                label: format!("file {}", file_upq.map_or(0, qpm)),
                score: file_upq.map_or(0, |f| i64::try_from(f).unwrap_or(i64::MAX)),
            },
        ],
        chosen: usize::from(Some(shown) == file_upq && shown != tracked_upq),
    });
    out.axis = Axis::Beats(knots);
    out.tempo.push(TempoAt {
        pos: Q::ZERO,
        mark: quarter_mark(q, None),
    });
    out.estimated_bpm = Some(q);
    out.decisions = decisions;
    out
}

/// `x / span` rounded to the nearest of 0, 1/4, 1/3, 1/2, 2/3, 3/4, 1 (beats).
fn nearest_fraction(x: u64, span: u64) -> Q {
    const F: [(i128, i128); 7] = [(0, 1), (1, 4), (1, 3), (1, 2), (2, 3), (3, 4), (1, 1)];
    let x = i128::from(x.min(span));
    let s = i128::from(span.max(1));
    let (n, d) = F
        .iter()
        .copied()
        .min_by_key(|&(n, d)| ((x * d - n * s).abs() * 12 / d, n * 12 / d))
        .unwrap_or((0, 1));
    Q::new(n, d)
}

#[cfg(test)]
mod tests {
    use super::super::grid::testkit::*;
    use super::super::model::{Profiles, Situation, SituationStats};
    use super::super::profiles::PROFILES;
    use super::*;

    fn sit(file: FileSituation) -> Situation {
        Situation {
            file,
            exact_parts: Vec::new(),
            stats: SituationStats::default(),
        }
    }

    fn run_on(src: &Source, file: FileSituation) -> TempoOut {
        let prof: Profiles = PROFILES;
        run(src, &[], &sit(file), &prof)
    }

    fn marks_of(out: &TempoOut) -> Vec<(Q, u32, Option<String>)> {
        out.tempo
            .iter()
            .map(|t| (t.pos, t.mark.per_minute, t.mark.text.clone()))
            .collect()
    }

    /// Whole notes of `quarters` quarters.
    fn qs(quarters: i128) -> Q {
        Q::new(quarters, 4)
    }

    #[test]
    fn the_clock_follows_the_tempo_map() {
        let mut s = source(480, vec![]);
        tempo(&mut s, 0, 120_000);
        tempo(&mut s, 960, 60_000);
        let c = Clock::new(&s.conductor);
        assert_eq!(c.us(480), 500_000);
        assert_eq!(c.us(960), 1_000_000);
        assert_eq!(c.us(1440), 2_000_000);
        assert_eq!(c.tick_at(2_000_000), 1440);
        assert_eq!(c.tick_at(250_000), 240);
        // no tempo event: 120 per minute
        let c = Clock::new(&source(96, vec![]).conductor);
        assert_eq!(c.us(96), 500_000);
    }

    /// A grid file of `bars` bars of 4/4 with quarter notes (and `extra`), with the tempo
    /// events given.
    fn grid_file_with(bars: u64, events: &[(u64, u64)], extra: &[N]) -> Source {
        let mut notes: Vec<N> = (0..bars * 4)
            .map(|q| N::new(q * 480, q * 480 + 480, 60))
            .collect();
        notes.extend_from_slice(extra);
        let mut s = source(480, notes);
        time(&mut s, 0, 4, 4);
        for &(tick, milli) in events {
            tempo(&mut s, tick, milli);
        }
        s
    }

    fn grid_file(bars: u64, events: &[(u64, u64)]) -> Source {
        grid_file_with(bars, events, &[])
    }

    #[test]
    fn steps_print_as_marks() {
        let s = grid_file(8, &[(0, 100_000), (4 * 1920, 132_000)]);
        let out = run_on(&s, FileSituation::Grid);
        assert_eq!(out.axis, Axis::Ticks);
        assert_eq!(
            marks_of(&out),
            vec![(Q::ZERO, 100, None), (Q::int(4), 132, None)]
        );
        assert!(out.fermatas.is_empty() && out.simplified.is_empty());
    }

    #[test]
    fn a_dip_with_return_is_a_fermata() {
        // MuseScore: half note at bar 3 held, the tempo returns at its end
        let half = N::new(2 * 1920, 2 * 1920 + 960, 64);
        let s = grid_file_with(
            6,
            &[(0, 120_000), (2 * 1920, 60_000), (2 * 1920 + 960, 120_000)],
            &[half],
        );
        let out = run_on(&s, FileSituation::Grid);
        assert_eq!(out.fermatas, vec![Q::int(2)]);
        assert_eq!(marks_of(&out), vec![(Q::ZERO, 120, None)]);
    }

    #[test]
    fn a_final_dip_without_return_is_a_fermata() {
        // ariolos-midi: a final fermata is the last tempo event
        let s = grid_file(4, &[(0, 90_000), (3 * 1920 + 1440, 45_000)]);
        let out = run_on(&s, FileSituation::Grid);
        assert_eq!(out.fermatas, vec![qs(15)]);
        assert_eq!(marks_of(&out), vec![(Q::ZERO, 90, None)]);
    }

    #[test]
    fn a_dip_followed_by_a_new_tempo_is_a_fermata() {
        let s = grid_file(
            8,
            &[(0, 120_000), (2 * 1920 + 1440, 70_000), (3 * 1920, 96_000)],
        );
        let out = run_on(&s, FileSituation::Grid);
        assert_eq!(out.fermatas, vec![qs(11)]);
        assert_eq!(
            marks_of(&out),
            vec![(Q::ZERO, 120, None), (Q::int(3), 96, None)]
        );
    }

    #[test]
    fn a_slowdown_that_holds_is_no_fermata() {
        // a new slower tempo lasting the rest of the piece, not one note value
        let s = grid_file(8, &[(0, 120_000), (4 * 1920, 80_000)]);
        let out = run_on(&s, FileSituation::Grid);
        assert!(out.fermatas.is_empty());
        assert_eq!(
            marks_of(&out),
            vec![(Q::ZERO, 120, None), (Q::int(4), 80, None)]
        );
    }

    #[test]
    fn a_ramp_is_rit_and_its_arrival() {
        let mut ev = vec![(0, 120_000)];
        // rit. from bar 3 over two bars down to 90, then held to the end
        for k in 0..32u64 {
            ev.push((2 * 1920 + k * 120, 120_000 - (k + 1) * 30_000 / 32));
        }
        let s = grid_file(8, &ev);
        let out = run_on(&s, FileSituation::Grid);
        let m = marks_of(&out);
        assert_eq!(m[0], (Q::ZERO, 120, None));
        assert_eq!(out.words, vec![(Q::int(2), "rit.")]);
        assert_eq!(m[1], (Q::int(2) + Q::new(31, 16), 90, None));
        assert_eq!(m.len(), 2);
        assert_eq!(out.simplified.len(), 31);
        assert!(out.fermatas.is_empty());
    }

    #[test]
    fn an_accelerando_and_a_rit_into_a_fermata() {
        let mut ev = vec![(0, 100_000)];
        for k in 0..8u64 {
            ev.push((1920 + k * 120, 100_000 + (k + 1) * 5_000));
        }
        // rit. in bar 4 into a fermata on the last quarter of bar 5, then a tempo
        for k in 0..8u64 {
            ev.push((3 * 1920 + k * 120, 140_000 - (k + 1) * 5_000));
        }
        ev.push((4 * 1920 + 1440, 50_000));
        ev.push((5 * 1920, 120_000));
        let s = grid_file(8, &ev);
        let out = run_on(&s, FileSituation::Grid);
        let m = marks_of(&out);
        assert_eq!(out.words, vec![(Q::int(1), "accel."), (Q::int(3), "rit.")]);
        assert_eq!(out.fermatas, vec![Q::int(4) + qs(3)]);
        assert!(m.contains(&(Q::int(5), 120, None)), "{m:?}");
    }

    #[test]
    fn compound_meters_get_a_dotted_unit() {
        let bars = vec![Bar {
            start: Q::ZERO,
            len: Q::new(3, 4),
            time: Meter { num: 6, den: 8 },
            pickup: false,
        }];
        let mut t = vec![
            TempoAt {
                pos: Q::ZERO,
                mark: quarter_mark(120, None),
            },
            TempoAt {
                pos: Q::int(2),
                mark: quarter_mark(121, None),
            },
        ];
        finish_units(&mut t, &bars);
        assert_eq!(t[0].mark.unit, (Q::new(1, 4), 1));
        assert_eq!(t[0].mark.per_minute, 80);
        // 121 quarters are no whole number of dotted quarters: stays a quarter
        assert_eq!(t[1].mark.unit, (Q::new(1, 4), 0));
        assert_eq!(t[1].mark.per_minute, 121);
    }

    #[test]
    fn steps_in_6_8_print_dotted_quarters() {
        // 6/8 at 120 quarters (80 dotted quarters), a step to 90 quarters (60) at bar 3
        let notes: Vec<N> = (0..24)
            .map(|e| N::new(e * 240, e * 240 + 240, 60))
            .collect();
        let mut s = source(480, notes);
        time(&mut s, 0, 6, 8);
        tempo(&mut s, 0, 120_000);
        tempo(&mut s, 2 * 1440, 90_000);
        let mut out = run_on(&s, FileSituation::Grid);
        let bars: Vec<Bar> = (0..4)
            .map(|i| Bar {
                start: Q::new(3 * i, 4),
                len: Q::new(3, 4),
                time: Meter { num: 6, den: 8 },
                pickup: false,
            })
            .collect();
        finish_units(&mut out.tempo, &bars);
        let m: Vec<(Q, (Q, u8), u32)> = out
            .tempo
            .iter()
            .map(|t| (t.pos, t.mark.unit, t.mark.per_minute))
            .collect();
        assert_eq!(
            m,
            vec![
                (Q::ZERO, (Q::new(1, 4), 1), 80),
                (Q::new(3, 2), (Q::new(1, 4), 1), 60)
            ]
        );
    }

    #[test]
    fn grid_and_click_positions() {
        let mut s = source(480, vec![]);
        s.conductor.origin = 43;
        assert_eq!(position(&Axis::Ticks, &s.conductor, 43 + 480), Q::new(1, 4));
        assert_eq!(position(&Axis::Ticks, &s.conductor, 0), Q::ZERO);
        let knots = vec![(43, -10_000_000), (43 + 480, -20_000_000)];
        let ax = Axis::TicksWithOffset(knots);
        // halfway: 15 ticks less
        assert_eq!(position(&ax, &s.conductor, 43 + 240), Q::new(225, 1920));
        let b = Axis::Beats(vec![(100, Q::ZERO), (600, Q::new(1, 4))]);
        assert_eq!(position(&b, &s.conductor, 350), Q::new(1, 8));
        assert_eq!(position(&b, &s.conductor, 1100), Q::new(1, 2));
    }

    /// Eighths and quarters at 100 per minute (480 per quarter, a bass note on every downbeat)
    /// played `latency_ms` late, with a triangle drift of up to `drift_ms` over 12 s and 10 ms
    /// jitter; with each onset's ideal tick.
    fn click_take(latency_ms: i64, drift_ms: i64, seed: u64) -> (Source, Vec<(u64, u64)>) {
        let ppq = 480u64;
        let tps = 480 * 100 / 60; // ticks per second
        let mut rng = Rng(seed);
        let mut notes = Vec::new();
        let mut truth = Vec::new();
        for q in 0..240u64 {
            let halves: &[u64] = if q % 3 == 0 { &[0, 1] } else { &[0] };
            for &h in halves {
                let ideal = q * ppq + h * ppq / 2;
                let s_ms = ideal * 1000 / tps;
                let ph = (s_ms % 12_000) as i64;
                let drift = if ph < 6000 {
                    ph * 2 * drift_ms / 6000 - drift_ms
                } else {
                    drift_ms - (ph - 6000) * 2 * drift_ms / 6000
                };
                let j = rng.gauss(10);
                let late = (latency_ms + drift + j) * tps as i64 / 1000;
                let on = (ideal as i64 + late).max(0) as u64;
                let len = if halves.len() == 2 { 200 } else { 400 };
                notes.push(N::new(on, on + len, 60 + (q % 7) as u8));
                if q % 4 == 0 && h == 0 {
                    notes.push(N::new(on, on + 4 * ppq - 40, 36));
                }
                truth.push((on, ideal));
            }
        }
        (source_with_tempo(480, 100, notes), truth)
    }

    #[test]
    fn a_click_latency_is_taken_off() {
        // 70 ms late (a sixteenth is 150 ms at 100 per minute)
        let (src, truth) = click_take(70, 15, 5);
        let out = run_on(&src, FileSituation::Click);
        let Axis::TicksWithOffset(knots) = &out.axis else {
            panic!("no offset: {:?}", out.axis)
        };
        assert_eq!(knots.len(), 1, "one constant offset");
        // every onset within a 32nd of its sixteenth with the offset; without it a large share
        // is wrong
        let snap16 = |p: Q| (p * Q::int(16)).round_half_even();
        let wrong = |axis: &Axis| {
            truth
                .iter()
                .filter(|&&(on, ideal)| {
                    snap16(position(axis, &src.conductor, on)) != (ideal / 120) as i128
                })
                .count()
        };
        assert!(wrong(&out.axis) * 100 < truth.len(), "{}", wrong(&out.axis));
        assert!(
            wrong(&Axis::Ticks) * 10 > truth.len(),
            "{}",
            wrong(&Axis::Ticks)
        );
    }

    #[test]
    fn a_steady_player_keeps_the_tick_axis() {
        // 10 ms jitter and 15 ms drift either side, no latency
        let (src, _) = click_take(0, 15, 7);
        assert_eq!(run_on(&src, FileSituation::Click).axis, Axis::Ticks);
    }

    #[test]
    fn a_player_drifting_far_from_the_click_is_followed() {
        // up to 90 ms either side (18 % of local tempo): the local offset fits the beats
        // much better than none
        let (src, truth) = click_take(0, 90, 9);
        let out = run_on(&src, FileSituation::Click);
        let Axis::TicksWithOffset(knots) = &out.axis else {
            panic!("no offset: {:?}", out.axis)
        };
        assert!(knots.len() > 1, "a local offset");
        let snap16 = |p: Q| (p * Q::int(16)).round_half_even();
        let wrong = |axis: &Axis| {
            truth
                .iter()
                .filter(|&&(on, ideal)| {
                    snap16(position(axis, &src.conductor, on)) != (ideal / 120) as i128
                })
                .count()
        };
        assert!(wrong(&out.axis) * 50 < truth.len(), "{}", wrong(&out.axis));
        assert!(wrong(&Axis::Ticks) > 4 * wrong(&out.axis).max(1));
    }

    #[test]
    fn a_sixteenth_texture_does_not_lock_onto_a_sixteenth() {
        // running sixteenths with a quarter bass, isolated sixteenths before rests on the odd
        // sixteenths: the offset must not become a sixteenth
        let ppq = 480u64;
        let mut notes = Vec::new();
        for q in 0..160u64 {
            let t = q * ppq;
            notes.push(N::new(t, t + ppq - 20, 40 + (q % 5) as u8));
            if q % 4 == 3 {
                // a sixteenth on the second sixteenth, then rest
                notes.push(N::new(t + ppq / 4, t + ppq / 2, 72));
            } else {
                for k in 0..4 {
                    let on = t + k * ppq / 4;
                    notes.push(N::new(on, on + ppq / 4 - 10, 72 + (k as u8 + q as u8) % 5));
                }
            }
        }
        let src = source_with_tempo(480, 100, notes);
        assert_eq!(run_on(&src, FileSituation::Click).axis, Axis::Ticks);
    }

    /// Notes with beats every `period(k)` microseconds at a file tempo of 100: quarters with
    /// some eighths, and a stronger note on every fourth beat.
    fn performed(beats: &[u64]) -> Source {
        let tps = 480 * 100; // ticks per minute at 100
        let tick = |us: u64| us * tps / 60_000_000;
        let mut notes = Vec::new();
        for (k, w) in beats.windows(2).enumerate() {
            let on = tick(w[0]);
            let vel = if k % 4 == 0 { 100 } else { 70 };
            notes.push(N {
                vel,
                ..N::new(on, tick(w[1]) - 10, 60 + (k % 5) as u8)
            });
            if k % 4 == 0 {
                notes.push(N {
                    vel,
                    ..N::new(on, tick(w[1]) - 10, 40)
                });
            }
            if k % 3 == 1 {
                let mid = tick((w[0] + w[1]) / 2);
                notes.push(N {
                    vel: 60,
                    ..N::new(mid, mid + 60, 67)
                });
            }
        }
        let mut s = source_with_tempo(480, 100, notes);
        time(&mut s, 0, 4, 4);
        s
    }

    #[test]
    fn the_tracker_follows_a_warped_beat() {
        // 120 beats around 600 ms, slowing by a third in the middle and back
        let mut beats = vec![0u64];
        for k in 0..120u64 {
            let x = (k as i64 - 60).abs();
            let per = 600_000 + if x < 20 { (20 - x as u64) * 10_000 } else { 0 };
            beats.push(beats.last().unwrap() + per);
        }
        let src = performed(&beats);
        let out = run_on(&src, FileSituation::Free);
        let Axis::Beats(knots) = &out.axis else {
            panic!("not tracked: {:?}", out.axis)
        };
        assert!(knots.len() >= 120);
        // every played beat lands within a sixteenth of its quarter
        let tps = 480 * 100;
        let mut off = 0;
        for (k, &us) in beats.iter().enumerate().take(120) {
            let t = us * tps / 60_000_000;
            let pos = position(&out.axis, &src.conductor, t);
            let want = Q::new(k as i128, 4);
            if (pos - want) * Q::int(16) > Q::ONE || (want - pos) * Q::int(16) > Q::ONE {
                off += 1;
            }
        }
        assert!(off <= 2, "{off} beats off");
        assert!(out.estimated_bpm.is_some());
    }

    #[test]
    fn a_free_file_prints_its_own_tempo_when_the_beats_agree() {
        let beats: Vec<u64> = (0..80u64).map(|k| k * 600_000 + (k % 3) * 8_000).collect();
        let src = performed(&beats);
        let out = run_on(&src, FileSituation::Free);
        assert_eq!(out.estimated_bpm, Some(100));
        assert_eq!(marks_of(&out), vec![(Q::ZERO, 100, None)]);
    }

    #[test]
    fn nearest_fractions() {
        assert_eq!(nearest_fraction(0, 600), Q::ZERO);
        assert_eq!(nearest_fraction(310, 600), Q::new(1, 2));
        assert_eq!(nearest_fraction(205, 600), Q::new(1, 3));
        assert_eq!(nearest_fraction(590, 600), Q::ONE);
    }
}
