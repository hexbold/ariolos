//! The loudness curve of each staff, in velocity units over score time, neutral to the sound
//! that plays it: marks set a level, `sf`-type marks (relative to the level: an `sf` in `p` is
//! softer than one in `f`) and `fp` accent the moment they are written at, hairpins and
//! `cresc.`/`dim.` (also in words such as `sempre cresc.`, `calando`, or as text spans) move the
//! level smoothly (evenly in decibels) from their start to their end (the next dynamic, `\!`
//! or the next hairpin), towards the next dynamic if it follows soon and goes their way, else
//! by one step. A dynamic marked `subito` is never a hairpin's target. The level table
//! (`ariolos_musicxml::playback`, shared with the MusicXML's `<sound dynamics>`), the step and
//! the accent decay are scaled by the [`Strength`] options.
//!
//! Dynamics belong to the staff they are written in; at moments where a staff has none of its
//! own it follows the other staves of its part (a piano part marked in the upper staff only,
//! or in the lower one only now and then).

use std::collections::{HashMap, HashSet};

use ariolos_musicxml::playback::{dynamic, Dyn, DEFAULT_LEVEL};
use ariolos_musicxml::q::Q;
use ariolos_musicxml::timeline::{
    Anchor, DirEv, DirKind, DynPart, Side, StaffId, TextRun, Timeline,
};

use crate::options::Strength;
use crate::tempo::{self, Folded};
use crate::words::{self, DynWord};

/// Level change of a hairpin that does not end at a dynamic in its direction, in decibels.
const HAIRPIN_STEP_DB: f64 = 4.0;
/// An accent stands at least this much above the level.
const ACCENT_MIN: f64 = 12.0;
/// An accent's loudness falls back to the level within this many seconds.
pub(crate) const ACCENT_DECAY_SECONDS: f64 = 0.2;
const FLOOR: f64 = 6.0;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Mark {
    Dyn(Dyn),
    Cresc,
    Dim,
    Stop,
    Subito,
}

fn dyn_word(runs: &[TextRun]) -> Option<DynWord> {
    let text: String = runs.iter().map(|r| format!("{} ", r.text)).collect();
    words::dynamic_word(&words::tokens(&text))
}

fn mark_of(d: &DirEv) -> Option<Mark> {
    match &d.kind {
        DirKind::Dynamic(name) => dynamic(name).map(Mark::Dyn),
        // A dynamic inside a markup (`p dolce`) plays like the dynamic.
        DirKind::DynamicText { parts, .. } => parts.iter().find_map(|p| match p {
            DynPart::Dynamic(name) => dynamic(name).map(Mark::Dyn),
            DynPart::Words(_) => None,
        }),
        DirKind::Wedge {
            ty: "crescendo", ..
        } => Some(Mark::Cresc),
        DirKind::Wedge {
            ty: "diminuendo", ..
        } => Some(Mark::Dim),
        DirKind::Wedge { ty: "stop", .. } | DirKind::Dashes(Side::Stop) => Some(Mark::Stop),
        DirKind::Words(runs) => match dyn_word(runs)? {
            DynWord::Cresc => Some(Mark::Cresc),
            DynWord::Dim => Some(Mark::Dim),
            DynWord::Subito => Some(Mark::Subito),
        },
        // `cresc. - - -` as a text span: from its start to its end.
        DirKind::TextSpan { side, words } => match (side, dyn_word(words)?) {
            (Side::Start, DynWord::Cresc) => Some(Mark::Cresc),
            (Side::Start, DynWord::Dim) => Some(Mark::Dim),
            (Side::Stop, DynWord::Cresc | DynWord::Dim) => Some(Mark::Stop),
            _ => None,
        },
        _ => None,
    }
}

#[derive(Debug, Clone, Copy)]
struct Seg {
    start: Q,
    /// End of a ramp; `None` for a constant level.
    end: Option<Q>,
    from: f64,
    to: f64,
}

#[derive(Debug, Clone, Copy)]
struct Accent {
    at: Q,
    value: f64,
    /// The loudness is back at the level here.
    until: Q,
}

#[derive(Debug, Clone, Default)]
pub struct Curve {
    segs: Vec<Seg>,
    /// Sorted by moment.
    attacks: Vec<Accent>,
}

fn ratio(t: Q, a: Q, b: Q) -> f64 {
    let (Ok(num), Ok(den)) = (t.sub(a), b.sub(a)) else {
        return 1.0;
    };
    let f = |q: Q| q.num() as f64 / q.den() as f64;
    let d = f(den);
    if d <= 0.0 {
        1.0
    } else {
        (f(num) / d).clamp(0.0, 1.0)
    }
}

/// Evenly in decibels from `a` to `b` (velocity maps to decibels logarithmically).
fn blend(a: f64, b: f64, x: f64) -> f64 {
    let (a, b) = (a.max(1.0), b.max(1.0));
    a * (b / a).powf(x)
}

struct Scale {
    s: Strength,
}

impl Scale {
    /// A written level with the dynamic range applied (in decibels around mezzo-forte).
    fn level(&self, v: f64) -> f64 {
        (DEFAULT_LEVEL * (v.max(1.0) / DEFAULT_LEVEL).powf(self.s.dynamic_range)).clamp(1.0, 127.0)
    }

    /// The accent velocity of a mark of nominal velocity `a` over `level`.
    fn accent(&self, a: f64, level: f64) -> f64 {
        self.accent_over(self.level(a), level)
    }

    /// The accent velocity `a` (already scaled) over `level`, by the accent strength.
    fn accent_over(&self, a: f64, level: f64) -> f64 {
        let a = a.max(level + ACCENT_MIN * self.s.dynamic_range.max(0.5));
        (level + (a - level) * self.s.accents).clamp(1.0, 127.0)
    }

    /// Velocity factor of a hairpin's own step.
    fn step(&self) -> f64 {
        10f64.powf(HAIRPIN_STEP_DB * self.s.hairpins * self.s.dynamic_range / 40.0)
    }
}

impl Curve {
    fn build(
        mut marks: Vec<(Q, usize, Mark)>,
        end: Q,
        strength: Strength,
        decay: &dyn Fn(Q) -> Q,
    ) -> Curve {
        let sc = Scale { s: strength };
        marks.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
        let subito: Vec<Q> = marks
            .iter()
            .filter(|m| m.2 == Mark::Subito)
            .map(|m| m.0)
            .collect();
        let mut c = Curve::default();
        let mut level = sc.level(DEFAULT_LEVEL);
        let mut i = 0;
        while i < marks.len() {
            let (t, _, m) = marks[i];
            match m {
                Mark::Dyn(Dyn::Level(v)) => {
                    level = sc.level(v);
                    c.flat(t, level);
                }
                Mark::Dyn(Dyn::Attack(r, cap)) => {
                    let a = (level * r).min(sc.level(cap));
                    c.accent(t, sc.accent_over(a, level), decay(t))
                }
                Mark::Dyn(Dyn::AttackThen(a, v)) => {
                    level = sc.level(v);
                    c.accent(t, sc.accent(a, level), decay(t));
                    c.flat(t, level);
                }
                Mark::Stop | Mark::Subito => {}
                Mark::Cresc | Mark::Dim => {
                    let up = m == Mark::Cresc;
                    let stop = marks[i + 1..]
                        .iter()
                        .find(|(u, _, n)| {
                            *u > t && !matches!(n, Mark::Dyn(Dyn::Attack(..)) | Mark::Subito)
                        })
                        .copied();
                    let t1 = stop.map_or(end, |s| s.0);
                    // The target: the next level-setting dynamic if it follows soon, goes the
                    // hairpin's way and is not marked subito, else one step.
                    let horizon = t1.add(t1.sub(t).unwrap_or(Q::ZERO)).unwrap_or(t1);
                    let next = marks[i + 1..].iter().find_map(|(u, _, n)| match n {
                        Mark::Dyn(Dyn::Level(v)) | Mark::Dyn(Dyn::AttackThen(_, v))
                            if *u >= t1 && *u <= horizon && !subito.contains(u) =>
                        {
                            Some(sc.level(*v))
                        }
                        _ => None,
                    });
                    let target = match next {
                        Some(v) if (up && v > level) || (!up && v < level) => v,
                        _ if up => (level * sc.step()).min(127.0),
                        _ => (level / sc.step()).max(FLOOR.min(level)),
                    };
                    if t1 > t {
                        c.segs.push(Seg {
                            start: t,
                            end: Some(t1),
                            from: level,
                            to: target,
                        });
                        level = target;
                    }
                }
            }
            i += 1;
        }
        c.attacks.sort_by_key(|a| a.at);
        c
    }

    fn flat(&mut self, t: Q, v: f64) {
        self.segs.push(Seg {
            start: t,
            end: None,
            from: v,
            to: v,
        });
    }

    fn accent(&mut self, t: Q, value: f64, len: Q) {
        let until = t.add(len).unwrap_or(t);
        self.attacks.push(Accent {
            at: t,
            value,
            until,
        });
    }

    /// The level at moment `t`; a mark at `t` already applies.
    pub fn level(&self, t: Q) -> f64 {
        let idx = self.segs.partition_point(|s| s.start <= t);
        let Some(s) = idx.checked_sub(1).map(|i| self.segs[i]) else {
            return DEFAULT_LEVEL;
        };
        match s.end {
            Some(e) if t < e => blend(s.from, s.to, ratio(t, s.start, e)),
            _ => s.to,
        }
    }

    /// The accent velocity of a `sf`-type mark at exactly `t`.
    pub fn attack(&self, t: Q) -> Option<f64> {
        let lo = self.attacks.partition_point(|a| a.at < t);
        self.attacks[lo..]
            .iter()
            .take_while(|a| a.at == t)
            .map(|a| a.value)
            .fold(None, |m, a| Some(m.map_or(a, |x: f64| x.max(a))))
    }

    /// The sounding loudness at `t`: the level, with accents falling back to it.
    pub fn loudness(&self, t: Q) -> f64 {
        let level = self.level(t);
        let hi = self.attacks.partition_point(|a| a.at <= t);
        let mut out = level;
        for a in self.attacks[..hi].iter().rev().take(4) {
            if t < a.until {
                let x = ratio(t, a.at, a.until);
                out = out.max(blend(a.value, level, x));
            }
        }
        out
    }
}

/// The loudness curve of every staff; `strength` is per part.
pub fn curves(tl: &Timeline, strength: &[Strength], tempo: &Folded) -> Vec<Curve> {
    let mut own: HashMap<StaffId, Vec<(Q, usize, Mark)>> = HashMap::new();
    let mut order = 0usize;
    for voice in &tl.voices {
        for ev in &voice.events {
            for d in ev.dirs.iter().chain(ev.dirs_after.iter()) {
                if let Some(m) = mark_of(d) {
                    order += 1;
                    // a voice that visits the other staff brings its dynamics along
                    own.entry(voice.home)
                        .or_default()
                        .push((ev.onset, order, m));
                }
            }
        }
    }
    for part in &tl.parts {
        let mut dirs: Vec<_> = part.dirs.iter().collect();
        dirs.sort_by_key(|d| d.seq);
        for d in dirs {
            if let Some(m) = mark_of(&d.dir) {
                let Anchor::Time { staff, at, .. } = d.anchor;
                order += 1;
                own.entry(staff).or_default().push((at, order, m));
            }
        }
    }
    let decay = |t: Q| tempo::whole_notes(ACCENT_DECAY_SECONDS, tempo.at(t)).unwrap_or(Q::ZERO);
    let mut out = Vec::with_capacity(tl.staves.len());
    for (s, staff) in tl.staves.iter().enumerate() {
        // The staff's own marks, and those of the part's other staves at moments where it has
        // none (a piano part marked in one staff, or in each only now and then); marks
        // repeated in several staves count once.
        let mine: &[(Q, usize, Mark)] = own.get(&s).map_or(&[], |m| m.as_slice());
        let marked: HashSet<Q> = mine.iter().map(|m| m.0).collect();
        let mut marks: Vec<(Q, usize, Mark)> = mine.to_vec();
        let mut taken: HashMap<Q, Vec<Mark>> = HashMap::new();
        for &o in &tl.parts[staff.part].staves {
            if o == s {
                continue;
            }
            for m in own.get(&o).into_iter().flatten() {
                let seen = taken.entry(m.0).or_default();
                if !marked.contains(&m.0) && !seen.contains(&m.2) {
                    seen.push(m.2);
                    marks.push(*m);
                }
            }
        }
        let st = strength.get(staff.part).copied().unwrap_or_default();
        out.push(Curve::build(marks, tl.end, st, &decay));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(n: i64, d: i64) -> Q {
        Q::new(i128::from(n), i128::from(d)).unwrap()
    }

    fn build(marks: Vec<(Q, usize, Mark)>, end: Q) -> Curve {
        Curve::build(marks, end, Strength::default(), &|_| q(1, 16))
    }

    #[test]
    fn levels_and_hairpins() {
        let c = build(
            vec![
                (q(0, 1), 0, Mark::Dyn(Dyn::Level(52.0))),
                (q(1, 1), 1, Mark::Cresc),
                (q(2, 1), 2, Mark::Stop),
                (q(2, 1), 3, Mark::Dyn(Dyn::Level(94.0))),
            ],
            q(4, 1),
        );
        assert_eq!(c.level(q(1, 2)), 52.0);
        // Halfway in decibels: the geometric mean.
        assert!((c.level(q(3, 2)) - (52.0f64 * 94.0).sqrt()).abs() < 1e-9);
        assert_eq!(c.level(q(2, 1)), 94.0);
        assert_eq!(c.level(q(3, 1)), 94.0);
        let samples: Vec<f64> = (0..=16).map(|k| c.level(q(16 + k, 16))).collect();
        assert!(samples.windows(2).all(|w| w[0] < w[1]), "{samples:?}");
    }

    #[test]
    fn hairpin_without_target_moves_one_step() {
        let c = build(
            vec![(q(0, 1), 0, Mark::Dim), (q(1, 1), 1, Mark::Stop)],
            q(2, 1),
        );
        // Four decibels down: a quarter of a power of ten in velocity squared.
        let down = DEFAULT_LEVEL / 10f64.powf(0.1);
        assert!((c.level(q(1, 1)) - down).abs() < 1e-9);
    }

    #[test]
    fn subito_is_no_target() {
        let c = build(
            vec![
                (q(0, 1), 0, Mark::Dyn(Dyn::Level(52.0))),
                (q(0, 1), 1, Mark::Cresc),
                (q(1, 1), 2, Mark::Subito),
                (q(1, 1), 3, Mark::Dyn(Dyn::Level(94.0))),
            ],
            q(2, 1),
        );
        let step = 52.0 * 10f64.powf(0.1);
        assert!((c.level(q(1, 1).sub(q(1, 1000)).unwrap()) - step).abs() < 0.1);
        assert_eq!(c.level(q(1, 1)), 94.0);
    }

    #[test]
    fn accents_and_fp() {
        let c = build(
            vec![
                (q(0, 1), 0, Mark::Dyn(Dyn::Attack(1.5, 112.0))),
                (q(1, 1), 1, Mark::Dyn(Dyn::AttackThen(94.0, 52.0))),
            ],
            q(2, 1),
        );
        assert_eq!(c.attack(q(0, 1)), Some(112.0));
        assert_eq!(c.level(q(0, 1)), DEFAULT_LEVEL);
        assert_eq!(c.attack(q(1, 1)), Some(94.0));
        assert_eq!(c.level(q(3, 2)), 52.0);
        assert_eq!(c.attack(q(1, 2)), None);
        // The fp's loudness falls from the attack to p within the decay.
        assert_eq!(c.loudness(q(1, 1)), 94.0);
        let mid = c.loudness(q(33, 32));
        assert!(mid < 94.0 && mid > 52.0, "{mid}");
        assert_eq!(c.loudness(q(17, 16)), 52.0);
    }

    #[test]
    fn sforzando_is_relative_to_the_level() {
        let at = |v: f64| {
            build(
                vec![
                    (q(0, 1), 0, Mark::Dyn(Dyn::Level(v))),
                    (q(0, 1), 1, Mark::Dyn(Dyn::Attack(1.5, 112.0))),
                ],
                q(1, 1),
            )
            .attack(q(0, 1))
            .unwrap()
        };
        assert_eq!(at(52.0), 78.0);
        assert_eq!(at(94.0), 112.0);
        // At least the minimum accent over a very soft level.
        assert_eq!(at(18.0), 18.0 + ACCENT_MIN);
    }

    #[test]
    fn strength_scales_levels_steps_and_accents() {
        let s = Strength {
            dynamic_range: 0.5,
            hairpins: 2.0,
            accents: 0.0,
            expression: true,
        };
        let c = Curve::build(
            vec![
                (q(0, 1), 0, Mark::Dyn(Dyn::Level(52.0))),
                (q(0, 1), 1, Mark::Dyn(Dyn::Attack(1.5, 112.0))),
                (q(1, 1), 2, Mark::Cresc),
                (q(2, 1), 3, Mark::Stop),
            ],
            q(3, 1),
            s,
            &|_| q(1, 16),
        );
        // Half the range: half the decibels from mf; the doubled hairpin step halved again.
        let p = 80.0 * (52.0f64 / 80.0).sqrt();
        assert!((c.level(q(0, 1)) - p).abs() < 1e-9);
        assert_eq!(c.attack(q(0, 1)), Some(c.level(q(0, 1))));
        assert!((c.level(q(2, 1)) - p * 10f64.powf(0.1)).abs() < 1e-9);
    }
}
