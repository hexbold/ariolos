//! The repeat plan, the assembly of each stream, bar lines and ending numbers.

use std::collections::{BTreeMap, BTreeSet};

use ariolos_score::model::{BarRef, Bare, Barline, Group, Item, Repeat, Top, TopAssign};

use super::Builder;
use crate::text::{int_or, is_unicode_space, strip_space};
use crate::types::StreamId;
use crate::unicode::decimal_value;

/// MusicXML bar style -> the bar line strict notation writes for it (it writes
/// only the final and the double bar line). The two of them are themselves; a bar line with a
/// heavy stroke marks a section, the double bar line; a dashed, dotted, tick or short one is a
/// plain bar line (`None`). Every other style is reported as `barline`, the two exact ones
/// excepted.
const BARLINES: &[(&str, Option<&str>)] = &[
    ("light-heavy", Some("|.")),
    ("light-light", Some("||")),
    ("heavy-light", Some("||")),
    ("heavy-heavy", Some("||")),
    ("heavy", Some("||")),
    ("dashed", None),
    ("dotted", None),
    ("tick", None),
    ("short", None),
];

/// Every bar line the importer writes.
pub const WRITTEN_BARLINES: &[&str] = &["|.", "||"];

/// The largest repeat count strict notation writes (`\repeat volta 999`).
const MAX_REPEAT_COUNT: i128 = 999;

/// A segment of `self.segments`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Segment {
    /// `("bars", measures)`.
    Bars(Vec<usize>),
    /// `("repeat", count, body, alternatives)`.
    Repeat {
        count: i64,
        body: Vec<usize>,
        alternatives: Option<Vec<Vec<usize>>>,
    },
}

/// An ending `(first measure, last measure, numbers)`.
type Ending = (i64, i64, Vec<i128>);

/// A repeat `(start, stop, count, alternatives)`.
type Region = (i64, i64, i128, Option<Vec<Vec<usize>>>);

impl<'d> Builder<'d> {
    /// `repeat_plan`: volta repeats and endings of the first part.
    pub fn repeat_plan(&mut self) {
        let n = self.n as i64;
        let mut fwd: BTreeSet<i64> = BTreeSet::new();
        let mut bwd: BTreeMap<i64, i64> = BTreeMap::new();
        let mut endings: Vec<Ending> = Vec::new();
        let mut ending_open: Option<(i64, Vec<i128>)> = None;
        for (mi, md) in self.parts[0].measures.iter().enumerate() {
            let mi = mi as i64;
            for (side, el) in &md.barlines {
                let el = self.xml().el(*el);
                if let Some(r) = el.find("repeat") {
                    // a forward repeat on a right bar line starts the next measure
                    match r.get("direction") {
                        Some("forward") => {
                            fwd.insert(if side == "left" { mi } else { mi + 1 });
                        }
                        Some("backward") => {
                            let k = if side == "right" { mi } else { mi - 1 };
                            if k >= 0 {
                                let times = int_or(r.get("times"), 2);
                                bwd.insert(k, if times == 0 { 2 } else { times });
                            }
                        }
                        _ => {}
                    }
                }
                if let Some(e) = el.find("ending") {
                    let nums = ending_numbers(e.get("number").unwrap_or(""));
                    match e.get("type") {
                        Some("start") => ending_open = Some((mi, nums)),
                        Some("stop" | "discontinue") => {
                            if let Some((start, nums)) = ending_open.take() {
                                endings.push((start, mi, nums));
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        if let Some((start, nums)) = ending_open {
            endings.push((start, n - 1, nums));
        }
        let mut regions: Vec<Region> = Vec::new();
        let mut used_bwd: BTreeSet<i64> = BTreeSet::new();
        let mut prev_end: i64 = -1;
        let mut ends = endings;
        ends.sort();
        let mut k: i64 = 0;
        while k < n {
            let grp: Vec<&Ending> = ends.iter().filter(|e| e.0 == k).collect();
            if !grp.is_empty() && k > prev_end {
                let mut alts: Vec<&Ending> = vec![grp[0]];
                let mut j = grp[0].1;
                while bwd.contains_key(&j) {
                    used_bwd.insert(j);
                    let Some(nxt) = ends.iter().find(|e| e.0 == j + 1) else {
                        break;
                    };
                    alts.push(nxt);
                    j = nxt.1;
                }
                let start = fwd
                    .iter()
                    .copied()
                    .filter(|&f| prev_end < f && f < k)
                    .max()
                    .unwrap_or(prev_end + 1);
                if (alts.len() == 1 && !bwd.contains_key(&grp[0].1)) || start >= k {
                    let bar = self.bar(k as usize);
                    self.report.add("repeat_structure", bar, None);
                    k += 1;
                    continue;
                }
                let count = alts
                    .iter()
                    .filter_map(|a| a.2.iter().max().copied())
                    .chain([alts.len() as i128, 2])
                    .max()
                    .expect("two candidates at least");
                let lists = alts
                    .iter()
                    .map(|a| (a.0..=a.1).map(|m| m as usize).collect())
                    .collect();
                regions.push((start, k - 1, count, Some(lists)));
                prev_end = j;
                k = j + 1;
                continue;
            }
            if let Some(&times) = bwd.get(&k) {
                if !used_bwd.contains(&k) && k > prev_end {
                    let start = fwd
                        .iter()
                        .copied()
                        .filter(|&f| prev_end < f && f <= k)
                        .max()
                        .unwrap_or(prev_end + 1);
                    regions.push((start, k, i128::from(times.max(2)), None));
                    prev_end = k;
                }
            }
            k += 1;
        }
        let mut segs = Vec::new();
        let mut k: i64 = 0;
        for (start, stop, count, alts) in regions {
            if start > k {
                segs.push(Segment::Bars((k..start).map(|m| m as usize).collect()));
            }
            k = match &alts {
                Some(a) => *a
                    .last()
                    .and_then(|l| l.last())
                    .expect("an ending has measures") as i64,
                None => stop,
            } + 1;
            let count = i64::try_from(count.min(MAX_REPEAT_COUNT)).expect("at most 999");
            segs.push(Segment::Repeat {
                count,
                body: (start..=stop).map(|m| m as usize).collect(),
                alternatives: alts,
            });
        }
        if k < n {
            segs.push(Segment::Bars((k..n).map(|m| m as usize).collect()));
        }
        self.segments = segs;
    }

    /// `assembly`: the stream's assign of bar references, bar lines, bar checks and repeats.
    /// Strict notation writes no `\bar` at the end of a repeat body or ending
    /// (`repeat.bounds`): the bar line of the repeat's last bar follows the repeat, one that
    /// ends its body or an earlier ending is not written (`barline`).
    pub fn assembly(&mut self, st: StreamId) -> Top {
        let mut items = Vec::new();
        for seg in self.segments.clone() {
            match seg {
                Segment::Bars(ks) => items.extend(self.bars(st, &ks)),
                Segment::Repeat {
                    count,
                    body,
                    alternatives,
                } => {
                    let mut parts: Vec<&[usize]> = vec![&body];
                    if let Some(alts) = &alternatives {
                        parts.extend(alts.iter().map(Vec::as_slice));
                    }
                    let last = parts.len() - 1;
                    let mut after = None;
                    let mut groups = Vec::with_capacity(parts.len());
                    for (i, ks) in parts.into_iter().enumerate() {
                        let (end, inner) = self.bars_in_repeat(st, ks);
                        if i == last {
                            after = end;
                        } else if end.is_some() {
                            let bar = ks.last().and_then(|&k| self.bar(k));
                            self.report.add("barline", bar, Some("end of a repeat"));
                        }
                        groups.push(Item::Seq(Group { items: inner }));
                    }
                    let music = groups.remove(0);
                    items.push(Item::Repeat(Repeat {
                        kind: "volta".to_string(),
                        count: Some(count),
                        music: Box::new(music),
                        alternatives: alternatives.map(|_| groups),
                    }));
                    if let Some(value) = after {
                        items.push(Item::Barline(Barline {
                            value: value.to_string(),
                        }));
                    }
                }
            }
        }
        Top::Assign(TopAssign {
            name: self.streams[st].name.clone(),
            value: Item::Seq(Group { items }),
        })
    }

    /// The bars of a repeat body or ending, and the bar line of its last bar, held out.
    fn bars_in_repeat(&mut self, st: StreamId, ks: &[usize]) -> (Option<&'static str>, Vec<Item>) {
        let mut items = self.bars(st, ks);
        let end = items.iter().rposition(|it| matches!(it, Item::BarRef(_)));
        let mut held = None;
        if let Some(i) = end {
            if let Some(Item::Barline(b)) = items.get(i + 1) {
                held = WRITTEN_BARLINES.iter().copied().find(|&w| w == b.value);
                items.remove(i + 1);
            }
        }
        (held, items)
    }

    /// `bars(ks)` of `assembly`.
    fn bars(&mut self, st: StreamId, ks: &[usize]) -> Vec<Item> {
        let mut out = Vec::new();
        for &k in ks {
            out.push(Item::BarRef(BarRef {
                stream: self.streams[st].name.clone(),
                label: self.labels[k].clone(),
            }));
            if let Some(bl) = self.barline(k) {
                out.push(Item::Barline(Barline {
                    value: bl.to_string(),
                }));
            }
            if self.lengths[k] == self.eff[k].total || (k == 0 && self.pickup) {
                out.push(Item::Barcheck(Bare {}));
            }
        }
        out
    }

    /// The special right bar line of a measure.
    fn barline(&mut self, k: usize) -> Option<&'static str> {
        let rights: Vec<_> = self.parts[0].measures[k]
            .barlines
            .iter()
            .filter(|(side, _)| side == "right")
            .map(|(_, el)| self.xml().el(*el))
            .collect();
        if rights.is_empty() || rights.iter().any(|el| el.find("repeat").is_some()) {
            return None;
        }
        let style = rights
            .iter()
            .filter_map(|el| el.findtext("bar-style").filter(|s| !s.is_empty()))
            .map(strip_space)
            .next()
            .unwrap_or("");
        if matches!(style, "" | "regular" | "none") {
            return None;
        }
        let written = BARLINES
            .iter()
            .find(|(s, _)| *s == style)
            .and_then(|&(_, bl)| bl);
        if !matches!(style, "light-heavy" | "light-light") {
            let bar = self.bar(k);
            self.report.add("barline", bar, Some(style));
        }
        written
    }
}

/// A digit run (Unicode decimal digits) at `i`: its value, saturated at i128 (only the
/// largest number and whether a range is empty matter), and the index after it.
fn digits_at(chars: &[char], mut i: usize) -> Option<(i128, usize)> {
    let mut value: Option<i128> = None;
    while let Some(d) = chars.get(i).and_then(|&c| decimal_value(c)) {
        let v = value.unwrap_or(0);
        value = Some(v.saturating_mul(10).saturating_add(i128::from(d)));
        i += 1;
    }
    value.map(|v| (v, i))
}

/// Ending numbers: `"1, 2"`, `"1-3"` -> sorted distinct numbers.
///
/// Each match of `(\d+)\s*(?:-\s*(\d+))?` in turn is a number or a range; a range is cut to
/// 17 numbers.
pub fn ending_numbers(text: &str) -> Vec<i128> {
    let chars: Vec<char> = text.chars().collect();
    let mut out: BTreeSet<i128> = BTreeSet::new();
    let mut i = 0;
    while i < chars.len() {
        let Some((lo, after)) = digits_at(&chars, i) else {
            i += 1;
            continue;
        };
        i = after;
        while chars.get(i).is_some_and(|&c| is_unicode_space(c)) {
            i += 1;
        }
        let mut hi = lo;
        if chars.get(i) == Some(&'-') {
            let mut j = i + 1;
            while chars.get(j).is_some_and(|&c| is_unicode_space(c)) {
                j += 1;
            }
            if let Some((h, after)) = digits_at(&chars, j) {
                hi = h;
                i = after;
            }
        }
        let top = hi.min(lo.saturating_add(16));
        let mut v = lo;
        while v <= top {
            out.insert(v);
            if v == i128::MAX {
                break;
            }
            v += 1;
        }
    }
    out.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ending_numbers_from_lists_and_ranges() {
        assert_eq!(ending_numbers("1, 2"), vec![1, 2]);
        assert_eq!(ending_numbers("1-3"), vec![1, 2, 3]);
        assert_eq!(ending_numbers("3 - 1"), Vec::<i128>::new());
        assert_eq!(ending_numbers("1-2-3"), vec![1, 2, 3]);
        assert_eq!(ending_numbers("1 - x 3"), vec![1, 3]);
        assert_eq!(ending_numbers("2,1,2"), vec![1, 2]);
        assert_eq!(ending_numbers("1-40"), (1..=17).collect::<Vec<i128>>());
        assert_eq!(ending_numbers(""), Vec::<i128>::new());
        assert_eq!(ending_numbers("\u{0661}-\u{0663}"), vec![1, 2, 3]);
        assert_eq!(
            ending_numbers("99999999999999999999"),
            vec![99_999_999_999_999_999_999]
        );
    }
}
