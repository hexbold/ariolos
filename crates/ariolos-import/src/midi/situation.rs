//! S3, the file situation: `grid`, `click` or `free`, and the exact parts. Uses
//! [`super::grid`].
//!
//! Input: [`Source`] and the parts. Output: [`Situation`] (and one `--explain` decision).
//!
//! 1. The onset sample O (after the origin): onsets of pitched notes of at least a 32nd and of
//!    all percussion notes, one per note; all onsets when fewer than
//!    `Params::grid_sample_min_onsets`.
//! 2. The grid test: the shortest prefix of the division order whose points hold at least
//!    `grid_hit_share_micro` of O; `grid` when the binomial tail of that many hits at the
//!    prefix's chance coverage is below `grid_tail_log10_micro` minus log10 of the prefix
//!    length.
//! 3. Exact parts: in a file that is not `grid`, a part with at least `exact_part_min_onsets`
//!    onsets that passes the same test on its own sample. The file is then never `free`.
//! 4. Click or free: the onsets of O whose next onset (merged over the parts, percussion included,
//!    so a drum fill is not isolated) is at least an eighth later, their signed residual to the
//!    nearest eighth point, less the median of each window of four quarters; `click` when the
//!    median absolute residual is at most `click_residual_max_micro` quarters. With fewer than
//!    `click_min_onsets` such onsets the file is `click`: a residual against a finer grid on such
//!    files measures the jitter, not a missing click (some click files score above free ones), so
//!    it is no evidence; the S8 quantization with S4's local offset follows a moderate drift either
//!    way. The residual is still computed for `--explain`. The tempo map plays no part. An SMPTE
//!    file is `free` (its ticks are nominal).

use std::collections::{BTreeMap, BTreeSet};

use super::grid::{coverage_micro, division_order, log10_micro, nearest_point, tail_log10_micro};
use super::model::{
    Candidate, Decision, FileSituation, Params, Situation, SituationStats, Source, SourceKey,
    SourcePart, SrcNote, Stage,
};

/// Divisions of the provisional quantization of a file with too few isolated onsets for the
/// click test (the beat divisions of S8 in a simple meter).
const PROVISIONAL_DIVISIONS: [u32; 5] = [1, 2, 4, 3, 6];

const MICRO: i128 = 1_000_000;

/// The outcome of the grid test on one onset sample.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct GridTest {
    pub onsets: u32,
    /// Length of the chosen prefix of the division order (all of it when none holds enough).
    pub prefix: u8,
    pub hits: u32,
    pub coverage_micro: u32,
    pub tail_log10_micro: i64,
    /// The threshold the tail was compared with: `grid_tail_log10_micro - log10(prefix)`.
    pub threshold_micro: i64,
    pub grid: bool,
}

/// The outcome of the click test.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct ClickTest {
    /// Onsets the test used (isolated onsets, or all of O for the provisional quantization).
    pub onsets: u32,
    /// Median absolute residual (isolated onsets) or root mean square residual (provisional),
    /// millionths of a quarter.
    pub residual_micro: u32,
    /// The provisional quantization decided (too few isolated onsets).
    pub provisional: bool,
    pub click: bool,
}

/// S3: the situation of the file, and the decision for `--explain`.
pub(crate) fn decide(
    source: &Source,
    parts: &[SourcePart],
    params: &Params,
) -> (Situation, Decision) {
    let c = &source.conductor;
    let ppq = c.ppq;
    let perc = percussion_sources(parts);
    let after: Vec<&SrcNote> = source.notes.iter().filter(|n| n.on >= c.origin).collect();
    let o = sample(&after, c.origin, ppq, &perc, params);
    let gt = grid_test(&o, ppq, params);
    let mut exact_parts = Vec::new();
    let mut ct = ClickTest::default();
    let file = if c.smpte {
        FileSituation::Free
    } else if gt.grid {
        FileSituation::Grid
    } else {
        let by_part = part_of_sources(parts);
        let mut per_part: BTreeMap<usize, Vec<&SrcNote>> = BTreeMap::new();
        for n in &after {
            if let Some(&p) = by_part.get(&n.source()) {
                per_part.entry(p).or_default().push(n);
            }
        }
        for (p, notes) in &per_part {
            let s = sample(notes, c.origin, ppq, &perc, params);
            if s.len() >= params.exact_part_min_onsets as usize && grid_test(&s, ppq, params).grid {
                exact_parts.push(parts[*p].pid.clone());
            }
        }
        let all: Vec<u64> = after.iter().map(|n| n.on - c.origin).collect();
        ct = click_test(&o, &all, ppq, params);
        if ct.click || !exact_parts.is_empty() {
            FileSituation::Click
        } else {
            FileSituation::Free
        }
    };
    let stats = SituationStats {
        onsets: gt.onsets,
        prefix: gt.prefix,
        hits: gt.hits,
        coverage_micro: gt.coverage_micro,
        tail_log10_micro: gt.tail_log10_micro,
        click_onsets: ct.onsets,
        residual_micro: ct.residual_micro,
    };
    let chosen = match file {
        FileSituation::Grid => 0,
        FileSituation::Click => 1,
        FileSituation::Free => 2,
    };
    let theta = i64::from(params.click_residual_max_micro);
    let how = if ct.provisional { " (provisional)" } else { "" };
    let decision = Decision {
        stage: Stage::Situation,
        what: "situation".into(),
        candidates: vec![
            // lower is better: the tail against its threshold, the residual against theta
            Candidate {
                label: "grid".into(),
                score: gt.tail_log10_micro.saturating_sub(gt.threshold_micro),
            },
            Candidate {
                label: format!("click{how}"),
                score: i64::from(ct.residual_micro) - theta,
            },
            Candidate {
                label: format!("free{how}"),
                score: theta - i64::from(ct.residual_micro),
            },
        ],
        chosen,
    };
    (
        Situation {
            file,
            exact_parts,
            stats,
        },
        decision,
    )
}

/// Source keys of the percussion parts.
pub(crate) fn percussion_sources(parts: &[SourcePart]) -> BTreeSet<SourceKey> {
    parts
        .iter()
        .filter(|p| p.percussion.is_some())
        .flat_map(|p| p.staves.iter().flat_map(|s| s.sources.iter().copied()))
        .collect()
}

/// Source key -> index of its part.
pub(crate) fn part_of_sources(parts: &[SourcePart]) -> BTreeMap<SourceKey, usize> {
    let mut map = BTreeMap::new();
    for (i, p) in parts.iter().enumerate() {
        for s in p.staves.iter().flat_map(|s| s.sources.iter()) {
            map.entry(*s).or_insert(i);
        }
    }
    map
}

/// The onset sample O of some notes (all at or after the origin), in ticks after the origin,
/// one per note, sorted.
fn sample(
    notes: &[&SrcNote],
    origin: u64,
    ppq: u32,
    perc: &BTreeSet<SourceKey>,
    params: &Params,
) -> Vec<u64> {
    let long = |n: &SrcNote| {
        perc.contains(&n.source()) || 8 * n.off.saturating_sub(n.on) >= u64::from(ppq)
    };
    let mut o: Vec<u64> = notes
        .iter()
        .filter(|n| long(n))
        .map(|n| n.on - origin)
        .collect();
    if o.len() < params.grid_sample_min_onsets as usize {
        o = notes.iter().map(|n| n.on - origin).collect();
    }
    o.sort_unstable();
    o
}

/// The grid test of S3 step 2 on a sample of ticks (relative to the origin).
pub(crate) fn grid_test(o: &[u64], ppq: u32, params: &Params) -> GridTest {
    let n = o.len() as u64;
    if ppq == 0 {
        return GridTest {
            onsets: o.len() as u32,
            ..GridTest::default()
        };
    }
    let order = division_order(ppq);
    // the first division (index into the order) holding a tick's position within its quarter
    // (u8::MAX: none); the points repeat every quarter
    let mut cache: Vec<Option<u8>> = vec![None; ppq as usize];
    let mut first = |tick: u64| -> u8 {
        let r = (tick % u64::from(ppq)) as usize;
        *cache[r].get_or_insert_with(|| {
            order
                .iter()
                .position(|&d| nearest_point(ppq, d, r as u64).is_some())
                .map_or(u8::MAX, |i| i as u8)
        })
    };
    let mut hist = vec![0u64; order.len()];
    for &t in o {
        let i = first(t);
        if let Some(h) = hist.get_mut(usize::from(i)) {
            *h += 1;
        }
    }
    let share = u128::from(params.grid_hit_share_micro);
    let mut hits = 0u64;
    let mut prefix = order.len();
    let mut enough = false;
    for (i, h) in hist.iter().enumerate() {
        hits += h;
        if u128::from(hits) * MICRO as u128 >= u128::from(n) * share {
            prefix = i + 1;
            enough = true;
            break;
        }
    }
    let coverage = coverage_micro(ppq, &order[..prefix]);
    let tail = tail_log10_micro(n, hits, coverage);
    let threshold = i64::from(params.grid_tail_log10_micro) - log10_micro(prefix as u64);
    GridTest {
        onsets: n as u32,
        prefix: prefix as u8,
        hits: hits as u32,
        coverage_micro: coverage,
        tail_log10_micro: tail,
        threshold_micro: threshold,
        // one onset tick (a single chord) is no evidence of a grid
        grid: n == 0 || (enough && tail < threshold && o.first() != o.last()),
    }
}

/// The click test of S3 step 4. `o`: the sample (sorted ticks after the origin); `all`: every
/// onset after the origin, of any length and part (any order), for the next onset.
pub(crate) fn click_test(o: &[u64], all: &[u64], ppq: u32, params: &Params) -> ClickTest {
    if ppq == 0 {
        return ClickTest {
            click: true,
            ..ClickTest::default()
        };
    }
    let p = i128::from(ppq);
    let mut next: Vec<u64> = all.to_vec();
    next.sort_unstable();
    next.dedup();
    let mut ons: Vec<u64> = o.to_vec();
    ons.dedup();
    // isolated onsets: the next onset (merged over all parts) at least an eighth later
    let mut windows: BTreeMap<u64, Vec<i64>> = BTreeMap::new();
    let mut count = 0usize;
    for &t in &ons {
        let i = next.partition_point(|&x| x <= t);
        let Some(&nx) = next.get(i) else { continue };
        if 2 * (nx - t) < u64::from(ppq) {
            continue;
        }
        // signed residual to the nearest eighth point, millionths of a quarter
        let t2 = 2 * i128::from(t);
        let k = (2 * t2 + p) / (2 * p);
        let r = (t2 - k * p) * MICRO / (2 * p);
        windows
            .entry(t / (4 * u64::from(ppq)))
            .or_default()
            .push(r as i64);
        count += 1;
    }
    if count < params.click_min_onsets as usize {
        return provisional(&ons, ppq);
    }
    let mut abs: Vec<i64> = Vec::with_capacity(count);
    for rs in windows.values_mut() {
        let m = median(rs);
        abs.extend(rs.iter().map(|r| (r - m).abs()));
    }
    let mad = median(&mut abs).max(0) as u32;
    ClickTest {
        onsets: count as u32,
        residual_micro: mad,
        provisional: false,
        click: mad <= params.click_residual_max_micro,
    }
}

/// The provisional quantization of a file with too few isolated onsets: the root mean square
/// of its onsets' residuals to the nearest point of the simple beat divisions, around their
/// median (for `--explain`); the file is `click` (module comment, step 4).
fn provisional(ons: &[u64], ppq: u32) -> ClickTest {
    let p = i128::from(ppq);
    let mut rs: Vec<i64> = ons
        .iter()
        .map(|&t| {
            let t = i128::from(t);
            PROVISIONAL_DIVISIONS
                .iter()
                .map(|&d| {
                    let d = i128::from(d);
                    let k = (2 * t * d + p) / (2 * p);
                    ((t * d - k * p) * MICRO / (d * p)) as i64
                })
                .min_by_key(|r| (r.abs(), *r))
                .unwrap_or(0)
        })
        .collect();
    let m = median(&mut rs);
    let sq: u128 = rs
        .iter()
        .map(|r| {
            let x = i128::from(r - m);
            (x * x) as u128
        })
        .sum();
    let n = ons.len();
    let rms = if n == 0 { 0 } else { isqrt(sq / n as u128) };
    ClickTest {
        onsets: n as u32,
        residual_micro: rms.min(u64::from(u32::MAX)) as u32,
        provisional: true,
        click: true,
    }
}

/// The median (of an even count the mean of the two middle values, rounded down); 0 for none.
/// Reorders the slice.
pub(crate) fn median(v: &mut [i64]) -> i64 {
    if v.is_empty() {
        return 0;
    }
    let n = v.len();
    let hi = *v.select_nth_unstable(n / 2).1;
    if n % 2 == 1 {
        return hi;
    }
    let lo = *v[..n / 2].iter().max().unwrap_or(&hi);
    (i128::from(lo) + i128::from(hi)).div_euclid(2) as i64
}

/// Integer square root (floor).
pub(crate) fn isqrt(x: u128) -> u64 {
    // Newton's method on the integers, from a power of two above the root
    if x < 2 {
        return x as u64;
    }
    let bits = 128 - x.leading_zeros();
    let mut r: u128 = 1 << bits.div_ceil(2);
    loop {
        let next = (r + x / r) / 2;
        if next >= r {
            break;
        }
        r = next;
    }
    r as u64
}

#[cfg(test)]
mod tests {
    use super::super::grid::testkit::*;
    use super::super::model::PercSource;
    use super::*;

    fn run(source: &Source, parts: &[SourcePart]) -> Situation {
        decide(source, parts, &Params::DEFAULT).0
    }

    #[test]
    fn notation_exports_are_grid_at_every_ppq() {
        for ppq in [96, 128, 384, 480, 960, 1000] {
            let notes = grid_melody(ppq, &[1, 2, 4, 3], 16, 7);
            let s = run(&source(ppq, notes), &[]);
            assert_eq!(s.file, FileSituation::Grid, "ppq {ppq}: {:?}", s.stats);
        }
    }

    #[test]
    fn floored_quintuplets_and_11_tuplets_are_grid() {
        // LilyPond floors the points of 5- and 11-tuplets at 384
        for ppq in [384, 480, 960] {
            let notes = grid_melody(ppq, &[2, 4, 5, 11], 24, 7);
            let s = run(&source(ppq, notes), &[]);
            assert_eq!(s.file, FileSituation::Grid, "ppq {ppq}: {:?}", s.stats);
            assert!(s.stats.prefix >= 9, "{:?}", s.stats);
        }
    }

    #[test]
    fn tiny_files() {
        // eight eighths: grid; a single note: nothing to test, quantized as a click file
        let notes: Vec<N> = (0..8).map(|i| N::new(i * 240, i * 240 + 240, 60)).collect();
        assert_eq!(run(&source(480, notes), &[]).file, FileSituation::Grid);
        let one = vec![N::new(0, 480, 60)];
        assert_eq!(run(&source(480, one), &[]).file, FileSituation::Click);
        // eight notes a few ticks off the grid are not grid
        let mut rng = Rng(3);
        let jittered: Vec<N> = (0..8)
            .map(|i| {
                let on = i * 240 + 5 + rng.below(20);
                N::new(on, on + 200, 60)
            })
            .collect();
        let s = run(&source(480, jittered), &[]);
        assert_eq!(s.file, FileSituation::Click, "{:?}", s.stats);
    }

    #[test]
    fn played_against_a_click_at_120_and_72_bpm() {
        for bpm in [120, 72] {
            let notes = played(480, bpm, 15, 32, 11);
            let s = run(&source_with_tempo(480, bpm, notes), &[]);
            assert_eq!(s.file, FileSituation::Click, "{bpm}: {:?}", s.stats);
            assert!(s.stats.click_onsets >= 16);
        }
    }

    #[test]
    fn a_free_performance_is_free() {
        // the beat wanders by up to a third of a quarter against the ticks
        let notes = warped(480, 100, 48, 5);
        let s = run(&source_with_tempo(480, 100, notes), &[]);
        assert_eq!(s.file, FileSituation::Free, "{:?}", s.stats);
    }

    #[test]
    fn grid_drums_under_a_played_piano_are_an_exact_part() {
        let mut notes = played(480, 110, 25, 24, 5);
        for n in &mut notes {
            n.track = 1;
        }
        // drums on channel 10: short notes on eighths
        for i in 0..(24 * 8) {
            let key = if i % 2 == 0 { 36 } else { 42 };
            notes.push(N {
                track: 2,
                ch: 9,
                ..N::new(i * 240, i * 240 + 10, key)
            });
        }
        let parts = vec![
            part("P1", &[(1, 0)], None),
            part("P2", &[(2, 9)], Some(PercSource::Channel10)),
        ];
        let s = run(&source_with_tempo(480, 110, notes), &parts);
        assert_eq!(s.file, FileSituation::Click, "{:?}", s.stats);
        assert_eq!(s.exact_parts, vec!["P2".to_string()]);
    }

    #[test]
    fn an_exact_part_keeps_a_file_from_being_free() {
        let mut notes = warped(480, 100, 48, 9);
        for i in 0..64 {
            notes.push(N {
                track: 2,
                ch: 9,
                ..N::new(i * 480, i * 480 + 5, 36)
            });
        }
        let parts = vec![
            part("P1", &[(0, 0)], None),
            part("P2", &[(2, 9)], Some(PercSource::Channel10)),
        ];
        let s = run(&source_with_tempo(480, 100, notes), &parts);
        assert_eq!(s.file, FileSituation::Click);
        assert_eq!(s.exact_parts, vec!["P2".to_string()]);
    }

    #[test]
    fn percussion_trigger_notes_count_however_short() {
        // one-tick drum triggers on sixteenths: the sample keeps them, and they are on the grid
        let notes: Vec<N> = (0..64)
            .map(|i| N {
                ch: 9,
                ..N::new(i * 120, i * 120 + 1, 38)
            })
            .collect();
        let parts = vec![part("P1", &[(0, 9)], Some(PercSource::Channel10))];
        let s = run(&source(480, notes), &parts);
        assert_eq!(s.file, FileSituation::Grid);
        assert_eq!(s.stats.onsets, 64);
    }

    #[test]
    fn short_pitched_notes_stay_out_of_the_sample() {
        // a grid melody with played-out graces just before its notes, shorter than a 32nd
        let mut notes = grid_melody(480, &[1, 2, 4], 16, 7);
        let ons: Vec<u64> = notes.iter().map(|n| n.on).step_by(3).collect();
        for on in ons {
            if on >= 37 {
                notes.push(N::new(on - 37, on - 2, 72));
            }
        }
        let s = run(&source(480, notes), &[]);
        assert_eq!(s.file, FileSituation::Grid, "{:?}", s.stats);
    }

    #[test]
    fn notes_before_the_origin_are_left_out() {
        let mut notes = grid_melody(384, &[1, 2], 8, 7);
        for n in &mut notes {
            n.on += 43;
            n.off += 43;
        }
        notes.push(N::new(0, 40, 70));
        let mut src = source(384, notes);
        src.conductor.origin = 43;
        assert_eq!(run(&src, &[]).file, FileSituation::Grid);
    }

    #[test]
    fn smpte_files_are_free() {
        let mut src = source(120, grid_melody(120, &[1, 2], 8, 7));
        src.conductor.smpte = true;
        assert_eq!(run(&src, &[]).file, FileSituation::Free);
    }

    #[test]
    fn the_decision_names_the_choice() {
        let src = source(480, grid_melody(480, &[2], 4, 7));
        let (s, d) = decide(&src, &[], &Params::DEFAULT);
        assert_eq!(s.file, FileSituation::Grid);
        assert_eq!(d.candidates[d.chosen].label, "grid");
        assert!(d.candidates[0].score < 0);
    }

    #[test]
    fn integer_helpers() {
        assert_eq!(median(&mut []), 0);
        assert_eq!(median(&mut [5]), 5);
        assert_eq!(median(&mut [4, 1, 3, 2]), 2);
        assert_eq!(median(&mut [4, 1, 3, 3]), 3);
        assert_eq!(median(&mut [-3, 0]), -2);
        for x in [0u128, 1, 2, 3, 15, 16, 17, 1 << 40, (1 << 40) + 1] {
            let r = u128::from(isqrt(x));
            assert!(r * r <= x && (r + 1) * (r + 1) > x, "{x}");
        }
        assert_eq!(isqrt(u128::from(u64::MAX) * u128::from(u64::MAX)), u64::MAX);
    }
}
