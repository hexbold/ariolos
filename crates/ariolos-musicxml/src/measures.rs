//! The score-wide measure grid: LilyPond keeps timing in the Score context, so `\time` and
//! `\partial` in any staff set the barlines of all staves.

use crate::error::{ExportError, R};
use crate::q::Q;
use crate::timeline::{RepeatEv, TimeSig, Timeline};

const MAX_MEASURES: usize = 200_000;

#[derive(Debug, Clone)]
pub struct Measure {
    pub number: i64,
    pub start: Q,
    pub end: Q,
    pub implicit: bool,
    pub time: TimeSig,
    /// The time signature is printed here (first measure or a change).
    pub show_time: bool,
    /// Measure position of `start` (non-zero in pickups, which end a full measure).
    pub pos_offset: Q,
    /// `\time` changes inside the measure (moment, signature), printed where they occur.
    pub mid_times: Vec<(Q, TimeSig)>,
    /// Cadenzas (`[on, off)`) inside the measure: their time does not advance the measure
    /// position.
    pub cadenzas: Vec<(Q, Q)>,
}

impl Measure {
    pub fn len(&self) -> R<Q> {
        self.end.sub(self.start)
    }

    /// The measure position at moment `t` of this measure: time since the start plus
    /// `pos_offset`, without cadenza time (it stands still in a cadenza).
    pub fn position(&self, t: Q) -> R<Q> {
        let mut pos = t.sub(self.start)?.add(self.pos_offset)?;
        for &(on, off) in &self.cadenzas {
            if on < t {
                pos = pos.sub(off.min(t).sub(on.max(self.start))?)?;
            }
        }
        Ok(pos)
    }

    /// Whether moment `t` lies in a cadenza.
    pub fn in_cadenza(&self, t: Q) -> bool {
        self.cadenzas.iter().any(|(on, off)| *on <= t && t < *off)
    }

    /// The time signature in force at moment `t` of this measure.
    pub fn sig_at(&self, t: Q) -> TimeSig {
        self.mid_times
            .iter()
            .rev()
            .find(|(m, _)| *m <= t)
            .map_or(self.time, |(_, s)| *s)
    }
}

pub fn sig_len(sig: TimeSig) -> R<Q> {
    Q::new(i128::from(sig.num), i128::from(sig.den))
}

const DEFAULT: TimeSig = TimeSig {
    num: 4,
    den: 4,
    numeric: false,
};

/// A measure being placed: where it starts and ends, its position offset (pickups and
/// continuations after a bar line inside a cadenza) and the cadenzas inside it.
struct Span {
    start: Q,
    stop: Q,
    implicit: bool,
    offset: Q,
    cadenzas: Vec<(Q, Q)>,
}

pub fn grid(tl: &Timeline) -> R<Vec<Measure>> {
    let mut times = tl.times.clone();
    times.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    let mut partials = tl.partials.clone();
    partials.sort_by_key(|a| a.0);
    let time_at = |m: Q| -> TimeSig {
        times
            .iter()
            .rev()
            .find(|(t, _, _)| *t <= m)
            .map(|(_, _, s)| *s)
            .unwrap_or(DEFAULT)
    };
    let cadenzas = tl.cadenzas();
    // Written bar lines end a measure only inside a cadenza or at its end.
    let mut bars: Vec<Q> = tl
        .barlines
        .iter()
        .map(|(t, _)| *t)
        .chain(tl.repeats.iter().filter_map(|(t, _, r)| {
            matches!(r, RepeatEv::Forward | RepeatEv::Backward(_)).then_some(*t)
        }))
        .collect();
    bars.sort_unstable();
    bars.dedup();
    let end = tl.end;
    let mut out: Vec<Measure> = Vec::new();
    let mut pos = Q::ZERO;
    let mut number = 1;
    let mut last_sig: Option<TimeSig> = None;
    let mut push = |out: &mut Vec<Measure>,
                    span: Span,
                    sig: TimeSig,
                    mid_times: Vec<(Q, TimeSig)>,
                    number: &mut i64|
     -> R<()> {
        if out.len() >= MAX_MEASURES {
            return Err(ExportError::limit("the score has too many measures"));
        }
        let show_time = last_sig != Some(sig);
        last_sig = Some(mid_times.last().map_or(sig, |(_, s)| *s));
        // A pickup is measure 0; the rest of a measure split by a bar line in a cadenza
        // keeps its measure's number.
        let n = match (span.implicit, out.is_empty()) {
            (false, _) => *number,
            (true, true) => 0,
            (true, false) => (*number - 1).max(0),
        };
        out.push(Measure {
            number: n,
            start: span.start,
            end: span.stop,
            implicit: span.implicit,
            time: sig,
            show_time,
            pos_offset: span.offset,
            mid_times,
            cadenzas: span.cadenzas,
        });
        if !span.implicit {
            *number += 1;
        }
        Ok(())
    };
    let plain = |start: Q, stop: Q| Span {
        start,
        stop,
        implicit: false,
        offset: Q::ZERO,
        cadenzas: Vec::new(),
    };
    if let Some((_, p)) = partials.iter().find(|(m, _)| m.is_zero()) {
        let sig = time_at(Q::ZERO);
        if *p < sig_len(sig)? && !p.is_zero() {
            let span = Span {
                implicit: true,
                offset: sig_len(sig)?.sub(*p)?,
                ..plain(Q::ZERO, *p)
            };
            push(&mut out, span, sig, Vec::new(), &mut number)?;
            pos = *p;
        }
    }
    // Measure position at `pos` (non-zero after a bar line inside a cadenza).
    let mut carried = Q::ZERO;
    // The previous measure ended at a bar line inside or at the end of a cadenza before its
    // position reached the measure's length: the bar goes on (cadenza time does not count,
    // so LilyPond starts no new bar number), also at position 0. LilyPond numbers a bar only
    // when the measure position comes round.
    let mut continues = false;
    while pos < end || out.is_empty() {
        let sig = time_at(pos);
        let len = sig_len(sig)?;
        let mut next = pos.add(len)?;
        let reach = pos.add(len.sub(carried)?)?;
        if carried > Q::ZERO || cadenzas.iter().any(|(on, off)| *off > pos && *on < reach) {
            let (mut span, after) = cadenza_span(pos, carried, len, &cadenzas, &bars, end)?;
            let stop = span.stop;
            if stop <= pos {
                return Err(ExportError::unsupported("unreadable cadenza timing"));
            }
            span.implicit |= continues;
            push(&mut out, span, sig, Vec::new(), &mut number)?;
            carried = if after >= len { Q::ZERO } else { after };
            continues = after < len;
            pos = stop;
            continue;
        }
        let implicit = std::mem::take(&mut continues);
        if let Some((m, p)) = partials
            .iter()
            .find(|(m, _)| *m > pos && *m < next && !m.is_zero())
        {
            // A mid-piece \partial ends the running measure early.
            push(&mut out, plain(pos, *m), sig, Vec::new(), &mut number)?;
            let sig2 = time_at(*m);
            let stop = m.add(*p)?;
            let span = Span {
                offset: sig_len(sig2)?.sub(*p)?.max(Q::ZERO),
                ..plain(*m, stop)
            };
            push(&mut out, span, sig2, Vec::new(), &mut number)?;
            pos = stop;
            continue;
        }
        if let Some((_, p)) = partials.iter().find(|(m, _)| *m == pos && !m.is_zero()) {
            let stop = pos.add(*p)?;
            let span = Span {
                offset: len.sub(*p)?.max(Q::ZERO),
                ..plain(pos, stop)
            };
            push(&mut out, span, sig, Vec::new(), &mut number)?;
            pos = stop;
            continue;
        }
        // A \time inside the bar (LilyPond warns) keeps the bar running until its position
        // reaches the new length. A bar already past that length ends at the change.
        let mut mid_times: Vec<(Q, TimeSig)> = Vec::new();
        let mut from = pos;
        while let Some(&(m, _, _)) = times.iter().find(|(m, _, _)| *m > from && *m < next) {
            let sig2 = time_at(m);
            let len2 = sig_len(sig2)?;
            if m.sub(pos)? >= len2 {
                next = m;
                break;
            }
            next = pos.add(len2)?;
            if mid_times.last().map_or(sig, |(_, s)| *s) != sig2 {
                mid_times.push((m, sig2));
            }
            from = m;
        }
        let span = Span {
            implicit,
            ..plain(pos, next)
        };
        push(&mut out, span, sig, mid_times, &mut number)?;
        pos = next;
        if end.is_zero() {
            break;
        }
    }
    Ok(out)
}

/// A measure that holds a cadenza or continues after a bar line written inside one, starting
/// at `start` with measure position `carried`. Cadenza time does not advance the position
/// (LilyPond's `timing` is off); a bar line written inside a cadenza or at its end ends the
/// measure there, and the measure position carries over. A cadenza at the end of the music
/// ends the last measure. Returns the measure and the position at its end.
fn cadenza_span(
    start: Q,
    carried: Q,
    len: Q,
    cadenzas: &[(Q, Q)],
    bars: &[Q],
    end: Q,
) -> R<(Span, Q)> {
    let mut t = start;
    let mut pos = carried;
    let mut inside = Vec::new();
    let stop = loop {
        let remaining = len.sub(pos)?.max(Q::ZERO);
        let reach = t.add(remaining)?;
        let full = cadenzas
            .iter()
            .find(|(_, off)| *off > t)
            .filter(|(on, _)| !remaining.is_zero() && (*on).max(t) < reach);
        let Some(&(on, off)) = full else {
            pos = len;
            break reach;
        };
        let from = on.max(t);
        pos = pos.add(from.sub(t)?)?;
        if let Some(&b) = bars
            .iter()
            .find(|b| **b > start && **b >= from && **b <= off)
        {
            if b > from {
                inside.push((from, b));
            }
            break b;
        }
        inside.push((from, off));
        t = off;
        if t >= end {
            break t;
        }
    };
    Ok((
        Span {
            start,
            stop,
            implicit: carried > Q::ZERO,
            offset: carried,
            cadenzas: inside,
        },
        pos,
    ))
}

/// Index of the measure containing moment `t` (the last measure for the end).
pub fn find(measures: &[Measure], t: Q) -> usize {
    match measures.binary_search_by(|m| {
        if t < m.start {
            std::cmp::Ordering::Greater
        } else if t >= m.end {
            std::cmp::Ordering::Less
        } else {
            std::cmp::Ordering::Equal
        }
    }) {
        Ok(i) => i,
        Err(i) => i.min(measures.len().saturating_sub(1)),
    }
}

/// Index of the measure that ends at or contains `t` (for things placed at a measure end).
pub fn find_ending(measures: &[Measure], t: Q) -> usize {
    let i = measures.partition_point(|m| m.end < t);
    match measures.get(i) {
        Some(m) if m.start < t => i,
        _ => find(measures, t),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_quick_search_finds_the_same_measure_as_a_walk() {
        let q = |n, d| Q::new(n, d).unwrap();
        let time = TimeSig {
            num: 4,
            den: 4,
            numeric: false,
        };
        // A pickup, full measures and one without length.
        let bars = [q(0, 1), q(1, 4), q(5, 4), q(5, 4), q(2, 1), q(3, 1)];
        let measures: Vec<Measure> = (bars.windows(2).enumerate())
            .map(|(i, bar)| Measure {
                number: i as i64,
                start: bar[0],
                end: bar[1],
                implicit: false,
                time,
                show_time: false,
                pos_offset: Q::ZERO,
                mid_times: Vec::new(),
                cadenzas: Vec::new(),
            })
            .collect();
        for eighths in -1..=26 {
            let t = q(eighths, 8);
            let walk = measures.iter().position(|m| m.start < t && t <= m.end);
            let expected = walk.unwrap_or_else(|| find(&measures, t));
            assert_eq!(find_ending(&measures, t), expected, "{t:?}");
        }
        assert_eq!(find_ending(&[], Q::ONE), 0);
    }
}
