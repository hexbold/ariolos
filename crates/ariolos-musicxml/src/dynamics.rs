//! The dynamics, hairpins, text crescendos and text spans of the engraving. The walk logs them
//! as each LilyPond Voice context receives them (`posts::DynEntry`), the note voice and the
//! spacer lines beside it in one Voice alike; here they are paired per context in time order,
//! as LilyPond's engravers pair them:
//!
//! - Dynamic_engraver: at a moment, a `\!`, an absolute dynamic or a new hairpin ends the
//!   hairpin or text crescendo started at an earlier moment (a `\!` at the moment of its own
//!   start ends nothing, a dynamic there is its left end). The first new one starts, another
//!   at that moment is dropped. One still open when the music ends is not printed
//!   ("unterminated crescendo").
//! - Dynamic_align_engraver: dynamics and hairpins that follow each other without a gap share
//!   one line (a DynamicLineSpanner). A hairpin, then the dynamics, join it at each moment; one
//!   with a side of its own (`^\f`, `_\<`) other than the line's starts a new line, while the
//!   running hairpin keeps that line going. A line still running when the music ends is not
//!   printed, with all on it: an unterminated hairpin takes the dynamics and hairpins of its
//!   line with it.
//! - Text_spanner_engraver: at a moment, `\stopTextSpan` ends the span started earlier, then
//!   `\startTextSpan` starts one unless one is still open ("already have a text spanner"). One
//!   still open at the end is not printed.

use std::collections::{BTreeMap, HashMap};

use ariolos_score::model::Dir;

use crate::posts::{DynEntry, DynRole};
use crate::q::Q;
use crate::timeline::*;

/// Time order of moments: grace notes before the note at their onset, in their order.
fn order((at, grace): (Q, usize)) -> (Q, bool, usize) {
    (at, grace == 0, grace)
}

/// Where a hairpin's stop is written: in place of the `\!` that ends it, or before the
/// dynamic or hairpin that does.
#[derive(Clone, Copy)]
enum Stop {
    Replaces(DynTag),
    Before(DynTag),
}

struct Spanner {
    start: DynTag,
    words: Option<DynTag>,
    /// The direction that ends it.
    ends_with: DirKind,
    /// Where that went, once it ended.
    stop: Option<Stop>,
}

#[derive(Clone, Copy)]
enum Member {
    Dynamic(DynTag),
    Spanner(usize),
}

struct Line {
    dir: Dir,
    members: Vec<Member>,
}

#[derive(Default)]
struct Fixes {
    /// Tagged directions written as these instead (none: left out).
    replace: HashMap<DynTag, Vec<DirEv>>,
    /// A direction written before a tagged one (a hairpin's stop).
    before: HashMap<DynTag, DirEv>,
}

impl Fixes {
    fn drop(&mut self, t: DynTag) {
        self.replace.insert(t, Vec::new());
    }

    fn drop_spanner(&mut self, s: &Spanner) {
        self.drop(s.start);
        if let Some(w) = s.words {
            self.drop(w);
        }
        match s.stop {
            Some(Stop::Replaces(t)) => self.drop(t),
            Some(Stop::Before(t)) => {
                self.before.remove(&t);
            }
            None => {}
        }
    }
}

fn stop_dir(kind: DirKind) -> DirEv {
    DirEv {
        kind,
        placement: None,
        src: None,
        tag: None,
    }
}

/// Pairs the logged directions of the timeline (`DirEv::tag`); `logs` holds each voice's
/// entries. The tags are cleared.
pub fn engrave(tl: &mut Timeline, logs: &[&[DynEntry]]) {
    let entry = |t: DynTag| logs.get(t.0).and_then(|l| l.get(t.1));
    let mut tags: Vec<DynTag> = Vec::new();
    for voice in &tl.voices {
        for ev in &voice.events {
            tags.extend(ev.dirs.iter().filter_map(|d| d.tag));
        }
    }
    for part in &tl.parts {
        tags.extend(part.dirs.iter().filter_map(|d| d.dir.tag));
    }
    if tags.is_empty() {
        return;
    }
    tags.sort_unstable();
    tags.dedup();
    let mut words_of: HashMap<DynTag, DynTag> = HashMap::new();
    let mut by_ctx: BTreeMap<usize, Vec<(DynTag, &DynEntry)>> = BTreeMap::new();
    for t in tags {
        let Some(e) = entry(t) else {
            continue;
        };
        if let DynRole::Words(k) = e.role {
            words_of.insert((t.0, k), t);
        }
        by_ctx.entry(e.ctx).or_default().push((t, e));
    }
    let mut fixes = Fixes::default();
    for (_, mut list) in by_ctx {
        list.sort_by_key(|(t, e)| (order(e.moment), *t));
        context(&list, &words_of, &mut fixes);
    }
    for voice in &mut tl.voices {
        for ev in &mut voice.events {
            if ev.dirs.iter().any(|d| d.tag.is_some()) {
                ev.dirs = rewrite(std::mem::take(&mut ev.dirs), &fixes);
            }
        }
    }
    for part in &mut tl.parts {
        if !part.dirs.iter().any(|d| d.dir.tag.is_some()) {
            continue;
        }
        let mut out = Vec::with_capacity(part.dirs.len());
        for td in std::mem::take(&mut part.dirs) {
            let anchor = td.anchor.clone();
            let seq = td.seq;
            out.extend(
                rewrite(vec![td.dir], &fixes)
                    .into_iter()
                    .map(|dir| TimedDir {
                        dir,
                        anchor: anchor.clone(),
                        seq,
                    }),
            );
        }
        part.dirs = out;
    }
}

/// The directions as fixed, without tags.
fn rewrite(dirs: Vec<DirEv>, fixes: &Fixes) -> Vec<DirEv> {
    let mut out = Vec::with_capacity(dirs.len());
    for mut d in dirs {
        let Some(t) = d.tag.take() else {
            out.push(d);
            continue;
        };
        if let Some(b) = fixes.before.get(&t) {
            out.push(b.clone());
        }
        match fixes.replace.get(&t) {
            Some(r) => out.extend(r.iter().cloned()),
            None => out.push(d),
        }
    }
    out
}

/// One Voice context's entries in time order.
fn context(list: &[(DynTag, &DynEntry)], words_of: &HashMap<DynTag, DynTag>, fixes: &mut Fixes) {
    let mut spanners: Vec<Spanner> = Vec::new();
    let mut lines: Vec<Line> = Vec::new();
    // The hairpin or text crescendo that runs, the dynamic line, the text span.
    let mut open: Option<usize> = None;
    let mut line: Option<usize> = None;
    let mut span: Option<(DynTag, &DynEntry)> = None;
    let mut i = 0;
    while i < list.len() {
        let at = order(list[i].1.moment);
        let n = list[i..]
            .iter()
            .position(|(_, e)| order(e.moment) != at)
            .unwrap_or(list.len() - i);
        let group = &list[i..i + n];
        i += n;
        let of = |want: fn(&DynRole) -> bool| -> Vec<(DynTag, &DynEntry)> {
            group
                .iter()
                .filter(|(_, e)| want(&e.role))
                .copied()
                .collect()
        };

        let mut span_ends = of(|r| matches!(r, DynRole::SpanEnd)).into_iter();
        if let Some((_, start)) = span {
            if let Some((t, _)) = span_ends.next() {
                if let DynRole::SpanStart(stop) = &start.role {
                    fixes.replace.insert(t, stop.clone());
                }
                span = None;
            }
        }
        for (t, _) in span_ends {
            fixes.drop(t);
        }
        for s in of(|r| matches!(r, DynRole::SpanStart(_))) {
            if span.is_some() {
                fixes.drop(s.0);
            } else {
                span = Some(s);
            }
        }

        let ends = of(|r| matches!(r, DynRole::End));
        let dynamics = of(|r| matches!(r, DynRole::Dynamic));
        let starts = of(|r| matches!(r, DynRole::Start(_)));
        // The stop goes where the first of them is written: in place of a `\!`, before a
        // dynamic or a new hairpin.
        let first = [ends.first(), dynamics.first(), starts.first()]
            .into_iter()
            .flatten()
            .map(|&(t, _)| t)
            .min();
        let mut ended = None;
        if let (Some(o), Some(t)) = (open, first) {
            open = None;
            let stop = stop_dir(spanners[o].ends_with.clone());
            spanners[o].stop = Some(if ends.iter().any(|(e, _)| *e == t) {
                fixes.replace.insert(t, vec![stop]);
                ended = Some(t);
                Stop::Replaces(t)
            } else {
                fixes.before.insert(t, stop);
                Stop::Before(t)
            });
        }
        for &(t, _) in &ends {
            if Some(t) != ended {
                fixes.drop(t);
            }
        }
        let mut starts = starts.into_iter();
        let new = starts.next().map(|(t, e)| {
            let ends_with = match &e.role {
                DynRole::Start(kind) => kind.clone(),
                _ => DirKind::Dashes(Side::Stop),
            };
            spanners.push(Spanner {
                start: t,
                words: words_of.get(&t).copied(),
                ends_with,
                stop: None,
            });
            (spanners.len() - 1, e)
        });
        for (t, _) in starts {
            fixes.drop(t);
            if let Some(w) = words_of.get(&t) {
                fixes.drop(*w);
            }
        }
        let joining = new
            .map(|(k, e)| (Member::Spanner(k), e))
            .into_iter()
            .chain(dynamics.iter().map(|(t, e)| (Member::Dynamic(*t), *e)));
        for (m, e) in joining {
            if let (Some(l), Some(d)) = (line, e.explicit) {
                if lines[l].dir != d {
                    line = None;
                }
            }
            let l = *line.get_or_insert_with(|| {
                lines.push(Line {
                    dir: e.line_dir,
                    members: Vec::new(),
                });
                lines.len() - 1
            });
            lines[l].members.push(m);
            if let Some(d) = e.explicit {
                lines[l].dir = d;
            }
        }
        if let Some((k, _)) = new {
            open = Some(k);
        }
        if open.is_none() {
            line = None;
        }
    }
    if let Some(o) = open {
        fixes.drop_spanner(&spanners[o]);
    }
    if let Some(l) = line {
        for m in &lines[l].members {
            match *m {
                Member::Dynamic(t) => fixes.drop(t),
                Member::Spanner(k) => fixes.drop_spanner(&spanners[k]),
            }
        }
    }
    if let Some((t, _)) = span {
        fixes.drop(t);
    }
}
