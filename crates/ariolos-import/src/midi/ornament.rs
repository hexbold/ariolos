//! S7, ornaments and grace notes before quantization.
//!
//! Input: the source, the parts, the situation, the timing (S3-S6) and the note map so far.
//! Output: [`OrnamentOut`]: the notes S8 quantizes ([`Pre`], one per written note, still in
//! ticks and raw axis positions), the fates S7 decides (absorbed ornament notes, dropped
//! zero-length pitched notes), the recognised patterns for `ornaments_recognised`, decisions.
//!
//! Which notes take part:
//!
//! - **Exact streams** (a `grid` file, or an exact part of a `click` file): a pattern is taken
//!   only when it starts on the stream's grid ([`GridView`]: the divisions its notes use) and
//!   at least one of its later onsets is off it, and its notes are fast
//!   (onset to onset at most a 16th at the tempo map or `Params::ornament_ioi_ms`). Exact-grid
//!   repeats are never collapsed: they cannot be told from written notes (an ariolos-midi stem
//!   tremolo is 32nds on the grid).
//! - **Played streams** (`click` and `free`): every onset is off a grid, so a pattern takes part
//!   only when its notes are faster than the finest value S8 writes (onset to onset below
//!   `Params::ornament_fast_micro` of a 32nd on the axis).
//!
//! Patterns, per source (track, port, channel), in this order, each note used once:
//!
//! | Pattern | Rule | Result |
//! |---|---|---|
//! | leading graces | notes before the origin of S1 | graces of the first note at the origin |
//! | tremolo, roll | 4 or more same-key notes, equal onset steps (3 ticks or 5 %) | one note with strokes from the step |
//! | trill | 4 or more notes alternating two keys a semitone or tone apart, steps within 35 % | the first key with a trill sign over the span |
//! | mordent, prall, turn | main-lower-main, main-upper-main, upper-main-lower-main, fast, at the start of a main note twice as long | the main note with the sign from the figure's onset |
//! | grace before the beat | up to 4 short notes, each ending within epsilon before the next, the last before the main onset (on the grid in exact streams; the graces off it) | graces of the main note; the note before them gets its stolen time back |
//! | grace on the beat | up to 4 short notes from an onset on the grid, the main note displaced by their length off the grid (exact streams only) | graces; the main note moves back to the first grace's onset |
//! | arpeggio | chord members 10-60 ms apart in one direction within half a beat, ending together (exact streams), or 3 or more with even steps all still sounding at the last onset (played streams) | the chord at the first member's onset, each member with the sign |
//!
//! "Short" for graces: at most `Params::grace_max_quarter_micro` of a quarter or
//! `Params::grace_max_ms` (either) in exact streams; both, and faster than the played-stream
//! limit, in played streams. A grace group must stand apart from the note before it (it starts
//! at least 1.25 times the group's span after it, twice in played streams), so the end of an
//! evenly spaced run is not read as graces; its main note lasts at least twice the longest grace. Epsilon is
//! `Params::grace_eps_ticks` in exact streams and `Params::grace_eps_ms` otherwise. Inverted
//! and delayed turns and compound prall signs have no sign in the score model: their notes stay
//! notes. Percussion streams only get tremolos (rolls).
//!
//! Every comparison is on integers or exact rationals.

use std::collections::{BTreeMap, BTreeSet};

use super::grid::{division_order, nearest_point};
use super::model::{
    Axis, Candidate, Conductor, Decision, DropReason, FileSituation, NoteFate, Ornament, Params,
    Profiles, Situation, Source, SourceKey, SourcePart, SrcNote, Stage, Timing,
};
use super::situation::grid_test;
use super::tempo::{position, tick_position, Clock};
use crate::num::Q;

/// Most grace notes before one main note.
const MAX_GRACES: usize = 4;
/// Fewest notes of a tremolo and of a trill.
const MIN_RUN: usize = 4;
/// Tremolo steps are equal within this many ticks or this share (millionths) of the step.
const TREMOLO_EQ_TICKS: u64 = 3;
const TREMOLO_EQ_MICRO: u64 = 50_000;
/// Trill steps are equal within this share (millionths) of the first step.
const TRILL_EQ_MICRO: u64 = 350_000;
/// Arpeggio steps, milliseconds.
const ARP_MIN_MS: u64 = 10;
const ARP_MAX_MS: u64 = 60;
/// Most members of one rolled chord.
const ARP_MAX: usize = 12;
/// A main note lasts at least this many times the figure's or the graces' notes.
const MAIN_FACTOR: u64 = 2;
/// Patterns look at most this many following notes of a stream (bounds the search).
const LOOKAHEAD: usize = 64;

const MICRO: u64 = 1_000_000;

/// A note for S8: one written note (a kept source note, an ornament's carrier or a grace).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Pre {
    /// Index into the parts.
    pub part: u16,
    /// Staff within the part, 1-based (the part's own staff layout).
    pub staff: u8,
    pub source: SourceKey,
    /// The source notes it stands for: the carrier first, then the absorbed notes.
    pub src: Vec<u32>,
    pub key: u8,
    /// Ticks after S7's moves (a grace on the beat moves its main note back, a grace before the
    /// beat gives the previous note its time back, an arpeggio starts at its first member, an
    /// ornament spans its figure).
    pub on_tick: u64,
    pub off_tick: u64,
    /// Raw positions of those ticks: the tick axis in exact streams, S4's axis otherwise.
    pub on: Q,
    pub off: Q,
    /// The stream is quantized exactly (a `grid` file or an exact part).
    pub exact: bool,
    pub percussion: bool,
    /// A grace note: index (into [`OrnamentOut::notes`]) of its main note.
    pub grace_of: Option<usize>,
    pub ornament: Option<Ornament>,
}

/// What S7 recognised (`ornaments_recognised`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Grace,
    Sign(Ornament),
}

impl Kind {
    /// The detail token of `ornaments_recognised`.
    pub(crate) fn token(self) -> &'static str {
        match self {
            Kind::Grace => "grace",
            Kind::Sign(o) => o.token(),
        }
    }
}

/// One recognised pattern.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Recognised {
    pub kind: Kind,
    /// Tick of the written note that carries it (the main note for a grace).
    pub tick: u64,
    /// Source notes: for a sign the carrier first, then the absorbed notes; for an arpeggio
    /// the chord members (none absorbed); for a grace the grace, then its main note.
    pub notes: Vec<u32>,
}

/// S7's result.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct OrnamentOut {
    /// Ordered by (part, staff, onset tick, key, source id).
    pub notes: Vec<Pre>,
    /// Fates S7 decided, by source id: `Absorbed` and `Dropped(ZeroLength)`.
    pub fates: Vec<(u32, NoteFate)>,
    pub recognised: Vec<Recognised>,
    pub decisions: Vec<Decision>,
}

/// The grid of an exact stream: the points of the divisions its notes use. These are the
/// prefix of the division order S3 chose (it holds 99 % of the sample) and every further
/// division of the order that is the first to hold at least [`USED_MIN_ONSETS`] onsets of the
/// sample (a few written 16ths or tuplets in a piece of quarters). Graces and played-out
/// ornament notes are shorter than a 32nd, so they are not in the sample.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GridView {
    pub ppq: u32,
    pub origin: u64,
    /// The prefix S3's grid test chose.
    pub prefix: Vec<u32>,
    /// The prefix and the further divisions in use, in the order of P.
    pub used: Vec<u32>,
}

/// A division outside the prefix is in use when it is the first to hold this many onsets.
const USED_MIN_ONSETS: usize = 2;

impl GridView {
    /// The grid of a sample (ticks after the origin, sorted).
    pub(crate) fn of(ppq: u32, origin: u64, onsets: &[u64], p: &Params) -> GridView {
        let order = division_order(ppq);
        let gt = grid_test(onsets, ppq, p);
        let n = usize::from(gt.prefix).clamp(1, order.len().max(1));
        let prefix: Vec<u32> = order.iter().copied().take(n).collect();
        let mut count: BTreeMap<u32, usize> = BTreeMap::new();
        for &t in onsets {
            if let Some(r) = super::grid::recover(ppq, &order, t) {
                *count.entry(r.division).or_default() += 1;
            }
        }
        let used = order
            .iter()
            .copied()
            .filter(|d| prefix.contains(d) || count.get(d).copied().unwrap_or(0) >= USED_MIN_ONSETS)
            .collect();
        GridView {
            ppq,
            origin,
            prefix,
            used,
        }
    }

    /// The tick lies on a point of a division in use (within `grid::tol`).
    pub(crate) fn on_grid(&self, tick: u64) -> bool {
        let rel = tick.saturating_sub(self.origin);
        self.used
            .iter()
            .any(|&d| nearest_point(self.ppq, d, rel).is_some())
    }
}

/// The grids of a file: the file's (a `grid` file) or each exact part's, from the onsets S3
/// samples (pitched notes of at least a 32nd and all percussion, all onsets when fewer than
/// `Params::grid_sample_min_onsets`). Shared with S8.
pub(crate) fn grids(
    source: &Source,
    parts: &[SourcePart],
    situation: &Situation,
    p: &Params,
) -> BTreeMap<u16, GridView> {
    let c = &source.conductor;
    let part_of = part_places(parts);
    let sample = |part: Option<u16>| -> Vec<u64> {
        let notes: Vec<&SrcNote> = source
            .notes
            .iter()
            .filter(|x| x.on >= c.origin)
            .filter(|x| part.is_none_or(|pi| part_of.get(&x.source()).is_some_and(|pl| pl.0 == pi)))
            .collect();
        let long = |x: &SrcNote| {
            part_of.get(&x.source()).is_some_and(|pl| pl.2)
                || 8 * x.off.saturating_sub(x.on) >= u64::from(c.ppq)
        };
        let mut o: Vec<u64> = notes
            .iter()
            .filter(|x| long(x))
            .map(|x| x.on - c.origin)
            .collect();
        if o.len() < p.grid_sample_min_onsets as usize {
            o = notes.iter().map(|x| x.on - c.origin).collect();
        }
        o.sort_unstable();
        o
    };
    let mut out = BTreeMap::new();
    if situation.file == FileSituation::Grid {
        let g = GridView::of(c.ppq, c.origin, &sample(None), p);
        for pi in 0..parts.len() {
            out.insert(pi as u16, g.clone());
        }
        return out;
    }
    for (pi, part) in parts.iter().enumerate() {
        if situation.exact_parts.contains(&part.pid) {
            let pi = pi as u16;
            out.insert(pi, GridView::of(c.ppq, c.origin, &sample(Some(pi)), p));
        }
    }
    out
}

/// Source -> (part index, staff 1-based, percussion).
pub(crate) fn part_places(parts: &[SourcePart]) -> BTreeMap<SourceKey, (u16, u8, bool)> {
    let mut place = BTreeMap::new();
    for (pi, part) in parts.iter().enumerate() {
        for (si, st) in part.staves.iter().enumerate() {
            for s in &st.sources {
                place.entry(*s).or_insert((
                    pi as u16,
                    (si + 1).min(usize::from(u8::MAX)) as u8,
                    part.percussion.is_some(),
                ));
            }
        }
    }
    place
}

/// The notes of one source in onset order.
struct Stream<'a> {
    idx: Vec<usize>,
    exact: bool,
    grid: Option<&'a GridView>,
    notes: &'a [SrcNote],
}

/// Mutable state shared by the detectors, indexed like the source notes.
struct Work {
    on: Vec<u64>,
    off: Vec<u64>,
    taken: Vec<bool>,
    absorbed: Vec<Option<(u32, Ornament)>>,
    ornament: Vec<Option<Ornament>>,
    grace_of: Vec<Option<usize>>,
    recognised: Vec<Recognised>,
}

struct Ctx<'a> {
    c: &'a Conductor,
    clock: Clock,
    axis: &'a Axis,
    p: &'a Params,
}

impl Ctx<'_> {
    fn ppq(&self) -> u64 {
        u64::from(self.c.ppq.max(1))
    }

    /// Milliseconds between two ticks through the tempo map (rounded down).
    fn ms(&self, a: u64, b: u64) -> u64 {
        let (a, b) = if a <= b { (a, b) } else { (b, a) };
        (self.clock.us(b).saturating_sub(self.clock.us(a))) / 1000
    }

    fn pos(&self, exact: bool, tick: u64) -> Q {
        if exact {
            tick_position(self.c, tick)
        } else {
            position(self.axis, self.c, tick)
        }
    }

    /// Onset to onset fast enough for an ornament (module comment).
    fn fast(&self, exact: bool, a: u64, b: u64) -> bool {
        if b <= a {
            return true;
        }
        if exact {
            (b - a) * 4 <= self.ppq() || self.ms(a, b) <= u64::from(self.p.ornament_ioi_ms)
        } else {
            self.played_fast(a, b)
        }
    }

    /// Below `ornament_fast_micro` of a 32nd on the axis.
    fn played_fast(&self, a: u64, b: u64) -> bool {
        let d = self.pos(false, b) - self.pos(false, a);
        d * Q::int(32 * MICRO as i128) < Q::int(i128::from(self.p.ornament_fast_micro))
    }

    /// Epsilon of the grace rules between an end tick and an onset tick.
    fn near(&self, exact: bool, a: u64, b: u64) -> bool {
        if exact {
            a.abs_diff(b) <= u64::from(self.p.grace_eps_ticks)
        } else {
            self.ms(a, b) <= u64::from(self.p.grace_eps_ms)
        }
    }

    /// A grace's length (module comment).
    fn grace_len(&self, exact: bool, on: u64, off: u64) -> bool {
        let len = off.saturating_sub(on);
        let by_quarter = u128::from(len) * u128::from(MICRO)
            <= u128::from(self.ppq()) * u128::from(self.p.grace_max_quarter_micro);
        let by_ms = self.ms(on, off) <= u64::from(self.p.grace_max_ms);
        if exact {
            by_quarter || by_ms
        } else {
            by_quarter && by_ms && self.played_fast(on, off)
        }
    }
}

/// S7.
pub(crate) fn run(
    source: &Source,
    parts: &[SourcePart],
    situation: &Situation,
    timing: &Timing,
    note_map: &[NoteFate],
    profiles: &Profiles,
) -> OrnamentOut {
    let c = &source.conductor;
    let p = &profiles.params;
    let ctx = Ctx {
        c,
        clock: Clock::new(c),
        axis: &timing.axis,
        p,
    };
    let notes = &source.notes;
    let n = notes.len();
    let mut out = OrnamentOut::default();
    let place = part_places(parts);
    let grid_of = grids(source, parts, situation, p);
    let exact_parts: BTreeSet<u16> = grid_of.keys().copied().collect();
    let mut w = Work {
        on: notes.iter().map(|x| x.on).collect(),
        off: notes.iter().map(|x| x.off).collect(),
        taken: vec![false; n],
        absorbed: vec![None; n],
        ornament: vec![None; n],
        grace_of: vec![None; n],
        recognised: Vec::new(),
    };
    // the notes that take part: pending, of a part; zero-length pitched notes are dropped
    let mut streams: BTreeMap<SourceKey, Vec<usize>> = BTreeMap::new();
    for (i, x) in notes.iter().enumerate() {
        let pending = note_map.get(i).is_none_or(|f| *f == NoteFate::Pending);
        let Some(&(_, _, perc)) = place.get(&x.source()) else {
            continue;
        };
        if !pending {
            continue;
        }
        if x.off <= x.on && !perc {
            out.fates
                .push((x.id, NoteFate::Dropped(DropReason::ZeroLength)));
            continue;
        }
        streams.entry(x.source()).or_default().push(i);
    }
    for (key, idx) in &mut streams {
        idx.sort_by_key(|&i| (notes[i].on, notes[i].key, notes[i].id));
        let (part, _, perc) = place[key];
        let s = Stream {
            idx: idx.clone(),
            exact: exact_parts.contains(&part),
            grid: grid_of.get(&part),
            notes,
        };
        leading_graces(&ctx, &s, &mut w);
        if !perc {
            trills(&ctx, &s, &mut w);
        }
        tremolos(&ctx, &s, &mut w);
        if !perc {
            figures(&ctx, &s, &mut w);
            graces_before(&ctx, &s, &mut w);
            if s.exact {
                graces_on(&ctx, &s, &mut w);
            }
            arpeggios(&ctx, &s, &mut w);
        }
    }
    // the notes for S8
    let mut order: Vec<usize> = streams
        .values()
        .flatten()
        .copied()
        .filter(|&i| w.absorbed[i].is_none())
        .collect();
    order.sort_by_key(|&i| {
        let (part, staff, _) = place[&notes[i].source()];
        (part, staff, w.on[i], notes[i].key, notes[i].id)
    });
    let mut absorbed_into: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for (i, a) in w.absorbed.iter().enumerate() {
        if let Some((by, kind)) = a {
            absorbed_into.entry(*by).or_default().push(notes[i].id);
            out.fates.push((
                notes[i].id,
                NoteFate::Absorbed {
                    by: *by,
                    kind: *kind,
                },
            ));
        }
    }
    let mut pre_of: Vec<Option<usize>> = vec![None; n];
    for &i in &order {
        let x = &notes[i];
        let (part, staff, perc) = place[&x.source()];
        let exact = exact_parts.contains(&part);
        let mut src = vec![x.id];
        src.extend(absorbed_into.get(&x.id).into_iter().flatten().copied());
        let off_tick = w.off[i].max(w.on[i]);
        pre_of[i] = Some(out.notes.len());
        out.notes.push(Pre {
            part,
            staff,
            source: x.source(),
            src,
            key: x.key,
            on_tick: w.on[i],
            off_tick,
            on: ctx.pos(exact, w.on[i]),
            off: ctx.pos(exact, off_tick),
            exact,
            percussion: perc,
            grace_of: None,
            ornament: w.ornament[i],
        });
    }
    for &i in &order {
        if let (Some(g), Some(m)) = (pre_of[i], w.grace_of[i].and_then(|m| pre_of[m])) {
            out.notes[g].grace_of = Some(m);
        }
    }
    out.fates.sort_by_key(|f| f.0);
    out.recognised = w.recognised;
    out.recognised
        .sort_by_key(|r| (r.tick, r.notes.first().copied()));
    let mut counts: BTreeMap<&'static str, i64> = BTreeMap::new();
    for r in &out.recognised {
        *counts.entry(r.kind.token()).or_default() += 1;
    }
    if !counts.is_empty() {
        out.decisions.push(Decision {
            stage: Stage::Ornaments,
            what: "ornaments".into(),
            candidates: counts
                .into_iter()
                .map(|(k, v)| Candidate {
                    label: k.into(),
                    score: v * MICRO as i64,
                })
                .collect(),
            chosen: 0,
        });
    }
    out
}

// ---------------------------------------------------------------------------------------
// The detectors. Each walks one stream in onset order and marks the notes it uses `taken`.

/// Positions (into the stream) of its untaken notes after position `k`, at most
/// [`LOOKAHEAD`].
fn following(s: &Stream, w: &Work, k: usize) -> Vec<usize> {
    s.idx[k + 1..]
        .iter()
        .enumerate()
        .filter(|(_, &i)| !w.taken[i])
        .map(|(j, _)| k + 1 + j)
        .take(LOOKAHEAD)
        .collect()
}

/// In an exact stream, the pattern starts on the grid (where its written note starts) and some
/// onset of `run[1..]` is off it; always true otherwise.
fn off_grid_inside(s: &Stream, w: &Work, run: &[usize]) -> bool {
    match s.grid {
        Some(g) if s.exact => {
            g.on_grid(w.on[run[0]]) && run.iter().skip(1).any(|&i| !g.on_grid(w.on[i]))
        }
        _ => !s.exact,
    }
}

fn on_grid(s: &Stream, tick: u64) -> bool {
    s.grid.is_none_or(|g| g.on_grid(tick))
}

/// Collapses `run` (source note indices) into `run[carrier]`, which then sounds from the
/// run's first onset to its last end with the sign.
fn collapse(w: &mut Work, s: &Stream, run: &[usize], carrier: usize, sign: Ornament) {
    let main = run[carrier];
    let first_on = run.iter().map(|&i| w.on[i]).min().unwrap_or(w.on[main]);
    let last_off = run.iter().map(|&i| w.off[i]).max().unwrap_or(w.off[main]);
    w.on[main] = first_on;
    w.off[main] = last_off.max(first_on);
    w.ornament[main] = Some(sign);
    for &i in run {
        w.taken[i] = true;
        if i != main {
            w.absorbed[i] = Some((s.notes[main].id, sign));
        }
    }
    let mut ids = vec![s.notes[main].id];
    ids.extend(run.iter().filter(|&&i| i != main).map(|&i| s.notes[i].id));
    w.recognised.push(Recognised {
        kind: Kind::Sign(sign),
        tick: first_on,
        notes: ids,
    });
}

/// Notes before the origin (S1) are graces of the first note at the origin.
fn leading_graces(ctx: &Ctx, s: &Stream, w: &mut Work) {
    let origin = ctx.c.origin;
    if origin == 0 {
        return;
    }
    let Some(&main) = s.idx.iter().find(|&&i| !w.taken[i] && w.on[i] == origin) else {
        return;
    };
    for &i in &s.idx {
        if w.taken[i] || w.on[i] >= origin {
            continue;
        }
        w.taken[i] = true;
        w.grace_of[i] = Some(main);
        w.recognised.push(Recognised {
            kind: Kind::Grace,
            tick: origin,
            notes: vec![s.notes[i].id, s.notes[main].id],
        });
    }
}

/// The number of strokes of a tremolo whose step is `step` whole notes: the beam count of the
/// nearest value (an eighth 1, a sixteenth 2, a 32nd 3, at most 4).
pub(crate) fn strokes(step: Q) -> u8 {
    if step <= Q::ZERO {
        return 4;
    }
    (1u8..=4)
        .min_by_key(|&k| {
            // |log2(step * 2^(k + 2))|, compared through max(v, 1 / v)
            let v = step * Q::int(1i128 << (k + 2));
            let r = if v >= Q::ONE { v } else { Q::ONE / v };
            (r, k)
        })
        .unwrap_or(2)
}

fn tremolos(ctx: &Ctx, s: &Stream, w: &mut Work) {
    let mut by_key: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
    for &i in &s.idx {
        if !w.taken[i] {
            by_key.entry(s.notes[i].key).or_default().push(i);
        }
    }
    // onsets of the stream a tone or less away from each key: a note there between two
    // strokes makes them a figure, not a tremolo
    let between = |w: &Work, key: u8, a: u64, b: u64| -> bool {
        s.idx.iter().any(|&i| {
            let k = s.notes[i].key;
            k != key && k.abs_diff(key) <= 2 && w.on[i] > a && w.on[i] < b
        })
    };
    for seq in by_key.values() {
        let mut a = 0;
        while a + 1 < seq.len() {
            let step0 = w.on[seq[a + 1]].saturating_sub(w.on[seq[a]]);
            let mut b = a + 1;
            while b < seq.len() {
                let (x, y) = (seq[b - 1], seq[b]);
                let step = w.on[y].saturating_sub(w.on[x]);
                let eq =
                    step.abs_diff(step0) <= TREMOLO_EQ_TICKS.max(step0 * TREMOLO_EQ_MICRO / MICRO);
                let ends = w.off[x] <= w.on[y] + u64::from(ctx.p.grace_eps_ticks);
                if step == 0
                    || !eq
                    || !ends
                    || !ctx.fast(s.exact, w.on[x], w.on[y])
                    || between(w, s.notes[x].key, w.on[x], w.on[y])
                {
                    break;
                }
                b += 1;
            }
            let run: Vec<usize> = seq[a..b].to_vec();
            if run.len() >= MIN_RUN && off_grid_inside(s, w, &run) {
                let step = ctx.pos(s.exact, w.on[run[1]]) - ctx.pos(s.exact, w.on[run[0]]);
                let sign = Ornament::Tremolo {
                    strokes: strokes(step),
                };
                collapse(w, s, &run, 0, sign);
                a = b;
            } else {
                a += 1;
            }
        }
    }
}

fn trills(ctx: &Ctx, s: &Stream, w: &mut Work) {
    for k in 0..s.idx.len() {
        let first = s.idx[k];
        if w.taken[first] {
            continue;
        }
        let x = s.notes[first].key;
        // the partner: the next note of the key or a semitone or tone away
        let next = following(s, w, k);
        let Some(&pk) = next.iter().find(|&&j| {
            let i = s.idx[j];
            let kj = s.notes[i].key;
            w.on[i] > w.on[first] && (kj == x || matches!(kj.abs_diff(x), 1 | 2))
        }) else {
            continue;
        };
        let partner = s.idx[pk];
        let y = s.notes[partner].key;
        if y == x {
            continue;
        }
        let step0 = w.on[partner] - w.on[first];
        let mut run = vec![first, partner];
        let mut want = x;
        for &j in next.iter().filter(|&&j| j > pk) {
            let i = s.idx[j];
            let ki = s.notes[i].key;
            if ki != x && ki != y {
                continue;
            }
            let prev = run[run.len() - 1];
            let step = w.on[i].saturating_sub(w.on[prev]);
            if ki != want
                || step == 0
                || step.abs_diff(step0) > step0 * TRILL_EQ_MICRO / MICRO
                || !ctx.fast(s.exact, w.on[prev], w.on[i])
            {
                break;
            }
            run.push(i);
            want = if want == x { y } else { x };
        }
        let fast = ctx.fast(s.exact, w.on[first], w.on[partner]);
        let slack = u64::from(ctx.p.grace_eps_ticks) + 1;
        let ends = !s.exact || run.windows(2).all(|q| w.off[q[0]] <= w.on[q[1]] + slack);
        if run.len() >= MIN_RUN && fast && ends && off_grid_inside(s, w, &run) {
            collapse(w, s, &run, 0, Ornament::Trill);
        }
    }
}

/// Mordent, prall and turn: main-lower-main, main-upper-main, upper-main-lower-main.
fn figures(ctx: &Ctx, s: &Stream, w: &mut Work) {
    for k in 0..s.idx.len() {
        let a = s.idx[k];
        if w.taken[a] {
            continue;
        }
        let ka = s.notes[a].key;
        // the next onsets within a major third of the first key (other voices lie further)
        let near: Vec<usize> = following(s, w, k)
            .into_iter()
            .map(|j| s.idx[j])
            .filter(|&i| w.on[i] > w.on[a] && s.notes[i].key.abs_diff(ka) <= 4)
            .take(3)
            .collect();
        let chain_ok = |run: &[usize]| -> bool {
            run.windows(2).all(|q| {
                w.on[q[1]] > w.on[q[0]]
                    && ctx.fast(s.exact, w.on[q[0]], w.on[q[1]])
                    && (!s.exact || ctx.near(true, w.off[q[0]], w.on[q[1]]))
            })
        };
        let longer = |run: &[usize]| -> bool {
            let main = run[run.len() - 1];
            let fig = run[..run.len() - 1]
                .iter()
                .map(|&i| w.off[i].saturating_sub(w.on[i]))
                .max()
                .unwrap_or(0);
            w.off[main].saturating_sub(w.on[main]) >= MAIN_FACTOR * fig.max(1)
        };
        if near.len() >= 2 {
            let (b, c) = (near[0], near[1]);
            let (kb, kc) = (s.notes[b].key, s.notes[c].key);
            let run = [a, b, c];
            if kc == ka
                && matches!(kb.abs_diff(ka), 1 | 2)
                && chain_ok(&run)
                && longer(&run)
                && off_grid_inside(s, w, &run)
            {
                let sign = if kb < ka {
                    Ornament::Mordent
                } else {
                    Ornament::Prall
                };
                collapse(w, s, &run, 0, sign);
                continue;
            }
        }
        if near.len() >= 3 {
            let (b, c, d) = (near[0], near[1], near[2]);
            let (kb, kc, kd) = (s.notes[b].key, s.notes[c].key, s.notes[d].key);
            let run = [a, b, c, d];
            if kd == kb
                && ka > kb
                && matches!(ka - kb, 1 | 2)
                && kc < kb
                && matches!(kb - kc, 1 | 2)
                && chain_ok(&run)
                && longer(&run)
                && off_grid_inside(s, w, &run)
            {
                // written on the main note (the second), from the figure's onset
                collapse(w, s, &run, 1, Ornament::Turn);
            }
        }
    }
}

/// The onset of the last untaken note (or ornament carrier) before stream position `k`.
fn previous_onset(s: &Stream, w: &Work, k: usize, before: u64) -> Option<u64> {
    s.idx[..k]
        .iter()
        .rev()
        .copied()
        .filter(|&i| w.absorbed[i].is_none() && w.grace_of[i].is_none())
        .map(|i| w.on[i])
        .find(|&t| t < before)
}

fn grace_marks(w: &mut Work, s: &Stream, chain: &[usize], main: usize) {
    for &g in chain {
        w.taken[g] = true;
        w.grace_of[g] = Some(main);
        w.recognised.push(Recognised {
            kind: Kind::Grace,
            tick: w.on[main],
            notes: vec![s.notes[g].id, s.notes[main].id],
        });
    }
}

/// Graces before the beat (LilyPond): short notes ending just before the main onset.
fn graces_before(ctx: &Ctx, s: &Stream, w: &mut Work) {
    for k in 0..s.idx.len() {
        let g1 = s.idx[k];
        if w.taken[g1] || !ctx.grace_len(s.exact, w.on[g1], w.off[g1]) {
            continue;
        }
        if s.exact && on_grid(s, w.on[g1]) {
            continue;
        }
        let mut chain = vec![g1];
        let mut main = None;
        for &j in &following(s, w, k) {
            let i = s.idx[j];
            let last = chain[chain.len() - 1];
            if w.on[i] <= w.on[last] || !ctx.near(s.exact, w.off[last], w.on[i]) {
                break;
            }
            let short = ctx.grace_len(s.exact, w.on[i], w.off[i]);
            let more = if s.exact { !on_grid(s, w.on[i]) } else { short };
            if short && more && chain.len() < MAX_GRACES {
                chain.push(i);
                continue;
            }
            main = Some(i);
            break;
        }
        let Some(m) = main else { continue };
        if s.exact && !on_grid(s, w.on[m]) {
            continue;
        }
        let span = w.on[m].saturating_sub(w.on[g1]);
        let glen = chain
            .iter()
            .map(|&i| w.off[i].saturating_sub(w.on[i]))
            .max()
            .unwrap_or(0);
        if w.off[m].saturating_sub(w.on[m]) < MAIN_FACTOR * glen.max(1) {
            continue;
        }
        if let Some(po) = previous_onset(s, w, k, w.on[g1]) {
            // exact streams: a quarter more than the span (a tuplet run is evenly spaced)
            let need = if s.exact {
                span + span / 4 + 1
            } else {
                2 * span
            };
            if w.on[g1] - po < need {
                continue;
            }
        }
        // the notes ending at the first grace get their stolen time back
        let main_on = w.on[m];
        for &i in &s.idx[..k] {
            if w.on[i] < w.on[g1] && ctx.near(s.exact, w.off[i], w.on[g1]) {
                w.off[i] = main_on;
            }
        }
        grace_marks(w, s, &chain, m);
    }
}

/// Graces on the beat (MuseScore, Ariolos playback), exact streams only: short notes from an
/// onset on the grid; the main note, displaced by their length off the grid, moves back.
fn graces_on(ctx: &Ctx, s: &Stream, w: &mut Work) {
    for k in 0..s.idx.len() {
        let g1 = s.idx[k];
        if w.taken[g1] || !on_grid(s, w.on[g1]) || !ctx.grace_len(true, w.on[g1], w.off[g1]) {
            continue;
        }
        let mut chain = vec![g1];
        let mut main = None;
        for &j in &following(s, w, k) {
            let i = s.idx[j];
            let last = chain[chain.len() - 1];
            if w.on[i] <= w.on[last] {
                continue;
            }
            if !ctx.near(true, w.off[last], w.on[i]) || on_grid(s, w.on[i]) {
                break;
            }
            let glen = w.off[last].saturating_sub(w.on[last]);
            if w.off[i].saturating_sub(w.on[i]) >= MAIN_FACTOR * glen.max(1) {
                main = Some(i);
                break;
            }
            if ctx.grace_len(true, w.on[i], w.off[i]) && chain.len() < MAX_GRACES {
                chain.push(i);
                continue;
            }
            break;
        }
        let Some(m) = main else { continue };
        w.on[m] = w.on[g1];
        grace_marks(w, s, &chain, m);
    }
}

fn arpeggios(ctx: &Ctx, s: &Stream, w: &mut Work) {
    let half_beat = ctx.ppq() / 2;
    for k in 0..s.idx.len() {
        let m1 = s.idx[k];
        if w.taken[m1] {
            continue;
        }
        let mut run = vec![m1];
        let mut dir: i32 = 0;
        for &j in &following(s, w, k) {
            let i = s.idx[j];
            let last = run[run.len() - 1];
            if w.on[i] <= w.on[last] || run.len() >= ARP_MAX {
                break;
            }
            let gap = ctx.ms(w.on[last], w.on[i]);
            let d = i32::from(s.notes[i].key) - i32::from(s.notes[last].key);
            let span_ok = if s.exact {
                w.on[i] - w.on[m1] <= half_beat
            } else {
                (ctx.pos(false, w.on[i]) - ctx.pos(false, w.on[m1])) * Q::int(8) <= Q::ONE
            };
            if !(ARP_MIN_MS..=ARP_MAX_MS).contains(&gap)
                || d == 0
                || (dir != 0 && d.signum() != dir)
                || !span_ok
            {
                break;
            }
            dir = d.signum();
            run.push(i);
        }
        if run.len() < if s.exact { 2 } else { 3 } {
            continue;
        }
        let last_on = w.on[run[run.len() - 1]];
        let together = if s.exact {
            let e0 = w.off[m1];
            run.iter()
                .all(|&i| w.off[i].abs_diff(e0) <= u64::from(ctx.p.grace_eps_ticks))
        } else {
            let gaps: Vec<u64> = run
                .windows(2)
                .map(|q| ctx.ms(w.on[q[0]], w.on[q[1]]))
                .collect();
            let lo = gaps.iter().copied().min().unwrap_or(0);
            let hi = gaps.iter().copied().max().unwrap_or(0);
            hi <= 2 * lo + 5
                && run.iter().all(|&i| {
                    w.off[i] > last_on && ctx.ms(last_on, w.off[i]) > u64::from(ctx.p.grace_eps_ms)
                })
        };
        if !together || !off_grid_inside(s, w, &run) {
            continue;
        }
        let start = w.on[m1];
        for &i in &run {
            w.on[i] = start;
            w.taken[i] = true;
            w.ornament[i] = Some(Ornament::Arpeggio);
        }
        w.recognised.push(Recognised {
            kind: Kind::Sign(Ornament::Arpeggio),
            tick: start,
            notes: run.iter().map(|&i| s.notes[i].id).collect(),
        });
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::grid::testkit::{part, source, source_with_tempo, N};
    use super::super::model::{Bar, Meter, SituationStats};
    use super::super::profiles::PROFILES;
    use super::*;

    pub(crate) fn sit(file: FileSituation) -> Situation {
        Situation {
            file,
            exact_parts: Vec::new(),
            stats: SituationStats::default(),
        }
    }

    /// `bars` bars of 4/4 on the tick axis.
    pub(crate) fn timing44(bars: i128) -> Timing {
        Timing {
            axis: Axis::Ticks,
            bars: (0..bars)
                .map(|i| Bar {
                    start: Q::int(i),
                    len: Q::ONE,
                    time: Meter { num: 4, den: 4 },
                    pickup: false,
                })
                .collect(),
            ..Timing::default()
        }
    }

    /// Quarter notes on track 1 (part P2) for `quarters` quarters: the grid of a test file.
    pub(crate) fn bed(ppq: u64, quarters: u64) -> Vec<N> {
        (0..quarters)
            .map(|q| N {
                track: 1,
                ..N::new(q * ppq, (q + 1) * ppq, 48)
            })
            .collect()
    }

    pub(crate) fn parts2() -> Vec<SourcePart> {
        vec![part("P1", &[(0, 0)], None), part("P2", &[(1, 0)], None)]
    }

    pub(crate) fn run_on(src: &Source, file: FileSituation) -> OrnamentOut {
        let map = vec![NoteFate::Pending; src.notes.len()];
        run(src, &parts2(), &sit(file), &timing44(80), &map, &PROFILES)
    }

    /// The P1 notes S7 hands on: (on tick, off tick, key, grace main key, ornament).
    type Row = (u64, u64, u8, Option<u8>, Option<Ornament>);

    fn p1(out: &OrnamentOut) -> Vec<Row> {
        out.notes
            .iter()
            .filter(|x| x.part == 0)
            .map(|x| {
                let main = x.grace_of.map(|m| out.notes[m].key);
                (x.on_tick, x.off_tick, x.key, main, x.ornament)
            })
            .collect()
    }

    /// A test file's notes plus a bed long enough that a few off-grid onsets stay below the
    /// one per cent S3 allows.
    fn with_bed(ppq: u64, mut notes: Vec<N>) -> Vec<N> {
        notes.extend(bed(ppq, 240));
        notes
    }

    #[test]
    fn a_grace_before_the_beat_gives_the_previous_note_its_time_back() {
        // LilyPond at 384: d'4 cut short at the grace, the grace ends a tick before f'4
        let src = source(
            384,
            with_bed(
                384,
                vec![
                    N::new(0, 340, 62),
                    N::new(340, 383, 64),
                    N::new(384, 768, 65),
                ],
            ),
        );
        let out = run_on(&src, FileSituation::Grid);
        assert_eq!(
            p1(&out),
            vec![
                (0, 384, 62, None, None),
                (340, 383, 64, Some(65), None),
                (384, 768, 65, None, None),
            ]
        );
        assert_eq!(out.recognised.len(), 1);
        assert_eq!(out.recognised[0].kind, Kind::Grace);
        assert!(out.fates.is_empty(), "graces are written, not absorbed");
    }

    #[test]
    fn two_graces_before_the_beat_are_one_group() {
        // a'2 then \grace { g'16 a'16 } before g'1 (LilyPond: 21 ticks each)
        let src = source(
            384,
            with_bed(
                384,
                vec![
                    N::new(0, 724, 69),
                    N::new(724, 745, 67),
                    N::new(746, 767, 69),
                    N::new(768, 2304, 67),
                ],
            ),
        );
        let out = run_on(&src, FileSituation::Grid);
        let v = p1(&out);
        assert_eq!(v[0], (0, 768, 69, None, None));
        assert_eq!(v[1].3, Some(67));
        assert_eq!(v[2].3, Some(67));
        assert_eq!(v[3], (768, 2304, 67, None, None));
    }

    #[test]
    fn a_grace_on_the_beat_moves_its_main_note_back() {
        // ariolos-midi at 60 per minute: the grace plays on the beat, the main note after it
        let src = source_with_tempo(
            960,
            60,
            with_bed(
                960,
                vec![
                    N::new(0, 960, 60),
                    N::new(960, 1075, 62),
                    N::new(1075, 1920, 64),
                ],
            ),
        );
        let out = run_on(&src, FileSituation::Grid);
        assert_eq!(
            p1(&out),
            vec![
                (0, 960, 60, None, None),
                (960, 1075, 62, Some(64), None),
                (960, 1920, 64, None, None),
            ]
        );
    }

    #[test]
    fn notes_before_the_origin_are_graces_of_the_first_note() {
        let mut src = source(
            384,
            vec![
                N::new(0, 43, 60),
                N::new(43, 427, 62),
                N::new(427, 811, 64),
                N {
                    track: 1,
                    ..N::new(43, 811, 48)
                },
            ],
        );
        src.conductor.origin = 43;
        let out = run_on(&src, FileSituation::Grid);
        let v = p1(&out);
        assert_eq!(v[0], (0, 43, 60, Some(62), None));
        assert_eq!(v[1].0, 43);
        let main = &out.notes[out.notes[0].grace_of.unwrap()];
        assert_eq!(main.on, Q::ZERO);
    }

    #[test]
    fn played_out_tremolo_strokes_off_the_grid_become_one_note() {
        // MuseScore at 480: 32nd strokes 59 or 61 ticks apart
        let strokes: Vec<N> = (0..8u64)
            .map(|k| {
                let on = 1920 + k * 60 - (k % 2);
                N::new(on, on + 59, 67)
            })
            .collect();
        let src = source(480, with_bed(480, strokes));
        let out = run_on(&src, FileSituation::Grid);
        let v = p1(&out);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].0, 1920);
        assert_eq!(v[0].4, Some(Ornament::Tremolo { strokes: 3 }));
        assert_eq!(out.fates.len(), 7);
        assert!(out.fates.iter().all(|f| matches!(
            f.1,
            NoteFate::Absorbed {
                kind: Ornament::Tremolo { .. },
                ..
            }
        )));
    }

    #[test]
    fn exact_grid_repeats_stay_notes() {
        // ariolos-midi's stem tremolo, 32nds on the grid; written 16ths alike
        let mut notes: Vec<N> = (0..8u64)
            .map(|k| N::new(1920 + k * 120, 2040 + k * 120, 67))
            .collect();
        notes.extend((0..8u64).map(|k| N::new(3840 + k * 240, 4080 + k * 240, 67)));
        let src = source(960, with_bed(960, notes));
        let out = run_on(&src, FileSituation::Grid);
        assert_eq!(p1(&out).len(), 16);
        assert!(out.recognised.is_empty());
    }

    #[test]
    fn an_alternation_off_the_grid_is_a_trill() {
        // ariolos-midi: 19 equal pieces over a half note at 960
        let mut notes: Vec<N> = (0..19u64)
            .map(|k| {
                let on = 3840 + k * 1920 / 19;
                let off = 3840 + (k + 1) * 1920 / 19;
                N::new(on, off, if k % 2 == 0 { 69 } else { 71 })
            })
            .collect();
        notes.push(N::new(5760, 7680, 67));
        let src = source(960, with_bed(960, notes));
        let out = run_on(&src, FileSituation::Grid);
        let v = p1(&out);
        assert_eq!(v[0], (3840, 5760, 69, None, Some(Ornament::Trill)));
        assert_eq!(v[1], (5760, 7680, 67, None, None));
        assert_eq!(out.fates.len(), 18);
    }

    #[test]
    fn an_alternation_on_the_grid_stays_notes() {
        let notes: Vec<N> = (0..16u64)
            .map(|k| N::new(k * 120, (k + 1) * 120, if k % 2 == 0 { 69 } else { 71 }))
            .collect();
        let src = source(960, with_bed(960, notes));
        let out = run_on(&src, FileSituation::Grid);
        assert_eq!(p1(&out).len(), 16);
        assert!(out.recognised.is_empty());
    }

    #[test]
    fn mordent_prall_and_turn_figures() {
        // ariolos-midi at 72 per minute: figure notes 98 ticks long at 960
        let src = source_with_tempo(
            960,
            72,
            with_bed(
                960,
                vec![
                    // mordent on b'4
                    N::new(0, 98, 71),
                    N::new(98, 196, 69),
                    N::new(196, 960, 71),
                    // prall on a'4
                    N::new(960, 1058, 69),
                    N::new(1058, 1156, 71),
                    N::new(1156, 1920, 69),
                    // turn on c''2: d'' c'' b' c''
                    N::new(1920, 2018, 74),
                    N::new(2018, 2116, 72),
                    N::new(2116, 2214, 71),
                    N::new(2214, 3840, 72),
                ],
            ),
        );
        let out = run_on(&src, FileSituation::Grid);
        assert_eq!(
            p1(&out),
            vec![
                (0, 960, 71, None, Some(Ornament::Mordent)),
                (960, 1920, 69, None, Some(Ornament::Prall)),
                (1920, 3840, 72, None, Some(Ornament::Turn)),
            ]
        );
        assert_eq!(out.fates.len(), 2 + 2 + 3);
        // the turn's sign sits on its main note (the second of the figure)
        let turn = out
            .recognised
            .iter()
            .find(|r| r.kind == Kind::Sign(Ornament::Turn))
            .unwrap();
        assert_eq!(src.notes[turn.notes[0] as usize].key, 72);
    }

    #[test]
    fn a_rolled_chord_is_an_arpeggio() {
        // ariolos-midi at 60 per minute: 30 ms between members, all ending together
        let src = source_with_tempo(
            960,
            60,
            with_bed(
                960,
                vec![
                    N::new(0, 1920, 48),
                    N::new(29, 1920, 52),
                    N::new(58, 1920, 55),
                    N::new(86, 1920, 60),
                ],
            ),
        );
        let out = run_on(&src, FileSituation::Grid);
        let v = p1(&out);
        assert_eq!(v.len(), 4);
        assert!(v
            .iter()
            .all(|x| x.0 == 0 && x.4 == Some(Ornament::Arpeggio)));
        assert!(out.fates.is_empty());
    }

    #[test]
    fn a_struck_chord_is_no_arpeggio() {
        let src = source_with_tempo(
            960,
            60,
            with_bed(
                960,
                vec![
                    N::new(0, 1920, 48),
                    N::new(0, 1920, 52),
                    N::new(0, 1920, 55),
                ],
            ),
        );
        let out = run_on(&src, FileSituation::Grid);
        assert!(out.recognised.is_empty());
        assert!(p1(&out).iter().all(|x| x.4.is_none()));
    }

    #[test]
    fn a_two_note_sixteenth_figure_stays_notes() {
        // dotted eighth and sixteenth, dotted sixteenth and 32nd before a beat, three times in
        // a piece of quarters (written values the piece uses, not graces)
        let mut notes = Vec::new();
        for r in 0..3u64 {
            let t = r * 1536;
            notes.extend([
                N::new(t, t + 288, 60),
                N::new(t + 288, t + 384, 62),
                N::new(t + 384, t + 768, 64),
                N::new(t + 768, t + 1104, 65),
                N::new(t + 1104, t + 1152, 67),
                N::new(t + 1152, t + 1536, 69),
            ]);
        }
        let src = source(384, with_bed(384, notes));
        let out = run_on(&src, FileSituation::Grid);
        assert_eq!(p1(&out).len(), 18);
        assert!(out.recognised.is_empty());
    }

    #[test]
    fn a_played_run_of_sixteenths_stays_notes() {
        // 150 per minute against a click, 16ths with 10 ms of jitter: slower than any ornament
        let ppq = 480u64;
        let mut notes = Vec::new();
        let jit = [3i64, -4, 7, -2, 0, 5, -6, 2];
        for k in 0..64u64 {
            let ideal = k * ppq / 4;
            // 10 ms at 150 per minute is 8 ticks at 480
            let on = (ideal as i64 + jit[(k % 8) as usize]).max(0) as u64;
            notes.push(N::new(on, on + 110, 60 + (k % 5) as u8 * 2));
        }
        let src = source_with_tempo(480, 150, notes);
        let out = run_on(&src, FileSituation::Click);
        assert_eq!(p1(&out).len(), 64);
        assert!(out.recognised.is_empty());
    }

    #[test]
    fn a_fast_played_trill_is_recognised_in_a_click_file() {
        // 120 per minute, 40 ms steps (below three quarters of a 32nd, 47 ms)
        let ppq = 480u64;
        let mut notes = vec![N::new(0, 480, 64)];
        for k in 0..12u64 {
            let on = 480 + k * 38 + (k % 3);
            notes.push(N::new(on, on + 36, if k % 2 == 0 { 67 } else { 69 }));
        }
        notes.push(N::new(960, 1440, 65));
        let src = source_with_tempo(ppq as u32, 120, notes);
        let out = run_on(&src, FileSituation::Click);
        let v = p1(&out);
        assert_eq!(v.len(), 3);
        assert_eq!(v[1].4, Some(Ornament::Trill));
        assert_eq!(v[1].2, 67);
    }

    #[test]
    fn zero_length_pitched_notes_are_dropped() {
        let src = source(
            384,
            with_bed(384, vec![N::new(0, 0, 60), N::new(0, 384, 62)]),
        );
        let out = run_on(&src, FileSituation::Grid);
        assert_eq!(
            out.fates,
            vec![(0, NoteFate::Dropped(DropReason::ZeroLength))]
        );
        assert_eq!(p1(&out).len(), 1);
    }

    #[test]
    fn notes_already_decided_do_not_take_part() {
        let src = source(384, with_bed(384, vec![N::new(0, 384, 60)]));
        let mut map = vec![NoteFate::Pending; src.notes.len()];
        map[0] = NoteFate::Dropped(DropReason::ChordPlayback);
        let out = run(
            &src,
            &parts2(),
            &sit(FileSituation::Grid),
            &timing44(16),
            &map,
            &PROFILES,
        );
        assert!(p1(&out).is_empty());
    }

    #[test]
    fn strokes_follow_the_step() {
        assert_eq!(strokes(Q::new(1, 8)), 1);
        assert_eq!(strokes(Q::new(1, 16)), 2);
        assert_eq!(strokes(Q::new(1, 32)), 3);
        assert_eq!(strokes(Q::new(59, 1920)), 3);
        assert_eq!(strokes(Q::new(1, 64)), 4);
        assert_eq!(strokes(Q::new(1, 256)), 4);
    }
}
