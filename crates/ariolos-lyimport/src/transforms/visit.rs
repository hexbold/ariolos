//! Mutable walks over the model, shared by the detail transforms (`pitch`, `parts`,
//! `spelling`, `layout`, `comments`): every item list of a bar, of a variable and of the
//! `\score` music, with the place it belongs to.

use ariolos_score::model::{Bar, Item, ScoreEntry, Top};
use ariolos_score::Score;

/// Where an item list stands: in bar `stream.label`, in variable `name`, or in the `\score`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Place {
    Bar { stream: String, label: String },
    Var(String),
    Score,
}

impl Place {
    /// The bar label for a report entry, when the place is a bar.
    pub(crate) fn bar(&self) -> Option<&str> {
        match self {
            Place::Bar { label, .. } => Some(label),
            _ => None,
        }
    }

    /// The place as a refusal's `at`: `stream.label`, the variable, or `\score`.
    pub(crate) fn at(&self) -> String {
        match self {
            Place::Bar { stream, label } => format!("{stream}.{label}"),
            Place::Var(name) => name.clone(),
            Place::Score => "\\score".to_string(),
        }
    }
}

/// Calls `f` on every item list inside `it`, innermost first (so `f` may rewrite a list after
/// the lists inside it).
pub(crate) fn lists_in(it: &mut Item, f: &mut dyn FnMut(&mut Vec<Item>)) {
    match it {
        Item::Seq(g) | Item::Sim(g) => lists(&mut g.items, f),
        Item::Tuplet(t) => lists(&mut t.items, f),
        Item::Grace(g) => lists(&mut g.items, f),
        Item::AfterGrace(a) => {
            lists_in(&mut a.main, f);
            lists(&mut a.items, f);
        }
        Item::Context(c) => lists_in(&mut c.music, f),
        Item::Repeat(r) => {
            lists_in(&mut r.music, f);
            for alt in r.alternatives.iter_mut().flatten() {
                lists_in(alt, f);
            }
        }
        Item::Lyricsto(l) => lists_in(&mut l.music, f),
        Item::Addlyrics(l) => lists_in(&mut l.music, f),
        Item::Mode(m) => lists_in(&mut m.music, f),
        _ => {}
    }
}

/// Calls `f` on `items` itself after every list inside it.
pub(crate) fn lists(items: &mut Vec<Item>, f: &mut dyn FnMut(&mut Vec<Item>)) {
    for it in items.iter_mut() {
        lists_in(it, f);
    }
    f(items);
}

/// Calls `f` with each top-level list of the model and its place: every structured bar's
/// items, every variable's value (as a one-item list, so `f` sees a `{ }` value whole), the
/// `\score` music entries (one list per entry).
pub(crate) fn places(score: &mut Score, f: &mut dyn FnMut(&Place, &mut Vec<Item>)) {
    for m in &mut score.measures {
        for (stream, b) in m.bars.iter_mut() {
            if let Bar::Structured(b) = b {
                let place = Place::Bar {
                    stream: stream.clone(),
                    label: m.label.clone(),
                };
                f(&place, &mut b.items);
            }
        }
    }
    for t in score.head.iter_mut().chain(score.tail.iter_mut()) {
        match t {
            Top::Assign(a) => {
                let place = Place::Var(a.name.clone());
                let mut one = vec![std::mem::replace(
                    &mut a.value,
                    Item::Seq(ariolos_score::model::Group { items: Vec::new() }),
                )];
                f(&place, &mut one);
                a.value = match one.len() {
                    1 => one.pop().expect("one item"),
                    _ => Item::Seq(ariolos_score::model::Group { items: one }),
                };
            }
            Top::Score(s) => {
                for e in &mut s.items {
                    if let ScoreEntry::Item(it) = e {
                        let mut one = vec![std::mem::replace(
                            it,
                            Item::Seq(ariolos_score::model::Group { items: Vec::new() }),
                        )];
                        f(&Place::Score, &mut one);
                        *it = match one.len() {
                            1 => one.pop().expect("one item"),
                            _ => Item::Seq(ariolos_score::model::Group { items: one }),
                        };
                    }
                }
            }
            _ => {}
        }
    }
}

/// [`places`], with `f` called on every list inside each place (innermost first).
pub(crate) fn all_lists(score: &mut Score, f: &mut dyn FnMut(&Place, &mut Vec<Item>)) {
    places(score, &mut |place, items| {
        lists(items, &mut |l| f(place, l));
    });
}

/// Gives each refusal without a line the line of its place in `source`: the definition of a
/// bar (`stream.label`) or variable, else the first reference to the variable, `\score`, or a
/// `\paper` / `\layout` / `\midi` block the file has once.
/// A bar that was relabelled has no definition under its new label and keeps no line.
pub(crate) fn fill_lines(source: &str, issues: &mut [crate::report::Issue]) {
    use ariolos_lex::Kind;
    if issues.iter().all(|i| i.line.is_some() || i.at.is_none()) {
        return;
    }
    let toks: Vec<ariolos_lex::Token> = ariolos_lex::tokenize(source)
        .into_iter()
        .filter(|t| !t.kind.is_comment())
        .collect();
    let lines = crate::ir::LineIndex::new(source);
    let find = |at: &str| -> Option<usize> {
        let at = at.split(':').next().unwrap_or(at);
        if at == "\\score" {
            return toks
                .iter()
                .find(|t| crate::read::is_command(t, "\\score"))
                .map(|t| t.start);
        }
        // A block (`\paper`, `\layout`, `\midi`): its line when the file has one such block.
        if matches!(at, "\\paper" | "\\layout" | "\\midi") {
            let mut found = toks.iter().filter(|t| t.text == at);
            return match (found.next(), found.next()) {
                (Some(t), None) => Some(t.start),
                _ => None,
            };
        }
        if let Some((stream, label)) = at.split_once('.') {
            return (0..toks.len())
                .find(|&i| {
                    crate::strict::definition(&toks[i..]).is_some_and(|(name, l, _)| {
                        toks[i].kind != ariolos_lex::Kind::String
                            && name == stream
                            && l.as_deref() == Some(label)
                    })
                })
                .map(|i| toks[i].start);
        }
        let reference = format!("\\{at}");
        toks.windows(2)
            .find(|w| w[0].text == at && w[1].kind == Kind::Equals)
            .map(|w| w[0].start)
            .or_else(|| toks.iter().find(|t| t.text == reference).map(|t| t.start))
    };
    for issue in issues.iter_mut().filter(|i| i.line.is_none()) {
        if let Some(start) = issue.at.as_deref().and_then(&find) {
            issue.line = Some(lines.line(start));
        }
    }
}
