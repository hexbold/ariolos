//! S8, quantization. Uses [`super::grid`].
//!
//! Input: the notes of S7 ([`OrnamentOut`]), the source, the parts, the situation and the
//! timing. Output: [`QuantizeOut`]: one [`QNote`] per written note with exact rational onset
//! and end (whole notes from the origin), its onset group, `moved`, `completed`, `staccato`;
//! the fates `Kept` of the written notes; swing, same-key overlaps and decisions for the report.
//! Staff and voice are the part's own staff and voice 1 (S9 and S10 decide them later).
//!
//! **Exact streams** (a `grid` file, an exact part): rational recovery: per quarter of a
//! source, the first division of the order P (S3, with the general step) that holds all its
//! onsets within `tol(d)` (at 96 per quarter the floored second point of an 11-tuplet is also a
//! 12th; the quarter's other onsets decide), else per onset the first division that holds it;
//! a tick no division holds goes to the nearest point of the stream's grid (the divisions its
//! notes use, [`super::ornament::GridView`]) and is `moved`. Ends lie on that grid and on the
//! divisions the onsets of the end's quarter took, never on a further division of P (an end
//! 5 % short would land on a 19-tuplet); first rule that applies: a staccato of the stream's
//! pattern (below); an end within [`END_TOL_TICKS`] of the next onset of its source ends there
//! (writer rounding); an end on the grid, or within [`END_TOL_TICKS`] of a grid point, goes
//! there; a gap to the next grid point (at most the next onset) shorter than the smallest grid
//! step and `Params::gate_close_share_micro` of the written length is closed (`completed`;
//! MuseScore plays a 95 % gate); an end on a plain value (an eighth in a piece of quarters), or
//! within [`END_TOL_TICKS`] of one, stays; else the nearest point of either (`moved`). A
//! zero-length percussion note lasts to the next onset of its source, at most a quarter.
//! Same-key overlaps are left to S10 (two voices).
//!
//! **Played streams** (`click`, `free`), on S4's axis:
//!
//! 1. Onset groups: notes of one source whose onsets lie within `Params::group_window_ms` of
//!    the group's first onset and within a quarter of a 16th on the axis form one group,
//!    quantized as a unit at its median onset (an arpeggio of S7 is one group already).
//! 2. Swing: in simple meters, when at least [`SWING_MIN_ONSETS`] onsets lie in the middle of
//!    the beat and their median lies between `Params::swing_min_micro` and `swing_max_micro`
//!    of the beat with at most a tenth as many onsets near the first third, the off-beats of
//!    every beat without a third-position onset are read straight (`swing`).
//! 3. Divisions: per beat (a quarter, a dotted quarter in compound meter, the denominator's
//!    value in other meters with eighths or shorter) a division from {1, 2, 4, 3, 6} (simple)
//!    or {1, 3, 6, 2, 4} (compound), with 8, 12 and 16 (12 in compound beats) only when the
//!    estimated onset spread is below a quarter of their step; cost = sum over the beat's
//!    onsets of (deviation / sigma)^2 / 2 plus ln(d) (each onset picks one of the d points)
//!    minus the log prior of the division given meter, beat and the previous beat's division
//!    (`profiles.divisions`, else [`default_logp`]); Viterbi over the
//!    beats of each source. Sigma: a first pass with [`SIGMA0_DEN`], the plain divisions and 8
//!    (12 in compound beats), then 1.4826 times the median absolute residual, at least
//!    [`SIGMA_FLOOR_US`] of real time; the second pass decides, with fine divisions only from
//!    [`FINE_MIN_GROUPS`] onset groups on (fewer keep the first pass's sigma).
//! 4. Ends, per onset group: the members' sounding lengths from the written onset (a note
//!    released while the sustain pedal is down sounds until the release or the next onset of its
//!    source); members whose ends lie within one grid step or `Params::end_share_micro` of the
//!    onset step form one end (a held note under moving notes splits). A staccato of the
//!    stream's pattern gets the next onset; an end within `end_share_micro` of the onset step
//!    around the next onset of the source (for the last notes: the bar line they sound to)
//!    becomes that onset (a legato overlap is cut there; a gap closed this way is `completed`);
//!    otherwise the nearest point of the grid at the end (the beat's division, at least 8ths),
//!    at least one step after the onset. Same-key overlaps are cut at the later onset
//!    (`overlapping_notes`).
//!
//! **Staccato pattern** per source: notes sounding between `Params::staccato_min_micro` and
//! `staccato_max_micro` of the step to the next onset of their source (exact streams: exactly
//! half, within a tick), that step a quarter or shorter, number at least [`STACCATO_MIN_NOTES`]
//! and at least [`STACCATO_MIN_SHARE_MICRO`] of the source's notes that have a next onset:
//! those notes get the full value and `staccato` (`durations_completed` "staccato"); in exact
//! streams a note of such a source sounding half a value of a quarter or less before a rest
//! gets that value and `staccato` too (right for 91 % of such LilyPond notes and 63 % of
//! ariolos-midi notes, the sounding value for 6 % and 11 %). LilyPond and ariolos-midi play
//! staccato at exactly half (LilyPond 2.26: staccatissimo 1/8, portato 3/4, accent, tenuto and
//! marcato full; ariolos-midi: staccatissimo 1/4, portato 3/4, marcato 2/3; those stay value
//! plus rest). A note sounding exactly half a step of a quarter or less is a staccato in 96 % of
//! the cases; half a step of a half note or more is a value and an equal rest in 95 %.
//!
//! Grace notes take their main note's written onset (`on == off`). `moved`: the written onset,
//! or an end that is not `completed`, differs from the file's tick by more than
//! [`END_TOL_TICKS`]. Every decision is on integers or exact rationals.

use std::collections::{BTreeMap, BTreeSet};

use super::grid::{division_order, nearest_point, recover};
use super::model::{
    Bar, Candidate, Decision, Meter, NoteFate, Params, PedalSpan, Profiles, QNote, Situation,
    Source, SourceKey, SourcePart, Stage, Timing, DIVISIONS,
};
use super::ornament::{grids, OrnamentOut, Pre};
use super::tempo::{position, tick_position, Clock};
use crate::num::Q;

/// Writer rounding of an end, and the tolerance of `moved`: two ticks.
pub(crate) const END_TOL_TICKS: u64 = 2;
/// The first pass's onset spread: 1/96 whole note.
const SIGMA0_DEN: i64 = 96;
/// Sigma from the median of the first pass's absolute residuals: a normal's median of |x| is
/// 0.6745 sigma (thousandths).
const SIGMA_PER_MAD: i64 = 1483;
/// Sigma is at least [`SIGMA_FLOOR_US`] of real time (nobody plays tighter; a few exact onsets
/// measure no spread) and 1/1024 whole note, at most 1/32 whole note.
const SIGMA_FLOOR_US: u64 = 5_000;
/// The `allow` value of the first pass: the plain divisions and the first fine one.
const FIRST_PASS: i64 = -1;
/// Fewer onset groups than this measure no spread: no fine divisions.
const FINE_MIN_GROUPS: usize = 32;
/// Sigma is clamped to 1/1024 .. 1/32 whole note.
const SIGMA_MIN_DEN: i64 = 1024;
const SIGMA_MAX_DEN: i64 = 32;
/// Fewest off-beat onsets of a swing.
const SWING_MIN_ONSETS: usize = 16;
/// Fewest notes and smallest share (millionths) of the staccato pattern.
const STACCATO_MIN_NOTES: usize = 3;
const STACCATO_MIN_SHARE_MICRO: u64 = 50_000;

/// Fixed point of the positions inside the quantizer: billionths of a whole note.
const NANO: i128 = 1_000_000_000;
const MICRO: i128 = 1_000_000;

/// S8's result.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct QuantizeOut {
    /// Ordered by (part, staff, onset, key, first source id).
    pub qnotes: Vec<QNote>,
    /// `Kept` for every written source note (graces too, with `on == off`), by source id.
    pub fates: Vec<(u32, NoteFate)>,
    /// Swung eighths written straight: the measured off-beat share of the beat, millionths.
    pub swing_micro: Option<u32>,
    /// Same-key overlaps cut in played streams: (source id of the cut note, written end).
    pub overlaps: Vec<(u32, Q)>,
    /// The onset spread of the played streams' second pass, millionths of a whole note.
    pub sigma_micro: Option<u32>,
    pub decisions: Vec<Decision>,
}

/// A beat of the quantizer: points `origin + k * len / d` between `start` and `end`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Beat {
    pub start: Q,
    pub end: Q,
    /// Where the beat's grid starts (before `start` for the partial first beat of a pickup).
    pub origin: Q,
    /// The full beat's length.
    pub len: Q,
    pub time: Meter,
    /// Index of the beat in its bar.
    pub index: u8,
    pub compound: bool,
}

/// Compound meters: 3, 6, 9, 12 eighths (or sixteenths).
fn compound(m: Meter) -> bool {
    m.den >= 8 && m.num.is_multiple_of(3)
}

/// The beats of the bars, continued with the last meter up to `end`.
pub(crate) fn beats(bars: &[Bar], end: Q) -> Vec<Beat> {
    let mut out = Vec::new();
    let default = Bar {
        start: Q::ZERO,
        len: Q::ONE,
        time: Meter { num: 4, den: 4 },
        pickup: false,
    };
    let push_bar = |bar: &Bar, out: &mut Vec<Beat>| {
        let m = bar.time;
        let comp = compound(m);
        let b = if comp {
            Q::new(3, i128::from(m.den))
        } else if m.den <= 4 {
            Q::new(1, 4)
        } else {
            Q::new(1, i128::from(m.den))
        };
        let bar_end = bar.start + bar.len;
        if bar.len <= Q::ZERO {
            return;
        }
        // a pickup's beats count back from its end; others from the start
        let anchor = if bar.pickup {
            bar_end - m.bar_len()
        } else {
            bar.start
        };
        let first_k = ((bar.start - anchor) / b).floor_i();
        let mut k = first_k;
        loop {
            let origin = anchor + Q::int(k) * b;
            if origin >= bar_end {
                break;
            }
            let start = origin.max(bar.start);
            let end = (origin + b).min(bar_end);
            out.push(Beat {
                start,
                end,
                origin,
                len: b,
                time: m,
                index: k.clamp(0, 255) as u8,
                compound: comp,
            });
            k += 1;
            if out.len() > 4_000_000 {
                break;
            }
        }
    };
    for bar in bars {
        push_bar(bar, &mut out);
    }
    let mut last = *bars.last().unwrap_or(&default);
    if bars.is_empty() {
        push_bar(&last, &mut out);
    }
    last.pickup = false;
    last.len = last.time.bar_len();
    while out.last().map_or(Q::ZERO, |b| b.end) <= end && out.len() <= 4_000_000 {
        last.start = out.last().map_or(Q::ZERO, |b| b.end);
        push_bar(&last, &mut out);
    }
    out
}

trait FloorI {
    fn floor_i(self) -> i128;
}

impl FloorI for Q {
    fn floor_i(self) -> i128 {
        self.numer().div_euclid(self.denom())
    }
}

fn nano(q: Q) -> i64 {
    let v = q * Q::int(NANO);
    i64::try_from(v.numer().div_euclid(v.denom())).unwrap_or(i64::MAX / 4)
}

/// Index of the beat containing `x` (the first for positions before it).
fn beat_of(beats: &[Beat], x: Q) -> usize {
    beats.partition_point(|b| b.start <= x).saturating_sub(1)
}

/// The divisions a beat may take (step 3 of the module comment).
fn divisions(beat: &Beat, sigma_n: i64) -> Vec<u8> {
    let (mut v, fine): (Vec<u8>, &[u8]) = if beat.compound {
        (vec![1, 3, 6, 2, 4], &[12])
    } else {
        (vec![1, 2, 4, 3, 6], &[8, 12, 16])
    };
    if sigma_n == FIRST_PASS {
        v.push(fine[0]);
        return v;
    }
    for &d in fine {
        // allowed when sigma is below a quarter of the step
        let step_n = nano(beat.len / Q::int(i128::from(d)));
        if i128::from(sigma_n) * 4 < i128::from(step_n) {
            v.push(d);
        }
    }
    v
}

/// ln(d) in millionths, d = 0..=24: an onset's choice among the d points of its beat's
/// division (the division priors count the smallest division that holds a beat's onsets, so a
/// finer one has to pay for its extra points).
const LN_MICRO: [i64; 25] = [
    0, 0, 693_147, 1_098_612, 1_386_294, 1_609_438, 1_791_759, 1_945_910, 2_079_442, 2_197_225,
    2_302_585, 2_397_895, 2_484_907, 2_564_949, 2_639_057, 2_708_050, 2_772_589, 2_833_213,
    2_890_372, 2_944_439, 2_995_732, 3_044_522, 3_091_042, 3_135_494, 3_178_054,
];

/// The divisions of the default tables, in their index order.
const SIMPLE_DIVS: [u8; 8] = [1, 2, 4, 3, 6, 8, 12, 16];
const COMPOUND_DIVS: [u8; 6] = [1, 3, 6, 2, 4, 12];

/// Default log P(division | previous beat's division), millionths of a nat, for quarter beats:
/// row 0 without a previous beat, then one row per previous division (index order of
/// [`SIMPLE_DIVS`]). Counted on a corpus of scores (beats of each staff, the smallest of the
/// divisions that holds the beat's onsets, add-one smoothing; pieces with one simple meter);
/// used while `profiles.divisions` is empty.
const SIMPLE_LOGP: [[i32; 8]; 9] = [
    [
        -49_274,
        -3_739_809,
        -4_069_845,
        -5_137_795,
        -7_558_599,
        -7_095_975,
        -11_490_424,
        -11_490_424,
    ],
    [
        -354_448,
        -2_013_012,
        -1_998_207,
        -3_590_356,
        -7_009_528,
        -7_185_985,
        -11_229_036,
        -11_229_036,
    ],
    [
        -1_424_926,
        -326_394,
        -3_357_370,
        -8_553_101,
        -7_071_496,
        -6_192_247,
        -10_855_686,
        -10_855_686,
    ],
    [
        -1_218_392,
        -2_701_551,
        -463_172,
        -6_180_470,
        -6_944_569,
        -5_341_031,
        -10_470_930,
        -9_777_783,
    ],
    [
        -1_283_978, -5_160_069, -5_200_074, -344_543, -5_956_400, -9_091_895, -7_705_600,
        -9_091_895,
    ],
    [
        -3_123_566, -4_317_488, -4_081_099, -7_718_685, -80_487, -6_332_391, -7_718_685, -7_718_685,
    ],
    [
        -2_613_007, -1_909_909, -1_304_674, -6_525_030, -5_138_735, -704_947, -6_525_030,
        -5_426_417,
    ],
    [
        -1_704_748, -2_397_895, -2_397_895, -1_299_283, -2_397_895, -2_397_895, -2_397_895,
        -2_397_895,
    ],
    [
        -2_564_949, -2_564_949, -1_466_337, -2_564_949, -2_564_949, -2_564_949, -2_564_949,
        -1_178_655,
    ],
];

/// The same for dotted-quarter beats (index order of [`COMPOUND_DIVS`]; pieces with one
/// compound meter).
const COMPOUND_LOGP: [[i32; 6]; 7] = [
    [
        -747_508, -885_038, -2_351_375, -5_934_894, -4_836_282, -4_836_282,
    ],
    [
        -309_453, -1_554_494, -3_029_200, -7_808_323, -6_422_029, -5_410_428,
    ],
    [
        -1_697_381, -286_924, -2_780_584, -8_165_079, -8_165_079, -5_600_130,
    ],
    [
        -2_756_953, -2_303_035, -196_926, -7_705_713, -7_705_713, -4_239_977,
    ],
    [
        -1_791_759, -1_791_759, -1_791_759, -1_791_759, -1_791_759, -1_791_759,
    ],
    [
        -916_291, -1_609_438, -2_302_585, -2_302_585, -2_302_585, -2_302_585,
    ],
    [
        -1_892_564, -1_805_553, -735_111, -4_290_459, -4_290_459, -1_725_510,
    ],
];

/// The default log prior of a division (millionths of a nat), used where the profiles have no
/// table: [`SIMPLE_LOGP`] or [`COMPOUND_LOGP`].
pub(crate) fn default_logp(compound: bool, d: u8, prev: Option<u8>) -> i64 {
    let (divs, row): (&[u8], &[i32]) = if compound {
        let r = prev
            .and_then(|p| COMPOUND_DIVS.iter().position(|&x| x == p))
            .map_or(0, |i| i + 1);
        (&COMPOUND_DIVS, &COMPOUND_LOGP[r])
    } else {
        let r = prev
            .and_then(|p| SIMPLE_DIVS.iter().position(|&x| x == p))
            .map_or(0, |i| i + 1);
        (&SIMPLE_DIVS, &SIMPLE_LOGP[r])
    };
    divs.iter()
        .position(|&x| x == d)
        .map_or(-12_000_000, |i| i64::from(row[i]))
}

fn logp(profiles: &Profiles, beat: &Beat, d: u8, prev: Option<u8>) -> i64 {
    let di = DIVISIONS.iter().position(|&x| x == d);
    let pi = prev
        .and_then(|p| DIVISIONS.iter().position(|&x| x == p))
        .unwrap_or(DIVISIONS.len());
    if let Some(di) = di {
        if let Some(row) = profiles.divisions.iter().find(|r| {
            r.time == beat.time
                && usize::from(r.beat) == usize::from(beat.index)
                && usize::from(r.prev) == pi
        }) {
            return i64::from(row.logp[di]);
        }
    }
    default_logp(beat.compound, d, prev)
}

/// The nearest point of division `d` of a beat to `x_n` (nano): (index k, point nano).
fn nearest_k(beat: &Beat, d: u8, x_n: i64) -> (i128, i64) {
    let o = nano(beat.origin);
    let b = i128::from(nano(beat.len)).max(1);
    let d = i128::from(d.max(1));
    let lo = ((beat.start - beat.origin) * Q::int(d) / beat.len)
        .numer()
        .div_euclid(((beat.start - beat.origin) * Q::int(d) / beat.len).denom());
    let lo = if Q::int(lo) * beat.len / Q::int(d) + beat.origin < beat.start {
        lo + 1
    } else {
        lo
    };
    let hi_q = (beat.end - beat.origin) * Q::int(d) / beat.len;
    let hi = hi_q.numer().div_euclid(hi_q.denom());
    let k0 = (i128::from(x_n) - i128::from(o)) * d / b;
    let mut best: Option<(i128, i64, i128)> = None;
    for k in [k0 - 1, k0, k0 + 1, k0 + 2] {
        let k = k.clamp(lo, hi.max(lo));
        let p = i128::from(o) + k * b / d;
        let dist = (p - i128::from(x_n)).abs();
        if best.is_none_or(|bb| dist < bb.2 || (dist == bb.2 && k < bb.0)) {
            best = Some((k, p as i64, dist));
        }
    }
    let (k, p, _) = best.unwrap_or((lo, o, 0));
    (k, p)
}

fn point(beat: &Beat, d: u8, k: i128) -> Q {
    beat.origin + Q::int(k) * beat.len / Q::int(i128::from(d.max(1)))
}

/// A Viterbi result: (beat index, division) along the path, and per group (written onset,
/// beat index, division).
type Path = (Vec<(usize, u8)>, Vec<(Q, usize, u8)>);

/// One onset group of a played stream.
#[derive(Debug, Clone)]
struct Group {
    /// Median raw onset.
    x: Q,
    x_n: i64,
    members: Vec<usize>,
}

/// S8.
pub(crate) fn run(
    source: &Source,
    parts: &[SourcePart],
    situation: &Situation,
    timing: &Timing,
    orn: &OrnamentOut,
    profiles: &Profiles,
) -> QuantizeOut {
    let c = &source.conductor;
    let p = &profiles.params;
    let ppq = c.ppq.max(1);
    let clock = Clock::new(c);
    let pres = &orn.notes;
    let n = pres.len();
    let mut out = QuantizeOut::default();
    let grid_of = grids(source, parts, situation, p);
    let order = division_order(ppq);
    let end_all = pres
        .iter()
        .map(|x| x.off.max(x.on))
        .max()
        .unwrap_or(Q::ZERO);
    let beats = beats(&timing.bars, end_all + Q::ONE);

    let mut q_on: Vec<Option<Q>> = vec![None; n];
    let mut q_off: Vec<Option<Q>> = vec![None; n];
    let mut moved = vec![false; n];
    let mut completed = vec![false; n];
    let mut staccato = vec![false; n];
    // the division chosen per (source, beat) in played streams, for the ends
    let mut chosen: BTreeMap<(SourceKey, usize), u8> = BTreeMap::new();

    // streams: (source) -> pre indices of written (non-grace) notes, by onset
    let mut streams: BTreeMap<SourceKey, Vec<usize>> = BTreeMap::new();
    for (i, x) in pres.iter().enumerate() {
        if x.grace_of.is_none() {
            streams.entry(x.source).or_default().push(i);
        }
    }
    for idx in streams.values_mut() {
        idx.sort_by_key(|&i| (pres[i].on_tick, pres[i].key, pres[i].src[0]));
    }

    // ---- onsets of exact streams: per quarter of a stream, the first division that holds all
    // its onsets, else per onset; the divisions used per (source, quarter) also hold its ends
    let mut qdiv: BTreeMap<(SourceKey, u64), Vec<u32>> = BTreeMap::new();
    for (skey, idx) in &streams {
        let exact: Vec<usize> = idx.iter().copied().filter(|&i| pres[i].exact).collect();
        let mut by_quarter: BTreeMap<u64, Vec<(usize, u64)>> = BTreeMap::new();
        for &i in &exact {
            let rel = pres[i].on_tick.saturating_sub(c.origin);
            by_quarter
                .entry(rel / u64::from(ppq))
                .or_default()
                .push((i, rel));
        }
        for ons in by_quarter.values() {
            let shared = order.iter().copied().find(|&d| {
                ons.iter()
                    .all(|&(_, rel)| nearest_point(ppq, d, rel).is_some())
            });
            for &(i, rel) in ons {
                let quarter = rel / u64::from(ppq);
                let at = shared
                    .and_then(|d| {
                        nearest_point(ppq, d, rel)
                            .map(|k| (d, Q::new(i128::from(k), 4 * i128::from(d))))
                    })
                    .or_else(|| recover(ppq, &order, rel).map(|r| (r.division, r.position())));
                if let Some((d, _)) = at {
                    let e = qdiv.entry((*skey, quarter)).or_default();
                    if !e.contains(&d) {
                        e.push(d);
                    }
                }
                let at = at.map(|a| a.1);
                match at {
                    Some(q) => q_on[i] = Some(q),
                    None => {
                        let g = grid_of.get(&pres[i].part);
                        let pre = g.map_or(&order[..1], |g| &g.used[..]);
                        q_on[i] = Some(snap_ticks(ppq, pre, rel).0);
                        moved[i] = true;
                    }
                }
            }
        }
    }

    // ---- onsets of played streams
    let played: Vec<(SourceKey, Vec<usize>)> = streams
        .iter()
        .map(|(k, v)| {
            (
                *k,
                v.iter()
                    .copied()
                    .filter(|&i| !pres[i].exact)
                    .collect::<Vec<_>>(),
            )
        })
        .filter(|(_, v)| !v.is_empty())
        .collect();
    let mut groups_of: BTreeMap<SourceKey, Vec<Group>> = BTreeMap::new();
    for (key, idx) in &played {
        groups_of.insert(*key, onset_groups(pres, idx, &clock, p.group_window_ms));
    }
    if !groups_of.is_empty() {
        // swing
        let swing = detect_swing(&groups_of, &beats, p);
        if let Some(r) = swing {
            out.swing_micro = Some(r);
            for gs in groups_of.values_mut() {
                straighten(gs, &beats, r);
            }
        }
        // two passes: sigma from the first
        // pass 1 may also take the first fine division (32nds; 32nds in compound beats): a
        // run of 32nds no plain division writes does not inflate sigma, and the priors keep
        // jittered notes on plain divisions
        let sigma0 = NANO as i64 / SIGMA0_DEN;
        let mut resid: Vec<i64> = Vec::new();
        for gs in groups_of.values() {
            let (_, qs) = viterbi(gs, &beats, sigma0, FIRST_PASS, profiles);
            for (g, (q, _, _)) in gs.iter().zip(&qs) {
                resid.push((nano(*q) - g.x_n).abs());
            }
        }
        // the median absolute residual read as a normal's (robust against the misfits of the
        // values the first pass cannot write, while they are fewer than half)
        let n_groups = resid.len();
        let mad = median_i64(&mut resid);
        let floor = sigma_floor(pres, &clock).max(NANO as i64 / SIGMA_MIN_DEN);
        let mut sigma = (mad * SIGMA_PER_MAD / 1000).clamp(floor, NANO as i64 / SIGMA_MAX_DEN);
        if n_groups < FINE_MIN_GROUPS {
            // a few onsets measure no spread: assume the first pass's
            sigma = sigma.max(sigma0);
        }
        out.sigma_micro = Some((i128::from(sigma) * MICRO / NANO) as u32);
        // too few onsets measure no spread: no fine divisions then
        let allow = if n_groups >= FINE_MIN_GROUPS {
            sigma
        } else {
            i64::MAX / 8
        };
        let mut hist: BTreeMap<u8, i64> = BTreeMap::new();
        for (key, gs) in &groups_of {
            let (path, qs) = viterbi(gs, &beats, sigma, allow, profiles);
            for (bi, d) in path {
                chosen.insert((*key, bi), d);
                *hist.entry(d).or_default() += 1;
            }
            for (g, (q, _, _)) in gs.iter().zip(&qs) {
                for &m in &g.members {
                    q_on[m] = Some(*q);
                }
            }
        }
        out.decisions.push(Decision {
            stage: Stage::Quantize,
            what: "sigma".into(),
            candidates: vec![Candidate {
                label: format!("sigma 1/{}", NANO as i64 / sigma.max(1)),
                score: i64::from(out.sigma_micro.unwrap_or(0)),
            }],
            chosen: 0,
        });
        out.decisions.push(Decision {
            stage: Stage::Quantize,
            what: "divisions".into(),
            candidates: hist
                .iter()
                .map(|(d, k)| Candidate {
                    label: format!("{d}"),
                    score: k * MICRO as i64,
                })
                .collect(),
            chosen: 0,
        });
        if let Some(r) = swing {
            out.decisions.push(Decision {
                stage: Stage::Quantize,
                what: "swing".into(),
                candidates: vec![Candidate {
                    label: "swing".into(),
                    score: i64::from(r),
                }],
                chosen: 0,
            });
        }
    }

    // ---- ends
    let mut stacc_sources: Vec<SourceKey> = Vec::new();
    for (key, idx) in &streams {
        let next_of = next_onsets(pres, idx, &q_on);
        let stacc = staccato_pattern(pres, idx, &next_of, &q_on, ppq, p);
        if stacc {
            stacc_sources.push(*key);
        }
        for &i in idx {
            let x = &pres[i];
            if !x.exact {
                continue;
            }
            let on = q_on[i].unwrap_or(x.on);
            let next = next_of.get(&i).copied();
            let end_quarter = x.off_tick.saturating_sub(c.origin) / u64::from(ppq);
            let mut grid: Vec<u32> = grid_of.get(&x.part).map_or_else(
                || order.iter().copied().take(8).collect(),
                |g| g.used.clone(),
            );
            for d in qdiv.get(&(*key, end_quarter)).into_iter().flatten() {
                if !grid.contains(d) {
                    grid.push(*d);
                }
            }
            let (e, mv, done, st) = exact_end(x, on, next, stacc, ppq, c.origin, &grid, p);
            q_off[i] = Some(e);
            moved[i] |= mv;
            completed[i] = done;
            staccato[i] = st;
        }
        // played: per onset group
        if let Some(gs) = groups_of.get(key) {
            let ec = EndCtx {
                key: *key,
                pres,
                q_on: &q_on,
                next_of: &next_of,
                raw_of: gs
                    .iter()
                    .filter_map(|g| g.members.first().and_then(|&m| q_on[m]).map(|q| (q, g.x)))
                    .collect(),
                stacc,
                beats: &beats,
                chosen: &chosen,
                source,
                timing,
                ppq,
                p,
            };
            for g in gs {
                played_ends(&ec, g, &mut q_off, &mut completed, &mut staccato);
            }
        }
    }
    if !stacc_sources.is_empty() {
        out.decisions.push(Decision {
            stage: Stage::Quantize,
            what: "staccato".into(),
            candidates: stacc_sources
                .iter()
                .map(|k| Candidate {
                    label: format!("track {} port {} channel {}", k.track, k.port, k.ch + 1),
                    score: 0,
                })
                .collect(),
            chosen: 0,
        });
    }

    // ---- same-key overlaps in played streams: cut at the later onset
    let mut by_key: BTreeMap<(SourceKey, u8), Vec<usize>> = BTreeMap::new();
    for (i, x) in pres.iter().enumerate() {
        if x.grace_of.is_none() && !x.exact {
            by_key.entry((x.source, x.key)).or_default().push(i);
        }
    }
    for v in by_key.values_mut() {
        v.sort_by_key(|&i| (q_on[i], pres[i].src[0]));
        for w in v.windows(2) {
            let (a, b) = (w[0], w[1]);
            let (Some(oa), Some(ob), Some(ea)) = (q_on[a], q_on[b], q_off[a]) else {
                continue;
            };
            if ob > oa && ea > ob {
                q_off[a] = Some(ob);
                out.overlaps.push((pres[a].src[0], ob));
            }
        }
    }

    // ---- graces take their main note's onset
    for (i, x) in pres.iter().enumerate() {
        if let Some(m) = x.grace_of {
            let at = q_on[m].unwrap_or(pres[m].on);
            q_on[i] = Some(at);
            q_off[i] = Some(at);
        }
    }

    // ---- moved: against the file's ticks
    let tolq = Q::new(i128::from(END_TOL_TICKS), 4 * i128::from(ppq));
    for (i, x) in pres.iter().enumerate() {
        if x.grace_of.is_some() || x.exact {
            continue;
        }
        let on = q_on[i].unwrap_or(x.on);
        let file_on = tick_position(c, x.on_tick);
        let mut mv = (on - file_on).abs_q() > tolq;
        if !completed[i] {
            let file_off = tick_position(c, x.off_tick);
            mv |= (q_off[i].unwrap_or(x.off) - file_off).abs_q() > tolq;
        }
        moved[i] = mv;
    }

    // ---- the notes
    let mut ids: Vec<usize> = (0..n).collect();
    ids.sort_by_key(|&i| {
        (
            pres[i].part,
            pres[i].staff,
            q_on[i].unwrap_or(pres[i].on),
            pres[i].grace_of.is_none(),
            pres[i].on_tick,
            pres[i].key,
            pres[i].src[0],
        )
    });
    let mut group_id: BTreeMap<(SourceKey, Q), u32> = BTreeMap::new();
    for &i in &ids {
        let x = &pres[i];
        let on = q_on[i].unwrap_or(x.on);
        let mut off = q_off[i].unwrap_or(on);
        if x.grace_of.is_none() && off <= on {
            off = on + min_step(&beats, on);
        }
        let next = group_id.len() as u32;
        let group = *group_id.entry((x.source, on)).or_insert(next);
        out.qnotes.push(QNote {
            part: x.part,
            src: x.src.clone(),
            key: x.key,
            on,
            off,
            group,
            staff: x.staff,
            voice: 1,
            grace: x.grace_of.is_some(),
            ornament: x.ornament,
            staccato: staccato[i],
            spelled: None,
            drum: None,
            lyrics: Vec::new(),
            moved: moved[i],
            completed: completed[i],
        });
        out.fates.push((
            x.src[0],
            NoteFate::Kept {
                part: x.part,
                on,
                off,
            },
        ));
    }
    out.fates.sort_by_key(|f| f.0);
    out
}

trait AbsQ {
    fn abs_q(self) -> Q;
}

impl AbsQ for Q {
    fn abs_q(self) -> Q {
        if self < Q::ZERO {
            -self
        } else {
            self
        }
    }
}

/// The nearest point of the divisions to `rel` ticks: (position, distance in ticks rounded
/// up). Ties go to the earlier division and the earlier point.
fn snap_ticks(ppq: u32, divisions: &[u32], rel: u64) -> (Q, u64) {
    let ppq = u128::from(ppq.max(1));
    let rel = u128::from(rel);
    let mut best: Option<(u128, u128, u128, u128)> = None; // (dist * d', d, k, dist num)
    for &d in divisions {
        let d = u128::from(d.max(1));
        let k = (2 * rel * d + ppq) / (2 * ppq);
        for k in [k.saturating_sub(1), k, k + 1] {
            let dist = (rel * d).abs_diff(k * ppq); // ticks * d
                                                    // compare dist / d across divisions: dist * other_d
            let better = match best {
                None => true,
                Some((_, bd, _, bdist)) => dist * bd < bdist * d,
            };
            if better {
                best = Some((0, d, k, dist));
            }
        }
    }
    let (_, d, k, dist) = best.unwrap_or((0, 1, 0, 0));
    let pos = Q::new(k as i128, 4 * d as i128);
    (pos, (dist.div_ceil(d.max(1))) as u64)
}

/// The written onset of the next onset of the same source after each note (by onset).
fn next_onsets(pres: &[Pre], idx: &[usize], q_on: &[Option<Q>]) -> BTreeMap<usize, Q> {
    let mut ons: Vec<Q> = idx.iter().map(|&i| q_on[i].unwrap_or(pres[i].on)).collect();
    ons.sort();
    ons.dedup();
    let mut out = BTreeMap::new();
    for &i in idx {
        let on = q_on[i].unwrap_or(pres[i].on);
        let j = ons.partition_point(|&t| t <= on);
        if let Some(&t) = ons.get(j) {
            out.insert(i, t);
        }
    }
    out
}

/// The staccato pattern of a source (module comment).
fn staccato_pattern(
    pres: &[Pre],
    idx: &[usize],
    next_of: &BTreeMap<usize, Q>,
    q_on: &[Option<Q>],
    ppq: u32,
    p: &Params,
) -> bool {
    let mut with_next = 0usize;
    let mut half = 0usize;
    for &i in idx {
        let x = &pres[i];
        let Some(&next) = next_of.get(&i) else {
            continue;
        };
        let on = q_on[i].unwrap_or(x.on);
        with_next += 1;
        if is_half(x, on, next, ppq, p) {
            half += 1;
        }
    }
    half >= STACCATO_MIN_NOTES
        && (half as u64) * 1_000_000 >= STACCATO_MIN_SHARE_MICRO * with_next as u64
}

/// The note sounds about half the step to its next onset, a quarter or shorter: exactly (within
/// a tick) in an exact stream, between `staccato_min_micro` and `staccato_max_micro` in a
/// played one.
fn is_half(x: &Pre, on: Q, next: Q, ppq: u32, p: &Params) -> bool {
    let step = next - on;
    if step <= Q::ZERO || step > Q::new(1, 4) {
        // a half note sounding a quarter is a quarter and a rest
        return false;
    }
    let sounding = x.off - x.on;
    if x.exact {
        let one = Q::new(1, 4 * i128::from(ppq.max(1)));
        (sounding * Q::int(2) - step).abs_q() <= one
    } else {
        let r = sounding / step * Q::int(MICRO);
        r >= Q::int(i128::from(p.staccato_min_micro))
            && r <= Q::int(i128::from(p.staccato_max_micro))
    }
}

/// The end of a note of an exact stream (module comment): (end, moved, completed, staccato).
/// `grid`: the divisions in use, and those the onsets of the end's quarter took.
#[allow(clippy::too_many_arguments)]
fn exact_end(
    x: &Pre,
    on: Q,
    next: Option<Q>,
    stacc: bool,
    ppq: u32,
    origin: u64,
    grid: &[u32],
    p: &Params,
) -> (Q, bool, bool, bool) {
    let tick = Q::new(1, 4 * i128::from(ppq.max(1)));
    let tol = tick * Q::int(i128::from(END_TOL_TICKS));
    let smallest = grid.iter().copied().max().unwrap_or(1);
    let step = Q::new(1, 4 * i128::from(smallest.max(1)));
    let on_rel = x.on_tick.saturating_sub(origin);
    let mut off_rel = x.off_tick.saturating_sub(origin);
    if x.off_tick <= x.on_tick {
        // a zero-length percussion note: to the next onset, at most a quarter
        let quarter = Q::new(1, 4);
        let len = next.map_or(quarter, |nx| (nx - on).min(quarter));
        let len_ticks = (len / tick).round_half_even().max(1) as u64;
        off_rel = on_rel + len_ticks;
    }
    let off = Q::new(i128::from(off_rel), 4 * i128::from(ppq.max(1)));
    let dyadic: Vec<u32> = [1u32, 2, 4, 8, 16, 32]
        .into_iter()
        .filter(|&d| d <= (ppq / 2).max(1))
        .collect();
    if let Some(nx) = next {
        // staccato of the stream's pattern
        if stacc && is_half(x, on, nx, ppq, p) {
            return (nx, false, true, true);
        }
        // a staccato before a rest: twice the sounding length, a quarter or less, on the grid
        let twice = on + (off - on) * Q::int(2);
        if stacc && x.off_tick > x.on_tick && twice + tol < nx && twice - on <= Q::new(1, 4) {
            let t2 = on_rel + 2 * (x.off_tick - x.on_tick);
            if grid
                .iter()
                .chain(&dyadic)
                .any(|&d| nearest_point(ppq, d, t2).is_some())
            {
                return (twice, false, true, true);
            }
        }
        // writer rounding at the next onset
        if (off - nx).abs_q() <= tol {
            return (nx, false, false, false);
        }
    }
    // a writer's gate: the end of the value the sounding length is that share of, unless the
    // end is a point of the grid or a plain value within the writer's rounding (it stays)
    if x.off_tick > x.on_tick {
        let mut all = grid.to_vec();
        all.extend(dyadic.iter().copied().filter(|d| !grid.contains(d)));
        if snap_ticks(ppq, &all, off_rel).1 > END_TOL_TICKS {
            if let Some(q) = gate_end(on, off, next, tol) {
                return (q, false, true, false);
            }
        }
    }
    // on the stream's grid, or within the writer's rounding of it
    if let Some(q) = on_or_near(ppq, grid, off_rel, on) {
        return (q, false, false, false);
    }
    // gate repair: the next point of the grid (at most the next onset) when the gap is below
    // the smallest step and `gate_close_share_micro` of the written length
    let after = next_point(ppq, grid, off_rel).min(next.unwrap_or(Q::int(i128::MAX / 8)));
    if after > off && after > on {
        let gap = after - off;
        let share =
            gap * Q::int(MICRO) < (after - on) * Q::int(i128::from(p.gate_close_share_micro));
        if gap < step && share {
            return (after, false, true, false);
        }
    }
    // a plain value the stream's onsets do not use (an eighth in a piece of quarters)
    if let Some(q) = on_or_near(ppq, &dyadic, off_rel, on) {
        return (q, false, false, false);
    }
    let mut all = grid.to_vec();
    all.extend(dyadic.iter().copied().filter(|d| !grid.contains(d)));
    let (sq, _) = snap_ticks(ppq, &all, off_rel);
    let q = if sq > on { sq } else { on + step };
    (q, true, false, false)
}

/// Shares of the written length that writers sound, off the written grid: 95 % (MuseScore one tick
/// less; unslurred winds) and two thirds (ariolos-midi's marcato). Staccato, staccatissimo and
/// portato end on the grid of plain values and stay.
const WRITER_GATES: [(i128, i128); 2] = [(19, 20), (2, 3)];

/// The written end of an exact stream's off-grid end that a writer's gate explains
/// ([`WRITER_GATES`]): the next onset of the source, else the end of one written value from
/// the onset (plain, dotted or double dotted, straight or a triplet value, a 64th to a dotted
/// whole), whose share is the sounding length within the writer's rounding (`tol`). Closing a
/// 95 % gate to the next grid point gives neither the written nor the file's length (a whole
/// note sounding 19/20 becomes 31/32).
fn gate_end(on: Q, off: Q, next: Option<Q>, tol: Q) -> Option<Q> {
    let sounding = off - on;
    for (n, d) in WRITER_GATES {
        let r = Q::new(n, d);
        let fits = |len: Q| len > sounding && (sounding - r * len).abs_q() <= tol;
        if let Some(nx) = next.filter(|nx| fits(*nx - on)) {
            return Some(nx);
        }
        let mut best: Option<Q> = None;
        for den in [1i128, 2, 4, 8, 16, 32, 64] {
            for dots in 0..=2i128 {
                let p = 1i128 << dots;
                for f in [Q::ONE, Q::new(2, 3)] {
                    let len = Q::new(2 * p - 1, p * den) * f;
                    if len <= Q::new(3, 2) && fits(len) && best.is_none_or(|b| len < b) {
                        best = Some(len);
                    }
                }
            }
        }
        if let Some(len) = best {
            return Some(on + len);
        }
    }
    None
}

/// A point of the divisions after `on` that holds the tick (within `tol(d)`) or lies within
/// [`END_TOL_TICKS`] of it.
fn on_or_near(ppq: u32, divisions: &[u32], rel: u64, on: Q) -> Option<Q> {
    for &d in divisions {
        if let Some(k) = nearest_point(ppq, d, rel) {
            let q = Q::new(i128::from(k), 4 * i128::from(d));
            if q > on {
                return Some(q);
            }
        }
    }
    let (sq, dist) = snap_ticks(ppq, divisions, rel);
    (dist <= END_TOL_TICKS && sq > on).then_some(sq)
}

/// The first point of the divisions after `rel` ticks (whole notes from the origin).
fn next_point(ppq: u32, divisions: &[u32], rel: u64) -> Q {
    let at = Q::new(i128::from(rel), 4 * i128::from(ppq.max(1)));
    divisions
        .iter()
        .map(|&d| {
            let d = i128::from(d.max(1));
            // the smallest k with k / (4 d) > at
            let k = (at * Q::int(4 * d))
                .numer()
                .div_euclid((at * Q::int(4 * d)).denom())
                + 1;
            Q::new(k, 4 * d)
        })
        .min()
        .unwrap_or(at)
}

/// The smallest step of the beat at `at` (a 16th of a quarter beat, at least).
fn min_step(beats: &[Beat], at: Q) -> Q {
    let b = beats
        .get(beat_of(beats, at))
        .map_or(Q::new(1, 4), |b| b.len);
    b / Q::int(4)
}

/// Onset groups of a played stream (module comment, step 1).
fn onset_groups(pres: &[Pre], idx: &[usize], clock: &Clock, window_ms: u32) -> Vec<Group> {
    let mut v: Vec<usize> = idx.to_vec();
    v.sort_by_key(|&i| (pres[i].on, pres[i].key, pres[i].src[0]));
    let window_us = u64::from(window_ms) * 1000;
    let max_pos = Q::new(1, 64);
    let mut out: Vec<Group> = Vec::new();
    let mut cur: Vec<usize> = Vec::new();
    let flush = |cur: &mut Vec<usize>, out: &mut Vec<Group>| {
        if cur.is_empty() {
            return;
        }
        let mut xs: Vec<Q> = cur.iter().map(|&i| pres[i].on).collect();
        xs.sort();
        let x = xs[(xs.len() - 1) / 2];
        out.push(Group {
            x,
            x_n: nano(x),
            members: std::mem::take(cur),
        });
    };
    for &i in &v {
        if let Some(&f) = cur.first() {
            let a = &pres[f];
            let b = &pres[i];
            let dt = clock.us(b.on_tick).saturating_sub(clock.us(a.on_tick));
            if dt > window_us || b.on - a.on > max_pos {
                flush(&mut cur, &mut out);
            }
        }
        cur.push(i);
    }
    flush(&mut cur, &mut out);
    out
}

/// [`SIGMA_FLOOR_US`] as nano whole notes at the tempo of the median onset.
fn sigma_floor(pres: &[Pre], clock: &Clock) -> i64 {
    let mut ticks: Vec<u64> = pres
        .iter()
        .filter(|x| !x.exact)
        .map(|x| x.on_tick)
        .collect();
    if ticks.is_empty() {
        return 0;
    }
    ticks.sort_unstable();
    let upq = clock.us_per_quarter(ticks[(ticks.len() - 1) / 2]).max(1);
    let v = i128::from(SIGMA_FLOOR_US) * NANO / (4 * i128::from(upq));
    i64::try_from(v).unwrap_or(0)
}

fn median_i64(v: &mut [i64]) -> i64 {
    if v.is_empty() {
        return 0;
    }
    v.sort_unstable();
    v[(v.len() - 1) / 2]
}

/// The phase (millionths of the beat) of a position in its beat.
fn phase(beats: &[Beat], x: Q) -> (usize, i64) {
    let bi = beat_of(beats, x);
    let b = &beats[bi.min(beats.len().saturating_sub(1))];
    let ph = (x - b.origin) / b.len * Q::int(MICRO);
    (
        bi,
        i64::try_from(ph.numer().div_euclid(ph.denom())).unwrap_or(0),
    )
}

/// Swing (module comment, step 2): the measured off-beat share, millionths.
fn detect_swing(
    groups: &BTreeMap<SourceKey, Vec<Group>>,
    beats: &[Beat],
    p: &super::model::Params,
) -> Option<u32> {
    if beats.is_empty() {
        return None;
    }
    let mut mid: Vec<i64> = Vec::new();
    let mut thirds = 0usize;
    for gs in groups.values() {
        for g in gs {
            let (bi, ph) = phase(beats, g.x);
            let b = &beats[bi];
            if b.compound || b.len != Q::new(1, 4) {
                continue;
            }
            if (400_000..800_000).contains(&ph) {
                mid.push(ph);
            } else if (250_000..400_000).contains(&ph) {
                thirds += 1;
            }
        }
    }
    if mid.len() < SWING_MIN_ONSETS || thirds * 10 > mid.len() {
        return None;
    }
    let m = median_i64(&mut mid);
    let (lo, hi) = (i64::from(p.swing_min_micro), i64::from(p.swing_max_micro));
    (lo..=hi).contains(&m).then_some(m as u32)
}

/// Reads the swung off-beats of beats without a third-position onset straight: phase r of the
/// beat maps to the middle, the halves either side stretch linearly.
fn straighten(groups: &mut [Group], beats: &[Beat], r: u32) {
    let r = Q::new(i128::from(r), MICRO);
    let mut third: BTreeSet<usize> = BTreeSet::new();
    for g in groups.iter() {
        let (bi, ph) = phase(beats, g.x);
        if (250_000..400_000).contains(&ph) {
            third.insert(bi);
        }
    }
    for g in groups.iter_mut() {
        let bi = beat_of(beats, g.x);
        let b = &beats[bi.min(beats.len() - 1)];
        if b.compound || b.len != Q::new(1, 4) || third.contains(&bi) {
            continue;
        }
        let ph = (g.x - b.origin) / b.len;
        if ph < Q::ZERO || ph > Q::ONE {
            continue;
        }
        let half = Q::new(1, 2);
        let mapped = if ph <= r {
            ph * half / r
        } else {
            half + (ph - r) * half / (Q::ONE - r)
        };
        g.x = b.origin + mapped * b.len;
        g.x_n = nano(g.x);
    }
}

/// The Viterbi of step 3 over the beats of one stream's groups: (beat index, division) along
/// the path, and per group (written onset, beat index, division).
fn viterbi(
    groups: &[Group],
    beats: &[Beat],
    sigma_n: i64,
    allow_n: i64,
    profiles: &Profiles,
) -> Path {
    if groups.is_empty() || beats.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let gbeat: Vec<usize> = groups.iter().map(|g| beat_of(beats, g.x)).collect();
    let first = gbeat.iter().copied().min().unwrap_or(0);
    let last = gbeat.iter().copied().max().unwrap_or(0);
    // groups per beat
    let mut in_beat: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (gi, &bi) in gbeat.iter().enumerate() {
        in_beat.entry(bi).or_default().push(gi);
    }
    let sig2 = i128::from(sigma_n.max(1)).pow(2);
    let mut states: Vec<Vec<u8>> = Vec::with_capacity(last - first + 1);
    let mut cost: Vec<Vec<i64>> = Vec::new();
    let mut back: Vec<Vec<usize>> = Vec::new();
    for (bi, beat) in beats.iter().enumerate().take(last + 1).skip(first) {
        let ds = divisions(beat, allow_n);
        let fit: Vec<i64> = ds
            .iter()
            .map(|&d| {
                let mut s: i128 = 0;
                for &gi in in_beat.get(&bi).map(Vec::as_slice).unwrap_or(&[]) {
                    let (_, pt) = nearest_k(beat, d, groups[gi].x_n);
                    let dev = i128::from(pt) - i128::from(groups[gi].x_n);
                    // the deviation, and the onset's choice among the division's points
                    s += dev * dev * MICRO / (2 * sig2)
                        + i128::from(LN_MICRO[usize::from(d.min(24))]);
                }
                i64::try_from(s.min(i128::from(i64::MAX / 8))).unwrap_or(i64::MAX / 8)
            })
            .collect();
        let mut row = Vec::with_capacity(ds.len());
        let mut brow = Vec::with_capacity(ds.len());
        for (j, &d) in ds.iter().enumerate() {
            if bi == first {
                row.push(fit[j] - logp(profiles, beat, d, None));
                brow.push(0);
                continue;
            }
            let prev_ds = &states[states.len() - 1];
            let prev_cost = &cost[cost.len() - 1];
            let mut best = (i64::MAX, 0usize);
            for (pj, &pd) in prev_ds.iter().enumerate() {
                let v = prev_cost[pj].saturating_add(fit[j]).saturating_sub(logp(
                    profiles,
                    beat,
                    d,
                    Some(pd),
                ));
                if v < best.0 {
                    best = (v, pj);
                }
            }
            row.push(best.0);
            brow.push(best.1);
        }
        states.push(ds);
        cost.push(row);
        back.push(brow);
    }
    // backtrack
    let lastrow = &cost[cost.len() - 1];
    let mut j = (0..lastrow.len())
        .min_by_key(|&j| (lastrow[j], j))
        .unwrap_or(0);
    let mut path = vec![0u8; states.len()];
    for t in (0..states.len()).rev() {
        path[t] = states[t][j];
        j = back[t][j];
    }
    let qs: Vec<(Q, usize, u8)> = groups
        .iter()
        .zip(&gbeat)
        .map(|(g, &bi)| {
            let d = path[bi - first];
            let (k, _) = nearest_k(&beats[bi], d, g.x_n);
            (point(&beats[bi], d, k), bi, d)
        })
        .collect();
    let path = path
        .iter()
        .enumerate()
        .map(|(t, &d)| (first + t, d))
        .collect();
    (path, qs)
}

/// What the ends of one played stream need.
struct EndCtx<'a> {
    key: SourceKey,
    pres: &'a [Pre],
    q_on: &'a [Option<Q>],
    next_of: &'a BTreeMap<usize, Q>,
    /// Written onset of a group -> its raw (median) onset.
    raw_of: BTreeMap<Q, Q>,
    stacc: bool,
    beats: &'a [Beat],
    chosen: &'a BTreeMap<(SourceKey, usize), u8>,
    source: &'a Source,
    timing: &'a Timing,
    ppq: u32,
    p: &'a Params,
}

impl EndCtx<'_> {
    /// The release (on the axis) of the sustain-pedal span a note's end falls in.
    fn pedal_release(&self, x: &Pre) -> Option<Q> {
        let spans: &[PedalSpan] = &self.source.controllers.pedal;
        let i = spans.partition_point(|s| {
            (s.port, s.ch, s.from) <= (x.source.port, x.source.ch, x.off_tick)
        });
        let s = spans.get(i.checked_sub(1)?)?;
        (s.port == x.source.port
            && s.ch == x.source.ch
            && s.from <= x.off_tick
            && x.off_tick < s.to)
            .then(|| position(&self.timing.axis, &self.source.conductor, s.to))
    }

    /// The grid at a position: the beat and the division its beat took in this stream, at
    /// least 8ths (eighths in compound beats).
    fn grid(&self, e: Q) -> (usize, u8) {
        let bi = beat_of(self.beats, e);
        let b = &self.beats[bi];
        let d = self.chosen.get(&(self.key, bi)).copied().unwrap_or(1);
        let min = if b.compound { 3 } else { 2 };
        (bi, d.max(min))
    }

    fn step(&self, e: Q) -> Q {
        let (bi, d) = self.grid(e);
        self.beats[bi].len / Q::int(i128::from(d))
    }

    fn snap(&self, e: Q) -> Q {
        let (bi, d) = self.grid(e);
        let b = &self.beats[bi];
        point(b, d, nearest_k(b, d, nano(e)).0)
    }

    fn share(&self, ioi: Q) -> Q {
        ioi * Q::new(i128::from(self.p.end_share_micro), MICRO)
    }

    /// The first bar line at or after `x` (bars continued with the last meter).
    fn bar_end_after(&self, x: Q) -> Q {
        let bars = &self.timing.bars;
        if let Some(b) = bars.iter().find(|b| b.start + b.len >= x) {
            return b.start + b.len;
        }
        let (mut end, len) = bars
            .last()
            .map_or((Q::ZERO, Q::ONE), |b| (b.start + b.len, b.time.bar_len()));
        let len = if len > Q::ZERO { len } else { Q::ONE };
        while end < x {
            end += len;
        }
        end
    }
}

/// The ends of one onset group of a played stream (module comment, step 4).
fn played_ends(
    ec: &EndCtx,
    g: &Group,
    q_off: &mut [Option<Q>],
    completed: &mut [bool],
    staccato: &mut [bool],
) {
    let Some(&first) = g.members.first() else {
        return;
    };
    let on = ec.q_on[first].unwrap_or(g.x);
    let next = ec.next_of.get(&first).copied();
    let ioi = next.map(|nx| nx - on);
    let next_raw = next.and_then(|nx| ec.raw_of.get(&nx).copied());
    // sounding ends counted from the written onset
    let mut ends: Vec<(Q, usize)> = g
        .members
        .iter()
        .map(|&m| {
            let x = &ec.pres[m];
            let mut raw_off = x.off;
            if let (Some(rel), Some(nr)) = (ec.pedal_release(x), next_raw) {
                if raw_off < nr {
                    raw_off = rel.min(nr).max(raw_off);
                }
            }
            (on + (raw_off - x.on).max(Q::ZERO), m)
        })
        .collect();
    ends.sort();
    // one written end per cluster of member ends
    let mut clusters: Vec<Vec<(Q, usize)>> = Vec::new();
    for &(e, m) in &ends {
        if let Some(cl) = clusters.last_mut() {
            let prev = cl[cl.len() - 1].0;
            let tol = ec.step(prev).max(ioi.map_or(Q::ZERO, |io| ec.share(io)));
            if e - prev <= tol {
                cl.push((e, m));
                continue;
            }
        }
        clusters.push(vec![(e, m)]);
    }
    for cl in clusters {
        let e = cl[(cl.len() - 1) / 2].0;
        // without a next onset the bar line the note sounds to is the legato target
        let (next, ioi) = match next {
            Some(nx) => (Some(nx), ioi),
            None => {
                let t = ec.bar_end_after(on + (e - on) * Q::new(3, 4));
                (Some(t), Some(t - on))
            }
        };
        let (end, done, st) = match (next, ioi) {
            (Some(nx), Some(_))
                if ec.stacc
                    && cl
                        .iter()
                        .all(|&(_, m)| is_half(&ec.pres[m], on, nx, ec.ppq, ec.p)) =>
            {
                (nx, true, true)
            }
            (Some(nx), Some(io)) if e >= nx - ec.share(io) && e <= nx + ec.share(io) => {
                // legato (an overlap is cut there; a gap closed this way is completed)
                (nx, ec.snap(e) < nx, false)
            }
            _ => {
                let q = ec.snap(e);
                (if q > on { q } else { on + ec.step(on) }, false, false)
            }
        };
        for &(_, m) in &cl {
            q_off[m] = Some(end);
            completed[m] = done;
            staccato[m] = st;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::grid::testkit::{part, source, source_with_tempo, Rng, N};
    use super::super::model::{Axis, FileSituation, Ornament};
    use super::super::ornament::tests::{bed, parts2, sit, timing44};
    use super::super::ornament::{self, OrnamentOut};
    use super::super::profiles::PROFILES;
    use super::*;

    fn s7_s8(
        src: &Source,
        parts: &[SourcePart],
        file: FileSituation,
        timing: &Timing,
    ) -> (OrnamentOut, QuantizeOut) {
        let map = vec![NoteFate::Pending; src.notes.len()];
        let situation = sit(file);
        let o = ornament::run(src, parts, &situation, timing, &map, &PROFILES);
        let q = run(src, parts, &situation, timing, &o, &PROFILES);
        (o, q)
    }

    /// (on, off) of the written notes of part 0 (graces too), in order.
    fn p1(q: &QuantizeOut) -> Vec<(Q, Q)> {
        q.qnotes
            .iter()
            .filter(|x| x.part == 0)
            .map(|x| (x.on, x.off))
            .collect()
    }

    fn w(n: i128, d: i128) -> Q {
        Q::new(n, d)
    }

    #[test]
    fn tick_exact_recovery_at_every_ppq_with_floored_tuplets() {
        for ppq in [96u64, 384, 480, 960] {
            let divs = [1u64, 2, 4, 3, 6, 5, 11, 7, 8, 12];
            let mut notes = Vec::new();
            let mut truth = Vec::new();
            for q in 0..40u64 {
                let d = divs[(q as usize) % divs.len()];
                if ppq < 2 * d {
                    continue;
                }
                for k in 0..d {
                    let on = q * ppq + k * ppq / d;
                    let off = q * ppq + (k + 1) * ppq / d;
                    notes.push(N::new(on, off, 60 + ((k * 5) % 12) as u8));
                    let (qi, di, ki) = (q as i128, d as i128, k as i128);
                    truth.push((w(qi * di + ki, 4 * di), w(qi * di + ki + 1, 4 * di)));
                }
            }
            notes.extend(bed(ppq, 240));
            let src = source(ppq as u32, notes);
            let (o, q) = s7_s8(&src, &parts2(), FileSituation::Grid, &timing44(80));
            assert!(o.recognised.is_empty(), "ppq {ppq}: {:?}", o.recognised);
            let got = p1(&q);
            assert_eq!(got.len(), truth.len(), "ppq {ppq}");
            for (g, t) in got.iter().zip(&truth) {
                assert_eq!(g, t, "ppq {ppq}");
            }
            assert!(
                q.qnotes.iter().all(|x| !x.moved && !x.completed),
                "ppq {ppq}"
            );
        }
    }

    #[test]
    fn gate_patterns_are_closed_in_exact_streams() {
        for (ppq, gate) in [(480u64, 455u64), (960, 911)] {
            let mut notes: Vec<N> = (0..16u64)
                .map(|k| N::new(k * ppq, k * ppq + gate, 60 + (k % 7) as u8))
                .collect();
            notes.extend(bed(ppq, 240));
            let src = source(ppq as u32, notes);
            let (_, q) = s7_s8(&src, &parts2(), FileSituation::Grid, &timing44(80));
            let v: Vec<&QNote> = q.qnotes.iter().filter(|x| x.part == 0).collect();
            for (k, x) in v.iter().enumerate().take(15) {
                assert_eq!(x.on, w(k as i128, 4));
                assert_eq!(x.off, w(k as i128 + 1, 4), "ppq {ppq} note {k}");
                assert!(x.completed && !x.moved);
            }
        }
    }

    #[test]
    fn writer_gates_off_the_grid_get_their_written_values() {
        // a bar of 32nds (the stream's grid has 32nds), then whole notes sounding 95 % and
        // quarters sounding two thirds, each before a rest: the written values, not the next
        // 32nd
        let mut notes: Vec<N> = (0..32u64)
            .map(|k| N::new(k * 60, k * 60 + 60, 60 + (k % 5) as u8))
            .collect();
        notes.push(N::new(1920, 1920 + 1824, 64));
        notes.push(N::new(3 * 1920, 3 * 1920 + 1823, 65));
        notes.push(N::new(5 * 1920, 5 * 1920 + 320, 67));
        notes.push(N::new(5 * 1920 + 960, 5 * 1920 + 960 + 320, 69));
        notes.push(N::new(6 * 1920, 6 * 1920 + 480, 60));
        notes.extend(bed(480, 28));
        let src = source(480, notes);
        let (_, q) = s7_s8(&src, &parts2(), FileSituation::Grid, &timing44(80));
        let v: Vec<&QNote> = q.qnotes.iter().filter(|x| x.part == 0).collect();
        let ends: Vec<(Q, Q, bool)> = v[32..36]
            .iter()
            .map(|x| (x.on, x.off, x.completed))
            .collect();
        assert_eq!(
            ends,
            [
                (w(1, 1), w(2, 1), true),
                (w(3, 1), w(4, 1), true),
                (w(5, 1), w(21, 4), true),
                (w(11, 2), w(23, 4), true),
            ]
        );
        assert!(v.iter().all(|x| !x.moved));
    }

    #[test]
    fn one_tick_early_ends_are_writer_rounding() {
        // MuseScore at 480: every note ends a tick early, also before rests
        let mut notes: Vec<N> = (0..8u64)
            .map(|k| N::new(k * 960, k * 960 + 479, 60 + k as u8))
            .collect();
        notes.extend(bed(480, 240));
        let src = source(480, notes);
        let (_, q) = s7_s8(&src, &parts2(), FileSituation::Grid, &timing44(80));
        for (k, x) in q.qnotes.iter().filter(|x| x.part == 0).enumerate() {
            assert_eq!((x.on, x.off), (w(k as i128, 2), w(2 * k as i128 + 1, 4)));
            assert!(!x.moved && !x.completed);
        }
    }

    #[test]
    fn the_staccato_pattern_gets_full_values_and_isolated_halves_stay() {
        // 12 quarters at half length (LilyPond's staccato): full values with the sign
        let mut notes: Vec<N> = (0..12u64)
            .map(|k| N::new(k * 384, k * 384 + 192, 60 + (k % 5) as u8))
            .collect();
        notes.extend(bed(384, 240));
        let src = source(384, notes);
        let (_, q) = s7_s8(&src, &parts2(), FileSituation::Grid, &timing44(80));
        let v: Vec<&QNote> = q.qnotes.iter().filter(|x| x.part == 0).collect();
        for (k, x) in v.iter().enumerate().take(11) {
            assert_eq!(x.off, w(k as i128 + 1, 4));
            assert!(x.staccato && x.completed);
        }
        // two such notes among legato ones: an eighth and a rest
        let mut notes: Vec<N> = (0..24u64)
            .map(|k| {
                let len = if k % 12 == 3 { 192 } else { 384 };
                N::new(k * 384, k * 384 + len, 60 + (k % 5) as u8)
            })
            .collect();
        notes.extend(bed(384, 240));
        let src = source(384, notes);
        let (_, q) = s7_s8(&src, &parts2(), FileSituation::Grid, &timing44(80));
        let x = q.qnotes.iter().filter(|x| x.part == 0).nth(3).unwrap();
        assert_eq!((x.on, x.off), (w(3, 4), w(7, 8)));
        assert!(!x.staccato && !x.completed);
        // half notes sounding a quarter: a quarter and a quarter rest, however many
        let mut notes: Vec<N> = (0..12u64)
            .map(|k| N::new(k * 768, k * 768 + 384, 60 + (k % 5) as u8))
            .collect();
        notes.extend(bed(384, 240));
        let src = source(384, notes);
        let (_, q) = s7_s8(&src, &parts2(), FileSituation::Grid, &timing44(80));
        for (k, x) in q.qnotes.iter().filter(|x| x.part == 0).enumerate() {
            assert_eq!((x.on, x.off), (w(k as i128, 2), w(2 * k as i128 + 1, 4)));
            assert!(!x.staccato);
        }
    }

    #[test]
    fn a_staccato_before_a_rest_gets_its_value_in_a_staccato_source() {
        // pizzicato quarters at half length, every other one followed by a quarter rest
        let mut notes: Vec<N> = (0..16u64)
            .map(|k| {
                let on = k * 384 + (k / 2) * 384;
                N::new(on, on + 192, 48 + (k % 5) as u8)
            })
            .collect();
        notes.extend(bed(384, 240));
        let src = source(384, notes);
        let (_, q) = s7_s8(&src, &parts2(), FileSituation::Grid, &timing44(80));
        for x in q.qnotes.iter().filter(|x| x.part == 0).take(15) {
            assert_eq!(x.off - x.on, w(1, 4), "{x:?}");
            assert!(x.staccato);
        }
    }

    #[test]
    fn graces_take_their_main_notes_onset() {
        let mut notes = vec![
            N::new(0, 340, 62),
            N::new(340, 383, 64),
            N::new(384, 768, 65),
        ];
        notes.extend(bed(384, 240));
        let src = source(384, notes);
        let (_, q) = s7_s8(&src, &parts2(), FileSituation::Grid, &timing44(80));
        let v: Vec<&QNote> = q.qnotes.iter().filter(|x| x.part == 0).collect();
        assert_eq!(v.len(), 3);
        assert_eq!((v[0].on, v[0].off, v[0].grace), (Q::ZERO, w(1, 4), false));
        assert_eq!(
            (v[1].key, v[1].on, v[1].off, v[1].grace),
            (64, w(1, 4), w(1, 4), true)
        );
        assert_eq!((v[2].key, v[2].on, v[2].off), (65, w(1, 4), w(1, 2)));
        // the note map: graces are kept with on == off
        assert!(q.fates.iter().any(|f| f.1
            == NoteFate::Kept {
                part: 0,
                on: w(1, 4),
                off: w(1, 4)
            }));
    }

    #[test]
    fn an_ornament_is_written_from_its_first_onset_to_its_end() {
        let mut notes: Vec<N> = (0..19u64)
            .map(|k| {
                let on = 3840 + k * 1920 / 19;
                let off = 3840 + (k + 1) * 1920 / 19;
                N::new(on, off, if k % 2 == 0 { 69 } else { 71 })
            })
            .collect();
        notes.extend(bed(960, 240));
        let src = source(960, notes);
        let (_, q) = s7_s8(&src, &parts2(), FileSituation::Grid, &timing44(80));
        let v: Vec<&QNote> = q.qnotes.iter().filter(|x| x.part == 0).collect();
        assert_eq!(v.len(), 1);
        assert_eq!(
            (v[0].on, v[0].off, v[0].ornament),
            (Q::ONE, w(3, 2), Some(Ornament::Trill))
        );
        assert_eq!(v[0].src.len(), 19);
    }

    #[test]
    fn an_off_grid_note_no_division_holds_is_moved() {
        let mut notes = vec![
            N::new(0, 384, 60),
            N::new(389, 768, 62),
            N::new(768, 1152, 64),
        ];
        notes.extend(bed(384, 240));
        let src = source(384, notes);
        let (_, q) = s7_s8(&src, &parts2(), FileSituation::Grid, &timing44(80));
        let v: Vec<&QNote> = q.qnotes.iter().filter(|x| x.part == 0).collect();
        assert_eq!(v[1].on, w(1, 4));
        assert!(v[1].moved && !v[0].moved && !v[2].moved);
    }

    #[test]
    fn a_zero_length_drum_note_lasts_to_the_next_onset() {
        let parts = vec![
            part(
                "P1",
                &[(0, 9)],
                Some(super::super::model::PercSource::Channel10),
            ),
            part("P2", &[(1, 0)], None),
        ];
        let mut notes: Vec<N> = (0..8u64)
            .map(|k| N {
                ch: 9,
                ..N::new(k * 240, k * 240, 38)
            })
            .collect();
        notes.extend(bed(480, 240));
        let src = source(480, notes);
        let (o, q) = s7_s8(&src, &parts, FileSituation::Grid, &timing44(80));
        assert!(o.fates.is_empty());
        let v: Vec<&QNote> = q.qnotes.iter().filter(|x| x.part == 0).collect();
        assert_eq!(v.len(), 8);
        for (k, x) in v.iter().enumerate().take(7) {
            assert_eq!((x.on, x.off), (w(k as i128, 8), w(k as i128 + 1, 8)));
        }
    }

    /// A played melody at 120 per minute (480 per quarter): per beat one of `divs`, onsets with
    /// gaussian jitter, sounding 90 % of their step. Returns the notes and the true onsets.
    fn played(divs: &[u64], beats: u64, jitter_ms: i64, seed: u64) -> (Vec<N>, Vec<Q>) {
        let ppq = 480u64;
        let mut rng = Rng(seed);
        let mut notes = Vec::new();
        let mut truth = Vec::new();
        for b in 0..beats {
            let d = divs[rng.below(divs.len() as u64) as usize];
            for k in 0..d {
                let ideal = b * ppq + k * ppq / d;
                let j = rng.gauss(jitter_ms) * 96 / 100; // 0.96 ticks per ms
                let on = (ideal as i64 + j).max(0) as u64;
                let len = ppq / d * 9 / 10;
                notes.push(N::new(on, on + len, 60 + rng.below(12) as u8));
                truth.push(Q::new((b * d + k) as i128, 4 * d as i128));
            }
        }
        (notes, truth)
    }

    #[test]
    fn jittered_onsets_against_a_click_are_quantized() {
        for (divs, jitter, need) in [
            (&[1u64, 2, 4][..], 8i64, 990u64),
            (&[1, 2, 3][..], 8, 980),
            (&[2, 4][..], 15, 950),
        ] {
            let (notes, truth) = played(divs, 64, jitter, 7);
            let src = source_with_tempo(480, 120, notes);
            let parts = vec![part("P1", &[(0, 0)], None)];
            let (_, q) = s7_s8(&src, &parts, FileSituation::Click, &timing44(32));
            let got: Vec<Q> = q.qnotes.iter().map(|x| x.on).collect();
            assert_eq!(got.len(), truth.len());
            let mut want = truth.clone();
            want.sort();
            let mut miss_g: Vec<Q> = got.clone();
            let mut miss_w: Vec<Q> = Vec::new();
            for t in &want {
                if let Some(i) = miss_g.iter().position(|g| g == t) {
                    miss_g.remove(i);
                } else {
                    miss_w.push(*t);
                }
            }
            let ok = (want.len() - miss_w.len()) as u64;
            let _ = &miss_g;
            assert!(
                ok * 1000 >= need * truth.len() as u64,
                "{divs:?} jitter {jitter}: {ok}/{}",
                truth.len()
            );
        }
    }

    #[test]
    fn a_chord_with_spread_onsets_and_unequal_ends_is_one_group() {
        // 120 per minute, 480 per quarter: 1 ms is 0.96 ticks
        let mut notes = Vec::new();
        for b in 0..16u64 {
            let t = b * 480;
            notes.push(N::new(t, t + 408, 60));
            notes.push(N::new(t + 12, t + 456, 64));
            notes.push(N::new(t.saturating_sub(10), t + 500, 67));
        }
        let src = source_with_tempo(480, 120, notes);
        let parts = vec![part("P1", &[(0, 0)], None)];
        let (_, q) = s7_s8(&src, &parts, FileSituation::Click, &timing44(8));
        for x in &q.qnotes[..q.qnotes.len() - 3] {
            assert_eq!(x.off - x.on, w(1, 4), "{x:?}");
            assert!(x.on.denom() <= 4);
        }
        let groups: BTreeSet<u32> = q.qnotes.iter().map(|x| x.group).collect();
        assert_eq!(groups.len(), 16);
    }

    #[test]
    fn swing_is_written_straight() {
        for share in [580u64, 660] {
            let mut notes = Vec::new();
            for b in 0..32u64 {
                let t = b * 480;
                let off = t + 480 * share / 1000;
                notes.push(N::new(t, off - 20, 60 + (b % 5) as u8));
                notes.push(N::new(off, t + 460, 62 + (b % 3) as u8));
            }
            let src = source_with_tempo(480, 120, notes);
            let parts = vec![part("P1", &[(0, 0)], None)];
            let (_, q) = s7_s8(&src, &parts, FileSituation::Click, &timing44(16));
            let r = q.swing_micro.expect("swing");
            assert!(r.abs_diff(share as u32 * 1000) <= 5_000, "{r}");
            for (k, x) in q.qnotes.iter().enumerate() {
                assert_eq!(x.on, w(k as i128, 8), "share {share}");
            }
        }
    }

    #[test]
    fn written_triplets_are_no_swing() {
        let mut notes = Vec::new();
        for b in 0..32u64 {
            for k in 0..3u64 {
                let on = b * 480 + k * 160;
                notes.push(N::new(on, on + 150, 60 + k as u8 * 3));
            }
        }
        let src = source_with_tempo(480, 120, notes);
        let parts = vec![part("P1", &[(0, 0)], None)];
        let (_, q) = s7_s8(&src, &parts, FileSituation::Click, &timing44(16));
        assert_eq!(q.swing_micro, None);
        assert!(q
            .qnotes
            .iter()
            .all(|x| x.on.denom() % 3 == 0 || x.on.denom() <= 4));
    }

    #[test]
    fn same_key_overlaps_are_cut_in_played_streams() {
        let notes = vec![
            N::new(0, 700, 60),
            N::new(480, 960, 60),
            N::new(960, 1440, 62),
            N::new(1440, 1920, 64),
        ];
        let src = source_with_tempo(480, 120, notes);
        let parts = vec![part("P1", &[(0, 0)], None)];
        let (_, q) = s7_s8(&src, &parts, FileSituation::Click, &timing44(4));
        assert_eq!(q.qnotes[0].off, w(1, 4));
        assert_eq!(q.overlaps.len(), 1);
    }

    #[test]
    fn compound_beats_take_triplet_eighths() {
        // 6/8 at a dotted quarter of 80 per minute (120 quarters): eighths, jittered
        let mut rng = Rng(3);
        let mut notes = Vec::new();
        for k in 0..48u64 {
            let ideal = k * 240;
            let on = (ideal as i64 + rng.gauss(8) * 96 / 100).max(0) as u64;
            notes.push(N::new(on, on + 220, 60 + (k % 7) as u8));
        }
        let src = source_with_tempo(480, 120, notes);
        let parts = vec![part("P1", &[(0, 0)], None)];
        let timing = Timing {
            axis: Axis::Ticks,
            bars: (0..8)
                .map(|i| Bar {
                    start: Q::new(3 * i, 4),
                    len: Q::new(3, 4),
                    time: Meter { num: 6, den: 8 },
                    pickup: false,
                })
                .collect(),
            ..Timing::default()
        };
        let (_, q) = s7_s8(&src, &parts, FileSituation::Click, &timing);
        for (k, x) in q.qnotes.iter().enumerate() {
            assert_eq!(x.on, w(k as i128, 8));
        }
    }

    #[test]
    fn the_beats_of_a_pickup_count_back_from_its_end() {
        let m = Meter { num: 4, den: 4 };
        let bars = vec![
            Bar {
                start: Q::ZERO,
                len: w(1, 8),
                time: m,
                pickup: true,
            },
            Bar {
                start: w(1, 8),
                len: Q::ONE,
                time: m,
                pickup: false,
            },
        ];
        let b = beats(&bars, w(9, 8));
        assert_eq!(
            (b[0].start, b[0].end, b[0].origin, b[0].index),
            (Q::ZERO, w(1, 8), w(-1, 8), 3)
        );
        assert_eq!((b[1].start, b[1].origin, b[1].index), (w(1, 8), w(1, 8), 0));
        assert_eq!(b[4].end, w(9, 8));
        assert!(b.last().unwrap().end > w(9, 8));
        // a point of a partial beat lies inside it
        let (k, _) = nearest_k(&b[0], 2, -1);
        assert_eq!(point(&b[0], 2, k), Q::ZERO);
    }

    #[test]
    fn same_input_same_output() {
        let (notes, _) = played(&[1, 2, 3, 4], 32, 12, 11);
        let src = source_with_tempo(480, 120, notes);
        let parts = vec![part("P1", &[(0, 0)], None)];
        let a = s7_s8(&src, &parts, FileSituation::Click, &timing44(16));
        let b = s7_s8(&src, &parts, FileSituation::Click, &timing44(16));
        assert_eq!(a, b);
    }
}
