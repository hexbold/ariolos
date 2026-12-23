//! Output layer for General MIDI sounds (MuseScore General): the loudness curve becomes note-on
//! velocities and, for sustained sounds (organs, bowed strings, voices, winds, brass, synth
//! leads and pads), expression (CC11) that follows the curve while notes are held, so a
//! crescendo on a long note is heard. Pianos, plucked and struck sounds and drums play by
//! velocity alone.
//!
//! CC11 can only attenuate and acts on the whole channel, so the part's notes are grouped into
//! cells: a cell ends where no note sounds on into the next onset (beyond the legato overlap of
//! slurred notes, so a slurred line is a cell per note). Inside a cell CC11 is the
//! loudness relative to the cell's loudest moment, and every note is struck with the velocity
//! that sounds at the curve's loudness under the CC11 in force (a General MIDI synthesizer
//! scales by velocity and CC11 alike). Held notes therefore follow the curve exactly, and a
//! note struck alone keeps its plain velocity. An accented note falls back from its struck
//! loudness to the curve within the accent decay (0.2 s).

use ariolos_musicxml::q::Q;
use ariolos_musicxml::ExportError;

use crate::dynamics::Curve;
use crate::perform::{PNote, LEGATO_OVERLAP};
use crate::unfold::Span;

type R<T> = Result<T, ExportError>;

/// CC11 is sampled every 1/64 whole note while a cell sounds.
const GRID: (i128, i128) = (1, 64);
/// Loudness ratio inside a cell below which its expression stays full (about half a decibel).
const FLAT: f64 = 1.03;
/// Most CC11 events of one performance.
pub const MAX_EVENTS: usize = 1_000_000;

/// General MIDI programs (0-based) whose notes sustain under the player's control.
pub fn sustained(program: u8) -> bool {
    matches!(program, 16..=23 | 40..=44 | 48..=54 | 56..=95 | 109..=111)
}

fn qf(q: Q) -> f64 {
    q.num() as f64 / q.den() as f64
}

/// Score moment of a performance moment.
fn score_time(spans: &[Span], p: Q) -> R<Q> {
    let i = spans.partition_point(|s| s.at <= p);
    let Some(s) = i.checked_sub(1).map(|i| &spans[i]) else {
        return Ok(p);
    };
    let t = s.from.add(p.sub(s.at)?)?;
    Ok(t.min(s.to))
}

/// CC11 changes (performance moment, value) from full expression for one part's notes, whose
/// velocities it adjusts; `curve` is the part's loudness.
pub fn realize(
    notes: &mut [&mut PNote],
    curve: &Curve,
    spans: &[Span],
    budget: &mut usize,
) -> R<Vec<(Q, u8)>> {
    notes.sort_by(|a, b| a.on.cmp(&b.on).then(a.pitch.cmp(&b.pitch)));
    let grid = Q::new(GRID.0, GRID.1)?;
    let eps = Q::new(1, 7680)?;
    let mut out: Vec<(Q, u8)> = Vec::new();
    // The channel starts at full expression.
    let mut last = 127u8;
    let mut i = 0;
    let overlap = Q::new(LEGATO_OVERLAP.0, LEGATO_OVERLAP.1)?;
    while i < notes.len() {
        // The cell: notes overlapping one another without a gap. A slurred note running into
        // the next by the legato overlap alone does not join it.
        let start = notes[i].on;
        let mut end = notes[i].off;
        let mut j = i + 1;
        while j < notes.len() && notes[j].on.add(overlap)? < end {
            end = end.max(notes[j].off);
            j += 1;
        }
        // The next cell takes over the controller at its first onset.
        if let Some(next) = notes.get(j) {
            end = end.min(next.on).max(start);
        }
        // Sample moments: the cell's start, its onsets and the grid inside it.
        let mut samples: Vec<Q> = notes[i..j].iter().map(|n| n.on).collect();
        let mut k = start.floor_div(grid)? + 1;
        loop {
            let g = grid.mul(Q::new(k, 1)?)?;
            if g >= end {
                break;
            }
            samples.push(g);
            k += 1;
            if samples.len() > MAX_EVENTS {
                return Err(ExportError::limit(
                    "the performance has too many controller changes",
                ));
            }
        }
        // Accented notes: struck above the curve, falling back to it.
        let accents: Vec<(Q, Q, f64)> = notes[i..j]
            .iter()
            .filter_map(|n| n.accent_until.map(|u| (n.on, u, f64::from(n.velocity))))
            .collect();
        samples.extend(accents.iter().map(|a| a.1).filter(|u| *u < end));
        samples.sort();
        samples.dedup();
        let mut loud: Vec<f64> = Vec::with_capacity(samples.len());
        for &p in &samples {
            let base = curve.loudness(score_time(spans, p)?).max(1.0);
            let mut l = base;
            for &(on, until, v) in &accents {
                if on <= p && p < until {
                    let x = qf(p.sub(on)?) / qf(until.sub(on)?);
                    l = l.max(v.max(1.0) * (base / v.max(1.0)).powf(x));
                }
            }
            loud.push(l);
        }
        let tail = curve.loudness(score_time(spans, end.sub(eps)?.max(start))?);
        let peak = loud.iter().copied().fold(tail.max(1.0), f64::max);
        let low = loud.iter().copied().fold(tail.max(1.0), f64::min);
        // A cell whose loudness hardly moves plays by velocity alone (full expression).
        let flat = peak / low < FLAT;
        let cc = |l: f64| {
            if flat {
                127
            } else {
                (127.0 * l / peak).round().clamp(1.0, 127.0) as u8
            }
        };
        for (&p, &l) in samples.iter().zip(&loud) {
            let v = cc(l);
            if v != last {
                if *budget == 0 {
                    return Err(ExportError::limit(
                        "the performance has too many controller changes",
                    ));
                }
                *budget -= 1;
                out.push((p, v));
                last = v;
            }
        }
        for n in notes[i..j].iter_mut() {
            let at = samples.partition_point(|s| *s < n.on);
            let c = cc(loud[at]);
            let v = f64::from(n.velocity) * 127.0 / f64::from(c);
            n.velocity = v.round().clamp(1.0, 127.0) as u8;
        }
        i = j;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sustained_programs() {
        for p in [19, 21, 40, 42, 48, 52, 56, 60, 68, 71, 73, 89] {
            assert!(sustained(p), "{p}");
        }
        for p in [0, 6, 11, 24, 32, 45, 46, 47, 55, 104, 114] {
            assert!(!sustained(p), "{p}");
        }
    }
}
