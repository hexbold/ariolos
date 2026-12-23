//! `Report`: constructs the import could not represent, by code, with the bars they occur in.
//! Codes are a stable contract for front ends.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use serde::Serialize;

/// A bar as recorded: a measure index while reading (relabelled after the grid) or a label.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
#[serde(untagged)]
pub enum BarLabel {
    Index(usize),
    Label(String),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReportItem {
    pub count: usize,
    pub bars: Vec<BarLabel>,
    pub details: Vec<String>,
}

/// Codes in a `BTreeMap`: `as_list` sorts them anyway, and byte order is code-point order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    items: BTreeMap<String, ReportItem>,
}

/// One entry of `Report.as_list()`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReportEntry {
    pub code: String,
    pub count: usize,
    pub bars: Vec<BarLabel>,
    pub details: Vec<String>,
}

/// Sort key of a bar: numeric labels first, by value, then text. Labels are ASCII digits or text;
/// digit strings compare by value without parsing (no overflow), and equal values ("05", "5") stay
/// in insertion order, as the stable sort keeps them.
fn bar_order(a: &BarLabel, b: &BarLabel) -> Ordering {
    fn key(b: &BarLabel) -> (u8, String) {
        let s = match b {
            BarLabel::Index(i) => i.to_string(),
            BarLabel::Label(s) => s.clone(),
        };
        if !s.is_empty() && s.chars().all(|c| c.is_ascii_digit()) {
            (0, s.trim_start_matches('0').to_string())
        } else {
            (1, s)
        }
    }
    let (ka, kb) = (key(a), key(b));
    match (ka.0, kb.0) {
        (0, 0) => ka.1.len().cmp(&kb.1.len()).then_with(|| ka.1.cmp(&kb.1)),
        // Code-point order, which is UTF-8 byte order.
        _ => ka.cmp(&kb),
    }
}

impl Report {
    pub fn new() -> Report {
        Report::default()
    }

    /// Adds an entry: counts, distinct bars, up to 8 distinct
    /// non-empty details.
    pub fn add(&mut self, code: &str, bar: Option<BarLabel>, detail: Option<&str>) {
        let it = self.items.entry(code.to_string()).or_default();
        it.count += 1;
        if let Some(bar) = bar {
            if !it.bars.contains(&bar) {
                it.bars.push(bar);
            }
        }
        if let Some(detail) = detail.filter(|d| !d.is_empty()) {
            if it.details.len() < 8 && !it.details.iter().any(|d| d == detail) {
                it.details.push(detail.to_string());
            }
        }
    }

    /// The entries by code; bars sorted numeric labels first.
    pub fn as_list(&self) -> Vec<ReportEntry> {
        self.items
            .iter()
            .map(|(code, v)| {
                let mut bars = v.bars.clone();
                bars.sort_by(bar_order);
                ReportEntry {
                    code: code.clone(),
                    count: v.count,
                    bars,
                    details: v.details.clone(),
                }
            })
            .collect()
    }

    /// Measure indexes recorded while reading become bar labels.
    pub fn relabel(&self, labels: &[String]) -> Report {
        let items = self
            .items
            .iter()
            .map(|(code, v)| {
                let bars = v
                    .bars
                    .iter()
                    .map(|b| match b {
                        BarLabel::Index(i) if *i < labels.len() => {
                            BarLabel::Label(labels[*i].clone())
                        }
                        other => other.clone(),
                    })
                    .collect();
                let item = ReportItem {
                    count: v.count,
                    bars,
                    details: v.details.clone(),
                };
                (code.clone(), item)
            })
            .collect();
        Report { items }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn label(s: &str) -> Option<BarLabel> {
        Some(BarLabel::Label(s.to_string()))
    }

    #[test]
    fn add_counts_and_keeps_distinct_bars_and_details() {
        let mut r = Report::new();
        r.add("other", Some(BarLabel::Index(2)), Some("x"));
        r.add("other", Some(BarLabel::Index(2)), Some("x"));
        r.add("other", None, Some(""));
        r.add("other", label("2"), None);
        for i in 0..10 {
            r.add("dynamic", None, Some(&format!("d{i}")));
        }
        let list = r.as_list();
        assert_eq!(list[0].code, "dynamic");
        assert_eq!(list[0].count, 10);
        assert_eq!(
            list[0].details,
            (0..8).map(|i| format!("d{i}")).collect::<Vec<_>>()
        );
        assert_eq!(list[1].code, "other");
        assert_eq!(list[1].count, 4);
        // an index and a label are different bars
        assert_eq!(
            list[1].bars,
            vec![BarLabel::Index(2), BarLabel::Label("2".into())]
        );
        assert_eq!(list[1].details, vec!["x".to_string()]);
    }

    #[test]
    fn as_list_sorts_numeric_labels_first_by_value() {
        let mut r = Report::new();
        for b in ["10", "x", "2", "0", "B", "05", "5", "", "1a"] {
            r.add("c", label(b), None);
        }
        let bars: Vec<String> = r.as_list()[0]
            .bars
            .iter()
            .map(|b| match b {
                BarLabel::Label(s) => s.clone(),
                BarLabel::Index(i) => i.to_string(),
            })
            .collect();
        // "05" and "5" are equal keys, insertion order kept
        assert_eq!(bars, ["0", "2", "05", "5", "10", "", "1a", "B", "x"]);
    }

    #[test]
    fn relabel_maps_indexes_in_range_only() {
        let mut r = Report::new();
        r.add("a", Some(BarLabel::Index(0)), Some("d"));
        r.add("a", Some(BarLabel::Index(7)), None);
        r.add("a", label("x"), None);
        r.add("a", None, None);
        let labels = vec!["0".to_string(), "1".to_string()];
        let out = r.relabel(&labels).as_list();
        assert_eq!(out[0].count, 4);
        assert_eq!(
            out[0].bars,
            vec![
                BarLabel::Label("0".into()),
                BarLabel::Index(7),
                BarLabel::Label("x".into())
            ]
        );
        assert_eq!(out[0].details, vec!["d".to_string()]);
    }
}
