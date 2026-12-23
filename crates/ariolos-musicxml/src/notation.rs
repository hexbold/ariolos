//! Automatic beaming and printed accidentals for MusicXML. Written `beatBase`,
//! `beatStructure` and `beamExceptions` mean what the LilyPond Notation Reference defines
//! for them ("How automatic beaming works"). Where a score writes none, the default rules
//! below decide, a choice of this exporter; their beams equal LilyPond's default beams in
//! 2/8, 3/8, 4/8, 5/8, 6/8, 8/8, 9/8, 12/8, 3/4, 4/4 and 5/4.

use crate::error::R;
use crate::q::Q;
use crate::timeline::{BeatRule, TimeSig};

/// An explicit grouping gives lengths, so a boundary is a partial sum in whole units.
fn written_boundary(offset: Q, groups: &[i64]) -> bool {
    if offset.den() != 1 {
        return false;
    }
    let mut remaining = offset.num();
    for &width in groups {
        remaining -= i128::from(width);
        if remaining <= 0 {
            return remaining == 0;
        }
    }
    false
}

/// Default pulses inside a bar, as the engraver groups them: in short units dotted beats where
/// possible (including 3+2 and 3+3+2), otherwise pairs, the final three together in odd meters.
fn pulse_boundary(offset: Q, sig: TimeSig) -> bool {
    if offset.den() != 1 {
        return false;
    }
    let beat = offset.num();
    if sig.den < 8 {
        let dotted = sig.den == 4 && sig.num > 3 && sig.num.is_multiple_of(3);
        return !dotted || beat % 3 == 0;
    }
    if sig.num.is_multiple_of(3) || matches!(sig.num, 5 | 8) {
        return beat % 3 == 0;
    }
    beat % 2 == 0 && beat + 1 < i128::from(sig.num)
}

/// Does a beam whose shortest duration is `len` end at this measure position? Written
/// rules decide in the order the Notation Reference gives: the beam exception for this
/// length, else the one for the nearest longer length, else the beat structure. Without
/// written rules the default for the meter decides.
pub fn beam_ends_at(pos: Q, len: Q, sig: TimeSig, rule: Option<&BeatRule>) -> R<bool> {
    let custom_base = rule.and_then(|r| r.base);
    let base = custom_base.unwrap_or(Q::new(1, i128::from(sig.den))?);
    let groups = rule
        .and_then(|r| r.structure.as_deref())
        .filter(|g| !g.is_empty() && g.iter().all(|&n| n > 0));
    let count = groups.map_or(i64::from(sig.num), |g| g.iter().sum());
    let cycle = base.mul(Q::int(count))?;
    let cycles = Q::new(pos.floor_div(cycle)?, 1)?;
    let pos = pos.sub(cycle.mul(cycles)?)?;
    if pos.is_zero() {
        return Ok(true);
    }

    // Written exceptions replace automatic exceptions, even when explicitly empty.
    // Use the nearest specified duration at least as long as the shortest note.
    let exceptions = rule.and_then(|r| r.exceptions.as_deref());
    if let Some((unit, widths)) = exceptions.and_then(|rules| {
        rules
            .iter()
            .filter(|(unit, _)| *unit >= len)
            .min_by_key(|(unit, _)| *unit)
    }) {
        return Ok(written_boundary(pos.div(*unit)?, widths));
    }

    let offset = pos.div(base)?;
    if let Some(widths) = groups {
        // Restating the regular quarter beats of common time keeps its half-bar
        // eighth-note beams until the score clears the exceptions.
        let regular = sig.den == 4 && sig.num == 4 && widths == [1, 1, 1, 1];
        if !regular || custom_base.is_some() || exceptions.is_some() {
            return Ok(written_boundary(offset, widths));
        }
    }
    if exceptions.is_none() && custom_base.is_none() && sig.den <= 4 {
        // Only even eighths span beats. End dotted upbeats on the quarter.
        if len != Q::new(1, 8)? {
            return Ok(pos.mul(Q::int(4))?.den() == 1);
        }
        if sig.den == 4 && sig.num <= 4 {
            return Ok(sig.num == 4 && offset == Q::int(2));
        }
    }
    Ok(pulse_boundary(offset, sig))
}

/// Beam states of one beamed group, from each note's number of beams.
pub fn beam_states(counts: &[u32]) -> Vec<Vec<(u32, &'static str)>> {
    let mut out = Vec::with_capacity(counts.len());
    for (i, &count) in counts.iter().enumerate() {
        let prev = if i > 0 { counts[i - 1] } else { 0 };
        let next = counts.get(i + 1).copied().unwrap_or(0);
        let mut states = Vec::new();
        for level in 1..=count.min(8) {
            let state = match (prev >= level, next >= level) {
                (true, true) => "continue",
                (false, true) => "begin",
                (true, false) => "end",
                (false, false) => {
                    if i == 0 {
                        "forward hook"
                    } else {
                        "backward hook"
                    }
                }
            };
            states.push((level, state));
        }
        out.push(states);
    }
    out
}

/// Key alteration (quarter tones) of each step for a key signature.
pub fn key_alters(fifths: i32) -> [i8; 7] {
    let mut out = [0i8; 7];
    const SHARPS: [usize; 7] = [3, 0, 4, 1, 5, 2, 6];
    const FLATS: [usize; 7] = [6, 2, 5, 1, 4, 0, 3];
    if fifths > 0 {
        for s in SHARPS.iter().take(fifths.min(7) as usize) {
            out[*s] = 2;
        }
    } else if fifths < 0 {
        for s in FLATS.iter().take((-fifths).min(7) as usize) {
            out[*s] = -2;
        }
    }
    out
}

/// A Scheme datum of a `beamExceptions` alist; a dotted tail that is a list is spliced.
#[derive(Debug, PartialEq)]
enum Datum {
    Atom(String),
    List(Vec<Datum>),
    Pair(Box<Datum>, Box<Datum>),
}

/// `#'((end . (((1 . 8) . (3 3 2)) ((1 . 16) . (4 4 4 4)))))`: the `end` groups by note
/// length. None for anything else (LilyPond knows only `end` rules).
pub fn parse_exceptions_alist(text: &str) -> Option<Vec<(Q, Vec<i64>)>> {
    let body = text.trim().strip_prefix("#'")?;
    if body.len() > 4096 {
        return None;
    }
    let spaced = body.replace('(', " ( ").replace(')', " ) ");
    let tokens: Vec<&str> = spaced.split_whitespace().collect();
    let mut i = 0;
    let datum = read_datum(&tokens, &mut i, 0)?;
    if i != tokens.len() {
        return None;
    }
    let Datum::List(entries) = datum else {
        return None;
    };
    let mut out = Vec::new();
    for entry in entries {
        let Datum::List(items) = entry else {
            return None;
        };
        let (head, rules) = items.split_first()?;
        if *head != Datum::Atom("end".into()) {
            return None;
        }
        for rule in rules {
            let Datum::List(parts) = rule else {
                return None;
            };
            let (len, groups) = parts.split_first()?;
            let atom = |x: &Datum| match x {
                Datum::Atom(a) => a.parse::<i64>().ok().filter(|v| (1..=1024).contains(v)),
                _ => None,
            };
            // The note length as a rational (`1/8`) or, as in older documentation, a pair.
            let (n, d) = match len {
                Datum::Pair(n, d) => (atom(n)?, atom(d)?),
                Datum::Atom(a) => match a.split_once('/') {
                    Some((n, d)) => (atom(&Datum::Atom(n.into()))?, atom(&Datum::Atom(d.into()))?),
                    None => (atom(len)?, 1),
                },
                Datum::List(_) => return None,
            };
            let len = Q::new(i128::from(n), i128::from(d)).ok()?;
            let groups: Option<Vec<i64>> = groups.iter().map(atom).collect();
            out.push((len, groups.filter(|g| !g.is_empty() && g.len() <= 64)?));
        }
    }
    Some(out)
}

fn read_datum(tokens: &[&str], i: &mut usize, depth: usize) -> Option<Datum> {
    let t = *tokens.get(*i)?;
    *i += 1;
    match t {
        "(" if depth < 16 => {
            let mut items = Vec::new();
            loop {
                match *tokens.get(*i)? {
                    ")" => {
                        *i += 1;
                        return Some(Datum::List(items));
                    }
                    "." => {
                        *i += 1;
                        let tail = read_datum(tokens, i, depth + 1)?;
                        if tokens.get(*i) != Some(&")") {
                            return None;
                        }
                        *i += 1;
                        return match tail {
                            Datum::List(rest) => {
                                items.extend(rest);
                                Some(Datum::List(items))
                            }
                            atom if items.len() == 1 => {
                                Some(Datum::Pair(Box::new(items.remove(0)), Box::new(atom)))
                            }
                            _ => None,
                        };
                    }
                    _ => items.push(read_datum(tokens, i, depth + 1)?),
                }
            }
        }
        "(" | ")" | "." => None,
        atom => Some(Datum::Atom(atom.to_string())),
    }
}

/// `end` groups from the end positions of beams, as LilyPond's `\beamExceptions` builds
/// them: per closing note length, the distinct whole-number end positions in that unit,
/// sorted, as successive group sizes.
pub fn exceptions_from_ends(ends: &[(Q, Q)]) -> R<Vec<(Q, Vec<i64>)>> {
    let mut by_len: Vec<(Q, Vec<i128>)> = Vec::new();
    for &(len, end) in ends {
        let units = end.div(len)?;
        if units.den() != 1 || units.num() <= 0 {
            continue;
        }
        match by_len.iter_mut().find(|(l, _)| *l == len) {
            Some((_, v)) => v.push(units.num()),
            None => by_len.push((len, vec![units.num()])),
        }
    }
    let mut out = Vec::new();
    for (len, mut v) in by_len {
        v.sort_unstable();
        v.dedup();
        let mut prev = 0;
        let mut groups = Vec::new();
        for e in v {
            groups.push(i64::try_from(e - prev).unwrap_or(i64::MAX));
            prev = e;
        }
        out.push((len, groups));
    }
    Ok(out)
}

/// The printed sign of an alteration (quarter tones). `restore` is LilyPond's `restore-first`
/// (`extraNatural`): a natural before a sharp or flat that lessens a double; quarter-tone
/// signs have no such MusicXML value and print alone.
pub fn accidental_name(alter: i8, restore: bool) -> &'static str {
    match alter {
        0 => "natural",
        2 if restore => "natural-sharp",
        -2 if restore => "natural-flat",
        2 => "sharp",
        -2 => "flat",
        4 => "double-sharp",
        -4 => "flat-flat",
        1 => "quarter-sharp",
        -1 => "quarter-flat",
        3 => "three-quarters-sharp",
        _ => "three-quarters-flat",
    }
}

/// LilyPond's `extraNatural` (default on): a sign that keeps the direction of the alteration
/// in force (key or earlier note) but lessens it gets a natural first (`restore-first`).
pub fn restores_first(previous: i8, alter: i8) -> bool {
    alter != 0 && previous.signum() == alter.signum() && alter.abs() < previous.abs()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sig(num: u32, den: u32) -> TimeSig {
        TimeSig {
            num,
            den,
            numeric: false,
        }
    }

    #[test]
    fn four_four_eighths_beam_by_half_measure() {
        let e = Q::new(1, 8).unwrap();
        assert!(!beam_ends_at(Q::new(1, 4).unwrap(), e, sig(4, 4), None).unwrap());
        assert!(beam_ends_at(Q::new(1, 2).unwrap(), e, sig(4, 4), None).unwrap());
        let dotted = Q::new(3, 16).unwrap();
        assert!(beam_ends_at(Q::new(1, 4).unwrap(), dotted, sig(4, 4), None).unwrap());
        // Sixteenths fall back to the beat structure.
        let s = Q::new(1, 16).unwrap();
        assert!(beam_ends_at(Q::new(1, 4).unwrap(), s, sig(4, 4), None).unwrap());
    }

    #[test]
    fn automatic_beams_follow_the_meter_and_the_shortest_note() {
        // Boundary positions in denominator units, including the final bar line.
        let ends = |num, den, shortest| {
            let len = Q::new(1, shortest).unwrap();
            (1..=num)
                .filter(|&i| {
                    let pos = Q::new(i128::from(i), i128::from(den)).unwrap();
                    beam_ends_at(pos, len, sig(num, den), None).unwrap()
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(ends(2, 4, 8), [2]);
        assert_eq!(ends(3, 4, 8), [3]);
        assert_eq!(ends(3, 4, 16), [1, 2, 3]);
        assert_eq!(ends(6, 4, 8), [3, 6]);
        assert_eq!(ends(6, 4, 16), [1, 2, 3, 4, 5, 6]);
        assert_eq!(ends(3, 8, 8), [3]);
        assert_eq!(ends(5, 8, 8), [3, 5]);
        assert_eq!(ends(7, 8, 8), [2, 4, 7]);
        assert_eq!(ends(8, 8, 8), [3, 6, 8]);
        assert_eq!(ends(12, 8, 16), [3, 6, 9, 12]);
        assert_eq!(ends(11, 16, 32), [2, 4, 6, 8, 11]);
    }

    #[test]
    fn written_groups_replace_the_automatic_pulse_and_repeat() {
        let rule = BeatRule {
            structure: Some(vec![3, 2, 2]),
            ..BeatRule::default()
        };
        let ends = |n| {
            beam_ends_at(
                Q::new(n, 8).unwrap(),
                Q::new(1, 8).unwrap(),
                sig(7, 8),
                Some(&rule),
            )
            .unwrap()
        };
        assert_eq!(
            (0..=14).filter(|&n| ends(n)).collect::<Vec<_>>(),
            [0, 3, 5, 7, 10, 12, 14]
        );
    }

    #[test]
    fn written_exceptions_and_clearing() {
        let e = Q::new(1, 8).unwrap();
        let four = BeatRule {
            structure: Some(vec![1, 1, 1, 1]),
            ..BeatRule::default()
        };
        let q = Q::new(1, 4).unwrap();
        assert!(!beam_ends_at(q, e, sig(4, 4), Some(&four)).unwrap());
        let cleared = BeatRule {
            exceptions: Some(Vec::new()),
            ..four
        };
        assert!(beam_ends_at(q, e, sig(4, 4), Some(&cleared)).unwrap());
        let rule = BeatRule {
            exceptions: Some(vec![
                (e, vec![3, 3, 2]),
                (Q::new(1, 16).unwrap(), vec![4; 4]),
            ]),
            ..cleared
        };
        assert!(!beam_ends_at(q, e, sig(4, 4), Some(&rule)).unwrap());
        assert!(beam_ends_at(q, Q::new(1, 32).unwrap(), sig(4, 4), Some(&rule)).unwrap());
    }

    #[test]
    fn beam_exceptions_alists_and_end_positions() {
        let q = |n, d| Q::new(n, d).unwrap();
        assert_eq!(
            parse_exceptions_alist("#'((end . (((1 . 8) . (3 3 2)) ((1 . 16) . (4 4 4 4)))))"),
            Some(vec![(q(1, 8), vec![3, 3, 2]), (q(1, 16), vec![4, 4, 4, 4])])
        );
        // LilyPond 2.26 reads the length as a rational too.
        assert_eq!(
            parse_exceptions_alist("#'((end (1/8 2 2 2 2)))"),
            Some(vec![(q(1, 8), vec![2, 2, 2, 2])])
        );
        assert_eq!(
            parse_exceptions_alist("#'((end . ((1/8 . (3 3 2)))))"),
            Some(vec![(q(1, 8), vec![3, 3, 2])])
        );
        assert_eq!(parse_exceptions_alist("#'()"), Some(Vec::new()));
        assert_eq!(
            parse_exceptions_alist("#'((end . (((1 . 8) . (3 3 2))"),
            None
        );
        assert_eq!(
            parse_exceptions_alist("#'((beginning . (((1 . 8) . (2)))))"),
            None
        );
        // LilyPond: { 8[ 8 8] 8[ 8 8] | 8[ 8] } gives (1/8 2 1 3); { 16[ 8 8] } nothing.
        let e = q(1, 8);
        let ends = [(e, q(3, 8)), (e, q(6, 8)), (e, q(2, 8)), (e, q(5, 16))];
        assert_eq!(
            exceptions_from_ends(&ends).unwrap(),
            vec![(e, vec![2, 1, 3])]
        );
    }

    #[test]
    fn hooks_for_dotted_pairs() {
        assert_eq!(
            beam_states(&[1, 2]),
            vec![vec![(1, "begin")], vec![(1, "end"), (2, "backward hook")]]
        );
    }

    #[test]
    fn double_sharp_glyph_and_restored_singles() {
        assert_eq!(accidental_name(4, false), "double-sharp");
        assert_eq!(accidental_name(-4, false), "flat-flat");
        assert_eq!(accidental_name(2, true), "natural-sharp");
        assert_eq!(accidental_name(-2, true), "natural-flat");
        assert_eq!(accidental_name(1, true), "quarter-sharp");
    }

    #[test]
    fn restore_first_only_lessens_the_same_direction() {
        assert!(restores_first(4, 2));
        assert!(restores_first(-4, -2));
        assert!(restores_first(3, 1));
        assert!(restores_first(2, 1));
        assert!(!restores_first(4, -2));
        assert!(!restores_first(4, 0));
        assert!(!restores_first(2, 4));
        assert!(!restores_first(0, 2));
    }

    #[test]
    fn key_alterations() {
        assert_eq!(key_alters(2), [2, 0, 0, 2, 0, 0, 0]);
        assert_eq!(key_alters(-3), [0, 0, -2, 0, 0, -2, -2]);
    }
}
