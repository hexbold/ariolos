//! Division grid arithmetic (S3 situation, S8 quantization).
//!
//! A *division* `d` splits a quarter note into `d` equal parts; its points are the ticks
//! `k * ppq / d` (k any integer, measured from the axis origin). A tick is *on* a division when
//! it lies within [`tol`] ticks of one of its points. All arithmetic is integer.

use crate::num::Q;

/// Largest division of the general step: no written value is shorter than a 128th.
pub const MAX_DIVISION: u32 = 32;

/// The fixed head of the division order P.
const HEAD: [u32; 16] = [1, 2, 4, 8, 3, 6, 16, 12, 5, 10, 32, 24, 7, 14, 9, 20];

/// The division order P for a file with `ppq` ticks per quarter: [`HEAD`], then every further
/// d up to `min(32, ppq / 2)` ascending (11, 13, 15, ...). A division finer than two ticks per
/// point (d above `ppq / 2`) is left out, except d = 1.
pub fn division_order(ppq: u32) -> Vec<u32> {
    let finest = (ppq / 2).min(MAX_DIVISION);
    let mut order: Vec<u32> = HEAD
        .iter()
        .copied()
        .filter(|&d| d == 1 || d <= finest)
        .collect();
    order.extend((1..=finest).filter(|d| !HEAD.contains(d)));
    order
}

/// `tol(d)`: 0 ticks when `d` divides `ppq`, else `min(1, floor(ppq / (4 d)))` (LilyPond floors
/// quintuplets at 384, so a point may be one tick off).
pub fn tol(ppq: u32, d: u32) -> u32 {
    if d == 0 || ppq.is_multiple_of(d) {
        0
    } else {
        (ppq / (4 * d)).min(1)
    }
}

/// The index `k` of the point `k * ppq / d` nearest to `tick` when `tick` lies within
/// [`tol`] of it; `None` otherwise (also for `ppq == 0` or `d == 0`). `tick` is relative to
/// the axis origin.
pub fn nearest_point(ppq: u32, d: u32, tick: u64) -> Option<u64> {
    if ppq == 0 || d == 0 {
        return None;
    }
    let (ppq, d, tick) = (u128::from(ppq), u128::from(d), u128::from(tick));
    // k = round(tick * d / ppq), computed on the integers
    let k = (2 * tick * d + ppq) / (2 * ppq);
    let off = (tick * d).abs_diff(k * ppq);
    let allowed = u128::from(tol(ppq as u32, d as u32)) * d;
    (off <= allowed).then(|| u64::try_from(k).unwrap_or(u64::MAX))
}

/// A tick recovered on a division.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Recovered {
    /// The division of [`division_order`] that holds the tick.
    pub division: u32,
    /// Index of its point: the position is `index / division` quarters.
    pub index: u64,
}

impl Recovered {
    /// The position in whole notes, from the axis origin.
    pub fn position(self) -> Q {
        Q::new(i128::from(self.index), 4 * i128::from(self.division))
    }
}

/// Rational recovery (S8): the first division of `order` that holds `tick` within [`tol`];
/// `None` when no division does.
pub fn recover(ppq: u32, order: &[u32], tick: u64) -> Option<Recovered> {
    order.iter().find_map(|&division| {
        nearest_point(ppq, division, tick).map(|index| Recovered { division, index })
    })
}

/// The share of a quarter note covered by the points of the divisions in `prefix` with their
/// tolerance windows, in millionths: the fraction of the ticks `0..ppq` that are on at least
/// one of them (S3 step 2, the chance level `c` of the binomial test).
pub fn coverage_micro(ppq: u32, prefix: &[u32]) -> u32 {
    if ppq == 0 {
        return 0;
    }
    let covered = (0..u64::from(ppq))
        .filter(|&t| prefix.iter().any(|&d| nearest_point(ppq, d, t).is_some()))
        .count() as u64;
    (covered * 1_000_000 / u64::from(ppq)) as u32
}

/// log10 of the binomial tail `P(X >= hits)` for `n` trials with success probability
/// `coverage_micro / 1e6`, in millionths (negative; 0 for a tail of 1). S3 compares it with
/// `Params::grid_tail_log10_micro` minus log10 of the prefix length.
///
/// Integer arithmetic only (fixed-point logarithms below), so that Mac and Linux decide alike;
/// accurate to about a thousandth of a decade. A tail of 0 (`hits > n`, or
/// a coverage of 0 with a hit) is `i64::MIN`.
pub fn tail_log10_micro(n: u64, hits: u64, coverage_micro: u32) -> i64 {
    if hits == 0 {
        return 0;
    }
    if hits > n || coverage_micro == 0 {
        return i64::MIN;
    }
    if u64::from(coverage_micro) >= MICRO {
        return 0;
    }
    let c = u64::from(coverage_micro);
    let lp = log2_q32(u128::from(c)) - LOG2_MICRO_Q32;
    let lq = log2_q32(u128::from(MICRO - c)) - LOG2_MICRO_Q32;
    // the mode of the distribution: terms grow up to it and fall after it
    let mode = (u128::from(n) + 1) * u128::from(c) / u128::from(MICRO);
    let mode = u64::try_from(mode).unwrap_or(u64::MAX);
    let term = |i: u64| log2_binomial(n, i) + mul_q32(i, lp) + mul_q32(n - i, lq);
    // log2 of term(i + 1) / term(i), for i < n
    let ratio = |i: u64| log2_q32(u128::from(n - i)) - log2_q32(u128::from(i) + 1) + lp - lq;
    let log2_tail = if hits > mode {
        // falling terms from `hits` on: sum until they no longer count
        let mut l = term(hits);
        let mut sum = l;
        let mut i = hits;
        while i < n {
            l += ratio(i);
            i += 1;
            if l < sum - NEGLIGIBLE_Q32 {
                break;
            }
            sum = log2_add(sum, l);
        }
        sum
    } else {
        // the tail is about one half or more: one minus the lower tail, summed downward
        let mut l = term(hits - 1);
        let mut sum = l;
        let mut i = hits - 1;
        while i > 0 {
            l -= ratio(i - 1);
            i -= 1;
            if l < sum - NEGLIGIBLE_Q32 {
                break;
            }
            sum = log2_add(sum, l);
        }
        let lower = exp2_neg_q62(-sum.min(0));
        let upper = (1u128 << 62).saturating_sub(lower).max(1);
        log2_q32(upper) - (62 << 32)
    };
    q32_to_log10_micro(log2_tail.min(0))
}

// ---------------------------------------------------------------------------------------
// Fixed-point logarithms (integer only). "Q32" is a signed fixed-point number with
// 32 fractional bits, "Q62" an unsigned one with 62. Also used by the tempo, meter and key
// stages for their integer scores.

const MICRO: u64 = 1_000_000;
/// log2(1e6), Q32.
const LOG2_MICRO_Q32: i64 = 85_605_435_163;
/// log10(2), Q32.
const LOG10_2_Q32: i64 = 1_292_913_986;
/// 1 / ln 2, Q32.
const INV_LN2_Q32: i64 = 6_196_328_019;
/// ln 2, Q62.
const LN2_Q62: u128 = 3_196_577_161_300_663_915;
/// log2(2 pi), Q32.
const LOG2_2PI_Q32: i64 = 11_388_089_162;
/// Terms more than 2^-64 below the running sum are left out.
const NEGLIGIBLE_Q32: i64 = 64 << 32;

/// log2 of a positive integer, Q32 (0 for 0, which no caller passes).
pub(crate) fn log2_q32(x: u128) -> i64 {
    if x == 0 {
        return 0;
    }
    let ip = 127 - x.leading_zeros();
    // mantissa in [1, 2) with 62 fractional bits
    let mut m: u128 = if ip >= 62 {
        x >> (ip - 62)
    } else {
        x << (62 - ip)
    };
    let mut frac: i64 = 0;
    for bit in (0..32).rev() {
        m = (m * m) >> 62;
        if m >= 2u128 << 62 {
            m >>= 1;
            frac |= 1 << bit;
        }
    }
    (i64::from(ip) << 32) + frac
}

/// log10 of a positive integer in millionths (`log10_micro(10) == 1_000_000` within one).
pub(crate) fn log10_micro(x: u64) -> i64 {
    q32_to_log10_micro(log2_q32(u128::from(x)))
}

/// A log2 value (Q32) as log10 in millionths, rounded toward minus infinity.
fn q32_to_log10_micro(l: i64) -> i64 {
    let v = i128::from(l) * i128::from(LOG10_2_Q32) * i128::from(MICRO);
    i64::try_from(v >> 64).unwrap_or(if v < 0 { i64::MIN } else { i64::MAX })
}

/// `k * l` for a count `k` and a Q32 value `l`, saturating far from the i64 bounds.
fn mul_q32(k: u64, l: i64) -> i64 {
    let v = i128::from(k) * i128::from(l);
    i64::try_from(v).unwrap_or(if v < 0 { i64::MIN / 4 } else { i64::MAX / 4 })
}

/// log2(k!), Q32: the exact sum below 16, Stirling's series with two correction terms above.
fn log2_factorial(k: u64) -> i64 {
    if k < 16 {
        return (2..=k).map(|j| log2_q32(u128::from(j))).sum();
    }
    let lk = i128::from(log2_q32(u128::from(k)));
    let k = i128::from(k);
    let inv = i128::from(INV_LN2_Q32);
    // k log2 k - k / ln 2 + (log2(2 pi) + log2 k) / 2 + (1/(12k) - 1/(360 k^3)) / ln 2
    let v = k * lk - k * inv + (i128::from(LOG2_2PI_Q32) + lk) / 2 + inv / (12 * k)
        - inv / (360 * k * k * k);
    i64::try_from(v).unwrap_or(i64::MAX / 4)
}

/// log2 of the binomial coefficient `C(n, k)`, Q32.
fn log2_binomial(n: u64, k: u64) -> i64 {
    log2_factorial(n) - log2_factorial(k) - log2_factorial(n - k)
}

/// `2^(-d)` for a Q32 value `d >= 0`, as Q62 (`1 << 62` for `d == 0`).
pub(crate) fn exp2_neg_q62(d: i64) -> u128 {
    let d = d.max(0);
    let whole = d >> 32;
    if whole >= 63 {
        return 0;
    }
    let frac = (d & 0xFFFF_FFFF) as u128;
    // 2^-f = e^(-f ln 2): Taylor series on 62 fractional bits (f ln 2 < 0.7)
    let z = (frac * LN2_Q62) >> 32;
    let one = 1u128 << 62;
    let (mut sum, mut term) = (one, one);
    for k in 1..=28u128 {
        term = ((term * z) >> 62) / k;
        if term == 0 {
            break;
        }
        if k % 2 == 1 {
            sum -= term;
        } else {
            sum += term;
        }
    }
    sum >> whole
}

/// log2(2^a + 2^b), Q32.
fn log2_add(a: i64, b: i64) -> i64 {
    let (hi, lo) = if a >= b { (a, b) } else { (b, a) };
    let d = hi - lo;
    if d >= NEGLIGIBLE_Q32 {
        return hi;
    }
    hi + log2_q32((1u128 << 62) + exp2_neg_q62(d)) - (62 << 32)
}

/// Synthetic inputs for the unit tests of the time stages (S3-S6): sources built directly as
/// records, so the stages are tested without the reader.
#[cfg(test)]
pub(crate) mod testkit {
    use super::super::model::{
        Conductor, Controllers, KeyEvent, Meter, PartOrigin, PercSource, Source, SourceKey,
        SourcePart, SrcNote, StaffSource, TempoEvent, TimeEvent,
    };

    /// A note for a test source: ticks, track, channel, key, velocity.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct N {
        pub on: u64,
        pub off: u64,
        pub track: u16,
        pub ch: u8,
        pub key: u8,
        pub vel: u8,
    }

    impl N {
        pub fn new(on: u64, off: u64, key: u8) -> N {
            N {
                on,
                off,
                track: 0,
                ch: 0,
                key,
                vel: 80,
            }
        }
    }

    /// A deterministic generator (xorshift64*).
    pub struct Rng(pub u64);

    impl Rng {
        pub fn next(&mut self) -> u64 {
            let mut x = self.0.max(1);
            x ^= x >> 12;
            x ^= x << 25;
            x ^= x >> 27;
            self.0 = x;
            x.wrapping_mul(0x2545_F491_4F6C_DD1D)
        }

        /// Uniform in `0..n` (n > 0).
        pub fn below(&mut self, n: u64) -> u64 {
            self.next() % n.max(1)
        }

        /// Roughly normal with standard deviation `sigma` (sum of four uniforms).
        pub fn gauss(&mut self, sigma: i64) -> i64 {
            if sigma == 0 {
                return 0;
            }
            let s: i64 = (0..4).map(|_| (self.below(2001) as i64) - 1000).sum();
            // the sum of four uniforms on [-1000, 1000] has standard deviation about 1155
            s * sigma / 1155
        }
    }

    /// A source of the notes (ids in track, then tick order) without conductor events.
    pub fn source(ppq: u32, mut notes: Vec<N>) -> Source {
        notes.sort_by_key(|n| (n.track, n.on, n.key, n.off));
        let notes = notes
            .iter()
            .enumerate()
            .map(|(i, n)| SrcNote {
                id: i as u32,
                track: n.track,
                port: 0,
                ch: n.ch,
                key: n.key,
                vel: n.vel,
                on: n.on,
                off: n.off,
            })
            .collect();
        Source {
            conductor: Conductor::new(ppq, 1),
            notes,
            controllers: Controllers::default(),
        }
    }

    /// [`source`] with one tempo event at tick 0.
    pub fn source_with_tempo(ppq: u32, bpm: u32, notes: Vec<N>) -> Source {
        let mut s = source(ppq, notes);
        s.conductor.tempo.push(TempoEvent {
            tick: 0,
            us_per_quarter: 60_000_000 / bpm,
        });
        s
    }

    pub fn tempo(s: &mut Source, tick: u64, bpm_milli: u64) {
        s.conductor.tempo.push(TempoEvent {
            tick,
            us_per_quarter: (60_000_000_000 / bpm_milli) as u32,
        });
    }

    pub fn time(s: &mut Source, tick: u64, num: u8, den: u8) {
        s.conductor.time.push(TimeEvent {
            tick,
            time: Meter::new(num, den).unwrap(),
        });
    }

    pub fn key(s: &mut Source, tick: u64, track: u16, fifths: i8, minor: bool) {
        s.conductor.keys.push(KeyEvent {
            tick,
            track,
            fifths,
            minor,
        });
    }

    /// A one-staff part of the sources `(track, channel)`.
    pub fn part(pid: &str, sources: &[(u16, u8)], percussion: Option<PercSource>) -> SourcePart {
        SourcePart {
            pid: pid.into(),
            name: pid.into(),
            context: None,
            instr_name: None,
            program: None,
            bank: None,
            percussion,
            suggested: "acoustic grand",
            origin: PartOrigin::Track,
            staves: vec![StaffSource {
                sources: sources
                    .iter()
                    .map(|&(track, ch)| SourceKey { track, port: 0, ch })
                    .collect(),
            }],
        }
    }

    /// A melody of `bars` bars of 4/4: each quarter split evenly into one of `divisions`
    /// (points floored, as LilyPond writes tuplets).
    pub fn grid_melody(ppq: u32, divisions: &[u32], bars: u64, seed: u64) -> Vec<N> {
        let ppq = u64::from(ppq);
        let mut out = Vec::new();
        let mut rng = Rng(seed);
        for q in 0..bars * 4 {
            let d = u64::from(divisions[rng.below(divisions.len() as u64) as usize]);
            for k in 0..d {
                let on = q * ppq + k * ppq / d;
                let off = q * ppq + (k + 1) * ppq / d;
                out.push(N::new(on, off, 60 + rng.below(12) as u8));
            }
        }
        out
    }

    /// Ticks per millisecond times 1000 at `bpm`.
    fn ticks_per_s(ppq: u32, bpm: u32) -> i64 {
        i64::from(ppq) * i64::from(bpm) / 60
    }

    /// Quarters and eighths in 4/4 played against a click at `bpm`: every onset off by a
    /// normal jitter of `jitter_ms`.
    pub fn played(ppq: u32, bpm: u32, jitter_ms: i64, bars: u64, seed: u64) -> Vec<N> {
        let mut rng = Rng(seed);
        let tps = ticks_per_s(ppq, bpm);
        let mut out = Vec::new();
        for q in 0..bars * 4 {
            let split = rng.below(3) == 0;
            let parts: &[u64] = if split { &[0, 1] } else { &[0] };
            for &h in parts {
                let ideal = (q * 2 + h) * u64::from(ppq) / 2;
                let len = if split { ppq / 2 } else { ppq } as i64;
                let j = rng.gauss(jitter_ms) * tps / 1000;
                let on = (ideal as i64 + j).max(0) as u64;
                out.push(N::new(
                    on,
                    on + (len * 9 / 10) as u64,
                    60 + rng.below(12) as u8,
                ));
            }
        }
        out
    }

    /// Like [`played`] (5 ms jitter), but the beat wanders against the ticks by up to a third
    /// of a quarter over six quarters: no usable click.
    pub fn warped(ppq: u32, bpm: u32, bars: u64, seed: u64) -> Vec<N> {
        let notes = played(ppq, bpm, 5, bars, seed);
        let p = i64::from(ppq);
        notes
            .into_iter()
            .map(|n| {
                // offset = p/3 * sin(2 pi q / 6), from a table of sixths of the cycle
                const SIN: [i64; 12] = [
                    0, 500, 866, 1000, 866, 500, 0, -500, -866, -1000, -866, -500,
                ];
                let phase = (n.on as i64 * 2 / p) % 12;
                let off = p / 3 * SIN[phase as usize] / 1000;
                let on = (n.on as i64 + off).max(0) as u64;
                N::new(on, on + (n.off - n.on), n.key)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_order_starts_with_the_design_head_and_then_goes_up() {
        let p = division_order(384);
        assert_eq!(&p[..16], &HEAD);
        assert_eq!(&p[16..20], &[11, 13, 15, 17]);
        assert_eq!(p.last(), Some(&31));
        assert_eq!(p.len(), 32);
        // no division is listed twice
        let mut sorted = p.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), p.len());
    }

    #[test]
    fn a_low_ppq_drops_divisions_finer_than_two_ticks() {
        assert_eq!(
            division_order(24),
            vec![1, 2, 4, 8, 3, 6, 12, 5, 10, 7, 9, 11]
        );
        assert_eq!(division_order(1), vec![1]);
        assert_eq!(division_order(0), vec![1]);
    }

    #[test]
    fn tolerance_is_zero_for_divisors_and_one_tick_otherwise() {
        assert_eq!(tol(384, 4), 0);
        assert_eq!(tol(384, 3), 0);
        assert_eq!(tol(384, 5), 1);
        assert_eq!(tol(384, 11), 1);
        assert_eq!(tol(480, 7), 1);
        // too fine for even one tick of slack
        assert_eq!(tol(24, 7), 0);
    }

    #[test]
    fn exact_points_are_recovered_on_the_first_division_that_holds_them() {
        let order = division_order(480);
        // a quarter, an eighth, a triplet eighth, a sixteenth
        let r = recover(480, &order, 480).unwrap();
        assert_eq!((r.division, r.index), (1, 1));
        let r = recover(480, &order, 240).unwrap();
        assert_eq!((r.division, r.index, r.position()), (2, 1, Q::new(1, 8)));
        let r = recover(480, &order, 160).unwrap();
        assert_eq!((r.division, r.index, r.position()), (3, 1, Q::new(1, 12)));
        let r = recover(480, &order, 120).unwrap();
        assert_eq!((r.division, r.index, r.position()), (4, 1, Q::new(1, 16)));
        // tick 0 and a far tick
        assert_eq!(recover(480, &order, 0).map(|r| r.position()), Some(Q::ZERO));
        assert_eq!(
            recover(480, &order, 480 * 1000).map(|r| r.position()),
            Some(Q::new(1000, 4))
        );
    }

    #[test]
    fn lilypond_floored_quintuplets_and_11_tuplets_are_recovered_at_384() {
        let order = division_order(384);
        for k in 0..5u64 {
            let tick = 384 * k / 5; // floored, as LilyPond writes it
            let r = recover(384, &order, tick).unwrap();
            if k == 0 {
                assert_eq!(r.position(), Q::ZERO);
            } else {
                assert_eq!((r.division, r.index), (5, k), "tick {tick}");
            }
        }
        for k in 1..11u64 {
            let tick = 384 * k / 11;
            let r = recover(384, &order, tick).unwrap();
            assert_eq!((r.division, r.index), (11, k), "tick {tick}");
        }
    }

    #[test]
    fn a_tick_between_points_is_not_recovered() {
        // 7 ticks after a quarter at ppq 480: no division up to 32 has a point within a tick
        let order = division_order(480);
        assert_eq!(recover(480, &order[..8], 487), None);
        assert_eq!(nearest_point(480, 4, 121), None);
        assert_eq!(nearest_point(480, 4, 120), Some(1));
        assert_eq!(nearest_point(0, 4, 5), None);
        assert_eq!(nearest_point(480, 0, 5), None);
    }

    #[test]
    fn coverage_grows_with_the_prefix() {
        let order = division_order(480);
        let mut last = 0;
        for len in 1..=8 {
            let c = coverage_micro(480, &order[..len]);
            assert!(c >= last, "prefix {len}");
            last = c;
        }
        // quarters only: tick 0 of 480
        assert_eq!(coverage_micro(480, &order[..1]), 1_000_000 / 480);
        // the whole quarter at ppq 1
        assert_eq!(coverage_micro(1, &[1]), 1_000_000);
        assert_eq!(coverage_micro(0, &[1]), 0);
    }

    #[test]
    fn the_binomial_tail_matches_exact_values() {
        // (n, hits, coverage) -> floor(log10 P(X >= hits) * 1e6), computed exactly with rationals
        let cases: [(u64, u64, u32, i64); 13] = [
            (10, 10, 2083, -26_813_108),
            (100, 99, 250_000, -57_727_433),
            (100, 100, 2083, -268_131_074),
            (50, 25, 500_000, -254_818),
            (50, 1, 500_000, -1),
            (50, 30, 500_000, -994_308),
            (20, 3, 100_000, -490_700),
            (1000, 990, 330_000, -454_987_658),
            (8, 8, 4166, -19_042_246),
            (200, 60, 250_000, -1_204_313),
            (16, 16, 500_000, -4_816_480),
            (3, 1, 999_999, -1),
            (400, 400, 2083, -1_072_524_293),
        ];
        for (n, hits, c, want) in cases {
            let got = tail_log10_micro(n, hits, c);
            // a thousandth of a decade
            assert!(
                (got - want).abs() <= 1000,
                "{n} {hits} {c}: {got} vs {want}"
            );
        }
    }

    #[test]
    fn the_tail_has_its_limits() {
        assert_eq!(tail_log10_micro(10, 0, 5000), 0);
        assert_eq!(tail_log10_micro(10, 11, 5000), i64::MIN);
        assert_eq!(tail_log10_micro(10, 3, 0), i64::MIN);
        assert_eq!(tail_log10_micro(10, 3, 1_000_000), 0);
        // monotone in the hits and the coverage
        let mut last = 0;
        for hits in 1..=60 {
            let t = tail_log10_micro(60, hits, 200_000);
            assert!(t <= last, "hits {hits}");
            last = t;
        }
        assert!(tail_log10_micro(60, 40, 100_000) < tail_log10_micro(60, 40, 300_000));
        // large samples stay finite and fast
        let t = tail_log10_micro(400_000, 399_000, 330_000);
        assert!(t < -100_000_000_000 && t > i64::MIN);
        let t = tail_log10_micro(400_000, 132_000, 330_000);
        assert!(t < 0 && t > -1_000_000, "{t}");
    }

    #[test]
    fn fixed_point_logarithms() {
        assert_eq!(log2_q32(1), 0);
        assert_eq!(log2_q32(2), 1 << 32);
        assert_eq!(log2_q32(1024), 10 << 32);
        assert!((log10_micro(10) - 1_000_000).abs() <= 1);
        assert!((log10_micro(1000) - 3_000_000).abs() <= 1);
        assert!((log10_micro(2) - 301_030).abs() <= 1);
        assert_eq!(exp2_neg_q62(0), 1 << 62);
        assert_eq!(exp2_neg_q62(1 << 32), 1 << 61);
        // 2^-0.5 = 0.70710678...
        let half = exp2_neg_q62(1 << 31);
        let want = (0.707_106_781_186_547_5_f64 * (1u64 << 62) as f64) as u128;
        assert!(half.abs_diff(want) < 1 << 20);
        assert_eq!(exp2_neg_q62(64 << 32), 0);
    }
}
