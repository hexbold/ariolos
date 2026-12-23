//! S11, pitch spelling.
//!
//! Input: the pitched [`QNote`]s and S6's key signatures. Output: [`QNote::spelled`];
//! percussion is not spelled.
//!
//! **ps13s1** (Meredith 2006, stage 1 of ps13): the notes are taken in onset order over all pitched
//! parts (then by key). For note `i`, every pitch class `p` of its context (the `pre` notes before
//! it, the note itself and the `post - 1` notes after it) is taken as a tonic, weighted by how
//! often it occurs there. Each tonic implies a letter for note `i`: its spelling in the harmonic
//! chromatic scale on that tonic (minor second, major second, minor third, major third, perfect
//! fourth, augmented fourth, perfect fifth, minor sixth, major sixth, minor seventh, major
//! seventh). The note takes the letter with the most weight.
//!
//! The paper names the first note from a fixed table and every other note relative to it, so a
//! piece in D flat that starts on its tonic comes out in C sharp. Here the tonics themselves are
//! named, by the key in effect: a tonic's name is its spelling within the thirteen fifths from
//! [`TONIC_LOW`] fifths below the key's tonic (the major tonic, or the minor tonic three fifths
//! above it) to seven fifths above it. The pitch class at both ends (D flat and C sharp in C
//! major) votes half with each name. In one key this is the paper's method with the anchor
//! chosen by the key signature; across key changes it follows the signature. Additions:
//!
//! - **Key prior:** the spelling that belongs to the key in effect (its scale; in minor also the
//!   raised sixth and seventh) gets [`KEY_BONUS`] extra weight, so near-ties go to the key.
//! - **Double accidentals** only where the line of fifths requires them: a double sharp or
//!   double flat gives way to its enharmonic neighbour unless it lies closer to the centre of
//!   its context (the weighted mean of the context's tonics) on the line of fifths.
//! - **Chromatic runs** (at least `run_min` single notes of one voice moving by semitones in
//!   one direction): a black-key note outside the key is spelled with a sharp going up and with
//!   a flat going down; white keys are left to the context (F major C B Bb keeps B natural). The
//!   rule is off ([`RUN_MIN`] = 0): in the fitting corpus it spells more notes wrong than
//!   right (Bach writes descending chromatic lines with sharps).
//!
//! Fitted values: `pre` 10 and `post` 40 as in the paper (other windows score within 0.0001),
//! the split thirteen-fifths window (slightly better than twelve fifths from 5 or 4 below),
//! [`KEY_BONUS`] flat between 3 and 10 notes, the doubles rule neutral.
//!
//! Everything is integer arithmetic with fixed tie-breaks, so the result depends only on the
//! input. Time and memory are linear in the notes (a sliding window of counts).

use std::collections::BTreeMap;

use ariolos_score::model::Step;

use super::model::{KeyAt, Mode, Params, QNote};
use crate::num::Q;
use crate::pitch::Spelled;

/// Weight of the key prior, in thousandths of a context note (fitted).
pub const KEY_BONUS: u32 = 6_000;
/// The tonic window starts this many fifths below the tonic of the key in effect and spans
/// thirteen fifths, the ends sharing their pitch class (fitted).
pub const TONIC_LOW: i32 = 5;
/// Shortest chromatic run the run rule respells; 0 switches the rule off (fitted: off).
pub const RUN_MIN: usize = 0;

/// The speller's parameters (`pre` and `post` from [`Params`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpellParams {
    /// Context notes before the note (K_pre).
    pub pre: usize,
    /// Context notes from the note on (K_post: the note and `post - 1` after it).
    pub post: usize,
    /// Key prior in thousandths of a context note.
    pub key_bonus: u32,
    /// Fifths from the start of the tonic window up to the key's tonic.
    pub tonic_low: i32,
    /// Shortest chromatic run respelled; 0 = off.
    pub run_min: usize,
    /// Apply the double-accidental rule.
    pub doubles: bool,
}

impl SpellParams {
    /// The parameters the import uses.
    pub fn from_params(p: &Params) -> SpellParams {
        SpellParams {
            pre: p.spell_pre as usize,
            post: (p.spell_post as usize).max(1),
            key_bonus: KEY_BONUS,
            tonic_low: TONIC_LOW,
            run_min: RUN_MIN,
            doubles: true,
        }
    }
}

impl Default for SpellParams {
    fn default() -> SpellParams {
        SpellParams::from_params(&Params::DEFAULT)
    }
}

/// One pitched note as the speller sees it, in ps13 order (onset, then key).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pitched {
    /// Sounding MIDI key.
    pub key: u8,
    /// Key signature in effect, fifths (-7..=7; anything else is clamped).
    pub fifths: i8,
    pub mode: Mode,
    /// The voice the note belongs to (any id that is equal for the notes of one voice); the
    /// run rule follows consecutive notes of one voice.
    pub voice: u32,
    /// Notes with the same `slot` in one voice sound together (a chord), and the run rule only
    /// follows single notes. The onset's rank in the piece serves.
    pub slot: u32,
}

// ---------------------------------------------------------------------------------------
// The line of fifths: F C G D A E B = -1..5; a sharp adds 7, a flat subtracts 7.

/// Fifths offset of each interval (semitones above the tonic) in the harmonic chromatic scale:
/// P1, m2, M2, m3, M3, P4, A4, P5, m6, M6, m7, M7.
const HARMONIC_CHROMATIC: [i32; 12] = [0, -5, 2, -3, 4, -1, 6, 1, -4, 3, -2, 5];

/// Letters in fifths order, index `(f + 1) mod 7`.
const FIFTHS_STEPS: [Step; 7] = [
    Step::F,
    Step::C,
    Step::G,
    Step::D,
    Step::A,
    Step::E,
    Step::B,
];

/// Spellings considered: at most a double sharp or double flat (Fbb .. B##).
const F_MIN: i32 = -15;
const F_MAX: i32 = 19;
const SPAN: usize = (F_MAX - F_MIN + 1) as usize;

/// The alteration of a fifths position in semitones.
pub fn alter_of(f: i32) -> i32 {
    (f + 1).div_euclid(7)
}

/// The letter of a fifths position.
pub fn step_of(f: i32) -> Step {
    FIFTHS_STEPS[(f + 1).rem_euclid(7) as usize]
}

/// The pitch class of a fifths position.
pub fn pc_of(f: i32) -> i32 {
    (7 * f).rem_euclid(12)
}

/// The fifths position of a spelling (the tests' inverse of `step_of` / `alter_of`).
#[cfg(test)]
pub fn fifths_of(step: Step, alter: i32) -> i32 {
    let base = match step {
        Step::F => -1,
        Step::C => 0,
        Step::G => 1,
        Step::D => 2,
        Step::A => 3,
        Step::E => 4,
        Step::B => 5,
    };
    base + 7 * alter
}

/// The spelling of pitch class `pc` within the twelve fifths from `low`.
fn in_window(pc: i32, low: i32) -> i32 {
    // 7 is its own inverse mod 12, so f ≡ 7 pc
    low + (7 * pc - low).rem_euclid(12)
}

/// The tonic's fifths position of a key: the major tonic, or the minor one (three fifths up).
fn tonic(fifths: i32, mode: Mode) -> i32 {
    match mode {
        Mode::Major => fifths,
        Mode::Minor => fifths + 3,
    }
}

/// Whether fifths position `f` belongs to the key: its scale, and in minor also the raised
/// sixth and seventh.
fn in_key(f: i32, fifths: i32, mode: Mode) -> bool {
    let d = f - fifths;
    (-1..=5).contains(&d) || (mode == Mode::Minor && (d == 6 || d == 8))
}

/// The spelled pitch of MIDI `key` at fifths position `f` (`pc_of(f) == key % 12`).
pub fn spelled(key: u8, f: i32) -> Spelled {
    let step = step_of(f);
    let alter = alter_of(f);
    let natural = crate::pitch::nat(step) as i32;
    // key = 12 (octave + 1) + natural + alter
    let octave = (i32::from(key) - natural - alter).div_euclid(12) - 1;
    Spelled {
        step,
        halves: (2 * alter) as i8,
        octave: i64::from(octave),
    }
}

// ---------------------------------------------------------------------------------------
// ps13s1 with the key prior

/// The fifths position of each note of `notes` (see the module comment).
pub fn spell_fifths(notes: &[Pitched], p: &SpellParams) -> Vec<i32> {
    let n = notes.len();
    let pcs: Vec<i32> = notes.iter().map(|x| i32::from(x.key % 12)).collect();
    let mut out = Vec::with_capacity(n);
    // per note: twice the sum of the counts and twice the sum of count * tonic position of its
    // context (the doubles rule's centre)
    let mut centres = Vec::with_capacity(n);
    let mut counts = [0u32; 12];
    // the context of note i is [i - pre, i + post - 1]; `counts` holds [lo, hi)
    let (mut lo, mut hi) = (0usize, 0usize);
    for i in 0..n {
        let want_lo = i.saturating_sub(p.pre);
        let want_hi = (i + p.post).min(n);
        while hi < want_hi {
            counts[pcs[hi] as usize] += 1;
            hi += 1;
        }
        while lo < want_lo {
            counts[pcs[lo] as usize] -= 1;
            lo += 1;
        }
        let x = &notes[i];
        let fifths = i32::from(x.fifths.clamp(-7, 7));
        let low = tonic(fifths, x.mode) - p.tonic_low;
        // votes in thousandths of a context note
        let mut votes = [0u64; SPAN];
        let mut vote = |tf: i32, w: u64| {
            let f = tf + HARMONIC_CHROMATIC[(pcs[i] - pc_of(tf)).rem_euclid(12) as usize];
            if (F_MIN..=F_MAX).contains(&f) {
                votes[(f - F_MIN) as usize] += w;
            }
        };
        let (mut s, mut t) = (0i64, 0i64);
        for (pc, &c) in counts.iter().enumerate() {
            if c == 0 {
                continue;
            }
            let tf = in_window(pc as i32, low);
            let c64 = u64::from(c);
            if tf == low {
                // both ends of the thirteen fifths name this pitch class: half a vote each
                vote(low, 500 * c64);
                vote(low + 12, 500 * c64);
            } else {
                vote(tf, 1000 * c64);
            }
            // the centre takes the lower name of the shared pitch class (as measured)
            s += 2 * i64::from(c);
            t += i64::from(c) * i64::from(2 * tf);
        }
        centres.push((s, t));
        let mut best: Option<(u64, i32)> = None;
        // the spellings of this pitch class: f ≡ 7 pc (mod 12), from F_MIN on
        let mut f = in_window(pcs[i], F_MIN);
        while f <= F_MAX {
            let mut score = votes[(f - F_MIN) as usize];
            if in_key(f, fifths, x.mode) {
                score += u64::from(p.key_bonus);
            }
            let better = match best {
                None => true,
                Some((bs, bf)) => {
                    score > bs
                        || (score == bs && rank(f, fifths, x.mode) < rank(bf, fifths, x.mode))
                }
            };
            if better {
                best = Some((score, f));
            }
            f += 12;
        }
        out.push(best.map_or(0, |b| b.1));
    }
    if p.doubles {
        for (f, c) in out.iter_mut().zip(&centres) {
            *f = no_needless_double(*f, *c);
        }
    }
    if p.run_min > 0 {
        runs(notes, &mut out, p.run_min);
    }
    out
}

/// Tie-break between spellings of equal weight: the key's own spelling, then fewer
/// accidentals, then nearer the key's tonic on the line of fifths, then flats.
fn rank(f: i32, fifths: i32, mode: Mode) -> (bool, i32, i32, i32) {
    (
        !in_key(f, fifths, mode),
        alter_of(f).abs(),
        (2 * f - 2 * tonic(fifths, mode) - 1).abs(),
        f,
    )
}

/// A double sharp or flat gives way to its enharmonic neighbour (twelve fifths towards the
/// middle) unless it lies closer to the context's centre: the mean of its tonics (`t / s`),
/// half a fifth up (the harmonic chromatic scale spans -5..6 around its tonic).
fn no_needless_double(f: i32, (s, t): (i64, i64)) -> i32 {
    let a = alter_of(f);
    if a.abs() < 2 || s == 0 {
        return f;
    }
    let alt = if a > 0 { f - 12 } else { f + 12 };
    // |g - (t / s + 1/2)| compared as |2 s g - 2 t - s|
    let dist = |g: i32| (2 * s * i64::from(g) - 2 * t - s).abs();
    if dist(f) < dist(alt) {
        f
    } else {
        alt
    }
}

/// The chromatic-run rule: along each voice, a run of at least `min` single notes
/// moving by one semitone in one direction spells its black-key notes outside the key with a
/// sharp going up and with a flat going down. A note where the direction turns keeps the
/// spelling of the run it ends.
fn runs(notes: &[Pitched], out: &mut [i32], min: usize) {
    let mut by_voice: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for (i, x) in notes.iter().enumerate() {
        by_voice.entry(x.voice).or_default().push(i);
    }
    for idx in by_voice.values() {
        // one entry per slot of the voice: the note, or None for a chord
        let mut singles: Vec<Option<usize>> = Vec::with_capacity(idx.len());
        let mut j = 0;
        while j < idx.len() {
            let mut k = j + 1;
            while k < idx.len() && notes[idx[k]].slot == notes[idx[j]].slot {
                k += 1;
            }
            singles.push((k == j + 1).then_some(idx[j]));
            j = k;
        }
        let mut start = 0;
        let mut keep_first = false;
        while start < singles.len() {
            let Some(first) = singles[start] else {
                start += 1;
                keep_first = false;
                continue;
            };
            let (mut end, mut dir, mut prev) = (start + 1, 0i32, first);
            while end < singles.len() {
                let Some(cur) = singles[end] else { break };
                let d = i32::from(notes[cur].key) - i32::from(notes[prev].key);
                if d.abs() != 1 || (dir != 0 && d != dir) {
                    break;
                }
                dir = d;
                prev = cur;
                end += 1;
            }
            if end - start < min.max(2) {
                start += 1;
                keep_first = false;
                continue;
            }
            let from = if keep_first { start + 1 } else { start };
            for i in singles[from..end].iter().flatten().copied() {
                let x = &notes[i];
                let fifths = i32::from(x.fifths.clamp(-7, 7));
                let pc = pc_of(out[i]);
                if !matches!(pc, 1 | 3 | 6 | 8 | 10) {
                    continue;
                }
                // a black key's sharp spelling is F# .. A# (6..=10), its flat one Gb .. Bb
                let sharp = in_window(pc, 6);
                let flat = sharp - 12;
                if in_key(sharp, fifths, x.mode) || in_key(flat, fifths, x.mode) {
                    continue;
                }
                out[i] = if dir > 0 { sharp } else { flat };
            }
            // the last note may start a run the other way
            start = end - 1;
            keep_first = true;
        }
    }
}

// ---------------------------------------------------------------------------------------
// The stage

/// The key signature in effect for a note at `on` on file staff `staff`: the latest of `keys`
/// at or before `on` that applies to the staff (staff-specific beats general at one position);
/// before the first key, the first one that applies; without any, C major.
pub fn key_at(keys: &[KeyAt], on: Q, staff: u16) -> (i8, Mode) {
    let applies = |k: &&KeyAt| k.staff.is_none_or(|s| s == staff);
    let mut best: Option<&KeyAt> = None;
    for k in keys.iter().filter(applies).filter(|k| k.pos <= on) {
        let keep = best.is_some_and(|b| {
            b.pos > k.pos || (b.pos == k.pos && b.staff.is_some() && k.staff.is_none())
        });
        if !keep {
            best = Some(k);
        }
    }
    let k = best.or_else(|| keys.iter().filter(applies).min_by_key(|k| k.pos));
    k.map_or((0, Mode::Major), |k| (k.fifths, k.mode))
}

/// S11: sets [`QNote::spelled`] on every pitched note (percussion, `drum.is_some()`, keeps
/// `None`). `keys` are S6's key signatures; `staff_index(part, staff)` is the file staff index
/// [`KeyAt::staff`] counts in.
pub fn spell(
    notes: &mut [QNote],
    keys: &[KeyAt],
    staff_index: &dyn Fn(u16, u8) -> u16,
    params: &Params,
) {
    let mut order: Vec<usize> = (0..notes.len())
        .filter(|&i| notes[i].drum.is_none())
        .collect();
    // onset, grace notes before their main note, then key; the rest fixes the order
    order.sort_by(|&a, &b| {
        let (x, y) = (&notes[a], &notes[b]);
        (x.on, !x.grace, x.key, x.part, x.staff, x.voice, a)
            .cmp(&(y.on, !y.grace, y.key, y.part, y.staff, y.voice, b))
    });
    let mut slot = 0u32;
    let mut seq = Vec::with_capacity(order.len());
    for (r, &i) in order.iter().enumerate() {
        let x = &notes[i];
        if r > 0 {
            let y = &notes[order[r - 1]];
            if (y.on, y.grace) != (x.on, x.grace) {
                slot += 1;
            }
        }
        let (fifths, mode) = key_at(keys, x.on, staff_index(x.part, x.staff));
        seq.push(Pitched {
            key: x.key,
            fifths,
            mode,
            voice: (u32::from(x.part) << 16) | (u32::from(x.staff) << 8) | u32::from(x.voice),
            slot,
        });
    }
    let fs = spell_fifths(&seq, &SpellParams::from_params(params));
    for (r, &i) in order.iter().enumerate() {
        notes[i].spelled = Some(spelled(notes[i].key, fs[r]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seq_of(keys: &[u8], fifths: i8, mode: Mode) -> Vec<Pitched> {
        keys.iter()
            .enumerate()
            .map(|(i, &key)| Pitched {
                key,
                fifths,
                mode,
                voice: 0,
                slot: i as u32,
            })
            .collect()
    }

    /// Spells a melody (one voice, one note per slot) in a key: LilyPond-like names with the
    /// octave (`cs4`, `ef5`, `fss3`).
    fn names(keys: &[u8], fifths: i8, mode: Mode, p: &SpellParams) -> Vec<String> {
        spell_fifths(&seq_of(keys, fifths, mode), p)
            .iter()
            .zip(keys)
            .map(|(&f, &k)| name(&spelled(k, f)))
            .collect()
    }

    fn name(s: &Spelled) -> String {
        format!("{}{}", letters(s.step, i32::from(s.halves / 2)), s.octave)
    }

    fn letters(step: Step, alter: i32) -> String {
        let acc = match alter {
            2 => "ss",
            1 => "s",
            0 => "",
            -1 => "f",
            -2 => "ff",
            _ => "?",
        };
        format!("{}{acc}", step.letter())
    }

    /// Names without the octave.
    fn bare(keys: &[u8], fifths: i8, mode: Mode, p: &SpellParams) -> Vec<String> {
        spell_fifths(&seq_of(keys, fifths, mode), p)
            .iter()
            .map(|&f| letters(step_of(f), alter_of(f)))
            .collect()
    }

    /// An ascending major scale from `tonic` (MIDI), eight notes.
    fn major_scale(tonic: u8) -> Vec<u8> {
        [0, 2, 4, 5, 7, 9, 11, 12]
            .iter()
            .map(|d| tonic + d)
            .collect()
    }

    /// The names of the major scale of the key with `fifths`.
    fn expected_major(fifths: i32) -> Vec<String> {
        // degrees 1..8 lie 0, 2, 4, -1, 1, 3, 5, 0 fifths from the tonic
        [0, 2, 4, -1, 1, 3, 5, 0]
            .iter()
            .map(|d| letters(step_of(fifths + d), alter_of(fifths + d)))
            .collect()
    }

    #[test]
    fn line_of_fifths_helpers() {
        assert_eq!((step_of(0), alter_of(0)), (Step::C, 0));
        assert_eq!((step_of(6), alter_of(6)), (Step::F, 1));
        assert_eq!((step_of(-2), alter_of(-2)), (Step::B, -1));
        assert_eq!((step_of(13), alter_of(13)), (Step::F, 2));
        assert_eq!((step_of(-10), alter_of(-10)), (Step::E, -2));
        for f in F_MIN..=F_MAX {
            assert_eq!(fifths_of(step_of(f), alter_of(f)), f);
            let key = 60 + pc_of(f) as u8;
            assert_eq!(
                crate::pitch::pitch_key(&spelled(key, f)),
                i64::from(key),
                "f {f}"
            );
        }
        // B#3 is middle C, Cb5 the B above it
        let bs = spelled(60, 12);
        assert_eq!((bs.step, bs.halves, bs.octave), (Step::B, 2, 3));
        let cf = spelled(71, -7);
        assert_eq!((cf.step, cf.halves, cf.octave), (Step::C, -2, 5));
    }

    #[test]
    fn major_scales_in_every_key_take_the_signature() {
        let p = SpellParams::default();
        for fifths in -7i32..=7 {
            let scale = major_scale(60 + pc_of(fifths) as u8);
            let got = bare(&scale, fifths as i8, Mode::Major, &p);
            assert_eq!(got, expected_major(fifths), "key {fifths}");
        }
    }

    #[test]
    fn scales_spell_from_their_context_alone() {
        // ps13s1 without the prior: up, down and up again, the context is the scale itself
        let p = SpellParams {
            key_bonus: 0,
            run_min: 0,
            ..SpellParams::default()
        };
        for fifths in -7i32..=7 {
            let scale = major_scale(48 + pc_of(fifths) as u8);
            let mut melody = scale.clone();
            melody.extend(scale.iter().rev().skip(1));
            melody.extend(scale.iter().skip(1));
            let got = bare(&melody, fifths as i8, Mode::Major, &p);
            assert_eq!(got[..8], expected_major(fifths), "key {fifths}");
        }
    }

    #[test]
    fn octaves_follow_the_letter() {
        let p = SpellParams::default();
        // C# major: its leading tone B# lies in the octave below its C#
        let got = names(&[61, 63, 65, 66, 68, 70, 72, 73], 7, Mode::Major, &p);
        assert_eq!(
            got,
            ["cs4", "ds4", "es4", "fs4", "gs4", "as4", "bs4", "cs5"]
        );
        // Cb major: Cb5 is MIDI 71
        let got = names(&[71, 73, 75, 76, 78, 80, 82, 83], -7, Mode::Major, &p);
        assert_eq!(
            got,
            ["cf5", "df5", "ef5", "ff5", "gf5", "af5", "bf5", "cf6"]
        );
    }

    #[test]
    fn harmonic_minor_keeps_its_leading_tone() {
        let p = SpellParams::default();
        // A minor: G#, not Ab
        let got = bare(
            &[69, 71, 72, 74, 76, 77, 80, 81, 80, 76],
            0,
            Mode::Minor,
            &p,
        );
        assert_eq!(got, ["a", "b", "c", "d", "e", "f", "gs", "a", "gs", "e"]);
        // G# minor (five sharps): the leading tone is F double sharp
        let got = bare(
            &[68, 70, 71, 73, 75, 76, 79, 80, 79, 75],
            5,
            Mode::Minor,
            &p,
        );
        assert_eq!(
            got,
            ["gs", "as", "b", "cs", "ds", "e", "fss", "gs", "fss", "ds"]
        );
    }

    #[test]
    fn diminished_seventh_in_minor() {
        let p = SpellParams::default();
        // C minor (three flats): i, vii°7 = B D F Ab, i
        let mut m = vec![60, 63, 67, 72, 67, 63];
        m.extend([71, 74, 77, 80, 77, 74, 71]);
        m.extend([72, 67, 63, 60]);
        assert_eq!(bare(&m, -3, Mode::Minor, &p)[6..10], ["b", "d", "f", "af"]);
        // A minor: G# B D F, not Ab
        let mut m = vec![69, 72, 76, 81, 76, 72];
        m.extend([68, 71, 74, 77, 74, 71, 68]);
        m.extend([69, 64, 60, 57]);
        assert_eq!(bare(&m, 0, Mode::Minor, &p)[6..10], ["gs", "b", "d", "f"]);
        // F# minor: E# G# B D
        let mut m = vec![66, 69, 73, 78, 73, 69];
        m.extend([65, 68, 71, 74, 71, 68, 65]);
        m.extend([66, 61, 57, 54]);
        assert_eq!(bare(&m, 3, Mode::Minor, &p)[6..10], ["es", "gs", "b", "d"]);
    }

    #[test]
    fn chromatic_runs_go_up_with_sharps_and_down_with_flats() {
        // the run rule, switched on (the import leaves it off, see RUN_MIN)
        let p = SpellParams {
            run_min: 3,
            ..SpellParams::default()
        };
        // C major: the tonic triad, the chromatic scale up an octave and down again
        let mut m = vec![60, 64, 67, 64];
        m.extend(60..=72);
        m.extend((60..72).rev());
        let got = bare(&m, 0, Mode::Major, &p);
        let up = [
            "c", "cs", "d", "ds", "e", "f", "fs", "g", "gs", "a", "as", "b", "c",
        ];
        let down = [
            "b", "bf", "a", "af", "g", "gf", "f", "e", "ef", "d", "df", "c",
        ];
        assert_eq!(got[4..17], up);
        assert_eq!(got[17..], down);
        // a note where the run turns keeps the spelling of the run it ends
        let got = bare(
            &[60, 64, 67, 60, 61, 62, 63, 62, 61, 60],
            0,
            Mode::Major,
            &p,
        );
        assert_eq!(got[3..], ["c", "cs", "d", "ds", "d", "df", "c"]);
        // white keys are left to the context: F major going down C B Bb A keeps B natural
        let got = bare(&[65, 69, 72, 71, 70, 69, 65], -1, Mode::Major, &p);
        assert_eq!(got, ["f", "a", "c", "b", "bf", "a", "f"]);
        // the key's own black keys stay: D major going down D C# C keeps C#
        let got = bare(&[62, 66, 69, 62, 61, 60], 2, Mode::Major, &p);
        assert_eq!(got[3..], ["d", "cs", "c"]);
    }

    #[test]
    fn chromatic_scales_with_the_import_defaults() {
        // the run rule is off; every note still sounds its key and nothing gets a double
        // accidental in a chromatic scale over a C major context
        let p = SpellParams::default();
        let mut m = vec![60, 64, 67, 72, 67, 64];
        m.extend(60..=72);
        m.extend((60..72).rev());
        let got = bare(&m, 0, Mode::Major, &p);
        assert!(
            got.iter().all(|s| !s.ends_with("ss") && !s.ends_with("ff")),
            "{got:?}"
        );
        // the white keys keep their names
        for (s, k) in got.iter().zip(&m) {
            if matches!(k % 12, 0 | 2 | 4 | 5 | 7 | 9 | 11) {
                assert_eq!(s.len(), 1, "{s} for {k}");
            }
        }
    }

    #[test]
    fn the_minor_second_follows_its_context() {
        // pitch class 1 lies at both ends of C major's tonic window: its name comes from the
        // context. A major (V of ii): C#; D flat major (the Neapolitan): Db
        let p = SpellParams::default();
        let a_major = [60, 64, 67, 69, 73, 76, 73, 69, 74, 77, 74, 67, 60];
        assert_eq!(bare(&a_major, 0, Mode::Major, &p)[4], "cs");
        let neapolitan = [60, 64, 67, 61, 65, 68, 65, 61, 68, 67, 71, 74, 72];
        assert_eq!(bare(&neapolitan, 0, Mode::Major, &p)[3], "df");
    }

    #[test]
    fn the_run_rule_follows_one_voice_and_single_notes() {
        let p = SpellParams {
            run_min: 3,
            ..SpellParams::default()
        };
        // a semitone run spread over two voices is no run: D C# C in D major alternates voices
        let notes: Vec<Pitched> = [(62, 0, 0), (61, 1, 1), (60, 0, 2), (61, 1, 3)]
            .iter()
            .map(|&(key, voice, slot)| Pitched {
                key,
                fifths: 2,
                mode: Mode::Major,
                voice,
                slot,
            })
            .collect();
        assert_eq!(spell_fifths(&notes, &p), vec![2, 7, 0, 7]);
        // a chord in the middle breaks the run: C, [C# E], D in C major is no run
        let chord = |key, slot| Pitched {
            key,
            fifths: 0,
            mode: Mode::Major,
            voice: 0,
            slot,
        };
        let with_chord = [
            chord(60, 0),
            chord(61, 1),
            chord(64, 1),
            chord(62, 2),
            chord(63, 3),
        ];
        let as_run = [chord(60, 0), chord(61, 1), chord(62, 2), chord(63, 3)];
        let off = SpellParams { run_min: 0, ..p };
        // without the run the result equals the rule switched off
        assert_eq!(
            spell_fifths(&with_chord, &p),
            spell_fifths(&with_chord, &off)
        );
        assert_eq!(spell_fifths(&as_run, &p)[1], 7);
    }

    #[test]
    fn no_double_accidental_unless_the_line_of_fifths_needs_it() {
        let p = SpellParams::default();
        // D flat major with a D natural (V of ii): D natural, not E double flat
        let m = [61, 65, 68, 73, 70, 62, 65, 70, 68, 65, 61];
        assert_eq!(bare(&m, -5, Mode::Major, &p)[5], "d");
        // a plain C major tune with a raised fourth: F#, and no double accidental anywhere
        let got = bare(
            &[60, 62, 64, 66, 67, 69, 67, 66, 64, 62, 60],
            0,
            Mode::Major,
            &p,
        );
        assert_eq!(got[3], "fs");
        assert!(
            got.iter().all(|s| !s.ends_with("ss") && !s.ends_with("ff")),
            "{got:?}"
        );
        // the rule itself: a double flat gives way unless the context lies on its side
        assert_eq!(no_needless_double(-10, (10, -20)), 2); // Ebb near Bb -> D
        assert_eq!(no_needless_double(-10, (10, -80)), -10); // context around Fb: Ebb stays
        assert_eq!(no_needless_double(13, (10, 80)), 13); // G# minor: Fx stays
        assert_eq!(no_needless_double(13, (10, 0)), 1); // C major: Fx -> G
        assert_eq!(no_needless_double(6, (10, 0)), 6); // single accidentals untouched
    }

    #[test]
    fn key_changes_follow_the_signature() {
        // pitch class 1 is C# in D major and Db in Ab major
        let mut seq = seq_of(&[62, 66, 69, 73, 74, 73, 69, 66, 62], 2, Mode::Major);
        let second = seq_of(&[68, 72, 75, 73, 72, 68, 73, 77, 80], -4, Mode::Major);
        seq.extend(second.into_iter().map(|x| Pitched {
            slot: x.slot + 9,
            ..x
        }));
        let p = SpellParams {
            pre: 3,
            post: 4,
            ..SpellParams::default()
        };
        let fs = spell_fifths(&seq, &p);
        assert_eq!(fs[3], 7); // C#
        assert_eq!(fs[12], -5); // Db
    }

    #[test]
    fn small_inputs_and_windows() {
        let p = SpellParams::default();
        assert!(spell_fifths(&[], &p).is_empty());
        assert_eq!(names(&[61], -4, Mode::Major, &p), ["df4"]);
        assert_eq!(names(&[61], 3, Mode::Major, &p), ["cs4"]);
        // the extreme MIDI keys spell
        assert_eq!(names(&[0, 1, 126, 127], 0, Mode::Major, &p).len(), 4);
        // a context of the note alone
        let p0 = SpellParams {
            pre: 0,
            post: 1,
            ..p
        };
        assert_eq!(
            names(&[60, 62, 64], 0, Mode::Major, &p0),
            ["c4", "d4", "e4"]
        );
        // a key outside -7..=7 is clamped
        assert_eq!(names(&[61], 100, Mode::Major, &p), ["cs4"]);
    }

    #[test]
    fn every_spelling_sounds_its_key() {
        let p = SpellParams::default();
        let keys: Vec<u8> = (0..128u32).map(|i| ((i * 37 + 11) % 128) as u8).collect();
        for fifths in -7i8..=7 {
            for mode in [Mode::Major, Mode::Minor] {
                let seq: Vec<Pitched> = keys
                    .iter()
                    .enumerate()
                    .map(|(i, &key)| Pitched {
                        key,
                        fifths,
                        mode,
                        voice: (i % 3) as u32,
                        slot: i as u32,
                    })
                    .collect();
                for (&f, &k) in spell_fifths(&seq, &p).iter().zip(&keys) {
                    let s = spelled(k, f);
                    assert_eq!(crate::pitch::pitch_key(&s), i64::from(k));
                    assert!(s.halves.abs() <= 4);
                }
            }
        }
    }

    #[test]
    fn long_inputs_stay_linear() {
        let p = SpellParams::default();
        let seq: Vec<Pitched> = (0..200_000u32)
            .map(|i| Pitched {
                key: (40 + (i * 7) % 48) as u8,
                fifths: 0,
                mode: Mode::Major,
                voice: i % 4,
                slot: i / 4,
            })
            .collect();
        let t = std::time::Instant::now();
        assert_eq!(spell_fifths(&seq, &p).len(), seq.len());
        assert!(t.elapsed().as_secs() < 10);
    }

    fn qnote(part: u16, staff: u8, key: u8, on: Q) -> QNote {
        QNote {
            part,
            src: vec![0],
            key,
            on,
            off: on + Q::new(1, 4),
            group: 0,
            staff,
            voice: 1,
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

    fn key(pos: Q, staff: Option<u16>, fifths: i8, mode: Mode) -> KeyAt {
        KeyAt {
            pos,
            staff,
            fifths,
            mode,
        }
    }

    #[test]
    fn the_stage_spells_pitched_notes_and_leaves_drums() {
        let q = |n: i128| Q::new(n, 4);
        let mut notes = vec![
            qnote(0, 1, 66, q(0)),
            qnote(0, 1, 62, q(1)),
            qnote(0, 1, 69, q(2)),
            qnote(1, 1, 42, q(0)),
        ];
        notes[3].drum = Some("hh");
        let keys = [key(Q::ZERO, None, -6, Mode::Major)];
        spell(
            &mut notes,
            &keys,
            &|part, staff| part + u16::from(staff) - 1,
            &Params::DEFAULT,
        );
        // G flat major: pitch class 6 is G flat
        let s = notes[0].spelled.unwrap();
        assert_eq!((s.step, s.halves, s.octave), (Step::G, -2, 4));
        assert!(notes[1].spelled.is_some() && notes[2].spelled.is_some());
        assert_eq!(notes[3].spelled, None);
    }

    #[test]
    fn staves_with_their_own_keys() {
        // the same pitch class 6 on two staves: Gb under six flats, F# under two sharps
        let q = |n: i128| Q::new(n, 4);
        let mut notes = Vec::new();
        for (i, k) in [66u8, 70, 73, 66].iter().enumerate() {
            notes.push(qnote(0, 1, *k, q(i as i128)));
        }
        for (i, k) in [62u8, 66, 69, 66].iter().enumerate() {
            notes.push(qnote(0, 2, *k - 24, q(i as i128)));
        }
        let keys = [
            key(Q::ZERO, Some(0), -6, Mode::Major),
            key(Q::ZERO, Some(1), 2, Mode::Major),
        ];
        spell(
            &mut notes,
            &keys,
            &|_, staff| u16::from(staff) - 1,
            &Params::DEFAULT,
        );
        assert_eq!(notes[0].spelled.unwrap().step, Step::G);
        assert_eq!(notes[5].spelled.unwrap().step, Step::F);
    }

    #[test]
    fn the_key_in_effect() {
        let keys = [
            key(Q::new(1, 4), None, 2, Mode::Major),
            key(Q::new(1, 4), Some(1), -3, Mode::Minor),
            key(Q::int(2), None, 0, Mode::Major),
        ];
        // before the first key: the first one that applies
        assert_eq!(key_at(&keys, Q::ZERO, 0), (2, Mode::Major));
        assert_eq!(key_at(&keys, Q::ZERO, 1), (2, Mode::Major));
        // a staff's own key wins at its position
        assert_eq!(key_at(&keys, Q::new(1, 2), 1), (-3, Mode::Minor));
        assert_eq!(key_at(&keys, Q::new(1, 2), 0), (2, Mode::Major));
        // a later general key replaces it
        assert_eq!(key_at(&keys, Q::int(3), 1), (0, Mode::Major));
        assert_eq!(key_at(&[], Q::ZERO, 0), (0, Mode::Major));
    }

    #[test]
    fn graces_come_first_and_input_order_does_not_matter() {
        let q = |n: i128| Q::new(n, 8);
        let mut a = vec![
            qnote(0, 1, 60, q(0)),
            qnote(0, 1, 64, q(1)),
            qnote(0, 1, 63, q(2)),
            qnote(0, 1, 62, q(2)),
            qnote(0, 1, 60, q(3)),
        ];
        a[2].grace = true;
        let keys = [key(Q::ZERO, None, -3, Mode::Major)];
        let mut b: Vec<QNote> = a.iter().rev().cloned().collect();
        spell(&mut a, &keys, &|_, _| 0, &Params::DEFAULT);
        spell(&mut b, &keys, &|_, _| 0, &Params::DEFAULT);
        let sa: Vec<_> = a.iter().map(|n| n.spelled).collect();
        let mut sb: Vec<_> = b.iter().map(|n| n.spelled).collect();
        sb.reverse();
        assert_eq!(sa, sb);
        // E flat major: the grace 63 is E flat
        assert_eq!(a[2].spelled.unwrap().step, Step::E);
    }
}
