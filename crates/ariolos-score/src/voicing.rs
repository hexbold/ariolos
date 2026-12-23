//! `\invertChords n`, `\dropNote n` and `\raiseNote n`: chord notes moved by octaves
//! (Notation Reference 2.7.1 "Chord inversions and specific voicings"; the rules below were
//! checked against LilyPond 2.26's `\displayLilyMusic` output).
//!
//! Each acts on every chord of its music (not on single notes or `q`), and the notes keep
//! their written order. Notes are ranked by pitch (staff position, then alteration); a moved
//! note is compared by staff position only:
//! - `\invertChords n` (n > 0) moves the lowest note up until it is above the highest, n
//!   times; n < 0 moves the highest down until it is not above the lowest.
//! - `\dropNote n` moves the n-th note from the top down until it is not above the lowest.
//! - `\raiseNote n` moves the n-th note from the bottom up until it is above the highest.
//!
//! For `\dropNote` and `\raiseNote` a position below 1 counts from the other end (0 is the
//! last, -1 the one before); a position outside the chord changes nothing.

/// Largest accepted inversion count (a few octaves already leave the pitch range).
pub const MAX_INVERSIONS: i64 = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Voicing {
    Invert(i64),
    Drop(i64),
    Raise(i64),
}

impl Voicing {
    /// The function `name` (without backslash) with its number, if it is one of the three.
    pub fn from_command(name: &str, n: i64) -> Option<Voicing> {
        match name {
            "invertChords" if n.abs() <= MAX_INVERSIONS => Some(Voicing::Invert(n)),
            "dropNote" => Some(Voicing::Drop(n)),
            "raiseNote" => Some(Voicing::Raise(n)),
            _ => None,
        }
    }

    /// Is `name` (without backslash) one of the three functions?
    pub fn is_command(name: &str) -> bool {
        matches!(name, "invertChords" | "dropNote" | "raiseNote")
    }

    /// The octaves each note moves by. `notes` are (diatonic index, alteration) in written
    /// order: the diatonic index is octave * 7 + step, the alteration any comparable unit.
    pub fn shifts(self, notes: &[(i64, i64)]) -> Vec<i64> {
        let mut cur: Vec<(i64, i64)> = notes.to_vec();
        let mut shift = vec![0; notes.len()];
        if notes.is_empty() {
            return shift;
        }
        let up = |cur: &mut Vec<(i64, i64)>, shift: &mut Vec<i64>, i: usize| {
            let top = cur.iter().map(|p| p.0).max().unwrap_or(0);
            while cur[i].0 <= top {
                cur[i].0 += 7;
                shift[i] += 1;
            }
        };
        let down = |cur: &mut Vec<(i64, i64)>, shift: &mut Vec<i64>, i: usize| {
            let bottom = cur.iter().map(|p| p.0).min().unwrap_or(0);
            while cur[i].0 > bottom {
                cur[i].0 -= 7;
                shift[i] -= 1;
            }
        };
        match self {
            Voicing::Invert(n) => {
                for _ in 0..n.unsigned_abs().min(MAX_INVERSIONS.unsigned_abs()) {
                    let order = ranked(&cur);
                    if n > 0 {
                        up(&mut cur, &mut shift, order[0]);
                    } else {
                        down(&mut cur, &mut shift, order[order.len() - 1]);
                    }
                }
            }
            Voicing::Drop(n) | Voicing::Raise(n) => {
                let mut order = ranked(&cur);
                let drop = matches!(self, Voicing::Drop(_));
                if drop {
                    order.reverse();
                }
                let len = i64::try_from(order.len()).unwrap_or(i64::MAX);
                let idx = if n < 1 { n - 1 + len } else { n - 1 };
                let Some(&i) = usize::try_from(idx).ok().and_then(|k| order.get(k)) else {
                    return shift;
                };
                if drop {
                    down(&mut cur, &mut shift, i);
                } else {
                    up(&mut cur, &mut shift, i);
                }
            }
        }
        shift
    }
}

/// Note indices from the lowest pitch to the highest (written order among equal pitches).
fn ranked(notes: &[(i64, i64)]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..notes.len()).collect();
    order.sort_by_key(|&i| notes[i]);
    order
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (step letter index 0..6, alteration in semitones, octave) to the shift input.
    fn notes(ps: &[(i64, i64, i64)]) -> Vec<(i64, i64)> {
        ps.iter().map(|&(s, a, o)| (o * 7 + s, a)).collect()
    }

    const C: i64 = 0;
    const D: i64 = 1;
    const E: i64 = 2;
    const G: i64 = 4;
    const B: i64 = 6;

    #[test]
    fn inversions_follow_lilypond() {
        let ceg = notes(&[(C, 0, 4), (E, 0, 4), (G, 0, 4)]);
        assert_eq!(Voicing::Invert(1).shifts(&ceg), [1, 0, 0]);
        assert_eq!(Voicing::Invert(2).shifts(&ceg), [1, 1, 0]);
        assert_eq!(Voicing::Invert(4).shifts(&ceg), [2, 1, 1]);
        assert_eq!(Voicing::Invert(-1).shifts(&ceg), [0, 0, -1]);
        assert_eq!(Voicing::Invert(0).shifts(&ceg), [0, 0, 0]);
        // <c e' g''>: up past the highest; -2 lowers g'' then e'.
        let wide = notes(&[(C, 0, 3), (E, 0, 4), (G, 0, 5)]);
        assert_eq!(Voicing::Invert(1).shifts(&wide), [3, 0, 0]);
        assert_eq!(Voicing::Invert(-2).shifts(&wide), [0, -2, -3]);
        // A single-note chord moves up, not down.
        let c = notes(&[(C, 0, 4)]);
        assert_eq!(Voicing::Invert(1).shifts(&c), [1]);
        assert_eq!(Voicing::Invert(-1).shifts(&c), [0]);
        // Staff position decides the move, the alteration only the ranking:
        // <c' cs' e'> and <cs' c' e'> move c'; <cs' e' c''> 1 gives cs''', -1 gives c'.
        let ties = notes(&[(C, 1, 4), (C, 0, 4), (E, 0, 4)]);
        assert_eq!(Voicing::Invert(1).shifts(&ties), [0, 1, 0]);
        let cs = notes(&[(C, 1, 4), (E, 0, 4), (C, 0, 5)]);
        assert_eq!(Voicing::Invert(1).shifts(&cs), [2, 0, 0]);
        assert_eq!(Voicing::Invert(-1).shifts(&cs), [0, 0, -1]);
        // <c' bs e'>: bs is the lowest by staff position.
        let bs = notes(&[(C, 0, 4), (B, 1, 3), (E, 0, 4)]);
        assert_eq!(Voicing::Invert(1).shifts(&bs), [0, 1, 0]);
    }

    #[test]
    fn drop_and_raise_follow_lilypond() {
        let ceg = notes(&[(C, 0, 4), (E, 0, 4), (G, 0, 4)]);
        let cegb = notes(&[(C, 0, 4), (E, 0, 4), (G, 0, 4), (B, 0, 4)]);
        assert_eq!(Voicing::Drop(2).shifts(&cegb), [0, 0, -1, 0]);
        assert_eq!(Voicing::Drop(1).shifts(&ceg), [0, 0, -1]);
        assert_eq!(Voicing::Drop(3).shifts(&ceg), [0, 0, 0]);
        assert_eq!(Voicing::Drop(4).shifts(&ceg), [0, 0, 0]);
        assert_eq!(Voicing::Drop(0).shifts(&ceg), [0, 0, 0]);
        assert_eq!(Voicing::Drop(-1).shifts(&ceg), [0, -1, 0]);
        assert_eq!(Voicing::Drop(-2).shifts(&ceg), [0, 0, -1]);
        assert_eq!(Voicing::Drop(-3).shifts(&ceg), [0, 0, 0]);
        assert_eq!(Voicing::Raise(1).shifts(&ceg), [1, 0, 0]);
        assert_eq!(Voicing::Raise(3).shifts(&ceg), [0, 0, 1]);
        assert_eq!(Voicing::Raise(4).shifts(&ceg), [0, 0, 0]);
        assert_eq!(Voicing::Raise(0).shifts(&ceg), [0, 0, 1]);
        assert_eq!(Voicing::Raise(-1).shifts(&ceg), [0, 1, 0]);
        assert_eq!(Voicing::Raise(-2).shifts(&ceg), [1, 0, 0]);
        assert_eq!(Voicing::Raise(-3).shifts(&ceg), [0, 0, 0]);
        assert_eq!(
            Voicing::Raise(2).shifts(&cegb),
            [0, 1, 0, 0],
            "<c' e' g' b'> raises e' to e''"
        );
        // <c e' g''>: e' drops two octaves below c, c rises above g''.
        let wide = notes(&[(C, 0, 3), (E, 0, 4), (G, 0, 5)]);
        assert_eq!(Voicing::Drop(2).shifts(&wide), [0, -2, 0]);
        assert_eq!(Voicing::Raise(1).shifts(&wide), [3, 0, 0]);
        // <c' e' g' c''> drop 1: c'' stops on c'; <c' cs' e'> drop 2 leaves cs'.
        let octave = notes(&[(C, 0, 4), (E, 0, 4), (G, 0, 4), (C, 0, 5)]);
        assert_eq!(Voicing::Drop(1).shifts(&octave), [0, 0, 0, -1]);
        let cs = notes(&[(C, 0, 4), (C, 1, 4), (E, 0, 4)]);
        assert_eq!(Voicing::Drop(2).shifts(&cs), [0, 0, 0]);
        // <c' e' e'' g''> drop 2: e'' falls to e.
        let doubled = notes(&[(C, 0, 4), (E, 0, 4), (E, 0, 5), (G, 0, 5)]);
        assert_eq!(Voicing::Drop(2).shifts(&doubled), [0, 0, -2, 0]);
        // <cf' e' b> raise 1: b is the lowest by staff position.
        let cf = notes(&[(C, -1, 4), (E, 0, 4), (B, 0, 3)]);
        assert_eq!(Voicing::Raise(1).shifts(&cf), [0, 0, 1]);
        assert_eq!(Voicing::Drop(1).shifts(&notes(&[(D, 0, 4)])), [0]);
    }

    #[test]
    fn commands() {
        assert_eq!(
            Voicing::from_command("invertChords", -2),
            Some(Voicing::Invert(-2))
        );
        assert_eq!(Voicing::from_command("invertChords", 65), None);
        assert_eq!(Voicing::from_command("dropNote", 2), Some(Voicing::Drop(2)));
        assert_eq!(
            Voicing::from_command("raiseNote", 1),
            Some(Voicing::Raise(1))
        );
        assert_eq!(Voicing::from_command("transpose", 1), None);
        assert!(Voicing::is_command("dropNote") && !Voicing::is_command("drop"));
    }
}
