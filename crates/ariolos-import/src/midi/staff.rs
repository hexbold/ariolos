//! S9, staff split and clefs.
//!
//! Input: the quantized [`QNote`]s, the parts of S2 with their staff sources, the instrument
//! chosen for each part (the user's choice, else [`SourcePart::suggested`]) and the bars of S5.
//! Output: [`QNote::staff`] on every note, the parts split into two staves
//! ([`StaffOut::split`], reported as `staves_split`) and the clefs of every staff
//! ([`StaffOut::clefs`]).
//!
//! - **Staves from the file.** A part S2 built from several staff sources keeps them: a note's
//!   staff is the staff source its source note belongs to.
//! - **Hand split.** A part with one staff source is split into a right-hand staff 1 and a
//!   left-hand staff 2 when its instrument is a keyboard, organ, harp, celesta or mallet
//!   instrument (General MIDI 0-8, 11, 12, 16-23, 46), its notes need both clefs (at least
//!   [`Params::split_share_micro`] of them below middle C and as many at or above it) and the
//!   two hands play together (at least [`TWO_HAND_SHARE_MICRO`] of its onsets find notes
//!   sounding on both sides of middle C; one-staff keyboard parts mostly play one line across
//!   middle C). A Viterbi pass over the onset slices chooses a split key per
//!   slice from C3 to C5 (25 states); notes at or above it go to the right hand. Costs
//!   ([`SplitCosts`], fitted): a hand's span above an octave and above a major tenth, more
//!   than five notes in a hand, each note's distance from its hand's running centre (the mean
//!   of the hand's notes in the neighbouring slices), a new note in a hand that still holds an
//!   earlier one, the split's distance from middle C and its jumps. The centres and the held
//!   notes come from the previous pass; the first pass starts from the split at middle C. A
//!   note keeps the hand of its onset. Middle C is the fallback: a part with more than
//!   [`MAX_SPLIT_SLICES`] slices is split there.
//! - **Clefs.** Per staff, a clef from the instrument's clef set ([`staffing`]): keyboard
//!   staves treble and bass; viola alto and treble; cello and bassoon bass, tenor and treble;
//!   trombone bass and tenor; voices treble, bass or `treble_8`; melodic treble instruments
//!   treble; guitars and the tenor and baritone saxophones `treble_8`, the contrabass and the
//!   bass guitars `bass_8` (the clefs the MusicXML path gives an octave-transposing part);
//!   everything else treble or bass. A dynamic programme over bars chooses segments of at least
//!   [`Params::clef_min_bars`] bars ([`ClefSet::changes`]; else one clef for the staff) by the
//!   ledger lines the notes need, a cost per bar with notes away from the staff's default clef
//!   (higher for an orchestral instrument, [`ClefSet::firm`]) and a penalty per change
//!   ([`ClefCosts`], fitted). A bar without notes costs nothing in any clef.
//!
//! Every decision is integer arithmetic with fixed tie-breaks. Time: the split is
//! O(slices x 625) per pass, the clefs O(bars x clefs x `clef_min_bars`).

use super::model::{
    Bar, Candidate, Decision, Params, QNote, SourceKey, SourcePart, SrcNote, Stage,
};
use crate::catalogue;
use crate::num::Q;

/// A clef the MIDI import writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Clef {
    Treble,
    /// Treble sounding an octave lower (guitar).
    Treble8,
    Bass,
    /// Bass sounding an octave lower (contrabass, bass guitar).
    Bass8,
    Alto,
    Tenor,
    Percussion,
}

impl Clef {
    /// The MusicXML clef: (sign, line, octave change), as the builder's `AttrValue::Clef` takes
    /// it.
    pub fn sign_line_octave(self) -> (&'static str, i64, i64) {
        match self {
            Clef::Treble => ("G", 2, 0),
            Clef::Treble8 => ("G", 2, -1),
            Clef::Bass => ("F", 4, 0),
            Clef::Bass8 => ("F", 4, -1),
            Clef::Alto => ("C", 3, 0),
            Clef::Tenor => ("C", 4, 0),
            Clef::Percussion => ("percussion", 2, 0),
        }
    }

    /// The LilyPond clef name (the tests read clefs by it).
    #[cfg(test)]
    pub fn name(self) -> &'static str {
        match self {
            Clef::Treble => "treble",
            Clef::Treble8 => "treble_8",
            Clef::Bass => "bass",
            Clef::Bass8 => "bass_8",
            Clef::Alto => "alto",
            Clef::Tenor => "tenor",
            Clef::Percussion => "percussion",
        }
    }

    /// Bottom and top line as diatonic numbers (octave x 7 + step, C4 = 28) of the sounding
    /// pitch.
    fn lines(self) -> (i32, i32) {
        match self {
            // E4 .. F5
            Clef::Treble | Clef::Percussion => (30, 38),
            // E3 .. F4
            Clef::Treble8 => (23, 31),
            // G2 .. A3
            Clef::Bass => (18, 26),
            // G1 .. A2
            Clef::Bass8 => (11, 19),
            // F3 .. G4
            Clef::Alto => (24, 32),
            // D3 .. E4
            Clef::Tenor => (22, 30),
        }
    }
}

/// The clefs a staff may use: `clefs[0]` is its default; with `changes` the clef may change
/// between segments, else one clef holds for the whole staff; `firm`: leaving the default
/// needs more evidence ([`ClefCosts::firm_off_default`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClefSet {
    pub clefs: &'static [Clef],
    pub changes: bool,
    pub firm: bool,
}

/// How an instrument is written: whether a one-stream part may be split into two hands, and
/// the clef set of each staff.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Staffing {
    pub keyboard: bool,
    /// Clef sets of staves 1, 2 and 3 (a staff beyond the third uses the third's).
    pub staves: [ClefSet; 3],
}

const fn fixed(clefs: &'static [Clef]) -> ClefSet {
    ClefSet {
        clefs,
        changes: false,
        firm: false,
    }
}

const fn changing(clefs: &'static [Clef]) -> ClefSet {
    ClefSet {
        clefs,
        changes: true,
        firm: false,
    }
}

/// Changing clefs of an orchestral instrument, which keeps its default clef longer than a
/// keyboard staff (in the fitting corpus cellos, bassoons and trombones are in tenor or treble
/// clef for 2 % of their notes).
const fn firm(clefs: &'static [Clef]) -> ClefSet {
    ClefSet {
        clefs,
        changes: true,
        firm: true,
    }
}

const TREBLE: ClefSet = fixed(&[Clef::Treble]);
const PERCUSSION: ClefSet = fixed(&[Clef::Percussion]);

/// A keyboard part: two hands and a pedal staff.
const KEYBOARD: Staffing = Staffing {
    keyboard: true,
    staves: [
        changing(&[Clef::Treble, Clef::Bass]),
        changing(&[Clef::Bass, Clef::Treble]),
        fixed(&[Clef::Bass]),
    ],
};

const fn one(set: ClefSet) -> Staffing {
    Staffing {
        keyboard: false,
        staves: [set, set, set],
    }
}

/// The instrument data of S9, by zero-based General MIDI program. The clef sets follow the
/// fitting corpus: treble instruments never leave the treble clef there, cellos and bassoons
/// rarely leave the bass clef, violas use treble for a quarter of their notes.
fn staffing_of_program(program: u8) -> Staffing {
    match program {
        // pianos, harpsichord, clavinet, celesta; vibraphone, marimba; organs, accordions,
        // harmonica; harp
        0..=8 | 11 | 12 | 16..=23 | 46 => KEYBOARD,
        // guitars; tenor and baritone saxophones
        24..=31 | 66 | 67 => one(fixed(&[Clef::Treble8])),
        // bass guitars, contrabass
        32..=39 | 43 => one(fixed(&[Clef::Bass8])),
        // viola
        41 => one(firm(&[Clef::Alto, Clef::Treble])),
        // cello, bassoon
        42 | 70 => one(firm(&[Clef::Bass, Clef::Tenor, Clef::Treble])),
        // timpani, tuba
        47 | 58 => one(fixed(&[Clef::Bass])),
        // trombone
        57 => one(firm(&[Clef::Bass, Clef::Tenor])),
        // choir and voices: one clef per staff by range (a tenor reads treble_8)
        52..=54 => one(fixed(&[Clef::Treble, Clef::Bass, Clef::Treble8])),
        // melodic treble instruments: mallets and bells, violin, trumpets and horn, soprano
        // and alto saxophones, oboe, english horn, clarinet, flutes and pipes
        9 | 10 | 13..=15 | 40 | 56 | 59 | 60 | 64 | 65 | 68 | 69 | 71..=79 => one(TREBLE),
        // everything else: treble or bass for the whole staff, by range
        _ => one(fixed(&[Clef::Treble, Clef::Bass])),
    }
}

/// The staffing of a part from its instrument (a catalogue name); `drums` and percussion
/// parts get the percussion clef, a name outside the catalogue treble or bass by range.
pub fn staffing(instrument: &str, percussion: bool) -> Staffing {
    if percussion || instrument == catalogue::DRUMS {
        return one(PERCUSSION);
    }
    match catalogue::program_of(instrument) {
        Some(p) => staffing_of_program(p),
        None => one(fixed(&[Clef::Treble, Clef::Bass])),
    }
}

// ---------------------------------------------------------------------------------------
// Hand split

/// Lowest and highest split key (C3, C5) and middle C.
const SPLIT_LOW: u8 = 48;
const SPLIT_HIGH: u8 = 72;
const MIDDLE_C: u8 = 60;
const STATES: usize = (SPLIT_HIGH - SPLIT_LOW + 1) as usize;
/// More slices than this: split at middle C (bounded time).
pub const MAX_SPLIT_SLICES: usize = 200_000;

/// The costs of the hand split, in integer units, fitted on keyboard parts with their staves
/// merged into one stream; `middle` fits at 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SplitCosts {
    /// Per semitone a hand's span exceeds an octave.
    pub span_soft: i64,
    /// Per semitone a hand's span exceeds a major tenth.
    pub span_hard: i64,
    /// Per note beyond five in a hand.
    pub count: i64,
    /// Per semitone a note lies further than `centre_free` semitones from its hand's centre.
    pub centre: i64,
    pub centre_free: i64,
    /// Slices on each side whose notes make a hand's running centre.
    pub centre_window: usize,
    /// Per semitone of the split's distance from middle C, per slice.
    pub middle: i64,
    /// Per semitone the split moves between slices.
    pub jump: i64,
    /// Per new note in a hand that still holds an earlier note (from the previous pass).
    pub busy: i64,
    /// Viterbi passes, each with the centres of the previous one.
    pub passes: usize,
}

impl SplitCosts {
    pub const DEFAULT: SplitCosts = SplitCosts {
        span_soft: 200,
        span_hard: 3_000,
        count: 3_000,
        centre: 100,
        centre_free: 4,
        centre_window: 16,
        middle: 0,
        jump: 10,
        busy: 300,
        passes: 3,
    };
}

/// Centres (semitones x 1000) of a hand without notes: G4 and D3.
const RH_CENTRE: i64 = 67_000;
const LH_CENTRE: i64 = 50_000;

/// An onset slice of a part for the hand split: its onset and its notes (key, end).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandSlice {
    pub on: Q,
    pub notes: Vec<(u8, Q)>,
}

/// The split key of each slice (the onset slices of a part in time order). Notes at or above
/// a slice's split key are the right hand.
pub fn split_keys(slices: &[HandSlice], c: &SplitCosts) -> Vec<u8> {
    if slices.len() > MAX_SPLIT_SLICES || slices.is_empty() {
        return vec![MIDDLE_C; slices.len()];
    }
    let sorted: Vec<Vec<u8>> = slices
        .iter()
        .map(|s| {
            let mut k: Vec<u8> = s.notes.iter().map(|n| n.0).collect();
            k.sort_unstable();
            k.dedup();
            k
        })
        .collect();
    let mut split = vec![MIDDLE_C; sorted.len()];
    for _ in 0..c.passes.max(1) {
        let (rh, lh) = centres(&sorted, &split, c.centre_window);
        let busy = busy_hands(slices, &split);
        split = viterbi(&sorted, &rh, &lh, &busy, c);
    }
    split
}

/// Whether each hand still holds a note of an earlier slice at each slice's onset, under a
/// split: (right, left).
fn busy_hands(slices: &[HandSlice], split: &[u8]) -> Vec<(bool, bool)> {
    let mut until: [Option<Q>; 2] = [None, None];
    let mut out = Vec::with_capacity(slices.len());
    for (i, s) in slices.iter().enumerate() {
        out.push((
            until[0].is_some_and(|u| u > s.on),
            until[1].is_some_and(|u| u > s.on),
        ));
        for &(key, off) in &s.notes {
            let h = usize::from(key < split[i]);
            if until[h].is_none_or(|u| off > u) {
                until[h] = Some(off);
            }
        }
    }
    out
}

/// Running centres (semitones x 1000) of both hands at every slice under a split.
fn centres(slices: &[Vec<u8>], split: &[u8], window: usize) -> (Vec<i64>, Vec<i64>) {
    let n = slices.len();
    // prefix sums of (key sum, count) per hand
    let mut pre = vec![[0i64; 4]; n + 1];
    for (i, keys) in slices.iter().enumerate() {
        let mut acc = pre[i];
        for &k in keys {
            if k >= split[i] {
                acc[0] += i64::from(k);
                acc[1] += 1;
            } else {
                acc[2] += i64::from(k);
                acc[3] += 1;
            }
        }
        pre[i + 1] = acc;
    }
    let total = pre[n];
    let mean = |sum: i64, cnt: i64, default: i64| -> i64 {
        if cnt > 0 {
            sum * 1000 / cnt
        } else {
            default
        }
    };
    let rh_all = mean(total[0], total[1], RH_CENTRE);
    let lh_all = mean(total[2], total[3], LH_CENTRE);
    let mut rh = Vec::with_capacity(n);
    let mut lh = Vec::with_capacity(n);
    for i in 0..n {
        let lo = i.saturating_sub(window);
        let hi = (i + window + 1).min(n);
        let (a, b) = (pre[lo], pre[hi]);
        rh.push(mean(b[0] - a[0], b[1] - a[1], rh_all));
        lh.push(mean(b[2] - a[2], b[3] - a[3], lh_all));
    }
    (rh, lh)
}

/// The cost of one hand's notes (sorted keys) at a slice.
fn hand_cost(keys: &[u8], centre: i64, c: &SplitCosts) -> i64 {
    let (Some(&lo), Some(&hi)) = (keys.first(), keys.last()) else {
        return 0;
    };
    let span = i64::from(hi - lo);
    let mut cost = (span - 12).max(0) * c.span_soft + (span - 16).max(0) * c.span_hard;
    cost += (keys.len() as i64 - 5).max(0) * c.count;
    let free = c.centre_free * 1000;
    for &k in keys {
        let d = (i64::from(k) * 1000 - centre).abs();
        cost += (d - free).max(0) * c.centre / 1000;
    }
    cost
}

fn viterbi(
    slices: &[Vec<u8>],
    rh: &[i64],
    lh: &[i64],
    busy: &[(bool, bool)],
    c: &SplitCosts,
) -> Vec<u8> {
    let n = slices.len();
    let mut back: Vec<[u8; STATES]> = vec![[0; STATES]; n];
    let mut prev = [0i64; STATES];
    let mut cur = [0i64; STATES];
    for (i, keys) in slices.iter().enumerate() {
        // the slice cost of each state; states with one partition share the hands' cost
        let mut local = [0i64; STATES];
        let mut cache: Option<(usize, i64)> = None;
        for (s, slot) in local.iter_mut().enumerate() {
            let key = SPLIT_LOW + s as u8;
            let p = keys.partition_point(|&k| k < key);
            let hands = match cache {
                Some((cp, v)) if cp == p => v,
                _ => {
                    let held = |b: bool, n: usize| if b { n as i64 * c.busy } else { 0 };
                    let v = hand_cost(&keys[p..], rh[i], c)
                        + hand_cost(&keys[..p], lh[i], c)
                        + held(busy[i].0, keys.len() - p)
                        + held(busy[i].1, p);
                    cache = Some((p, v));
                    v
                }
            };
            *slot = hands + i64::from(key.abs_diff(MIDDLE_C)) * c.middle;
        }
        for s in 0..STATES {
            if i == 0 {
                cur[s] = local[s];
                continue;
            }
            // ties: the predecessor nearest the state, then the lower one
            let mut best = (i64::MAX, usize::MAX, 0usize);
            for (p, &pc) in prev.iter().enumerate() {
                let cand = (pc + (s.abs_diff(p) as i64) * c.jump, s.abs_diff(p), p);
                if cand < best {
                    best = cand;
                }
            }
            cur[s] = best.0 + local[s];
            back[i][s] = best.2 as u8;
        }
        prev = cur;
    }
    // the cheapest end; ties to the state nearest middle C, then the lower
    let mut end = (i64::MAX, u8::MAX, 0usize);
    for (s, &v) in prev.iter().enumerate() {
        let cand = (v, (SPLIT_LOW + s as u8).abs_diff(MIDDLE_C), s);
        if cand < end {
            end = cand;
        }
    }
    let mut out = vec![MIDDLE_C; n];
    let mut s = end.2;
    for i in (0..n).rev() {
        out[i] = SPLIT_LOW + s as u8;
        s = usize::from(back[i][s]);
    }
    out
}

/// Share (millionths) of the keys on the less used side of middle C (below it, or at and
/// above it).
fn minority_share_micro(keys: &[u8]) -> u32 {
    if keys.is_empty() {
        return 0;
    }
    let low = keys.iter().filter(|&&k| k < MIDDLE_C).count() as u64;
    let n = keys.len() as u64;
    (low.min(n - low) * 1_000_000 / n) as u32
}

/// A one-stream part needs two hands when at least this share (millionths) of its onsets find
/// notes sounding on both sides of middle C (in the fitting corpus, 9 of 11 one-staff keyboard
/// parts whose notes need both clefs have no such onset; 85 of 85 merged two-staff parts have
/// at least 20 %).
pub const TWO_HAND_SHARE_MICRO: u32 = 100_000;

/// The notes need both clefs: at least `share_micro` of them lie below middle C and as many at
/// or above it.
pub fn needs_two_staves(keys: &[u8], share_micro: u32) -> bool {
    !keys.is_empty() && minority_share_micro(keys) >= share_micro
}

/// Share (millionths) of the distinct onsets of `notes` (key, onset, end) at which notes sound
/// on both sides of middle C (a note ending at an onset no longer sounds there).
pub fn two_hand_share_micro(notes: &[(u8, Q, Q)]) -> u32 {
    let mut ons: Vec<(Q, bool)> = notes.iter().map(|n| (n.1, n.0 < MIDDLE_C)).collect();
    let mut offs: Vec<(Q, bool)> = notes.iter().map(|n| (n.2, n.0 < MIDDLE_C)).collect();
    ons.sort_unstable();
    offs.sort_unstable();
    let (mut low, mut high) = (0i64, 0i64);
    let (mut i, mut j) = (0usize, 0usize);
    let (mut onsets, mut both) = (0u64, 0u64);
    while i < ons.len() {
        let t = ons[i].0;
        while j < offs.len() && offs[j].0 <= t {
            if offs[j].1 {
                low -= 1;
            } else {
                high -= 1;
            }
            j += 1;
        }
        while i < ons.len() && ons[i].0 == t {
            if ons[i].1 {
                low += 1;
            } else {
                high += 1;
            }
            i += 1;
        }
        onsets += 1;
        both += u64::from(low > 0 && high > 0);
    }
    (both * 1_000_000).checked_div(onsets).unwrap_or(0) as u32
}

/// Splits a one-stream keyboard part: the staff (1 right hand, 2 left hand) of each note.
/// A grace note takes the staff of the main note nearest in pitch at its onset (else of the
/// side of middle C it lies on).
pub fn split_hands(notes: &[&QNote], c: &SplitCosts) -> Vec<u8> {
    let mut order: Vec<usize> = (0..notes.len()).filter(|&i| !notes[i].grace).collect();
    order.sort_by(|&a, &b| (notes[a].on, notes[a].key, a).cmp(&(notes[b].on, notes[b].key, b)));
    let mut slices: Vec<HandSlice> = Vec::new();
    let mut slice_on: Vec<Q> = Vec::new();
    let mut slice_of = vec![usize::MAX; notes.len()];
    for &i in &order {
        if slice_on.last() != Some(&notes[i].on) {
            slice_on.push(notes[i].on);
            slices.push(HandSlice {
                on: notes[i].on,
                notes: Vec::new(),
            });
        }
        let s = slices.len() - 1;
        slices[s].notes.push((notes[i].key, notes[i].off));
        slice_of[i] = s;
    }
    let split = split_keys(&slices, c);
    let mut staff = vec![1u8; notes.len()];
    for &i in &order {
        staff[i] = if notes[i].key >= split[slice_of[i]] {
            1
        } else {
            2
        };
    }
    for (i, n) in notes.iter().enumerate().filter(|(_, n)| n.grace) {
        let s = slice_on.partition_point(|&o| o < n.on);
        let near = (slice_on.get(s) == Some(&n.on))
            .then(|| {
                order
                    .iter()
                    .filter(|&&j| slice_of[j] == s)
                    .min_by_key(|&&j| (notes[j].key.abs_diff(n.key), j))
                    .copied()
            })
            .flatten();
        staff[i] = match near {
            Some(j) => staff[j],
            None if n.key >= MIDDLE_C => 1,
            None => 2,
        };
    }
    staff
}

// ---------------------------------------------------------------------------------------
// Clefs

/// The costs of the clef segments, in thousandths of a note on its first ledger line (fitted).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClefCosts {
    /// Per bar in another clef than the staff's default.
    pub off_default: i64,
    /// The same for a firm clef set.
    pub firm_off_default: i64,
    /// Per clef change.
    pub change: i64,
}

impl ClefCosts {
    pub const DEFAULT: ClefCosts = ClefCosts {
        off_default: 3_000,
        firm_off_default: 30_000,
        change: 6_000,
    };
}

/// Diatonic number of a key in half steps (C4 = 56, C#4 = 57, D4 = 58): a black key lies
/// between its two neighbours, since the spelling is not known yet.
fn diatonic2(key: u8) -> i32 {
    // C C# D D# E F F# G G# A A# B
    const STEP2: [i32; 12] = [0, 1, 2, 3, 4, 6, 7, 8, 9, 10, 11, 12];
    let octave = i32::from(key / 12) - 1;
    octave * 14 + STEP2[usize::from(key % 12)]
}

/// The cost of one note under a clef: 1, 3, 6, 10, .. thousand for 1, 2, 3, 4, .. ledger lines.
fn ledger_cost(key: u8, clef: Clef) -> i64 {
    let (lo, hi) = clef.lines();
    let d = diatonic2(key);
    let out = (d - 2 * hi).max(2 * lo - d).max(0);
    // the first ledger line sits two diatonic steps (four half steps) beyond the staff
    let lines = i64::from(out / 4);
    lines * (lines + 1) / 2 * 1000
}

/// The clef segments of a staff: (first bar, clef), the first at bar 0. `notes` are (bar, key)
/// of its non-grace notes; `set[0]` is the default; every segment lasts at least `min_bars`
/// bars (a staff with one segment may be shorter).
pub fn clef_segments(
    notes: &[(usize, u8)],
    n_bars: usize,
    set: &[Clef],
    min_bars: usize,
    off_default: i64,
    change: i64,
) -> Vec<(usize, Clef)> {
    let Some(&default) = set.first() else {
        return vec![(0, Clef::Treble)];
    };
    if set.len() == 1 || n_bars == 0 {
        return vec![(0, default)];
    }
    let m = min_bars.max(1);
    let k = set.len();
    let mut cost = vec![vec![0i64; k]; n_bars];
    let mut has_notes = vec![false; n_bars];
    for &(b, key) in notes {
        let b = b.min(n_bars - 1);
        has_notes[b] = true;
        for (ci, &clef) in set.iter().enumerate() {
            cost[b][ci] += ledger_cost(key, clef);
        }
    }
    // a bar without notes costs nothing in any clef: a staff that starts empty takes the clef
    // of its first notes
    for (row, _) in cost.iter_mut().zip(&has_notes).filter(|(_, h)| **h) {
        for v in row.iter_mut().skip(1) {
            *v += off_default;
        }
    }
    // state (clef, run 1..=m, changed); run m means "at least m"
    let states = k * m * 2;
    let idx = |ci: usize, r: usize, ch: usize| (ci * m + (r - 1)) * 2 + ch;
    const INF: i64 = i64::MAX / 4;
    let mut dp = vec![INF; states];
    let mut back: Vec<Vec<u32>> = vec![vec![u32::MAX; states]; n_bars];
    for ci in 0..k {
        dp[idx(ci, 1, 0)] = cost[0][ci];
    }
    for (b, row) in cost.iter().enumerate().skip(1) {
        let mut nd = vec![INF; states];
        let mut relax = |nd: &mut Vec<i64>, to: usize, nv: i64, from: usize| {
            if nv < nd[to] || (nv == nd[to] && (from as u32) < back[b][to]) {
                nd[to] = nv;
                back[b][to] = from as u32;
            }
        };
        for ci in 0..k {
            for r in 1..=m {
                for ch in 0..2 {
                    let from = idx(ci, r, ch);
                    let v = dp[from];
                    if v >= INF {
                        continue;
                    }
                    relax(&mut nd, idx(ci, (r + 1).min(m), ch), v + row[ci], from);
                    // a change once the segment is long enough
                    if r == m {
                        for cj in (0..k).filter(|&cj| cj != ci) {
                            relax(&mut nd, idx(cj, 1, 1), v + change + row[cj], from);
                        }
                    }
                }
            }
        }
        dp = nd;
    }
    // an end: the last segment complete, or the only one
    let mut end = (INF, usize::MAX);
    for ci in 0..k {
        for r in 1..=m {
            for ch in 0..2 {
                let s = idx(ci, r, ch);
                if (ch == 0 || r == m) && (dp[s], s) < end {
                    end = (dp[s], s);
                }
            }
        }
    }
    if end.0 >= INF {
        return vec![(0, default)];
    }
    let mut path = vec![0usize; n_bars];
    let mut s = end.1;
    for b in (0..n_bars).rev() {
        path[b] = s / (m * 2);
        if b > 0 {
            s = back[b][s] as usize;
        }
    }
    let mut out: Vec<(usize, Clef)> = Vec::new();
    for (b, &ci) in path.iter().enumerate() {
        if out.last().is_none_or(|l| l.1 != set[ci]) {
            out.push((b, set[ci]));
        }
    }
    out
}

/// The bar of a position: the last bar starting at or before it (0 before the first).
pub fn bar_index(bars: &[Bar], pos: Q) -> usize {
    bars.partition_point(|b| b.start <= pos).saturating_sub(1)
}

// ---------------------------------------------------------------------------------------
// The stage

/// The clefs of one staff.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StaffClefs {
    /// Index into the parts.
    pub part: u16,
    /// 1-based.
    pub staff: u8,
    /// (bar index, the bar's start, clef), the first at bar 0.
    pub clefs: Vec<(usize, Q, Clef)>,
}

/// What S9 decided.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StaffOut {
    /// Staves of each part (index = part index).
    pub staves: Vec<u8>,
    /// Ids of the parts split into two staves (`staves_split`), in part order.
    pub split: Vec<String>,
    /// The clefs of every staff, in (part, staff) order.
    pub clefs: Vec<StaffClefs>,
    pub decisions: Vec<Decision>,
}

/// S9: sets [`QNote::staff`] on every note and chooses the clefs. `source_notes` are the file's
/// notes indexed by [`SrcNote::id`] (for the staff source of a note); `instruments` the chosen
/// catalogue name of each part (missing: the part's suggestion).
pub fn run(
    notes: &mut [QNote],
    source_notes: &[SrcNote],
    parts: &[SourcePart],
    instruments: &[&str],
    bars: &[Bar],
    params: &Params,
) -> StaffOut {
    run_with(
        notes,
        source_notes,
        parts,
        instruments,
        bars,
        params,
        &SplitCosts::DEFAULT,
        &ClefCosts::DEFAULT,
    )
}

/// [`run`] with explicit costs (for tuning).
#[allow(clippy::too_many_arguments)]
pub fn run_with(
    notes: &mut [QNote],
    source_notes: &[SrcNote],
    parts: &[SourcePart],
    instruments: &[&str],
    bars: &[Bar],
    params: &Params,
    split_costs: &SplitCosts,
    clef_costs: &ClefCosts,
) -> StaffOut {
    let mut out = StaffOut {
        staves: vec![1; parts.len()],
        ..StaffOut::default()
    };
    let mut by_part: Vec<Vec<usize>> = vec![Vec::new(); parts.len()];
    for (i, n) in notes.iter().enumerate() {
        if let Some(list) = by_part.get_mut(usize::from(n.part)) {
            list.push(i);
        }
    }
    for (pi, part) in parts.iter().enumerate() {
        let idx = &by_part[pi];
        let instrument = instruments.get(pi).copied().unwrap_or(part.suggested);
        let staffing = staffing(instrument, part.percussion.is_some());
        let n_staves = part.staves.len().clamp(1, usize::from(u8::MAX));
        if n_staves > 1 {
            let staff_of = |key: SourceKey| -> u8 {
                part.staves
                    .iter()
                    .position(|s| s.sources.contains(&key))
                    .map_or(1, |p| (p + 1) as u8)
            };
            for &i in idx {
                let key = notes[i]
                    .src
                    .first()
                    .and_then(|&id| source_notes.get(id as usize))
                    .map(SrcNote::source);
                notes[i].staff = key.map_or(1, staff_of);
            }
            out.staves[pi] = n_staves as u8;
        } else {
            let keys: Vec<u8> = idx
                .iter()
                .filter(|&&i| !notes[i].grace)
                .map(|&i| notes[i].key)
                .collect();
            let share = minority_share_micro(&keys);
            let timed: Vec<(u8, Q, Q)> = idx
                .iter()
                .filter(|&&i| !notes[i].grace)
                .map(|&i| (notes[i].key, notes[i].on, notes[i].off))
                .collect();
            let split = staffing.keyboard
                && needs_two_staves(&keys, params.split_share_micro)
                && two_hand_share_micro(&timed) >= TWO_HAND_SHARE_MICRO;
            out.decisions.push(Decision {
                stage: Stage::Staves,
                what: format!("staff split {}", part.pid),
                candidates: vec![
                    Candidate {
                        label: "one staff".into(),
                        score: i64::from(params.split_share_micro),
                    },
                    Candidate {
                        label: "two staves".into(),
                        score: i64::from(share),
                    },
                ],
                chosen: usize::from(split),
            });
            if split {
                let refs: Vec<&QNote> = idx.iter().map(|&i| &notes[i]).collect();
                let staff = split_hands(&refs, split_costs);
                for (j, &i) in idx.iter().enumerate() {
                    notes[i].staff = staff[j];
                }
                out.staves[pi] = 2;
                out.split.push(part.pid.clone());
            } else {
                for &i in idx {
                    notes[i].staff = 1;
                }
            }
        }
        for st in 1..=out.staves[pi] {
            let set = staffing.staves[usize::from(st - 1).min(2)];
            let staff_notes: Vec<(usize, u8)> = idx
                .iter()
                .filter(|&&i| notes[i].staff == st && !notes[i].grace)
                .map(|&i| (bar_index(bars, notes[i].on), notes[i].key))
                .collect();
            let n_bars = bars.len().max(1);
            let min_bars = if set.changes {
                params.clef_min_bars as usize
            } else {
                n_bars
            };
            let off = if set.firm {
                clef_costs.firm_off_default
            } else {
                clef_costs.off_default
            };
            let segs = clef_segments(
                &staff_notes,
                n_bars,
                set.clefs,
                min_bars,
                off,
                clef_costs.change,
            );
            out.clefs.push(StaffClefs {
                part: pi as u16,
                staff: st,
                clefs: segs
                    .into_iter()
                    .map(|(b, c)| (b, bars.get(b).map_or(Q::ZERO, |x| x.start), c))
                    .collect(),
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::midi::model::{Meter, PartOrigin, PercSource, StaffSource};

    fn qn(part: u16, id: u32, key: u8, on: Q, off: Q) -> QNote {
        QNote {
            part,
            src: vec![id],
            key,
            on,
            off,
            group: id,
            staff: 0,
            voice: 0,
            grace: false,
            ornament: None,
            staccato: false,
            spelled: None,
            drum: None,
            lyrics: Vec::new(),
            moved: false,
            completed: false,
        }
    }

    fn src(id: u32, track: u16, key: u8) -> SrcNote {
        SrcNote {
            id,
            track,
            port: 0,
            ch: 0,
            key,
            vel: 80,
            on: 0,
            off: 0,
        }
    }

    fn part(pid: &str, tracks: &[&[u16]]) -> SourcePart {
        SourcePart {
            pid: pid.into(),
            name: pid.into(),
            context: None,
            instr_name: None,
            program: Some(0),
            bank: None,
            percussion: None,
            suggested: "acoustic grand",
            origin: PartOrigin::Track,
            staves: tracks
                .iter()
                .map(|t| StaffSource {
                    sources: t
                        .iter()
                        .map(|&track| SourceKey {
                            track,
                            port: 0,
                            ch: 0,
                        })
                        .collect(),
                })
                .collect(),
        }
    }

    fn bars(n: usize) -> Vec<Bar> {
        let time = Meter::new(4, 4).unwrap();
        (0..n)
            .map(|i| Bar {
                start: Q::int(i as i128),
                len: Q::ONE,
                time,
                pickup: false,
            })
            .collect()
    }

    /// Notes of one track from (onset in quarters, length in quarters, key); the note ids
    /// start at `first`.
    fn stream(track: u16, first: u32, spec: &[(i128, i128, u8)]) -> (Vec<QNote>, Vec<SrcNote>) {
        let mut ns = Vec::new();
        let mut ss = Vec::new();
        for (i, &(on, len, key)) in spec.iter().enumerate() {
            let id = first + i as u32;
            ns.push(qn(0, id, key, Q::new(on, 4), Q::new(on + len, 4)));
            ss.push(src(id, track, key));
        }
        (ns, ss)
    }

    fn run_one(
        notes: &mut [QNote],
        srcs: &[SrcNote],
        p: &SourcePart,
        instrument: &str,
        n_bars: usize,
    ) -> StaffOut {
        run(
            notes,
            srcs,
            std::slice::from_ref(p),
            &[instrument],
            &bars(n_bars),
            &Params::DEFAULT,
        )
    }

    fn clef_list(out: &StaffOut) -> Vec<Vec<Clef>> {
        out.clefs
            .iter()
            .map(|s| s.clefs.iter().map(|c| c.2).collect())
            .collect()
    }

    #[test]
    fn a_two_hand_texture_splits_into_treble_and_bass_staves() {
        // right hand: a melody around C5 that dips to B3 (over a low left-hand chord, out of
        // the left hand's reach); left hand: root, fifth and octave in half notes
        let melody = [
            67u8, 69, 71, 72, 74, 72, 71, 69, 59, 65, 64, 62, 64, 65, 67, 72,
        ];
        let bass = [36u8, 43, 41, 43, 36, 43, 41, 43];
        let mut spec: Vec<(i128, i128, u8)> = melody
            .iter()
            .enumerate()
            .map(|(i, &k)| (i as i128, 1, k))
            .collect();
        for (i, &k) in bass.iter().enumerate() {
            let on = 2 * i as i128;
            spec.extend([(on, 2, k), (on, 2, k + 7), (on, 2, k + 12)]);
        }
        let (mut notes, srcs) = stream(0, 0, &spec);
        let p = part("P1", &[&[0]]);
        let out = run_one(&mut notes, &srcs, &p, "acoustic grand", 4);
        assert_eq!(out.split, vec!["P1".to_string()]);
        assert_eq!(out.staves, vec![2]);
        for n in &notes {
            let melody_note = (n.src[0] as usize) < melody.len();
            assert_eq!(n.staff, if melody_note { 1 } else { 2 }, "{n:?}");
        }
        assert_eq!(clef_list(&out), vec![vec![Clef::Treble], vec![Clef::Bass]]);
    }

    #[test]
    fn crossing_lines_stay_with_their_hands() {
        // the left hand climbs to D4 while the right hand plays high: each line keeps its hand
        let rh = [76u8, 77, 79, 81, 79, 77, 76, 74];
        let lh = [48u8, 52, 55, 60, 62, 60, 55, 52];
        let mut spec = Vec::new();
        for i in 0..8 {
            spec.push((i as i128, 1, rh[i]));
            spec.push((i as i128, 1, lh[i]));
        }
        let (mut notes, srcs) = stream(0, 0, &spec);
        let p = part("P1", &[&[0]]);
        run_one(&mut notes, &srcs, &p, "acoustic grand", 2);
        for n in &notes {
            let right = n.src[0] % 2 == 0;
            assert_eq!(n.staff, if right { 1 } else { 2 }, "{n:?}");
        }
    }

    #[test]
    fn a_one_octave_melody_is_not_split() {
        let spec: Vec<(i128, i128, u8)> = [60u8, 62, 64, 65, 67, 69, 71, 72]
            .iter()
            .enumerate()
            .map(|(i, &k)| (i as i128, 1, k))
            .collect();
        let (mut notes, srcs) = stream(0, 0, &spec);
        let p = part("P1", &[&[0]]);
        let out = run_one(&mut notes, &srcs, &p, "acoustic grand", 2);
        assert!(out.split.is_empty());
        assert_eq!(out.staves, vec![1]);
        assert!(notes.iter().all(|n| n.staff == 1));
        assert_eq!(out.clefs[0].clefs, vec![(0, Q::ZERO, Clef::Treble)]);
        assert_eq!(out.decisions[0].chosen, 0);
    }

    #[test]
    fn one_line_across_middle_c_stays_on_one_staff() {
        // a keyboard melody between G3 and A4: both clefs' range, but one hand at a time
        let spec: Vec<(i128, i128, u8)> = [55u8, 57, 59, 60, 62, 64, 65, 67, 69, 67, 59, 55]
            .iter()
            .enumerate()
            .map(|(i, &k)| (i as i128, 1, k))
            .collect();
        let (mut notes, srcs) = stream(0, 0, &spec);
        let keys: Vec<u8> = notes.iter().map(|n| n.key).collect();
        assert!(needs_two_staves(&keys, Params::DEFAULT.split_share_micro));
        let out = run_one(&mut notes, &srcs, &part("P1", &[&[0]]), "acoustic grand", 3);
        assert!(out.split.is_empty());
        assert!(notes.iter().all(|n| n.staff == 1));
    }

    #[test]
    fn the_two_hand_share_counts_onsets_with_notes_on_both_sides() {
        let q = |n: i128| Q::new(n, 4);
        // onsets 0, 1, 2, 3: a bass held from 0 to 2 under treble notes at 0 and 1; a note
        // ending at an onset no longer sounds there
        let notes = [
            (48u8, q(0), q(2)),
            (72, q(0), q(1)),
            (74, q(1), q(2)),
            (76, q(2), q(3)),
            (50, q(3), q(4)),
        ];
        assert_eq!(two_hand_share_micro(&notes), 500_000);
        assert_eq!(two_hand_share_micro(&[]), 0);
    }

    #[test]
    fn a_wide_violin_part_is_never_split() {
        let spec: Vec<(i128, i128, u8)> = [55u8, 50, 57, 62, 79, 84, 55, 50]
            .iter()
            .enumerate()
            .map(|(i, &k)| (i as i128, 1, k))
            .collect();
        let (mut notes, srcs) = stream(0, 0, &spec);
        let out = run_one(&mut notes, &srcs, &part("P1", &[&[0]]), "violin", 2);
        assert!(out.split.is_empty());
        assert_eq!(clef_list(&out), vec![vec![Clef::Treble]]);
    }

    #[test]
    fn a_guitar_gets_the_octave_treble_clef() {
        let spec: Vec<(i128, i128, u8)> = [40u8, 45, 52, 57, 64, 59, 55, 47]
            .iter()
            .enumerate()
            .map(|(i, &k)| (i as i128, 1, k))
            .collect();
        let (mut notes, srcs) = stream(0, 0, &spec);
        let p = part("P1", &[&[0]]);
        let out = run_one(&mut notes, &srcs, &p, "acoustic guitar (nylon)", 2);
        assert_eq!(out.clefs[0].clefs, vec![(0, Q::ZERO, Clef::Treble8)]);
        assert_eq!(Clef::Treble8.sign_line_octave(), ("G", 2, -1));
        assert_eq!(Clef::Treble8.name(), "treble_8");
        let out = run_one(&mut notes, &srcs, &p, "contrabass", 2);
        assert_eq!(clef_list(&out), vec![vec![Clef::Bass8]]);
    }

    #[test]
    fn the_file_staves_of_a_two_track_part_are_kept() {
        // the second track is high, but it stays the second staff (and reads in treble)
        let (mut notes, mut srcs) = stream(0, 0, &[(0, 4, 84), (4, 4, 86)]);
        let (b, sb) = stream(1, 2, &[(0, 4, 72), (4, 4, 74)]);
        notes.extend(b);
        srcs.extend(sb);
        let p = part("P1", &[&[0], &[1]]);
        let out = run_one(&mut notes, &srcs, &p, "acoustic grand", 2);
        assert_eq!(out.staves, vec![2]);
        assert!(out.split.is_empty());
        let staves: Vec<u8> = notes.iter().map(|n| n.staff).collect();
        assert_eq!(staves, vec![1, 1, 2, 2]);
        assert_eq!(
            clef_list(&out),
            vec![vec![Clef::Treble], vec![Clef::Treble]]
        );
    }

    #[test]
    fn grace_notes_take_the_staff_of_their_main_note() {
        let melody = [72u8, 74, 76, 77, 76, 74, 72, 71];
        let bass = [36u8, 38, 40, 41, 40, 38, 36, 35];
        let mut spec = Vec::new();
        for i in 0..8 {
            spec.push((i as i128, 1, melody[i]));
            spec.push((i as i128, 1, bass[i]));
        }
        let (mut notes, mut srcs) = stream(0, 0, &spec);
        // two grace notes at beat 2: D2 next to the left hand's E2, and C4, nearer the right
        // hand's E5 (16 semitones) than the left hand's E2 (20)
        for (j, key) in [(16u32, 38u8), (17, 60)] {
            let mut g = qn(0, j, key, Q::new(2, 4), Q::new(2, 4));
            g.grace = true;
            notes.push(g);
            srcs.push(src(j, 0, key));
        }
        let out = run_one(&mut notes, &srcs, &part("P1", &[&[0]]), "acoustic grand", 2);
        assert_eq!(out.staves, vec![2]);
        assert_eq!(notes[16].staff, 2);
        assert_eq!(notes[17].staff, 1);
    }

    #[test]
    fn clef_segments_last_at_least_the_minimum_and_change_only_with_evidence() {
        // a cello: bars 0-5 low, bars 6-11 very high, and one high bar (2) among the low ones
        let mut notes = Vec::new();
        for b in 0..12usize {
            let key = if b >= 6 || b == 2 { 79 } else { 43 };
            notes.extend([(b, key); 4]);
        }
        let set = [Clef::Bass, Clef::Tenor, Clef::Treble];
        let segs = clef_segments(&notes, 12, &set, 4, 500, 8_000);
        assert_eq!(segs, vec![(0, Clef::Bass), (6, Clef::Treble)]);
        // too few bars for two segments: one clef
        assert_eq!(clef_segments(&notes[..20], 5, &set, 4, 500, 8_000).len(), 1);
        // no notes: the default
        assert_eq!(
            clef_segments(&[], 3, &set, 4, 500, 8_000),
            vec![(0, Clef::Bass)]
        );
    }

    #[test]
    fn ledger_lines_count_from_the_staff() {
        // treble: G5 needs none, A5 one, C6 two
        assert_eq!(ledger_cost(79, Clef::Treble), 0);
        assert_eq!(ledger_cost(81, Clef::Treble), 1000);
        assert_eq!(ledger_cost(84, Clef::Treble), 3000);
        // middle C: one ledger line in treble and in bass, none in alto
        assert_eq!(ledger_cost(60, Clef::Treble), 1000);
        assert_eq!(ledger_cost(60, Clef::Bass), 1000);
        assert_eq!(ledger_cost(60, Clef::Alto), 0);
        assert_eq!(ledger_cost(43, Clef::Bass), 0);
        assert_eq!(ledger_cost(40, Clef::Bass), 1000);
        // a black key between two white ones: C#6 like C6
        assert_eq!(ledger_cost(85, Clef::Treble), 3000);
    }

    #[test]
    fn a_huge_part_falls_back_to_middle_c() {
        let slices: Vec<HandSlice> = (0..=MAX_SPLIT_SLICES)
            .map(|i| HandSlice {
                on: Q::int(i as i128),
                notes: vec![(50, Q::int(i as i128 + 1)), (70, Q::int(i as i128 + 1))],
            })
            .collect();
        let split = split_keys(&slices, &SplitCosts::DEFAULT);
        assert!(split.iter().all(|&s| s == MIDDLE_C));
        assert!(split_keys(&[], &SplitCosts::DEFAULT).is_empty());
    }

    #[test]
    fn percussion_parts_keep_one_staff_with_the_percussion_clef() {
        let (mut notes, srcs) = stream(0, 0, &[(0, 1, 36), (1, 1, 38), (2, 1, 42)]);
        let mut p = part("P1", &[&[0]]);
        p.percussion = Some(PercSource::Channel10);
        let out = run_one(&mut notes, &srcs, &p, "drums", 1);
        assert_eq!(out.staves, vec![1]);
        assert_eq!(clef_list(&out), vec![vec![Clef::Percussion]]);
        assert_eq!(Clef::Percussion.sign_line_octave().0, "percussion");
    }
}
