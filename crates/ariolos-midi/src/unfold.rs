//! Repeats played out: the printed volta repeats of the timeline (the same repeat signs the
//! MusicXML shows) and `\repeat segno` (printed with D.C./D.S. marks, played alike) become a
//! list of spans of score time in playing order, as LilyPond's `\unfoldRepeats` plays them:
//! `\volta n` music inside a body or an alternative only on its passes. `\repeat unfold` and
//! `percent` are already written out in the timeline; text instructions (`\jump "D.C."`) and
//! manual segno or coda marks are not followed, as in LilyPond's MIDI. Manual repeat bar lines
//! (`\bar ".|:"`) repeat like a volta repeat, unlike LilyPond's MIDI, which plays them once.

use ariolos_musicxml::q::Q;
use ariolos_musicxml::timeline::{RepeatEv, Timeline};
use ariolos_musicxml::ExportError;

/// Most spans a performance may consist of.
pub const MAX_SPANS: usize = 100_000;

/// A stretch of score time `[from, to)` played starting at performance time `at`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub from: Q,
    pub to: Q,
    pub at: Q,
}

/// `\volta n` music: `[from, to)` played only on the listed passes.
type Skip = (Q, Q, Vec<u32>);

#[derive(Debug, Clone)]
struct Ending {
    numbers: Vec<u32>,
    start: Q,
    end: Option<Q>,
    children: Vec<Repeat>,
    voltas: Vec<Skip>,
}

#[derive(Debug, Clone)]
struct Repeat {
    start: Q,
    body_end: Option<Q>,
    times: Option<u32>,
    endings: Vec<Ending>,
    /// Repeats inside the body.
    children: Vec<Repeat>,
    /// `\volta n` music inside the body.
    voltas: Vec<Skip>,
    closed: bool,
}

impl Repeat {
    fn open(start: Q) -> Repeat {
        Repeat {
            start,
            body_end: None,
            times: None,
            endings: Vec::new(),
            children: Vec::new(),
            voltas: Vec::new(),
            closed: false,
        }
    }

    fn end(&self) -> Q {
        self.endings
            .last()
            .and_then(|e| e.end)
            .or(self.body_end)
            .unwrap_or(self.start)
    }

    fn passes(&self) -> u32 {
        let numbered = self
            .endings
            .iter()
            .flat_map(|e| e.numbers.iter().copied())
            .max()
            .unwrap_or(0);
        self.times.unwrap_or(2).max(numbered).clamp(1, 10_000)
    }
}

fn numbers(label: &str) -> Vec<u32> {
    label
        .split([',', ' ', '.'])
        .filter_map(|n| n.trim().parse().ok())
        .collect()
}

/// The repeat signs once each, in time order (staves that share a repeat all record it).
fn markers(tl: &Timeline) -> Vec<(Q, RepeatEv)> {
    let mut all: Vec<&(Q, usize, RepeatEv)> =
        tl.repeats.iter().chain(tl.segno_repeats.iter()).collect();
    all.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    let mut out: Vec<(Q, RepeatEv)> = Vec::new();
    for (t, _, ev) in all {
        if !out.iter().any(|(u, e)| u == t && e == ev) {
            out.push((*t, ev.clone()));
        }
    }
    out
}

/// Attaches a closed repeat to the innermost open repeat (its body or current ending) or to
/// the top level.
fn attach(stack: &mut [Repeat], top: &mut Vec<Repeat>, r: Repeat) {
    match stack.last_mut() {
        Some(parent) => match parent.endings.last_mut() {
            Some(e) if e.end.is_none() => e.children.push(r),
            _ => parent.children.push(r),
        },
        None => top.push(r),
    }
}

fn structure(tl: &Timeline) -> Vec<Repeat> {
    let mut top: Vec<Repeat> = Vec::new();
    let mut stack: Vec<Repeat> = Vec::new();
    for (t, ev) in markers(tl) {
        match ev {
            RepeatEv::Forward => stack.push(Repeat::open(t)),
            RepeatEv::Backward(times) => {
                let in_ending = stack
                    .last()
                    .is_some_and(|r| r.endings.last().is_some_and(|e| e.end == Some(t)));
                if in_ending {
                    if let Some(r) = stack.last_mut() {
                        r.times = r.times.or(times);
                    }
                    continue;
                }
                // A backward repeat without a forward one goes back to the end of the
                // previous repeat at this level, or to the start.
                let mut r = match stack.pop() {
                    Some(r) if r.endings.is_empty() => r,
                    Some(r) => {
                        stack.push(r);
                        continue;
                    }
                    None => {
                        let start = top.last().map_or(Q::ZERO, Repeat::end);
                        Repeat::open(start)
                    }
                };
                if t <= r.start {
                    continue;
                }
                r.body_end = Some(t);
                r.times = times;
                r.closed = true;
                attach(&mut stack, &mut top, r);
            }
            RepeatEv::EndingStart(label) => {
                let Some(r) = stack.last_mut() else { continue };
                if r.body_end.is_none() {
                    r.body_end = Some(t);
                }
                r.endings.push(Ending {
                    numbers: numbers(&label),
                    start: t,
                    end: None,
                    children: Vec::new(),
                    voltas: Vec::new(),
                });
            }
            RepeatEv::EndingStop(_) | RepeatEv::EndingDiscontinue(_) => {
                let last = matches!(ev, RepeatEv::EndingDiscontinue(_));
                let Some(r) = stack.last_mut() else { continue };
                if let Some(e) = r.endings.last_mut() {
                    if e.end.is_none() {
                        e.end = Some(t);
                    }
                }
                if last {
                    if let Some(mut r) = stack.pop() {
                        r.closed = true;
                        attach(&mut stack, &mut top, r);
                    }
                }
            }
        }
    }
    // Repeats left open by a missing sign play once, their nested repeats still count.
    while let Some(r) = stack.pop() {
        let mut children = r.children;
        for e in r.endings {
            children.extend(e.children);
        }
        for c in children {
            attach(&mut stack, &mut top, c);
        }
    }
    top.retain(|r| r.closed);
    let mut voltas: Vec<&Skip> = tl.volta_music.iter().filter(|v| v.0 < v.1).collect();
    voltas.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    voltas.dedup();
    for v in voltas {
        place(&mut top, v);
    }
    top
}

/// Gives `\volta n` music to the innermost repeat body or ending holding it.
fn place(repeats: &mut [Repeat], v: &Skip) -> bool {
    for r in repeats.iter_mut() {
        if v.0 < r.start || v.1 > r.end() {
            continue;
        }
        let body_end = r.body_end.unwrap_or(r.start);
        if v.1 <= body_end {
            if !place(&mut r.children, v) {
                r.voltas.push(v.clone());
            }
            return true;
        }
        for e in r.endings.iter_mut() {
            if v.0 >= e.start && e.end.is_some_and(|end| v.1 <= end) {
                if !place(&mut e.children, v) {
                    e.voltas.push(v.clone());
                }
                return true;
            }
        }
    }
    false
}

/// Most nested passes walked while unfolding (empty repeats push no span).
const MAX_WORK: usize = 1_000_000;

struct Out {
    spans: Vec<(Q, Q)>,
    work: usize,
}

impl Out {
    fn push(&mut self, from: Q, to: Q) -> Result<(), ExportError> {
        if to <= from {
            return Ok(());
        }
        if let Some(last) = self.spans.last_mut() {
            if last.1 == from {
                last.1 = to;
                return Ok(());
            }
        }
        if self.spans.len() >= MAX_SPANS {
            return Err(ExportError::limit("the repeats unfold too often"));
        }
        self.spans.push((from, to));
        Ok(())
    }

    /// `[from, to)` on pass `pass`, leaving out the `\volta` music of other passes.
    fn play_pass(
        &mut self,
        from: Q,
        to: Q,
        children: &[Repeat],
        voltas: &[Skip],
        pass: u32,
    ) -> Result<(), ExportError> {
        let mut cursor = from;
        for (a, b, passes) in voltas {
            if passes.contains(&pass) || *b <= cursor || *a >= to {
                continue;
            }
            self.play(cursor, (*a).max(cursor), children)?;
            cursor = (*b).min(to);
        }
        self.play(cursor, to, children)
    }

    fn play(&mut self, from: Q, to: Q, children: &[Repeat]) -> Result<(), ExportError> {
        self.work += 1;
        if self.work > MAX_WORK {
            return Err(ExportError::limit("the repeats unfold too often"));
        }
        let mut cursor = from;
        for r in children {
            if r.start < cursor || r.end() > to {
                continue;
            }
            self.push(cursor, r.start)?;
            self.repeat(r)?;
            cursor = r.end();
        }
        self.push(cursor, to)
    }

    fn repeat(&mut self, r: &Repeat) -> Result<(), ExportError> {
        let body_end = r.body_end.unwrap_or(r.start);
        let passes = r.passes();
        let k = r.endings.len() as u32;
        for pass in 1..=passes {
            self.play_pass(r.start, body_end, &r.children, &r.voltas, pass)?;
            if k == 0 {
                continue;
            }
            // The ending numbered for this pass; unnumbered passes take the first ending
            // until only one pass per remaining ending is left (LilyPond's rule).
            let idx = r
                .endings
                .iter()
                .position(|e| e.numbers.contains(&pass))
                .unwrap_or_else(|| {
                    pass.saturating_sub(passes.saturating_sub(k) + 1).min(k - 1) as usize
                });
            let e = &r.endings[idx];
            self.play_pass(
                e.start,
                e.end.unwrap_or(e.start),
                &e.children,
                &e.voltas,
                pass,
            )?;
        }
        Ok(())
    }
}

/// The performance of score time `[0, end)` as spans. Without repeats this is one span.
pub fn spans(tl: &Timeline, end: Q) -> Result<Vec<Span>, ExportError> {
    let top = structure(tl);
    let mut out = Out {
        spans: Vec::new(),
        work: 0,
    };
    out.play(Q::ZERO, end, &top)?;
    let mut at = Q::ZERO;
    let mut result = Vec::with_capacity(out.spans.len());
    for (from, to) in out.spans {
        result.push(Span { from, to, at });
        at = at.add(to.sub(from)?)?;
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(n: i64) -> Q {
        Q::int(n)
    }

    fn tl(end: i64, repeats: Vec<(i64, RepeatEv)>) -> Timeline {
        Timeline {
            end: q(end),
            repeats: repeats
                .into_iter()
                .enumerate()
                .map(|(i, (t, e))| (q(t), i, e))
                .collect(),
            ..Timeline::default()
        }
    }

    fn plain(spans: &[Span]) -> Vec<(i64, i64)> {
        spans
            .iter()
            .map(|s| (s.from.num() as i64, s.to.num() as i64))
            .collect()
    }

    #[test]
    fn no_repeats_is_one_span() {
        assert_eq!(plain(&spans(&tl(5, vec![]), q(5)).unwrap()), vec![(0, 5)]);
    }

    #[test]
    fn simple_and_counted_repeats() {
        let t = tl(
            4,
            vec![(1, RepeatEv::Forward), (2, RepeatEv::Backward(Some(3)))],
        );
        assert_eq!(
            plain(&spans(&t, t.end).unwrap()),
            vec![(0, 2), (1, 2), (1, 4)]
        );
        // A backward sign alone goes back to the start.
        let t = tl(3, vec![(2, RepeatEv::Backward(None))]);
        assert_eq!(plain(&spans(&t, t.end).unwrap()), vec![(0, 2), (0, 3)]);
    }

    #[test]
    fn alternatives_follow_their_numbers() {
        let t = tl(
            6,
            vec![
                (0, RepeatEv::Forward),
                (2, RepeatEv::EndingStart("1".into())),
                (3, RepeatEv::EndingStop("1".into())),
                (3, RepeatEv::Backward(None)),
                (3, RepeatEv::EndingStart("2".into())),
                (4, RepeatEv::EndingDiscontinue("2".into())),
            ],
        );
        let s = spans(&t, t.end).unwrap();
        assert_eq!(plain(&s), vec![(0, 3), (0, 2), (3, 6)]);
        assert_eq!(s[2].at, q(5));
    }

    #[test]
    fn duplicated_signs_count_once() {
        let t = tl(
            3,
            vec![
                (0, RepeatEv::Forward),
                (1, RepeatEv::Backward(None)),
                (0, RepeatEv::Forward),
                (1, RepeatEv::Backward(None)),
            ],
        );
        assert_eq!(plain(&spans(&t, t.end).unwrap()), vec![(0, 1), (0, 3)]);
    }

    #[test]
    fn unfolding_is_bounded() {
        let mut reps = Vec::new();
        for i in 0..20 {
            reps.push((2 * i, RepeatEv::Forward));
            reps.push((2 * i + 1, RepeatEv::Backward(Some(10_000))));
        }
        let t = tl(40, reps);
        assert_eq!(spans(&t, t.end).unwrap_err().code(), "export_limit");
    }
}
