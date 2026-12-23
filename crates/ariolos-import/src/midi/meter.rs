//! S5, meter, bars and pickup: trusted time signatures, the DAW default, the two pickup
//! encodings, meter estimation by position profiles.
//!
//! Input: source, parts, situation, axis (S4). Output: [`MeterOut`]: the bars of
//! [`super::model::Timing`] and the facts the report needs.
//!
//! 1. Time-signature events are trusted, except:
//!    (i) the DAW default (the only meter is 4/4 at the start, the tempo map one 120 event or
//!    none, the key absent or only C major): an estimated meter wins by [`DAW_MARGIN`];
//!    (ii) MuseScore's pickup: a short first signature whose bar ends where the next starts is
//!    a pickup bar under the next meter;
//!    (iii) an unpadded pickup (real meter and pickup note at the start): a time-signature event
//!    off the rotation-0 bar grid is the rotation when the likelihood does not speak against it
//!    (else it is a mid-bar change, step 3); later events on the rotation-0 grid rule a rotation
//!    out (it would put every change inside a bar). Otherwise the one candidate rotation is the end
//!    cue's: the music's end ([`cue_end`]) taken modulo the bar, when that is a whole number of
//!    eighths (as every pickup in the fitting corpus is). It wins over rotation 0 when the
//!    meter-position likelihood prefers it by [`ROTATION_MARGIN`] ([`ROTATION_MARGIN_PLAYED`] in
//!    played files, whose end is less sure). In the fitting corpus 94 % of the pieces without a
//!    pickup end on a bar line, 77 % of those with one end a whole number of bars after the pickup
//!    (the end modulo the bar is the pickup; the others complete it with a short last bar and are
//!    not found), and the likelihood alone (all rotations) invents a pickup in a fifth of the files
//!    without one;
//!    a rotation whose pickup bar would be silent is none (that is a padded start, iv);
//!    (iv) the padded pickup of a DAW: no note in the first half of bar 1 and the music
//!    starting inside it on an eighth (rotation 0 chosen): bar 1 becomes a pickup from the
//!    first onset ([`MeterOut::origin_shift`]); its bar lines are rotation 0's, so the
//!    likelihood cannot tell it from a first bar that starts with rests (2 of 817 corpus pieces
//!    without a pickup start that way).
//! 2. No time signature (or (i)): every meter of [`ESTIMATED`] with rotation 0 and its end-cue
//!    rotation, scored alike, plus the meter prior and the end cue; `meter_estimated`.
//! 3. A time-signature event off the current bar grid starts a new bar there; the bar before
//!    is irregular (`irregular_measure`).
//! 4. Bars cover the music; the last bar is shortened only to complete a pickup.
//!
//! The likelihood: on a sixteenth grid from the origin, five features per grid point (an onset;
//! a long note starting, a quarter or more; a bass onset, in the lowest quarter of the piece's
//! range; a chord onset, three notes or more; a pitch-class-set change against the previous
//! onset), each a Bernoulli variable whose probability depends on the point's metrical level
//! under the candidate meter and rotation (bar line, half bar of a four-beat bar, beat, beat
//! division, sixteenth). Present and absent features both count, so a "downbeat" without a bass
//! speaks against a meter. Scores are integers in millionths of a log2 unit. The built-in
//! probabilities ([`LEVEL_P`]) hold for every meter without a [`super::model::MeterProfile`]
//! table (per-position log-likelihood weights) in the profiles.

use super::grid::log2_q32;
use super::model::{
    Axis, Bar, Candidate, Conductor, Decision, FileSituation, Meter, MeterProfile, Profiles,
    Situation, Source, SourcePart, SrcNote, Stage, FEATURES,
};
use super::situation::percussion_sources;
use super::tempo::{position, tick_position};
use crate::num::Q;

/// The grid of the likelihood and of the rotations: sixteenths (whole notes).
const TATUM: i128 = 16;
/// Grid points scored at most (5000 bars of 4/4); a longer piece is scored on its start.
const MAX_POINTS: usize = 80_000;
/// Meters scored when the file has none; 5/4 and 7/8 have a low prior, so they need strong
/// evidence.
const ESTIMATED: [(u8, u8); 10] = [
    (4, 4),
    (3, 4),
    (2, 4),
    (2, 2),
    (6, 8),
    (3, 8),
    (9, 8),
    (12, 8),
    (5, 4),
    (7, 8),
];
/// Built-in log2 priors of [`ESTIMATED`] (millionths): 4/4 most common.
const METER_PRIOR: [i64; 10] = [
    0, -1_000_000, -1_500_000, -2_000_000, -1_500_000, -2_500_000, -3_000_000, -3_000_000,
    -8_000_000, -8_000_000,
];
/// A meter estimated against a DAW-default 4/4 must beat it by this much (millionths of log2;
/// fitted so that no file with a true 4/4 flips).
const DAW_MARGIN: i64 = 40_000_000;
/// The end-cue rotation must beat rotation 0 by this much in the likelihood (log2
/// millionths; fitted).
const ROTATION_MARGIN: i64 = 4_000_000;
/// [`ROTATION_MARGIN`] in `click` and `free` files (fitted: against 4 and 12 bits, 20 keeps
/// the bar lines of `click` files and improves those of `free` files; 40 loses some).
const ROTATION_MARGIN_PLAYED: i64 = 20_000_000;
/// What 2/2 must beat 4/4 by in the meter estimate (log2 millionths; [`cut_time_cost`];
/// fitted on files without time signatures).
const CUT_TIME_MARGIN: i64 = 20_000_000;
/// The end cue in the meter estimate (2.): the end falls on a bar line of the candidate.
const END_BONUS: i64 = 2_500_000;
/// Rotations and padded pickups are whole eighths: tatums per eighth.
const EIGHTH: i64 = 2;
/// Built-in probability (millionths) of each feature (onset, long note, bass onset, chord
/// onset, pitch-class-set change) at each metrical level (bar line, half bar, beat, beat
/// division, sixteenth).
const LEVEL_P: [[u32; 5]; FEATURES] = [
    [950_000, 850_000, 750_000, 500_000, 250_000],
    [600_000, 450_000, 300_000, 100_000, 50_000],
    [800_000, 500_000, 350_000, 150_000, 50_000],
    [500_000, 300_000, 200_000, 80_000, 30_000],
    [800_000, 550_000, 400_000, 200_000, 100_000],
];

/// What S5 decided.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MeterOut {
    pub bars: Vec<Bar>,
    /// `meter_estimated`: the meter chosen against or without the file's time signature.
    pub estimated: Option<Meter>,
    /// `pickup_estimated`: the pickup found by scoring (iii) or by padding (iv).
    pub pickup_estimated: Option<Q>,
    /// (iv): the axis position where the score starts (the first bar's start; the padded
    /// silence before it is left out), else zero. Goes to `Timing::origin_shift`.
    pub origin_shift: Q,
    /// Indices of irregular bars (`irregular_measure`).
    pub irregular: Vec<usize>,
    pub decisions: Vec<Decision>,
}

/// The features on the sixteenth grid: one bit per feature per grid point.
#[derive(Debug, Clone, Default)]
struct Grid {
    points: Vec<u8>,
}

/// S5.
pub(crate) fn run(
    source: &Source,
    parts: &[SourcePart],
    situation: &Situation,
    axis: &Axis,
    profiles: &Profiles,
) -> MeterOut {
    let c = &source.conductor;
    let meta_pos = |tick: u64| -> Q {
        match situation.file {
            // a free file's metas moved with the music
            FileSituation::Free => position(axis, c, tick).max(Q::ZERO),
            _ => tick_position(c, tick),
        }
    };
    let mut events: Vec<(Q, Meter)> = Vec::new();
    for e in &c.time {
        let p = meta_pos(e.tick.max(c.origin));
        match events.last_mut() {
            Some(last) if last.0 == p => last.1 = e.time,
            Some(last) if last.1 == e.time => {}
            _ => events.push((p, e.time)),
        }
    }
    let end = music_end(source, situation, axis);
    let cue = cue_end(source, situation, axis);
    let grid = features(source, parts, axis, end);
    let played = situation.file != FileSituation::Grid;
    let margin = if played {
        ROTATION_MARGIN_PLAYED
    } else {
        ROTATION_MARGIN
    };
    let mut out = MeterOut {
        bars: Vec::new(),
        estimated: None,
        pickup_estimated: None,
        origin_shift: Q::ZERO,
        irregular: Vec::new(),
        decisions: Vec::new(),
    };

    // (ii) MuseScore's pickup: a first meter of at most half the next one's bar whose one bar
    // ends at the next event (a longer first bar, 2/4 before 3/4, is a meter of its own)
    if let [(p0, m0), (p1, m1), ..] = events.as_slice() {
        if *p0 == Q::ZERO && *p1 == m0.bar_len() && m0.bar_len() * Q::int(2) <= m1.bar_len() {
            let pick = *p1;
            (out.bars, out.irregular) = build_bars(&events[1..], Some(pick), end);
            return out;
        }
    }

    let daw = daw_default(c, &events);
    if events.is_empty() || daw {
        // 2. estimate (against a DAW-default 4/4 only by the margin)
        let (m, r, d) = estimate(&grid, cue, profiles, daw, margin);
        out.decisions.push(d);
        if events.first().map(|e| e.1) != Some(m) || events.is_empty() {
            out.estimated = Some(m);
            let pick = (r > 0).then(|| Q::new(i128::from(r), TATUM));
            out.pickup_estimated = pick;
            (out.bars, out.irregular) = build_bars(&[(Q::ZERO, m)], pick, end);
            if pick.is_none() {
                padded(&mut out, source, situation, axis, end);
            }
            return out;
        }
    }
    if events.first().is_none_or(|e| e.0 > Q::ZERO) {
        // a signature starting later: 4/4 before it
        events.insert(0, (Q::ZERO, Meter { num: 4, den: 4 }));
    }
    // (iii) the unpadded pickup
    let m0 = events[0].1;
    let profile = profiles.meters.iter().find(|p| p.time == m0);
    let model = Model::new(m0, profile);
    let rot = match off_grid_cue(&events) {
        Some(cue) => {
            // the cue, unless the likelihood clearly prefers no rotation (a mid-bar change)
            let rc = (cue * Q::int(TATUM)).round_half_even() as i64;
            let at_cue = model.score(&grid, rc);
            let at_zero = model.score(&grid, 0);
            (at_cue + margin >= at_zero).then_some(cue)
        }
        // later signatures on the rotation-0 grid: a rotation would put them inside bars
        None if events.len() > 1 => None,
        None => {
            let (r, d) = rotation(&grid, &model, cue, margin);
            out.decisions.push(d);
            let r = Q::new(i128::from(r), TATUM);
            (r > Q::ZERO).then(|| {
                out.pickup_estimated = Some(r);
                r
            })
        }
    };
    (out.bars, out.irregular) = build_bars(&events, rot, end);
    if rot.is_none() {
        padded(&mut out, source, situation, axis, end);
    }
    out
}

/// (iv) the padded pickup, on bars built without a rotation: when no note sounds in the
/// first half of bar 1 and the music starts inside it on an eighth (in a `grid` file the
/// eighth at or before the first onset, so no note falls before the score), bar 1 becomes a
/// pickup from the first onset; the last bar completes it like an unpadded pickup's.
fn padded(out: &mut MeterOut, source: &Source, situation: &Situation, axis: &Axis, end: Q) {
    let c = &source.conductor;
    let Some(first) = out.bars.first().copied() else {
        return;
    };
    if first.pickup || first.len != first.time.bar_len() || out.irregular.first() == Some(&0) {
        return;
    }
    let Some(on) = source
        .notes
        .iter()
        .filter(|n| n.on >= c.origin)
        .map(|n| position(axis, c, n.on))
        .min()
    else {
        return;
    };
    // the first onset on the eighth grid
    let eighth = Q::new(1, 8);
    let steps = if situation.file == FileSituation::Grid {
        (on / eighth).floor_i()
    } else {
        (on / eighth).round_half_even()
    };
    let start = Q::int(steps) * eighth;
    if start * Q::int(2) < first.len || start >= first.len {
        return;
    }
    let pick = first.len - start;
    out.bars[0] = Bar {
        start,
        len: pick,
        time: first.time,
        pickup: true,
    };
    if out.bars.len() > 1 {
        if let Some(last) = out.bars.last_mut() {
            if end > last.start && end - last.start == start {
                last.len = start;
            }
        }
    }
    out.origin_shift = start;
    out.pickup_estimated = Some(pick);
}

/// The DAW default of S5 (i): the only meter 4/4 at the start, one tempo event of 120 per
/// minute or none, no key or only C major.
fn daw_default(c: &Conductor, events: &[(Q, Meter)]) -> bool {
    let meter = matches!(events, [(p, m)] if *p == Q::ZERO && *m == Meter { num: 4, den: 4 });
    let tempo = c.tempo.is_empty() || (c.tempo.len() == 1 && c.tempo[0].us_per_quarter == 500_000);
    let key = c.keys.iter().all(|k| k.fifths == 0 && !k.minor);
    meter && tempo && key
}

/// The rotation an event off the rotation-0 bar grid fixes: the event's offset in its bar.
fn off_grid_cue(events: &[(Q, Meter)]) -> Option<Q> {
    let (first, rest) = events.split_first()?;
    let mut start = first.0;
    let mut len = first.1.bar_len();
    for &(p, m) in rest {
        let bars = ((p - start) / len).floor_i();
        let line = start + len * Q::int(bars);
        if line != p {
            // the offset of p from its bar line, as a rotation of the first meter's grid,
            // when only the first meter came before
            if start == first.0 {
                let r = p - line;
                return (r > Q::ZERO && r < first.1.bar_len()).then_some(r);
            }
            return None;
        }
        start = p;
        len = m.bar_len();
    }
    None
}

trait FloorI {
    fn floor_i(self) -> i128;
}

impl FloorI for Q {
    fn floor_i(self) -> i128 {
        self.numer().div_euclid(self.denom())
    }
}

/// Bars from the meter events (the first at 0), with a pickup of `pickup` under the first
/// meter, covering the music up to `end`.
fn build_bars(events: &[(Q, Meter)], pickup: Option<Q>, end: Q) -> (Vec<Bar>, Vec<usize>) {
    let mut bars: Vec<Bar> = Vec::new();
    let mut irregular = Vec::new();
    let Some(&(_, first)) = events.first() else {
        return (bars, irregular);
    };
    let mut meter = first;
    let mut start = Q::ZERO;
    if let Some(p) = pickup.filter(|p| *p > Q::ZERO && *p < first.bar_len()) {
        bars.push(Bar {
            start: Q::ZERO,
            len: p,
            time: first,
            pickup: true,
        });
        start = p;
    }
    let mut next_ev = 1;
    // one bar past the importer's limit is enough for the builder to refuse the file
    let limit = crate::MAX_MEASURES + 1;
    while (start < end || bars.is_empty()) && bars.len() < limit {
        // a meter event inside this bar cuts it
        let mut len = meter.bar_len();
        while next_ev < events.len() && events[next_ev].0 <= start {
            meter = events[next_ev].1;
            len = meter.bar_len();
            next_ev += 1;
        }
        if next_ev < events.len() && events[next_ev].0 < start + len {
            len = events[next_ev].0 - start;
            irregular.push(bars.len());
        }
        bars.push(Bar {
            start,
            len,
            time: meter,
            pickup: false,
        });
        start += len;
    }
    // complete a pickup: a last bar that ends where the pickup's complement does
    if let (Some(p), Some(last)) = (pickup, bars.last_mut()) {
        if !last.pickup && end > last.start && end - last.start == last.time.bar_len() - p {
            last.len = end - last.start;
        }
    }
    (bars, irregular)
}

/// The end of the music on the axis: the last note end; in played files a note's end counts
/// three quarters of its length and the last onset plus a tatum at least (a held final note
/// does not open a bar).
fn music_end(source: &Source, situation: &Situation, axis: &Axis) -> Q {
    let c = &source.conductor;
    let tatum = Q::new(1, TATUM);
    let mut end = Q::ZERO;
    for n in source.notes.iter().filter(|n| n.on >= c.origin) {
        let on = position(axis, c, n.on);
        let off = position(axis, c, n.off);
        let e = match situation.file {
            FileSituation::Grid => off,
            _ => (on + (off - on) * Q::new(3, 4)).max(on + tatum),
        };
        end = end.max(e);
    }
    if situation.file != FileSituation::Grid {
        // rounded to the tatum
        end = (end / tatum).round_half_even_q() * tatum;
    }
    end
}

/// The end the end cue reads (whole notes on the axis): in `grid` files the last note end; in
/// played files the last note end at its full sounding length, on the eighth grid (a held or
/// shortened final note moves it by less than an eighth in most played files).
fn cue_end(source: &Source, situation: &Situation, axis: &Axis) -> Q {
    let c = &source.conductor;
    let mut end = Q::ZERO;
    for n in source.notes.iter().filter(|n| n.on >= c.origin) {
        end = end.max(position(axis, c, n.off));
    }
    if situation.file != FileSituation::Grid {
        let eighth = Q::new(1, 8);
        end = Q::int((end / eighth).round_half_even()) * eighth;
    }
    end
}

trait RoundQ {
    fn round_half_even_q(self) -> Q;
}

impl RoundQ for Q {
    fn round_half_even_q(self) -> Q {
        Q::int(self.round_half_even())
    }
}

/// The features of the music on the sixteenth grid, at the points before `end` (module
/// comment). The end itself is no point: nothing starts there, and as a bar line of the end
/// cue's rotation it would count against exactly that rotation.
fn features(source: &Source, parts: &[SourcePart], axis: &Axis, end: Q) -> Grid {
    let c = &source.conductor;
    let perc = percussion_sources(parts);
    let x = end * Q::int(TATUM);
    let ceil = x.numer().div_euclid(x.denom()) + i128::from(x.numer().rem_euclid(x.denom()) != 0);
    let n = (ceil.max(1) as usize).min(MAX_POINTS);
    let mut points = vec![0u8; n];
    let notes: Vec<&SrcNote> = source.notes.iter().filter(|x| x.on >= c.origin).collect();
    let mut keys: Vec<u8> = notes
        .iter()
        .filter(|x| !perc.contains(&x.source()))
        .map(|x| x.key)
        .collect();
    keys.sort_unstable();
    let bass = keys.get(keys.len() / 4).copied().unwrap_or(0);
    // per grid point: pitched notes starting, their pitch classes
    let mut count = vec![0u16; n];
    let mut sets = vec![0u16; n];
    for x in &notes {
        let on = position(axis, c, x.on);
        let at = (on * Q::int(TATUM)).round_half_even();
        let Ok(i) = usize::try_from(at) else { continue };
        if i >= n {
            continue;
        }
        points[i] |= 1;
        if perc.contains(&x.source()) {
            continue;
        }
        let off = position(axis, c, x.off);
        if (off - on) * Q::int(4) >= Q::ONE {
            points[i] |= 2;
        }
        if x.key <= bass {
            points[i] |= 4;
        }
        count[i] += 1;
        sets[i] |= 1 << (x.key % 12);
    }
    let mut prev = 0u16;
    for i in 0..n {
        if count[i] >= 3 {
            points[i] |= 8;
        }
        if count[i] > 0 {
            if sets[i] != prev {
                points[i] |= 16;
            }
            prev = sets[i];
        }
    }
    Grid { points }
}

/// Metrical level of a grid point `x` inside a bar of `m`, in absolute note values so that
/// meters compare fairly: 0 bar line; 1 the middle of a bar of four or more beats (quarters,
/// or dotted beats in compound meter); 2 a beat (a quarter in x/4 and x/2, an eighth in simple
/// x/8, a dotted beat in compound meter); 3 an eighth; 4 a sixteenth.
fn level(m: Meter, x: i64) -> usize {
    let bar = bar_points(m);
    let x = x.rem_euclid(bar.max(1));
    if x == 0 {
        return 0;
    }
    let beat = beat_points(m);
    let beats = bar / beat.max(1);
    if bar % 2 == 0 && beats >= 4 && beats % 2 == 0 && x * 2 == bar {
        return 1;
    }
    if x % beat == 0 {
        return 2;
    }
    if x % 2 == 0 {
        return 3;
    }
    4
}

fn compound(m: Meter) -> bool {
    m.num.is_multiple_of(3) && m.num > 3 && m.den >= 8
}

/// Sixteenths in a bar (meters finer than sixteenths count one point per unit).
fn bar_points(m: Meter) -> i64 {
    (i64::from(m.num) * TATUM as i64 / i64::from(m.den)).max(1)
}

/// Sixteenths in a beat: a quarter for x/4 and x/2, the unit for simple x/8 and x/16, three
/// units in compound meter.
fn beat_points(m: Meter) -> i64 {
    let unit = (TATUM as i64 / i64::from(m.den)).max(1);
    if compound(m) {
        3 * unit
    } else {
        unit.min(4)
    }
}

/// log2 of a probability in millionths, as millionths.
fn log2_micro(p: u32) -> i64 {
    let l = log2_q32(u128::from(p.max(1))) - log2_q32(1_000_000);
    ((i128::from(l) * 1_000_000) >> 32) as i64
}

/// The likelihood of one meter: per point of the bar and feature, the log2 likelihood of the
/// feature present and absent (millionths).
struct Model {
    present: Vec<[i64; FEATURES]>,
    absent: Vec<[i64; FEATURES]>,
}

impl Model {
    fn new(m: Meter, profile: Option<&MeterProfile>) -> Model {
        let bar = bar_points(m) as usize;
        if let Some(p) = profile.filter(|p| p.weights.len() == bar) {
            // learned: per-position log-likelihood ratios of presence
            return Model {
                present: p.weights.iter().map(|w| w.map(i64::from)).collect(),
                absent: vec![[0; FEATURES]; bar],
            };
        }
        let mut present = vec![[0i64; FEATURES]; bar];
        let mut absent = vec![[0i64; FEATURES]; bar];
        for x in 0..bar {
            let l = level(m, x as i64);
            for f in 0..FEATURES {
                let p = LEVEL_P[f][l];
                present[x][f] = log2_micro(p);
                absent[x][f] = log2_micro(1_000_000 - p);
            }
        }
        Model { present, absent }
    }

    /// The log2 likelihood of the grid under this meter rotated by `r` points (the bar lines
    /// at `r + k * bar`).
    fn score(&self, g: &Grid, r: i64) -> i64 {
        self.score_hist(&Hist::new(g, self.present.len()), r)
    }

    fn score_hist(&self, h: &Hist, r: i64) -> i64 {
        let bar = self.present.len() as i64;
        let mut s: i128 = 0;
        for (c, (counts, total)) in h.counts.iter().zip(&h.totals).enumerate() {
            let x = (c as i64 - r).rem_euclid(bar) as usize;
            #[allow(clippy::needless_range_loop)]
            for f in 0..FEATURES {
                let on = i128::from(counts[f]);
                let off = i128::from(*total) - on;
                s += on * i128::from(self.present[x][f]) + off * i128::from(self.absent[x][f]);
            }
        }
        i64::try_from(s).unwrap_or(i64::MIN / 4)
    }
}

/// Feature counts of the grid per residue class of a bar length.
struct Hist {
    counts: Vec<[u32; FEATURES]>,
    totals: Vec<u32>,
}

impl Hist {
    fn new(g: &Grid, bar: usize) -> Hist {
        let bar = bar.max(1);
        let mut counts = vec![[0u32; FEATURES]; bar];
        let mut totals = vec![0u32; bar];
        for (i, &bits) in g.points.iter().enumerate() {
            let c = i % bar;
            totals[c] += 1;
            for (f, n) in counts[c].iter_mut().enumerate() {
                *n += u32::from(bits >> f & 1);
            }
        }
        Hist { counts, totals }
    }
}

/// 2/2 has 4/4's bar lines and differs only in the weight of beat 3, which the position
/// profiles over-read (a 2/2 profile learned from 13 works beats 4/4 on a plain 4/4 tune);
/// against 4/4, 82 % of the first meters in the fitting corpus, it needs [`CUT_TIME_MARGIN`].
fn cut_time_cost(m: Meter) -> i64 {
    if m == (Meter { num: 2, den: 2 }) {
        CUT_TIME_MARGIN
    } else {
        0
    }
}

/// The end position in points, when it is on the sixteenth grid.
fn end_points(end: Q) -> Option<i64> {
    let x = end * Q::int(TATUM);
    (x.denom() == 1).then(|| i64::try_from(x.numer()).unwrap_or(0))
}

/// The end cue's rotation (points) for a bar of `bar` points: the end modulo the bar, when
/// that is a whole number of eighths other than 0 and a note starts in the pickup bar it makes
/// (a silent first bar is a padded start, iv, not a pickup).
fn cue_rotation(g: &Grid, end: Q, bar: i64) -> Option<i64> {
    let e = end_points(end)?.rem_euclid(bar.max(1));
    let sounds = g.points.iter().take(e as usize).any(|b| b & 1 != 0);
    (e != 0 && e % EIGHTH == 0 && sounds).then_some(e)
}

/// (iii): rotation 0 (with `margin`) against the end cue's rotation (points).
fn rotation(g: &Grid, model: &Model, end: Q, margin: i64) -> (i64, Decision) {
    let bar = model.present.len() as i64;
    let h = Hist::new(g, bar as usize);
    let zero = model.score_hist(&h, 0) + margin;
    let mut cands = vec![Candidate {
        label: "pickup 0/16".into(),
        score: zero,
    }];
    let mut best = (0i64, 0usize);
    if let Some(e) = cue_rotation(g, end, bar) {
        let s = model.score_hist(&h, e);
        cands.push(Candidate {
            label: format!("pickup {e}/16"),
            score: s,
        });
        if s > zero {
            best = (e, 1);
        }
    }
    (
        best.0,
        Decision {
            stage: Stage::Meter,
            what: "pickup".into(),
            candidates: cands,
            chosen: best.1,
        },
    )
}

/// 2: the best meter and rotation (points) for a file without a trusted signature, each meter
/// with rotation 0 (plus `margin`) and its end-cue rotation; the end cue adds
/// [`END_BONUS`] where the end falls on a bar line. `daw`: the file's 4/4 is a DAW default,
/// which another meter must beat by [`DAW_MARGIN`].
fn estimate(
    g: &Grid,
    end: Q,
    profiles: &Profiles,
    daw: bool,
    margin: i64,
) -> (Meter, i64, Decision) {
    let mut cands: Vec<Candidate> = Vec::new();
    // (score, index into ESTIMATED, rotation, index into the candidates)
    let mut best: (i64, usize, i64, usize) = (i64::MIN, 0, 0, 0);
    for (i, &(num, den)) in ESTIMATED.iter().enumerate() {
        let m = Meter { num, den };
        if daw && matches!((num, den), (2, 4) | (2, 2)) {
            // the duple relatives of the DAW's 4/4 differ only in where every other bar line
            // goes, which the likelihood cannot tell (a 448-bar 4/4 piece scored 2/4)
            continue;
        }
        let profile = profiles.meters.iter().find(|p| p.time == m);
        let model = Model::new(m, profile);
        let bar = model.present.len() as i64;
        let prior = profile.map_or(METER_PRIOR[i], |p| i64::from(p.prior));
        let daw_cost = if daw && i != 0 { DAW_MARGIN } else { 0 } + cut_time_cost(m);
        let h = Hist::new(g, bar as usize);
        let on_line = end_points(end).is_some_and(|e| e.rem_euclid(bar.max(1)) == 0);
        let mut bs = model.score_hist(&h, 0) + margin + prior - daw_cost;
        if on_line {
            bs += END_BONUS;
        }
        let mut br = 0;
        if let Some(e) = cue_rotation(g, end, bar) {
            let s = model.score_hist(&h, e) + END_BONUS + prior - daw_cost;
            if s > bs {
                bs = s;
                br = e;
            }
        }
        if bs > best.0 {
            best = (bs, i, br, cands.len());
        }
        cands.push(Candidate {
            label: format!("{m} pickup {br}/16"),
            score: bs,
        });
    }
    let (num, den) = ESTIMATED[best.1];
    (
        Meter { num, den },
        best.2,
        Decision {
            stage: Stage::Meter,
            what: "meter".into(),
            candidates: cands,
            chosen: best.3,
        },
    )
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

    fn run_on(src: &Source) -> MeterOut {
        let prof: Profiles = PROFILES;
        run(src, &[], &sit(FileSituation::Grid), &Axis::Ticks, &prof)
    }

    /// A tune in `num`/4 at 480: a bass note and a chord on each downbeat, a longer melody
    /// note on the downbeat, quarters elsewhere; it starts `pickup` quarters before the first
    /// bar line (at tick 0) and ends on a bar line.
    fn tune(num: u64, bars: u64, pickup: u64) -> Vec<N> {
        let q = 480u64;
        let mut out = Vec::new();
        for k in 0..pickup {
            out.push(N::new(k * q, k * q + q, 67 + k as u8));
        }
        let base = pickup * q;
        for b in 0..bars {
            let bar = base + b * num * q;
            out.push(N {
                vel: 100,
                ..N::new(bar, bar + 2 * q, 72)
            });
            out.push(N::new(bar, bar + num * q, 64));
            out.push(N::new(bar, bar + num * q, 60));
            out.push(N::new(bar, bar + num * q, 40 + (b % 5) as u8));
            for k in 2..num {
                out.push(N::new(bar + k * q, bar + k * q + q, 74 + (k % 3) as u8));
            }
        }
        // a pickup piece ends a pickup short of the last bar line
        if pickup > 0 {
            let total = base + bars * num * q - pickup * q;
            out.retain(|n| n.on < total);
            for n in &mut out {
                n.off = n.off.min(total);
            }
        }
        out
    }

    #[test]
    fn an_explicit_meter_is_trusted() {
        let mut s = source(480, tune(3, 8, 0));
        time(&mut s, 0, 3, 4);
        tempo(&mut s, 0, 96_000);
        let out = run_on(&s);
        assert_eq!(out.bars.len(), 8);
        assert!(out
            .bars
            .iter()
            .all(|b| b.time == Meter { num: 3, den: 4 } && !b.pickup));
        assert_eq!(out.estimated, None);
        assert_eq!(out.pickup_estimated, None);
    }

    #[test]
    fn an_explicit_4_4_of_a_notation_writer_is_kept() {
        // 4/4 at 100 per minute in G: not the DAW default, even if the notes looked like 3/4
        let mut s = source(480, tune(3, 8, 0));
        time(&mut s, 0, 4, 4);
        tempo(&mut s, 0, 100_000);
        key(&mut s, 0, 0, 1, false);
        let out = run_on(&s);
        assert!(out.bars.iter().all(|b| b.time == Meter { num: 4, den: 4 }));
        assert_eq!(out.estimated, None);
    }

    #[test]
    fn the_daw_default_is_overridden_by_clear_evidence() {
        let mut s = source(480, tune(3, 16, 0));
        time(&mut s, 0, 4, 4);
        tempo(&mut s, 0, 120_000);
        let out = run_on(&s);
        assert_eq!(
            out.estimated,
            Some(Meter { num: 3, den: 4 }),
            "{:?}",
            out.decisions
        );
        assert_eq!(out.bars.len(), 16);
        // a real 4/4 piece with the same metadata keeps its meter
        let mut s = source(480, tune(4, 16, 0));
        time(&mut s, 0, 4, 4);
        tempo(&mut s, 0, 120_000);
        let out = run_on(&s);
        assert_eq!(out.estimated, None);
        assert!(out.bars.iter().all(|b| b.time == Meter { num: 4, den: 4 }));
    }

    #[test]
    fn no_signature_is_estimated() {
        for num in [3u8, 4] {
            let s = source(480, tune(u64::from(num), 12, 0));
            let out = run_on(&s);
            assert_eq!(
                out.estimated,
                Some(Meter { num, den: 4 }),
                "{:?}",
                out.decisions
            );
        }
    }

    #[test]
    fn musescore_pickup_is_a_partial_bar() {
        // 1/4 for one bar, then 4/4
        let mut s = source(480, tune(4, 6, 1));
        time(&mut s, 0, 1, 4);
        time(&mut s, 480, 4, 4);
        let out = run_on(&s);
        assert!(out.bars[0].pickup);
        assert_eq!(out.bars[0].len, Q::new(1, 4));
        assert_eq!(out.bars[0].time, Meter { num: 4, den: 4 });
        assert_eq!(out.bars[1].start, Q::new(1, 4));
        assert_eq!(out.pickup_estimated, None);
        assert!(out.irregular.is_empty());
    }

    /// [`tune`] with a pickup of `pickup` quarters that ends on a full bar after the pickup (the
    /// end cue: the end falls on a bar line of the rotation).
    fn tune_ending_full(num: u64, bars: u64, pickup: u64) -> Vec<N> {
        let mut notes = tune(num, bars, pickup);
        let last = notes.iter().map(|n| n.off).max().unwrap();
        notes.push(N::new(last, last + pickup * 480, 60));
        notes
    }

    #[test]
    fn an_unpadded_pickup_is_found_by_the_end_cue() {
        let mut s = source(480, tune_ending_full(4, 8, 1));
        time(&mut s, 0, 4, 4);
        tempo(&mut s, 0, 90_000);
        let out = run_on(&s);
        assert_eq!(
            out.pickup_estimated,
            Some(Q::new(1, 4)),
            "{:?}",
            out.decisions
        );
        assert_eq!(out.bars[0].len, Q::new(1, 4));
        assert!(out.bars[0].pickup);
        assert_eq!(out.bars[1].start, Q::new(1, 4));
        assert_eq!(out.bars.last().unwrap().len, Q::ONE);
        assert_eq!(out.bars.len(), 9);
        assert_eq!(out.origin_shift, Q::ZERO);
    }

    #[test]
    fn without_the_end_cue_no_rotation_is_read() {
        // the piece completes its pickup with a short last bar: the end is on rotation 0's
        // bar line, so the only candidate is rotation 0 (the likelihood alone invents
        // pickups in a fifth of the files without one)
        let mut s = source(480, tune(4, 8, 1));
        time(&mut s, 0, 4, 4);
        tempo(&mut s, 0, 90_000);
        let out = run_on(&s);
        assert_eq!(out.pickup_estimated, None, "{:?}", out.decisions);
        assert!(!out.bars[0].pickup);
    }

    #[test]
    fn a_later_signature_on_the_bar_grid_rules_out_a_rotation() {
        let mut s = source(480, tune_ending_full(4, 8, 1));
        time(&mut s, 0, 4, 4);
        time(&mut s, 4 * 1920, 3, 4);
        tempo(&mut s, 0, 90_000);
        let out = run_on(&s);
        assert_eq!(out.pickup_estimated, None);
        assert_eq!(out.bars[4].start, Q::int(4));
        assert_eq!(out.bars[4].time, Meter { num: 3, den: 4 });
    }

    #[test]
    fn a_padded_pickup_starts_the_score_at_the_first_onset() {
        // a DAW's bar 1: three quarters of silence, then the quarter pickup; the last bar
        // completes it
        let mut notes = tune(4, 8, 1);
        for n in &mut notes {
            n.on += 3 * 480;
            n.off += 3 * 480;
        }
        let mut s = source(480, notes);
        time(&mut s, 0, 4, 4);
        tempo(&mut s, 0, 90_000);
        let out = run_on(&s);
        assert_eq!(out.origin_shift, Q::new(3, 4));
        assert_eq!(out.pickup_estimated, Some(Q::new(1, 4)));
        assert_eq!(
            out.bars[0],
            Bar {
                start: Q::new(3, 4),
                len: Q::new(1, 4),
                time: Meter { num: 4, den: 4 },
                pickup: true,
            }
        );
        assert_eq!(out.bars[1].start, Q::ONE);
        assert_eq!(out.bars.last().unwrap().len, Q::new(3, 4));
        assert_eq!(out.bars.len(), 9);
    }

    #[test]
    fn a_padded_pickup_never_starts_after_the_first_note() {
        // the first note a sixteenth after the bar's half (6/16: at 3/16 of 3/8): rounded to
        // the eighth the pickup would start after it; on the eighth before, no half bar of
        // rests is left
        let q = 480u64;
        let mut notes = vec![N::new(3 * q / 4, q, 70)];
        for b in 1..8u64 {
            notes.push(N::new(b * 6 * q / 4, b * 6 * q / 4 + q, 60));
        }
        let mut s = source(480, notes);
        time(&mut s, 0, 6, 16);
        tempo(&mut s, 0, 90_000);
        let out = run_on(&s);
        assert_eq!(out.origin_shift, Q::ZERO);
        assert!(!out.bars[0].pickup);
    }

    #[test]
    fn a_first_bar_with_rests_of_less_than_half_a_bar_is_no_padded_pickup() {
        // a quarter rest, then the first note
        let mut notes = tune(4, 8, 0);
        notes.retain(|n| n.on >= 480);
        notes.push(N::new(480, 960, 70));
        let mut s = source(480, notes);
        time(&mut s, 0, 4, 4);
        tempo(&mut s, 0, 90_000);
        let out = run_on(&s);
        assert_eq!(out.origin_shift, Q::ZERO);
        assert!(!out.bars[0].pickup);
    }

    #[test]
    fn no_pickup_is_invented() {
        let mut s = source(480, tune(4, 8, 0));
        time(&mut s, 0, 4, 4);
        tempo(&mut s, 0, 90_000);
        let out = run_on(&s);
        assert_eq!(out.pickup_estimated, None, "{:?}", out.decisions);
        assert!(!out.bars[0].pickup);
    }

    #[test]
    fn a_time_signature_off_the_grid_fixes_the_rotation() {
        // a quarter pickup in 4/4 and a change to 3/4 at the bar line of bar 4 (tick 480 + 3 bars)
        let mut s = source(480, tune(4, 6, 1));
        time(&mut s, 0, 4, 4);
        time(&mut s, 480 + 3 * 1920, 3, 4);
        tempo(&mut s, 0, 90_000);
        let out = run_on(&s);
        assert_eq!(out.bars[0].len, Q::new(1, 4));
        assert_eq!(out.pickup_estimated, None);
        assert!(out.irregular.is_empty());
        assert_eq!(out.bars[4].start, Q::new(1, 4) + Q::int(3));
        assert_eq!(out.bars[4].time, Meter { num: 3, den: 4 });
    }

    #[test]
    fn a_change_inside_a_bar_makes_it_irregular() {
        let mut s = source(480, tune(4, 6, 0));
        time(&mut s, 0, 4, 4);
        time(&mut s, 2 * 1920 + 960, 3, 4);
        tempo(&mut s, 0, 90_000);
        let out = run_on(&s);
        assert_eq!(out.bars[2].len, Q::new(1, 2));
        assert_eq!(out.irregular, vec![2]);
        assert_eq!(out.bars[3].start, Q::new(5, 2));
        assert_eq!(out.bars[3].time, Meter { num: 3, den: 4 });
    }

    #[test]
    fn a_first_bar_longer_than_half_the_next_is_a_meter_of_its_own() {
        // 2/4 for one bar, then 3/4: not MuseScore's pickup encoding
        let mut s = source(480, tune(3, 6, 0));
        time(&mut s, 0, 2, 4);
        time(&mut s, 960, 3, 4);
        tempo(&mut s, 0, 90_000);
        let out = run_on(&s);
        assert!(!out.bars[0].pickup);
        assert_eq!(out.bars[0].time, Meter { num: 2, den: 4 });
        assert_eq!(out.bars[0].len, Q::new(1, 2));
        assert_eq!(out.bars[1].time, Meter { num: 3, den: 4 });
    }

    #[test]
    fn a_daw_default_4_4_is_not_traded_for_a_duple_meter() {
        // 2/4 music under the DAW default: 2/4 and 2/2 differ from 4/4 only in every other
        // bar line, which the notes cannot tell
        let mut s = source(480, tune(2, 16, 0));
        time(&mut s, 0, 4, 4);
        tempo(&mut s, 0, 120_000);
        let out = run_on(&s);
        assert!(
            out.estimated
                .is_none_or(|m| !matches!((m.num, m.den), (2, 4) | (2, 2))),
            "{:?}",
            out.estimated
        );
    }

    #[test]
    fn the_grace_shifted_origin_is_no_pickup() {
        let mut notes = tune(4, 8, 0);
        for n in &mut notes {
            n.on += 43;
            n.off += 43;
        }
        notes.push(N::new(0, 40, 79));
        let mut s = source(384 + 96, notes);
        s.conductor.origin = 43;
        time(&mut s, 0, 4, 4);
        time(&mut s, 43, 4, 4);
        tempo(&mut s, 0, 90_000);
        let out = run_on(&s);
        assert_eq!(out.pickup_estimated, None, "{:?}", out.decisions);
        assert_eq!(out.bars[0].start, Q::ZERO);
        assert_eq!(out.bars.len(), 8);
    }

    #[test]
    fn metrical_levels() {
        let m44 = Meter { num: 4, den: 4 };
        assert_eq!(
            (0..16).map(|x| level(m44, x)).collect::<Vec<_>>(),
            vec![0, 4, 3, 4, 2, 4, 3, 4, 1, 4, 3, 4, 2, 4, 3, 4]
        );
        let m68 = Meter { num: 6, den: 8 };
        assert_eq!(
            (0..12).map(|x| level(m68, x)).collect::<Vec<_>>(),
            vec![0, 4, 3, 4, 3, 4, 2, 4, 3, 4, 3, 4]
        );
        // 2/2 reads like 4/4; 2/4 has no half bar
        let m22 = Meter { num: 2, den: 2 };
        assert_eq!(
            (0..16).map(|x| level(m22, x)).collect::<Vec<_>>(),
            (0..16).map(|x| level(m44, x)).collect::<Vec<_>>()
        );
        let m24 = Meter { num: 2, den: 4 };
        assert_eq!(
            (0..8).map(|x| level(m24, x)).collect::<Vec<_>>(),
            vec![0, 4, 3, 4, 2, 4, 3, 4]
        );
    }
}
