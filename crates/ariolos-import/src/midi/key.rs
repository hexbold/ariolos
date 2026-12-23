//! S6, key signatures: per-track key events, percussion ignored, the mode rule, estimation by
//! pitch-class profiles and a DP over bars.
//!
//! Input: source, parts, situation, axis (S4), bars (S5). Output: [`KeyOut`]: the keys of
//! [`super::model::Timing`], the score key, and the facts the report needs.
//!
//! - Key events stay per track; events of tracks whose notes are all percussion are ignored;
//!   the events of note-less (conductor) tracks apply to the pitched tracks without their own.
//! - Where every pitched track has the same key sequence, one key per change (`staff: None`);
//!   otherwise every staff keeps its track's keys (`staff: Some(i)`, `i` counting the staves of
//!   the parts in order). The score key (the reader of S11 and the report) is the first key of
//!   the majority over pitched tracks weighted by their notes, never the event order.
//! - Mode: a stated minor is trusted. A stated major (MuseScore writes every key as major)
//!   becomes its relative minor only when the notes of its span favour the minor profile and
//!   its first and its last bass note (the lowest note starting first, and of the notes
//!   sounding at the end) are both the minor tonic; the mode is decided once for all the
//!   pitched tracks that state the same keys. On files with a stated major this flips no major
//!   piece and finds 21 of 38 MuseScore minor pieces; the profile margin alone flips 61 major
//!   pieces and finds 26.
//! - DAW-default evidence (the same condition as S5 (i)) with a stated C major only: another
//!   signature that at least halves the notes needing an accidental replaces it.
//! - No key events: a dynamic programme over the bars, cost = notes needing an accidental plus
//!   [`CHANGE_COST`] per change, runs of at least `Params::key_min_run_bars` bars; the mode of
//!   each run by the profiles.
//! - `key_estimated` whenever the printed key differs from the file's key events or there were
//!   none ([`KeyOut::estimated`]).
//!
//! Profiles: `Profiles::keys` (log2 likelihood of each pitch class above the tonic,
//! millionths); while they are all zero the built-in [`DEFAULT_MAJOR`] / [`DEFAULT_MINOR`]
//! stand (duration-weighted pitch-class shares of LilyPond files, each work weighted 1).

use std::collections::{BTreeMap, BTreeSet};

use super::model::{
    Axis, Bar, Candidate, Conductor, Decision, FileSituation, KeyAt, KeyProfiles, KeySummary,
    Meter, Mode, Profiles, Situation, Source, SourcePart, SrcNote, Stage,
};
use super::situation::percussion_sources;
use super::tempo::{position, tick_position};
use crate::num::Q;

/// Built-in log2 profiles (millionths) of the pitch classes above the tonic.
pub(crate) const DEFAULT_MAJOR: [i32; 12] = [
    -1_902_622, -7_342_900, -2_974_929, -7_847_529, -2_614_063, -3_242_529, -7_150_729, -2_636_278,
    -7_424_143, -3_569_194, -7_464_898, -4_005_963,
];
pub(crate) const DEFAULT_MINOR: [i32; 12] = [
    -1_977_400, -6_922_923, -3_426_837, -2_884_331, -6_349_189, -3_339_611, -6_621_210, -2_377_034,
    -3_769_089, -5_776_699, -3_878_515, -4_791_861,
];
/// An estimated key (no key events) is minor when the minor profile is better by this much
/// per unit of note weight (millionths of log2; fit). A stated major has its own rule.
const MODE_MARGIN: i64 = 250_000;
/// Cost of a key change in the estimating DP, in notes needing an accidental (fit).
const CHANGE_COST: u64 = 8;

/// What S6 decided.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct KeyOut {
    pub keys: Vec<KeyAt>,
    /// The score key: the first key of the majority over pitched tracks weighted by notes.
    pub score_key: KeySummary,
    /// `key_estimated`: the printed key (the score key) when it differs from the file's key
    /// events or there were none.
    pub estimated: Option<KeySummary>,
    pub decisions: Vec<Decision>,
}

/// A key in force from a position.
type Seq = Vec<(Q, i8, Mode)>;

/// S6.
pub(crate) fn run(
    source: &Source,
    parts: &[SourcePart],
    situation: &Situation,
    axis: &Axis,
    bars: &[Bar],
    profiles: &Profiles,
) -> KeyOut {
    let c = &source.conductor;
    let prof = key_profiles(&profiles.keys);
    let perc = percussion_sources(parts);
    let meta_pos = |tick: u64| -> Q {
        match situation.file {
            FileSituation::Free => position(axis, c, tick).max(Q::ZERO),
            _ => tick_position(c, tick),
        }
    };
    // tracks: pitched notes per track, tracks with percussion only
    let mut pitched: BTreeMap<u16, usize> = BTreeMap::new();
    let mut with_notes: BTreeSet<u16> = BTreeSet::new();
    for n in &source.notes {
        with_notes.insert(n.track);
        if !perc.contains(&n.source()) {
            *pitched.entry(n.track).or_default() += 1;
        }
    }
    let mut own: BTreeMap<u16, Seq> = BTreeMap::new();
    let mut conductor: Seq = Vec::new();
    for e in &c.keys {
        let mode = if e.minor { Mode::Minor } else { Mode::Major };
        let entry = (meta_pos(e.tick.max(c.origin)), e.fifths, mode);
        if pitched.contains_key(&e.track) {
            own.entry(e.track).or_default().push(entry);
        } else if !with_notes.contains(&e.track) {
            conductor.push(entry);
        }
    }
    let clean = |mut s: Seq| -> Seq {
        s.sort_by_key(|k| k.0);
        let mut out: Seq = Vec::new();
        for k in s {
            match out.last_mut() {
                Some(last) if last.0 == k.0 => *last = k,
                Some(last) if (last.1, last.2) == (k.1, k.2) => {}
                _ => out.push(k),
            }
        }
        out
    };
    let conductor = clean(conductor);
    let mut per_track: BTreeMap<u16, Seq> = BTreeMap::new();
    for &t in pitched.keys() {
        let s = own
            .remove(&t)
            .map(clean)
            .unwrap_or_else(|| conductor.clone());
        per_track.insert(t, s);
    }
    let notes: Vec<Weighted> = weighted_notes(source, &perc, axis);
    let mut decisions = Vec::new();
    let any_key = per_track.values().any(|s| !s.is_empty());
    if !any_key {
        // estimate from the notes
        let keys = estimate(
            &notes,
            bars,
            &prof,
            profiles.params.key_min_run_bars,
            &mut decisions,
        );
        let first = keys.first().map_or(
            KeySummary {
                fifths: 0,
                mode: Mode::Major,
            },
            |k| KeySummary {
                fifths: k.fifths,
                mode: k.mode,
            },
        );
        return KeyOut {
            keys,
            score_key: first,
            estimated: Some(first),
            decisions,
        };
    }
    // the mode rule and the C-major override, once per stated sequence on the notes of all
    // the tracks that state it: the mode is the piece's, and deciding it per track would make
    // tracks that agree on the signature disagree on the mode (one staff minor, the next major)
    let daw = daw_default(c);
    let file_first = majority_first(&per_track, &pitched);
    let mut fixed: BTreeMap<u16, Seq> = BTreeMap::new();
    let mut groups: BTreeMap<&Seq, Vec<u16>> = BTreeMap::new();
    for (&t, s) in &per_track {
        groups.entry(s).or_default().push(t);
    }
    for (s, tracks) in groups {
        let mine: Vec<&Weighted> = notes.iter().filter(|n| tracks.contains(&n.track)).collect();
        let out = correct(s, &mine, &prof, daw, &mut decisions);
        for t in tracks {
            fixed.insert(t, out.clone());
        }
    }
    // one sequence when all pitched tracks agree, else per staff
    let seqs: BTreeSet<&Seq> = fixed.values().filter(|s| !s.is_empty()).collect();
    let mut keys: Vec<KeyAt> = Vec::new();
    if seqs.len() <= 1 {
        if let Some(s) = seqs.into_iter().next() {
            keys = s
                .iter()
                .map(|&(pos, fifths, mode)| KeyAt {
                    pos,
                    staff: None,
                    fifths,
                    mode,
                })
                .collect();
        }
    } else {
        let mut staff: u16 = 0;
        for p in parts {
            for st in &p.staves {
                let track = st.sources.first().map(|s| s.track);
                if let Some(s) = track.and_then(|t| fixed.get(&t)) {
                    keys.extend(s.iter().map(|&(pos, fifths, mode)| KeyAt {
                        pos,
                        staff: Some(staff),
                        fifths,
                        mode,
                    }));
                }
                staff += 1;
            }
        }
        keys.sort_by_key(|k| (k.pos, k.staff));
    }
    if let Some(start) = bars.first().map(|b| b.start).filter(|s| *s > Q::ZERO) {
        // a padded pickup starts the score later (S5 iv): keys before it move to its start,
        // the last of a staff in force there
        let mut kept: Vec<KeyAt> = Vec::with_capacity(keys.len());
        for mut k in keys {
            k.pos = k.pos.max(start);
            match kept
                .iter()
                .rposition(|x| x.pos == k.pos && x.staff == k.staff)
            {
                Some(i) => kept[i] = k,
                None => kept.push(k),
            }
        }
        keys = kept;
    }
    let printed_first = majority_first(&fixed, &pitched);
    let score_key = printed_first.or(file_first).unwrap_or(KeySummary {
        fifths: 0,
        mode: Mode::Major,
    });
    let changed = fixed != per_track;
    KeyOut {
        keys,
        score_key,
        estimated: changed.then_some(score_key),
        decisions,
    }
}

/// Profiles in use: the learned ones, or the built-in ones while those are all zero.
fn key_profiles(k: &KeyProfiles) -> KeyProfiles {
    if k.major.iter().all(|&x| x == 0) && k.minor.iter().all(|&x| x == 0) {
        KeyProfiles {
            major: DEFAULT_MAJOR,
            minor: DEFAULT_MINOR,
        }
    } else {
        *k
    }
}

/// The DAW default of S5 (i): one 4/4 at the start, one tempo event of 120 or none, no key or
/// only C major.
fn daw_default(c: &Conductor) -> bool {
    let meter = c
        .time
        .iter()
        .all(|t| t.time == Meter { num: 4, den: 4 } && t.tick <= c.origin);
    let tempo = c.tempo.is_empty() || (c.tempo.len() == 1 && c.tempo[0].us_per_quarter == 500_000);
    let key = c.keys.iter().all(|k| k.fifths == 0 && !k.minor);
    meter && tempo && key
}

/// The first key of the majority over pitched tracks weighted by their notes (ties: the lower
/// fifths, major first).
fn majority_first(seqs: &BTreeMap<u16, Seq>, pitched: &BTreeMap<u16, usize>) -> Option<KeySummary> {
    let mut votes: BTreeMap<(i8, Mode), usize> = BTreeMap::new();
    for (t, s) in seqs {
        if let Some(&(_, f, m)) = s.first() {
            *votes.entry((f, m)).or_default() += pitched.get(t).copied().unwrap_or(0);
        }
    }
    votes
        .into_iter()
        .max_by_key(|&((f, m), n)| (n, -i32::from(f), m == Mode::Major))
        .map(|((fifths, mode), _)| KeySummary { fifths, mode })
}

/// A pitched note with its track, key, position, end and weight (duration in 64ths, 1 to 64).
#[derive(Debug, Clone, Copy)]
struct Weighted {
    track: u16,
    key: u8,
    pos: Q,
    end: Q,
    pc: u8,
    weight: u64,
}

fn weighted_notes(
    source: &Source,
    perc: &BTreeSet<super::model::SourceKey>,
    axis: &Axis,
) -> Vec<Weighted> {
    let c = &source.conductor;
    source
        .notes
        .iter()
        .filter(|n| n.on >= c.origin && !perc.contains(&n.source()))
        .map(|n: &SrcNote| {
            let on = position(axis, c, n.on);
            let off = position(axis, c, n.off);
            let w = ((off - on) * Q::int(64)).round_half_even().clamp(1, 64) as u64;
            Weighted {
                track: n.track,
                key: n.key,
                pos: on,
                end: off,
                pc: n.key % 12,
                weight: w,
            }
        })
        .collect()
}

/// The pitch classes of the first bass note (the lowest of the notes starting within a 32nd of
/// the first onset) and of the last (the lowest of the notes ending within a 16th of the last
/// end).
fn outer_basses(notes: &[&Weighted]) -> (Option<u8>, Option<u8>) {
    let Some(first) = notes.iter().map(|n| n.pos).min() else {
        return (None, None);
    };
    let last = notes.iter().map(|n| n.end).max().unwrap_or(first);
    let low = |it: &mut dyn Iterator<Item = &&Weighted>| it.min_by_key(|n| n.key).map(|n| n.pc);
    let a = low(&mut notes.iter().filter(|n| n.pos <= first + Q::new(1, 32)));
    let b = low(&mut notes.iter().filter(|n| n.end >= last - Q::new(1, 16)));
    (a, b)
}

/// The pitch class of the major tonic of a signature.
fn major_tonic(fifths: i8) -> u8 {
    (i32::from(fifths) * 7).rem_euclid(12) as u8
}

/// Log2 likelihood (millionths) of a pitch-class histogram under a profile at a tonic.
fn likelihood(h: &[u64; 12], profile: &[i32; 12], tonic: u8) -> i64 {
    (0..12)
        .map(|pc| h[pc] as i64 * i64::from(profile[(pc + 12 - usize::from(tonic)) % 12]))
        .sum()
}

/// Notes needing an accidental under a signature.
fn accidentals(h: &[u64; 12], fifths: i8) -> u64 {
    let tonic = major_tonic(fifths);
    const SCALE: [u8; 7] = [0, 2, 4, 5, 7, 9, 11];
    (0..12u8)
        .filter(|pc| !SCALE.contains(&((pc + 12 - tonic) % 12)))
        .map(|pc| h[usize::from(pc)])
        .sum()
}

/// The mode the notes favour for a signature (major unless the relative minor wins by the
/// margin), with the two scores.
fn mode_of(h: &[u64; 12], fifths: i8, prof: &KeyProfiles) -> (Mode, i64, i64) {
    let total: u64 = h.iter().sum();
    let t = major_tonic(fifths);
    let maj = likelihood(h, &prof.major, t);
    let min = likelihood(h, &prof.minor, (t + 9) % 12);
    let mode = if total > 0 && min - maj > MODE_MARGIN * total as i64 {
        Mode::Minor
    } else {
        Mode::Major
    };
    (mode, maj, min)
}

/// The mode rule and the C-major override on one track's sequence.
fn correct(
    s: &Seq,
    notes: &[&Weighted],
    prof: &KeyProfiles,
    daw: bool,
    decisions: &mut Vec<Decision>,
) -> Seq {
    let mut out = s.clone();
    for i in 0..out.len() {
        let from = out[i].0;
        let to = out.get(i + 1).map(|k| k.0);
        let mut h = [0u64; 12];
        let mut count = [0u64; 12];
        for n in notes
            .iter()
            .filter(|n| n.pos >= from && to.is_none_or(|t| n.pos < t))
        {
            h[usize::from(n.pc)] += n.weight;
            count[usize::from(n.pc)] += 1;
        }
        let (mut fifths, mode) = (out[i].1, out[i].2);
        if daw && fifths == 0 && mode == Mode::Major {
            // another signature that halves the accidentals
            let base = accidentals(&count, 0);
            let best = (-7i8..=7)
                .min_by_key(|&f| (accidentals(&count, f), f.unsigned_abs(), f))
                .unwrap_or(0);
            if best != 0 && base > 0 && 2 * accidentals(&count, best) <= base {
                fifths = best;
                out[i].1 = best;
            }
        }
        if mode == Mode::Major {
            let seg: Vec<&Weighted> = notes
                .iter()
                .copied()
                .filter(|n| n.pos >= from && to.is_none_or(|t| n.pos < t))
                .collect();
            let (_, maj, min) = mode_of(&h, fifths, prof);
            let minor_tonic = (major_tonic(fifths) + 9) % 12;
            let (first, last) = outer_basses(&seg);
            let m = if min > maj && first == Some(minor_tonic) && last == Some(minor_tonic) {
                Mode::Minor
            } else {
                Mode::Major
            };
            decisions.push(Decision {
                stage: Stage::Key,
                what: "mode".into(),
                candidates: vec![
                    Candidate {
                        label: format!("{fifths} major"),
                        score: maj,
                    },
                    Candidate {
                        label: format!("{fifths} minor"),
                        score: min,
                    },
                ],
                chosen: usize::from(m == Mode::Minor),
            });
            out[i].2 = m;
        }
    }
    // a change that now repeats the key before it is no change
    out.dedup_by(|b, a| (a.1, a.2) == (b.1, b.2));
    out
}

/// Keys of a file without key events: the DP over bars (module comment).
fn estimate(
    notes: &[Weighted],
    bars: &[Bar],
    prof: &KeyProfiles,
    min_run: u32,
    decisions: &mut Vec<Decision>,
) -> Vec<KeyAt> {
    if notes.is_empty() || bars.is_empty() {
        return Vec::new();
    }
    let nb = bars.len();
    let mut counts = vec![[0u64; 12]; nb];
    let mut weights = vec![[0u64; 12]; nb];
    for n in notes {
        let b = bars.partition_point(|x| x.start <= n.pos).saturating_sub(1);
        counts[b][usize::from(n.pc)] += 1;
        weights[b][usize::from(n.pc)] += n.weight;
    }
    const SIGS: usize = 15;
    let run = min_run.max(1) as usize;
    // cost in thousandths of a note; ties prefer fewer accidentals in the signature
    let cost = |b: usize, s: usize| -> u64 {
        let f = s as i8 - 7;
        accidentals(&counts[b], f) * 1000 + u64::from(f.unsigned_abs())
    };
    // state (signature, bars in the run so far capped at `run`)
    const INF: u64 = u64::MAX / 4;
    let states = SIGS * run;
    let mut dp = vec![INF; states];
    let mut back: Vec<Vec<u32>> = vec![vec![u32::MAX; states]; nb];
    for s in 0..SIGS {
        dp[s * run] = cost(0, s);
    }
    #[allow(clippy::needless_range_loop)]
    for b in 1..nb {
        let mut next = vec![INF; states];
        for s in 0..SIGS {
            for r in 0..run {
                let v = dp[s * run + r];
                if v >= INF {
                    continue;
                }
                // stay
                let r2 = (r + 1).min(run - 1);
                let stay = v + cost(b, s);
                if stay < next[s * run + r2] {
                    next[s * run + r2] = stay;
                    back[b][s * run + r2] = (s * run + r) as u32;
                }
                // change, after a full run
                if r + 1 >= run {
                    for s2 in 0..SIGS {
                        if s2 == s {
                            continue;
                        }
                        let ch = v + CHANGE_COST * 1000 + cost(b, s2);
                        if ch < next[s2 * run] {
                            next[s2 * run] = ch;
                            back[b][s2 * run] = (s * run + r) as u32;
                        }
                    }
                }
            }
        }
        dp = next;
    }
    // the last run may be short only if the piece is
    let mut best = (INF, 0usize);
    for (i, &v) in dp.iter().enumerate() {
        let full = i % run + 1 >= run || nb < run;
        if full && v < best.0 {
            best = (v, i);
        }
    }
    if best.0 >= INF {
        best = dp
            .iter()
            .enumerate()
            .map(|(i, &v)| (v, i))
            .min()
            .unwrap_or((0, 0));
    }
    let mut sig = vec![0usize; nb];
    let mut state = best.1;
    for b in (0..nb).rev() {
        sig[b] = state / run;
        if b > 0 {
            state = back[b][state] as usize;
        }
    }
    // runs and their modes
    let mut keys: Vec<KeyAt> = Vec::new();
    let mut b = 0;
    while b < nb {
        let mut e = b;
        while e + 1 < nb && sig[e + 1] == sig[b] {
            e += 1;
        }
        let mut h = [0u64; 12];
        for w in &weights[b..=e] {
            for pc in 0..12 {
                h[pc] += w[pc];
            }
        }
        let fifths = sig[b] as i8 - 7;
        let (mode, maj, min) = mode_of(&h, fifths, prof);
        decisions.push(Decision {
            stage: Stage::Key,
            what: "key estimated".into(),
            candidates: vec![
                Candidate {
                    label: format!("{fifths} major"),
                    score: maj,
                },
                Candidate {
                    label: format!("{fifths} minor"),
                    score: min,
                },
            ],
            chosen: usize::from(mode == Mode::Minor),
        });
        if keys
            .last()
            .is_none_or(|k| (k.fifths, k.mode) != (fifths, mode))
        {
            keys.push(KeyAt {
                pos: bars[b].start,
                staff: None,
                fifths,
                mode,
            });
        }
        b = e + 1;
    }
    keys
}

#[cfg(test)]
mod tests {
    use super::super::grid::testkit::*;
    use super::super::model::{PercSource, Profiles, Situation, SituationStats};
    use super::super::profiles::PROFILES;
    use super::*;

    fn bars(n: usize) -> Vec<Bar> {
        (0..n)
            .map(|i| Bar {
                start: Q::int(i as i128),
                len: Q::ONE,
                time: Meter { num: 4, den: 4 },
                pickup: false,
            })
            .collect()
    }

    fn run_on(src: &Source, parts: &[SourcePart], nbars: usize) -> KeyOut {
        let prof: Profiles = PROFILES;
        let sit = Situation {
            file: FileSituation::Grid,
            exact_parts: Vec::new(),
            stats: SituationStats::default(),
        };
        run(src, parts, &sit, &Axis::Ticks, &bars(nbars), &prof)
    }

    /// Quarter notes on the given pitch classes (above `base`), cycling, on `track`.
    fn line(track: u16, base: u8, pcs: &[u8], quarters: u64) -> Vec<N> {
        (0..quarters)
            .map(|q| N {
                track,
                ..N::new(q * 480, q * 480 + 480, base + pcs[q as usize % pcs.len()])
            })
            .collect()
    }

    /// A tune in G major: the G major scale with G and D stressed, ending on G.
    fn g_major(track: u16, quarters: u64) -> Vec<N> {
        line(track, 55, &[0, 4, 7, 12, 11, 9, 7, 5, 4, 2, 0, 7], quarters)
    }

    /// A tune in A minor with the leading tone: A C E A G# B A E.
    fn a_minor(track: u16, quarters: u64) -> Vec<N> {
        line(
            track,
            57,
            &[0, 3, 7, 12, 11, 14, 12, 7, 0, 3, 5, 0],
            quarters,
        )
    }

    fn summary(fifths: i8, mode: Mode) -> KeySummary {
        KeySummary { fifths, mode }
    }

    #[test]
    fn a_drum_track_with_c_major_beside_g_major_tracks() {
        let mut notes = g_major(1, 32);
        notes.extend(g_major(2, 32).into_iter().map(|n| N {
            key: n.key - 12,
            ..n
        }));
        for i in 0..64 {
            notes.push(N {
                track: 3,
                ch: 9,
                ..N::new(i * 240, i * 240 + 10, 36)
            });
        }
        let mut s = source(480, notes);
        key(&mut s, 0, 1, 1, false);
        key(&mut s, 0, 2, 1, false);
        key(&mut s, 0, 3, 0, false);
        let parts = vec![
            part("P1", &[(1, 0)], None),
            part("P2", &[(2, 0)], None),
            part("P3", &[(3, 9)], Some(PercSource::Channel10)),
        ];
        let out = run_on(&s, &parts, 8);
        assert_eq!(out.keys.len(), 1);
        assert_eq!(
            (out.keys[0].fifths, out.keys[0].mode, out.keys[0].staff),
            (1, Mode::Major, None)
        );
        assert_eq!(out.score_key, summary(1, Mode::Major));
        assert_eq!(out.estimated, None);
    }

    #[test]
    fn two_pitched_tracks_with_different_keys_keep_them_per_staff() {
        // a transposing writer: B-flat clarinet part written in its own key
        let mut notes = g_major(1, 32);
        notes.extend(a_minor(2, 16));
        let mut s = source(480, notes);
        key(&mut s, 0, 1, 1, false);
        key(&mut s, 0, 2, 3, false);
        let parts = vec![part("P1", &[(1, 0)], None), part("P2", &[(2, 0)], None)];
        let out = run_on(&s, &parts, 8);
        let mut per: Vec<(Option<u16>, i8)> =
            out.keys.iter().map(|k| (k.staff, k.fifths)).collect();
        per.sort();
        assert_eq!(per, vec![(Some(0), 1), (Some(1), 3)]);
        // the score key by notes: track 1 has twice as many
        assert_eq!(out.score_key.fifths, 1);
    }

    #[test]
    fn a_major_flagged_minor_piece_becomes_minor() {
        // MuseScore writes A minor as C major (fifths 0, major)
        let mut s = source(480, a_minor(1, 48));
        key(&mut s, 0, 1, 0, false);
        tempo(&mut s, 0, 90_000);
        let parts = vec![part("P1", &[(1, 0)], None)];
        let out = run_on(&s, &parts, 12);
        assert_eq!(
            out.score_key,
            summary(0, Mode::Minor),
            "{:?}",
            out.decisions
        );
        assert_eq!(out.estimated, Some(summary(0, Mode::Minor)));
    }

    #[test]
    fn a_major_flagged_piece_without_the_minor_cadence_stays_major() {
        // the A-minor material, but the piece ends on C: the relative major's tonic
        let mut notes = a_minor(1, 47);
        notes.push(N {
            track: 1,
            ..N::new(47 * 480, 48 * 480, 60)
        });
        let mut s = source(480, notes);
        key(&mut s, 0, 1, 0, false);
        tempo(&mut s, 0, 90_000);
        let parts = vec![part("P1", &[(1, 0)], None)];
        let out = run_on(&s, &parts, 12);
        assert_eq!(
            out.score_key,
            summary(0, Mode::Major),
            "{:?}",
            out.decisions
        );
        assert_eq!(out.estimated, None);
    }

    #[test]
    fn tracks_stating_the_same_major_get_one_mode() {
        // alone, the melody would read A minor and the bass (starting on C) C major
        let mut notes = a_minor(1, 48);
        notes.extend(line(2, 45, &[3, 7, 3, 0], 48));
        let mut s = source(480, notes);
        key(&mut s, 0, 1, 0, false);
        key(&mut s, 0, 2, 0, false);
        tempo(&mut s, 0, 90_000);
        let parts = vec![part("P1", &[(1, 0)], None), part("P2", &[(2, 0)], None)];
        let out = run_on(&s, &parts, 12);
        assert_eq!(out.keys.len(), 1, "{:?}", out.keys);
        assert_eq!(out.keys[0].staff, None);
    }

    #[test]
    fn a_stated_minor_is_kept_and_a_major_piece_stays_major() {
        let mut s = source(480, g_major(1, 48));
        key(&mut s, 0, 1, 1, true);
        let parts = vec![part("P1", &[(1, 0)], None)];
        let out = run_on(&s, &parts, 12);
        assert_eq!(out.score_key, summary(1, Mode::Minor));
        assert_eq!(out.estimated, None);
        let mut s = source(480, g_major(1, 48));
        key(&mut s, 0, 1, 1, false);
        let out = run_on(&s, &parts, 12);
        assert_eq!(out.score_key, summary(1, Mode::Major));
        assert_eq!(out.estimated, None);
    }

    #[test]
    fn an_explicit_c_major_with_many_accidentals_stays() {
        // a notation writer's C major (tempo 96): the accidentals of a G major tune stay
        let mut s = source(480, g_major(1, 48));
        key(&mut s, 0, 1, 0, false);
        tempo(&mut s, 0, 96_000);
        time(&mut s, 0, 3, 4);
        let parts = vec![part("P1", &[(1, 0)], None)];
        let out = run_on(&s, &parts, 12);
        assert_eq!(out.score_key.fifths, 0);
    }

    #[test]
    fn a_daw_default_c_major_is_overridden() {
        let mut s = source(480, g_major(1, 48));
        key(&mut s, 0, 1, 0, false);
        tempo(&mut s, 0, 120_000);
        time(&mut s, 0, 4, 4);
        let parts = vec![part("P1", &[(1, 0)], None)];
        let out = run_on(&s, &parts, 12);
        assert_eq!(
            out.score_key,
            summary(1, Mode::Major),
            "{:?}",
            out.decisions
        );
        assert_eq!(out.estimated, Some(summary(1, Mode::Major)));
    }

    #[test]
    fn no_key_events_are_estimated() {
        let s = source(480, g_major(1, 48));
        let parts = vec![part("P1", &[(1, 0)], None)];
        let out = run_on(&s, &parts, 12);
        assert_eq!(out.score_key, summary(1, Mode::Major));
        assert_eq!(out.estimated, Some(summary(1, Mode::Major)));
        let s = source(480, a_minor(1, 48));
        let out = run_on(&s, &parts, 12);
        assert_eq!(
            out.score_key,
            summary(0, Mode::Minor),
            "{:?}",
            out.decisions
        );
        // a modulation after eight bars from G major to E-flat major
        let mut notes = g_major(1, 32);
        notes.extend(
            line(1, 51, &[0, 4, 7, 12, 11, 9, 7, 5, 4, 2, 0, 7], 32)
                .into_iter()
                .map(|n| N {
                    on: n.on + 32 * 480,
                    off: n.off + 32 * 480,
                    ..n
                }),
        );
        let out = run_on(&source(480, notes), &parts, 16);
        let ks: Vec<(Q, i8)> = out.keys.iter().map(|k| (k.pos, k.fifths)).collect();
        assert_eq!(ks, vec![(Q::ZERO, 1), (Q::int(8), -3)]);
    }

    #[test]
    fn a_conductor_track_key_applies_to_the_tracks_without_their_own() {
        let mut s = source(480, g_major(1, 32));
        key(&mut s, 0, 0, 1, false);
        let parts = vec![part("P1", &[(1, 0)], None)];
        let out = run_on(&s, &parts, 8);
        assert_eq!(out.score_key, summary(1, Mode::Major));
        assert_eq!(out.estimated, None);
    }
}
