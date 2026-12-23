//! Invariants of an engraving, checked on the scene alone (font boxes, roles, element ids),
//! for tests. Each finding names its rule, page, system and element.
//!
//! Rules:
//! - `heads.overlap`: noteheads of different elements on one staff do not overlap (a unison
//!   head shared by two voices, drawn at the same place, is allowed, and counts as a head of
//!   both: a second beside it is as close as in one chord). Heads count one staff space high: a
//!   font's heads may be taller to cover the staff lines (Emmentaler's 1.088 sp), and heads a
//!   third apart in one column touch there without colliding.
//! - `accidental.head`: no accidental's ink touches a notehead: the sign's outline as the layout
//!   places it (its box less the SMuFL cut-outs, [`crate::layout::columns::glyph_bands`]), so a
//!   head may stand in a sign's open corner but never on its strokes.
//! - `dot.head`, `head.barline`: no dot or bar line overlaps a notehead (by their boxes).
//! - `stem.attached`: every stem touches a head of its own element: its x lies on the head and
//!   one of its ends within the head's height.
//! - `head.grid`: every head's centre is on a line or in a space of its staff.
//! - `x.order`: along each stream, the elements of one bar stand in the order of their onsets
//!   from left to right; elements that start together (crossed or shifted `<< \\ >>` voices)
//!   may stand in any order, and a whole-bar rest (centred) in any place of its bar. A new bar
//!   starts at another bar variable, or at the same one used again (its source indices start
//!   over); nothing stands left of an earlier bar of the system.
//! - `dynamic.overlap`: dynamics, hairpins and texts of different marks on one staff do not
//!   overlap (two texts are left to `label.overlap` and the rows of their lanes); a dynamic
//!   drawn as one glyph by the boxes of its letters, as the lanes place it.
//! - `marks.line_end`: tempo marks, rehearsal marks, texts and dynamics end where their
//!   system's staff lines end (0.05 sp tolerance): none runs into the margin.
//! - `system.width`: no staff line ends beyond the page's right margin (taken equal to the
//!   left margin: where the least indented system after the first starts, its instrument
//!   names included).
//! - `page.bounds`: no ink leaves the page, texts included (their boxes are the text font's:
//!   the advance across, the glyphs' ink up and down).
//! - `address.missing`: every item has an address ([`crate::scene::Addr`]), so a click can be
//!   resolved to the source.
//! - `label.overlap`: a part label of a combined staff (`a2`, `1.`, `2.`; `/label`) overlaps no
//!   glyph or text of its staff (heads, accidentals, rests, dots, stems, flags, articulations,
//!   dynamics, texts, other labels, tempo and rehearsal marks, syllables).

use std::collections::HashMap;

use ariolos_score::frac::Frac;

use crate::dump::item_bounds;
use crate::font::Font;
use crate::scene::{Engraving, EventPart, Item, Rect, Role, Shape, Target};

/// One violated invariant.
#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    pub rule: &'static str,
    pub message: String,
    pub page: usize,
    /// System number through the piece.
    pub system: Option<usize>,
    pub element: Option<String>,
}

impl std::fmt::Display for Finding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} page {}", self.rule, self.page)?;
        if let Some(s) = self.system {
            write!(f, " system {s}")?;
        }
        if let Some(e) = &self.element {
            write!(f, " {e}")?;
        }
        write!(f, ": {}", self.message)
    }
}

/// The boxes an item of the dynamics rows is judged by: the letters of a dynamic drawn as one
/// glyph ([`crate::layout::marks::dynamic_letter_boxes`]), else its box `b`.
fn ink_boxes(it: &Item, b: Rect, font: &Font) -> Vec<Rect> {
    use crate::layout::marks::{dynamic_letter_boxes, dynamic_of_glyph};
    if let (Role::Dynamic, Shape::Glyph { code, x, y, scale }) = (it.role, &it.shape) {
        let letters = dynamic_of_glyph(*code).map_or(Vec::new(), |s| dynamic_letter_boxes(font, s, *code));
        if !letters.is_empty() {
            return letters.iter().map(|r| Rect::new(x + r.x0 * scale, y + r.y0 * scale, x + r.x1 * scale, y + r.y1 * scale)).collect();
        }
    }
    vec![b]
}

/// Overlap area below which two boxes count as touching.
const EPS_AREA: f32 = 0.005;
/// A head's box for collisions: at most one staff space high, about its centre.
fn nominal_head(b: Rect) -> Rect {
    let (c, half) = ((b.y0 + b.y1) / 2.0, ((b.y1 - b.y0) / 2.0).min(0.5));
    Rect { y0: c - half, y1: c + half, ..b }
}

struct Boxed<'a> {
    item: &'a Item,
    b: Rect,
}

/// All invariants above. An empty list means the engraving passed.
pub fn check(eng: &Engraving, font: &Font) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut system_no = 0usize;
    // The left margin: where the least indented system after the first starts (the first
    // may be indented), its names included. With a single system only the page bounds are
    // checked.
    let left_margin = eng
        .pages
        .iter()
        .flat_map(|p| p.systems.iter())
        .skip(1)
        .map(|s| {
            s.items
                .iter()
                .filter(|i| i.role == Role::InstrumentName)
                .map(|i| s.origin.0 + item_bounds(&i.shape, font).x0)
                .fold(s.origin.0, f32::min)
        })
        .fold(f32::INFINITY, f32::min);
    for (pi, page) in eng.pages.iter().enumerate() {
        for item in &page.items {
            let b = item_bounds(&item.shape, font);
            if outside(&b, page.width, page.height) {
                out.push(finding("page.bounds", format!("page item {:?} leaves the page", item.role), pi, None, None));
            }
            if item.addr.is_none() {
                out.push(finding("address.missing", format!("page item {:?} has no address", item.role), pi, None, None));
            }
        }
        for sys in &page.systems {
            check_system(eng, font, pi, system_no, sys, &mut out);
            // Page bounds and line width.
            let mut line_end = f32::NEG_INFINITY;
            for it in &sys.items {
                let b = item_bounds(&it.shape, font).translate(sys.origin.0, sys.origin.1);
                if it.role == Role::StaffLine {
                    line_end = line_end.max(b.x1);
                }
                if outside(&b, page.width, page.height) {
                    out.push(finding(
                        "page.bounds",
                        format!("{:?} at ({:.2}, {:.2})..({:.2}, {:.2}) leaves the page", it.role, b.x0, b.y0, b.x1, b.y1),
                        pi,
                        Some(system_no),
                        elem(eng, it),
                    ));
                }
                if it.addr.is_none() {
                    out.push(finding("address.missing", format!("{:?} has no address", it.role), pi, Some(system_no), elem(eng, it)));
                }
            }
            // Texts above and below the staves end where the staff lines end.
            let marks = sys.items.iter().filter(|it| {
                matches!(
                    it.role,
                    Role::Tempo | Role::RehearsalMark | Role::TextMark | Role::Text | Role::Dynamic
                )
            });
            for it in marks.filter(|_| line_end.is_finite()) {
                let x1 = item_bounds(&it.shape, font).x1 + sys.origin.0;
                if x1 > line_end + 0.05 {
                    out.push(finding(
                        "marks.line_end",
                        format!("{:?} ends at {x1:.2}, past the staff lines' end at {line_end:.2}", it.role),
                        pi,
                        Some(system_no),
                        elem(eng, it),
                    ));
                }
            }
            if left_margin.is_finite() && line_end > page.width - left_margin + 0.05 {
                out.push(finding(
                    "system.width",
                    format!("staff lines end at {line_end:.2}, the line ends at {:.2}", page.width - left_margin),
                    pi,
                    Some(system_no),
                    None,
                ));
            }
            system_no += 1;
        }
    }
    out
}

fn outside(b: &Rect, w: f32, h: f32) -> bool {
    b.x0 < -0.05 || b.y0 < -0.05 || b.x1 > w + 0.05 || b.y1 > h + 0.05
}

fn finding(rule: &'static str, message: String, page: usize, system: Option<usize>, element: Option<String>) -> Finding {
    Finding { rule, message, page, system, element }
}

fn elem(eng: &Engraving, it: &Item) -> Option<String> {
    it.element.and_then(|e| eng.elements.get(e as usize)).map(|e| e.id.clone())
}

fn check_system(eng: &Engraving, font: &Font, pi: usize, sno: usize, sys: &crate::scene::System, out: &mut Vec<Finding>) {
    let boxed = |role: Role| -> Vec<Boxed> {
        sys.items
            .iter()
            .filter(|it| it.role == role)
            .map(|it| Boxed { item: it, b: item_bounds(&it.shape, font) })
            .collect()
    };
    let heads = boxed(Role::NoteHead);
    let accs = boxed(Role::Accidental);
    let dots = boxed(Role::Dot);
    let bars: Vec<Boxed> = boxed(Role::BarLine).into_iter().filter(|b| b.item.staff.is_some()).collect();
    let stems = boxed(Role::Stem);

    let push = |out: &mut Vec<Finding>, rule: &'static str, msg: String, it: &Item| {
        out.push(finding(rule, msg, pi, Some(sno), elem(eng, it)));
    };

    // Heads of different elements.
    let mut sorted: Vec<&Boxed> = heads.iter().collect();
    sorted.sort_by(|a, b| a.b.x0.total_cmp(&b.b.x0));
    for i in 0..sorted.len() {
        for j in i + 1..sorted.len() {
            let (a, b) = (sorted[i], sorted[j]);
            if b.b.x0 >= a.b.x1 {
                break;
            }
            if a.item.staff != b.item.staff || a.item.element == b.item.element {
                continue;
            }
            let same_place = |x: &Boxed, y: &Boxed| (x.b.x0 - y.b.x0).abs() < 1e-3 && (x.b.y0 - y.b.y0).abs() < 1e-3;
            // A head drawn where a head of the other element stands is that element's head too.
            let shared = |x: &Boxed, other: &Boxed| {
                heads.iter().any(|h| h.item.element == other.item.element && h.item.staff == x.item.staff && same_place(h, x))
            };
            if same_place(a, b) || shared(a, b) || shared(b, a) {
                continue;
            }
            if nominal_head(a.b).overlap(&nominal_head(b.b)) > EPS_AREA {
                push(out, "heads.overlap", format!("overlaps the head of {}", elem(eng, b.item).unwrap_or_default()), a.item);
            }
        }
    }
    let against_heads = |out: &mut Vec<Finding>, others: &[Boxed], rule: &'static str, what: &str| {
        for o in others {
            for h in &heads {
                if o.item.staff == h.item.staff && o.b.overlap(&h.b) > EPS_AREA {
                    push(out, rule, format!("{what} overlaps the head of {}", elem(eng, h.item).unwrap_or_default()), o.item);
                }
            }
        }
    };
    // Accidentals by their ink (the outline the layout places them by): a head may stand in a
    // sign's open corner.
    for a in &accs {
        for h in &heads {
            if a.item.staff != h.item.staff || a.b.overlap(&h.b) <= EPS_AREA {
                continue;
            }
            let ink = match a.item.shape {
                Shape::Glyph { code, x, y, scale } => crate::layout::columns::glyph_bands(font, code, scale)
                    .iter()
                    .map(|b| Rect::new(x + b.x0, y + b.y0, x + b.x1, y + b.y1).overlap(&h.b))
                    .sum(),
                _ => a.b.overlap(&h.b),
            };
            if ink > EPS_AREA {
                push(out, "accidental.head", format!("accidental overlaps the head of {}", elem(eng, h.item).unwrap_or_default()), a.item);
            }
        }
    }
    against_heads(out, &dots, "dot.head", "dot");
    against_heads(out, &bars, "head.barline", "bar line");

    // Part labels clear the glyphs and texts of their staff.
    let is_label = |it: &Item| matches!(it.addr.target, Target::Event { part: EventPart::Label, .. });
    let solid = |r: Role| {
        matches!(
            r,
            Role::NoteHead
                | Role::Accidental
                | Role::Rest
                | Role::Dot
                | Role::Stem
                | Role::Flag
                | Role::Articulation
                | Role::Dynamic
                | Role::Text
                | Role::Tempo
                | Role::RehearsalMark
                | Role::TextMark
                | Role::Lyric
        )
    };
    for (i, l) in sys.items.iter().enumerate().filter(|(_, it)| is_label(it)) {
        let lb = item_bounds(&l.shape, font);
        for (j, it) in sys.items.iter().enumerate() {
            if i == j || it.staff != l.staff || !solid(it.role) {
                continue;
            }
            if lb.overlap(&item_bounds(&it.shape, font)) > EPS_AREA {
                push(out, "label.overlap", format!("part label overlaps a {:?}", it.role), l);
            }
        }
    }

    // Dynamics, hairpins and texts of different marks on one staff; a dynamic drawn as one
    // glyph by its letters, as the lanes place it.
    let lane: Vec<(Boxed, Vec<Rect>)> = sys
        .items
        .iter()
        .filter(|it| matches!(it.role, Role::Dynamic | Role::Hairpin | Role::Text) && it.staff.is_some())
        .map(|it| {
            let b = item_bounds(&it.shape, font);
            (Boxed { item: it, b }, ink_boxes(it, b, font))
        })
        .collect();
    for (i, (a, ia)) in lane.iter().enumerate() {
        for (b, ib) in &lane[i + 1..] {
            if a.item.staff != b.item.staff || a.item.addr == b.item.addr || (a.item.role == Role::Text && b.item.role == Role::Text) {
                continue;
            }
            if ia.iter().any(|p| ib.iter().any(|q| p.overlap(q) > EPS_AREA)) {
                let what = |x: &Boxed| format!("{:?} of {} ({:.2}..{:.2})", x.item.role, elem(eng, x.item).unwrap_or_default(), x.b.x0, x.b.x1);
                push(out, "dynamic.overlap", format!("{} overlaps {}", what(a), what(b)), a.item);
            }
        }
    }

    // Stems touch a head of their element.
    for s in &stems {
        let Shape::Line { x0, y0, y1, .. } = s.item.shape else { continue };
        let ok = heads.iter().any(|h| {
            h.item.element == s.item.element
                && h.item.staff == s.item.staff
                && x0 >= h.b.x0 - 0.05
                && x0 <= h.b.x1 + 0.05
                && [y0, y1].iter().any(|&y| y >= h.b.y0 - 0.05 && y <= h.b.y1 + 0.05)
        });
        if !ok {
            push(out, "stem.attached", "stem does not touch a head of its note".into(), s.item);
        }
    }

    // Heads on the line/space grid of their staff.
    for h in &heads {
        let Some(st) = h.item.staff else { continue };
        // A head on a staff the system does not show has no grid to be on.
        let Some(top) = sys.top_of(usize::from(st)) else { continue };
        let c = (h.b.y0 + h.b.y1) / 2.0;
        let steps = (c - top) * 2.0;
        if (steps - steps.round()).abs() > 0.05 {
            push(out, "head.grid", format!("head centre {:.3} steps from the top line", steps), h.item);
        }
    }

    // x order along each stream.
    let mut first_x: HashMap<u32, f32> = HashMap::new();
    for it in &sys.items {
        if !matches!(it.role, Role::NoteHead | Role::Rest) {
            continue;
        }
        let Some(e) = it.element else { continue };
        let b = item_bounds(&it.shape, font);
        let x = first_x.entry(e).or_insert(b.x0);
        *x = x.min(b.x0);
    }
    let mut ids: Vec<u32> = first_x.keys().copied().collect();
    ids.sort_unstable();
    let mut by_stream: HashMap<&str, Vec<u32>> = HashMap::new();
    for e in ids {
        if let Some(el) = eng.elements.get(e as usize) {
            by_stream.entry(el.stream.as_str()).or_default().push(e);
        }
    }
    for list in by_stream.values() {
        // x and onset of the elements of the current bar so far.
        let mut seen: Vec<(f32, Option<Frac>, &str)> = Vec::new();
        // Rightmost x of the bars before the current one in this system.
        let mut floor = f32::NEG_INFINITY;
        let mut bar: Option<(u32, u32)> = None;
        for &b in list {
            let eb = &eng.elements[b as usize];
            let xb = first_x[&b];
            // A new bar: another bar variable, or the same one again (its indices start over).
            if bar.is_none_or(|(label, index)| label != eb.label || eb.index <= index) {
                floor = seen.iter().map(|s| s.0).fold(floor, f32::max);
                seen.clear();
            }
            bar = Some((eb.label, eb.index));
            let before = |&&(xa, oa, _): &&(f32, Option<Frac>, &str)| match (oa, eb.onset) {
                (Some(oa), Some(ob)) => (oa < ob && xb + 0.01 < xa) || (ob < oa && xa + 0.01 < xb),
                _ => false,
            };
            if xb + 0.01 < floor {
                out.push(finding("x.order", format!("{} stands left of an earlier bar ({xb:.2} < {floor:.2})", eb.id), pi, Some(sno), Some(eb.id.clone())));
            } else if let Some((xa, _, ida)) = seen.iter().find(before) {
                out.push(finding("x.order", format!("{} and {ida} stand out of time order ({xb:.2}, {xa:.2})", eb.id), pi, Some(sno), Some(eb.id.clone())));
            }
            seen.push((xb, eb.onset, eb.id.as_str()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font::bravura;
    use crate::scene::{Addr, Element, EventPart, Page, System, Target};

    fn head(x: f32, y: f32, e: u32) -> Item {
        let addr = Addr::of(Target::Event { element: e, part: EventPart::Head(0) });
        Item { shape: Shape::Glyph { code: crate::smufl::NOTEHEAD_BLACK, x, y, scale: 1.0 }, role: Role::NoteHead, element: Some(e), staff: Some(0), addr }
    }

    fn eng(items: Vec<Item>) -> Engraving {
        let el = |i: u32| Element { id: format!("m.1:{i}"), stream: "m".into(), label: 1, index: i, onset: None };
        Engraving {
            pages: vec![Page {
                width: 50.0,
                height: 30.0,
                items: vec![],
                systems: vec![System { origin: (5.0, 5.0), first_measure: 0, last_measure: 0, staves: vec![], staff_tops: vec![0.0], measure_x: vec![], items }],
            }],
            elements: (0..3).map(el).collect(),
            staff_space_mm: 1.75,
            warnings: Vec::new(),
        }
    }

    #[test]
    fn finds_overlaps_off_grid_heads_and_loose_stems() {
        let f = bravura();
        assert!(check(&eng(vec![head(1.0, 2.0, 0), head(4.0, 1.5, 1)]), f).is_empty());
        let rules = |e: &Engraving| check(e, f).into_iter().map(|x| x.rule).collect::<Vec<_>>();
        assert!(rules(&eng(vec![head(1.0, 2.0, 0), head(1.5, 2.0, 1)])).contains(&"heads.overlap"));
        assert!(rules(&eng(vec![head(1.0, 2.2, 0)])).contains(&"head.grid"));
        let stem = Item {
            shape: Shape::Line { x0: 9.0, y0: 2.0, x1: 9.0, y1: -1.5, width: 0.12 },
            role: Role::Stem,
            element: Some(0),
            staff: Some(0),
            addr: Addr::of(Target::Event { element: 0, part: EventPart::Whole }),
        };
        assert!(rules(&eng(vec![head(1.0, 2.0, 0), stem.clone()])).contains(&"stem.attached"));
        // An item without an address, an item below the page's foot (30 sp; the system's
        // origin is 5 sp down).
        assert_eq!(rules(&eng(vec![Item { addr: Addr::NONE, ..head(1.0, 2.0, 0) }])), vec!["address.missing"]);
        assert_eq!(rules(&eng(vec![head(1.0, 25.5, 0)])), vec!["page.bounds"]);
    }

    #[test]
    fn a_shared_head_counts_for_both_voices_and_labels_keep_clear() {
        let f = bravura();
        let rules = |e: &Engraving| check(e, f).into_iter().map(|x| x.rule).collect::<Vec<_>>();
        // Element 0 has heads at 1.0 and (displaced, a second higher) 2.1; element 1 shares the
        // head at 1.0. The displaced head overlaps the shared one as it overlaps its own.
        let shared = vec![head(1.0, 2.0, 0), head(2.1, 1.5, 0), head(1.0, 2.0, 1)];
        assert!(!rules(&eng(shared)).contains(&"heads.overlap"));
        // Without the shared head at 1.0 it is a collision.
        assert!(rules(&eng(vec![head(1.0, 2.0, 0), head(2.1, 1.5, 1)])).contains(&"heads.overlap"));
        let label = |x: f32, y: f32| Item {
            shape: Shape::Text { text: "a2".into(), x, y, size: 2.2, style: crate::scene::TextStyle::Bold, anchor: crate::scene::TextAnchor::Start },
            role: Role::Text,
            element: Some(0),
            staff: Some(0),
            addr: Addr::derived(Target::Event { element: 0, part: EventPart::Label }),
        };
        assert!(!rules(&eng(vec![head(1.0, 2.0, 0), label(1.0, -2.0)])).contains(&"label.overlap"));
        assert!(rules(&eng(vec![head(1.0, 2.0, 0), label(1.0, 2.5)])).contains(&"label.overlap"));
        assert!(rules(&eng(vec![head(1.0, 2.0, 0), label(1.0, -2.0), label(2.0, -2.0)])).contains(&"label.overlap"));
    }

    #[test]
    fn the_head_grid_is_read_from_the_shown_staves() {
        let f = bravura();
        let grid = |heads: Vec<(u16, f32)>| {
            let items = heads
                .into_iter()
                .enumerate()
                .map(|(k, (staff, y))| Item { staff: Some(staff), ..head(1.0 + 4.0 * k as f32, y, k as u32) })
                .collect();
            let mut e = eng(items);
            // Shows staves 2 and 5 of the piece, 9 sp apart.
            let sys = &mut e.pages[0].systems[0];
            sys.staves = vec![2, 5];
            sys.staff_tops = vec![0.0, 9.0];
            check(&e, f).into_iter().filter(|x| x.rule == "head.grid").count()
        };
        // On the grid of the staff's own top, however far down the list it stands.
        assert_eq!(grid(vec![(2, 2.0), (5, 11.0), (5, 9.5)]), 0);
        assert_eq!(grid(vec![(5, 11.2)]), 1);
        assert_eq!(grid(vec![(2, 2.2), (5, 11.0)]), 1);
        // A staff the system does not show has no grid to be on.
        assert_eq!(grid(vec![(0, 2.2), (1, 2.2), (3, 5.3)]), 0);
    }

    /// Heads `(x, element)` on one staff; elements `(label, source index, onset in eighths)` of
    /// stream `m` (`None`: a whole-bar rest).
    fn bars(heads: &[(f32, u32)], elements: &[(u32, u32, Option<i128>)]) -> Engraving {
        let mut e = eng(heads.iter().map(|&(x, el)| head(x, 2.0 - 0.5 * el as f32, el)).collect());
        e.elements = elements
            .iter()
            .map(|&(label, index, onset)| Element {
                id: format!("m.{label}:{index}"),
                stream: "m".into(),
                label,
                index,
                onset: onset.map(|n| Frac::new(n, 8).unwrap()),
            })
            .collect();
        e
    }

    #[test]
    fn elements_stand_in_time_order() {
        let f = bravura();
        let order = |e: &Engraving| check(e, f).into_iter().filter(|x| x.rule == "x.order").count();
        // A later onset drawn left of an earlier one.
        let heads = [(6.0, 0), (3.0, 1), (9.0, 2)];
        assert_eq!(order(&bars(&heads, &[(1, 0, Some(0)), (1, 1, Some(2)), (1, 2, Some(4))])), 1);
        // `<< { e''2 d''2 } \\ { c''2 b'2 } >>` with the second branch's first chord shifted left
        // of the first's (crossed voices): equal onsets, in either order.
        let heads = [(4.3, 0), (9.0, 1), (3.0, 2), (9.0, 3)];
        let crossed = [(1, 0, Some(0)), (1, 1, Some(4)), (1, 2, Some(0)), (1, 3, Some(4))];
        assert_eq!(order(&bars(&heads, &crossed)), 0);
        let heads = [(3.0, 0), (9.0, 1), (4.3, 2), (9.0, 3)];
        assert_eq!(order(&bars(&heads, &crossed)), 0);
        // `<< { s2 g''4 f''4 } \\ { c''2 b'2 } >>`: a branch starts left of what the other drew.
        let heads = [(6.0, 1), (9.0, 2), (3.0, 3), (6.0, 4)];
        let spacers = [(1, 0, Some(0)), (1, 1, Some(4)), (1, 2, Some(6)), (1, 3, Some(0)), (1, 4, Some(4))];
        assert_eq!(order(&bars(&heads, &spacers)), 0);
        // A whole-bar rest stands anywhere in its bar.
        let heads = [(6.0, 0), (3.0, 1)];
        assert_eq!(order(&bars(&heads, &[(1, 0, Some(0)), (1, 1, None)])), 0);
        // A bar variable used twice in a row: its indices start over, a new bar begins.
        let heads = [(3.0, 0), (6.0, 1), (9.0, 2), (12.0, 3)];
        assert_eq!(order(&bars(&heads, &[(1, 0, Some(0)), (1, 1, Some(4)), (1, 0, Some(0)), (1, 1, Some(4))])), 0);
        // Nothing stands left of an earlier bar, whatever its onset.
        let heads = [(3.0, 0), (12.0, 1), (15.0, 2), (2.0, 3)];
        assert_eq!(order(&bars(&heads, &[(1, 0, Some(0)), (2, 0, Some(0)), (2, 1, Some(4)), (2, 2, None)])), 1);
        assert_eq!(order(&bars(&heads, &[(1, 0, Some(0)), (2, 0, Some(0)), (2, 1, Some(2)), (2, 2, Some(4))])), 1);
        // The reused bar variable keeps the floor of the bar before.
        let heads = [(3.0, 0), (6.0, 1), (2.0, 2)];
        assert_eq!(order(&bars(&heads, &[(1, 0, Some(0)), (1, 1, Some(4)), (1, 0, Some(0))])), 1);
    }

    #[test]
    fn accidentals_are_judged_by_their_ink() {
        let f = bravura();
        let found = |items: Vec<Item>| check(&eng(items), f).into_iter().filter(|x| x.rule == "accidental.head").count();
        let sign = |code: u32, x: f32, y: f32| Item {
            shape: Shape::Glyph { code, x, y, scale: 1.0 },
            role: Role::Accidental,
            element: Some(1),
            staff: Some(0),
            addr: Addr::of(Target::Event { element: 1, part: EventPart::Head(0) }),
        };
        let (flat, sharp) = (crate::smufl::ACCIDENTAL_FLAT, crate::smufl::ACCIDENTAL_SHARP);
        // A head in a flat's open corner (above its bowl, right of its stem) with 0.2 sp of
        // white to the ink: the boxes overlap, the ink does not.
        let bands = crate::layout::columns::glyph_bands(f, flat, 1.0);
        let fb = crate::layout::columns::bbox(f, flat, 1.0);
        let top = bands.iter().find(|b| (b.y0 - fb.y0).abs() < 1e-4).unwrap();
        let (hx, hy) = (top.x1 + 0.2, top.y1 - 0.2 - 0.5);
        let (ax, ay) = (3.0 - hx, 2.0 - hy);
        let tucked = vec![sign(flat, ax, ay), head(3.0, 2.0, 0)];
        assert!(item_bounds(&tucked[0].shape, f).overlap(&item_bounds(&tucked[1].shape, f)) > 0.05);
        assert_eq!(found(tucked), 0);
        // A sharp whose strokes reach 0.04 sp into a head's glyph box.
        let sb = crate::layout::columns::bbox(f, sharp, 1.0);
        assert_eq!(found(vec![sign(sharp, 3.0 - sb.x1 + 0.04, 2.15), head(3.0, 2.0, 0)]), 1);
        assert_eq!(found(vec![sign(sharp, 3.0 - sb.x1 - 0.04, 2.15), head(3.0, 2.0, 0)]), 0);
    }

    #[test]
    fn dynamics_hairpins_and_texts_keep_apart() {
        let f = bravura();
        let found = |items: Vec<Item>| check(&eng(items), f).into_iter().filter(|x| x.rule == "dynamic.overlap").count();
        let mark = |e: u32, k: u16| Addr::of(Target::Event { element: e, part: EventPart::Mark(k) });
        let dynamic = |x: f32, addr: Addr| Item {
            shape: Shape::Glyph { code: crate::smufl::DYNAMIC_PIANO, x, y: 7.0, scale: 1.0 },
            role: Role::Dynamic,
            element: Some(0),
            staff: Some(0),
            addr,
        };
        let hairpin = |x0: f32, x1: f32, addr: Addr| Item {
            shape: Shape::Line { x0, y0: 6.6, x1, y1: 6.2, width: 0.1 },
            role: Role::Hairpin,
            element: Some(0),
            staff: Some(0),
            addr,
        };
        let text = |x: f32, addr: Addr| Item {
            shape: Shape::Text { text: "dolce".into(), x, y: 7.0, size: 2.2, style: crate::scene::TextStyle::Italic, anchor: crate::scene::TextAnchor::Start },
            role: Role::Text,
            element: Some(1),
            staff: Some(0),
            addr,
        };
        // A hairpin over another mark's dynamic, and clear of it.
        assert_eq!(found(vec![dynamic(3.0, mark(0, 0)), hairpin(3.2, 8.0, mark(1, 0))]), 1);
        assert_eq!(found(vec![dynamic(3.0, mark(0, 0)), hairpin(6.0, 8.0, mark(1, 0))]), 0);
        // The parts of one mark (a crescendo's word and its dashes) may touch.
        assert_eq!(found(vec![text(3.0, mark(0, 1)), hairpin(3.5, 8.0, mark(0, 1))]), 0);
        // Two dynamics drawn over each other; a text over a dynamic; two texts are not judged.
        assert_eq!(found(vec![dynamic(3.0, mark(0, 0)), dynamic(3.5, mark(1, 0))]), 1);
        assert_eq!(found(vec![dynamic(3.0, mark(0, 0)), text(3.4, mark(1, 1))]), 1);
        assert_eq!(found(vec![text(3.0, mark(0, 1)), text(3.4, mark(1, 1))]), 0);
        // On other staves.
        assert_eq!(found(vec![dynamic(3.0, mark(0, 0)), Item { staff: Some(1), ..dynamic(3.5, mark(1, 0)) }]), 0);
    }

    #[test]
    fn dynamics_are_judged_by_their_letters() {
        // Emmentaler's mf: its m is lower than the f's ascender. An sfz over the m, clear of its
        // letters, is clear of it although the boxes overlap; as the lanes place them.
        let f = crate::DEFAULT_FONT.font();
        let found = |items: Vec<Item>| check(&eng(items), f).into_iter().filter(|x| x.rule == "dynamic.overlap").count();
        let dynamic = |code: u32, x: f32, y: f32, e: u32| Item {
            shape: Shape::Glyph { code, x, y, scale: 1.0 },
            role: Role::Dynamic,
            element: Some(e),
            staff: Some(0),
            addr: Addr::of(Target::Event { element: e, part: EventPart::Mark(0) }),
        };
        let (sfz, mf) = (crate::smufl::DYNAMIC_SFORZATO, crate::smufl::DYNAMIC_MF);
        let letters = crate::layout::marks::dynamic_letter_boxes(f, "mf", mf);
        assert_eq!(letters.len(), 2, "mf is drawn by its letters");
        let m = letters[0];
        // The sfz's letters before its z end left of the m, its z stands over the m with its foot
        // `dy` below the m's top.
        let sl = crate::layout::marks::dynamic_letter_boxes(f, "sfz", sfz);
        assert_eq!(sl.len(), 3, "sfz is drawn by its letters");
        let (z, before) = (sl[2], sl[0].x1.max(sl[1].x1));
        let (x, y) = (3.0, 10.0);
        let at = |dy: f32| dynamic(sfz, x + m.x0 - 0.05 - before, y + m.y0 + dy - z.y1, 0);
        let clear = vec![at(-0.1), dynamic(mf, x, y, 1)];
        let boxes: Vec<Rect> = clear.iter().map(|it| item_bounds(&it.shape, f)).collect();
        assert!(boxes[0].overlap(&boxes[1]) > EPS_AREA, "the boxes overlap: {boxes:?}");
        assert_eq!(found(clear), 0);
        assert_eq!(found(vec![at(0.3), dynamic(mf, x, y, 1)]), 1);
    }

    #[test]
    fn marks_end_with_the_staff_lines() {
        let f = bravura();
        let found = |items: Vec<Item>| check(&eng(items), f).into_iter().filter(|x| x.rule == "marks.line_end").count();
        let line = Item {
            shape: Shape::Line { x0: 0.0, y0: 0.0, x1: 20.0, y1: 0.0, width: 0.1 },
            role: Role::StaffLine,
            element: None,
            staff: Some(0),
            addr: Addr::of(Target::Staff { staff: 0, part: crate::scene::NamePart::Whole }),
        };
        let tempo = |x: f32, role: Role| Item {
            shape: Shape::Text { text: "Andante".into(), x, y: -3.0, size: 2.2, style: crate::scene::TextStyle::Bold, anchor: crate::scene::TextAnchor::Start },
            role,
            element: None,
            staff: Some(0),
            addr: Addr::of(Target::Measure { label: 1, part: crate::scene::MeasurePart::Tempo }),
        };
        let w = item_bounds(&tempo(0.0, Role::Tempo).shape, f).x1;
        assert_eq!(found(vec![line.clone(), tempo(20.0 - w, Role::Tempo)]), 0);
        assert_eq!(found(vec![line.clone(), tempo(20.2 - w, Role::Tempo)]), 1);
        for role in [Role::RehearsalMark, Role::Text, Role::Dynamic] {
            assert_eq!(found(vec![line.clone(), tempo(20.2 - w, role)]), 1, "{role:?}");
        }
        // Other ink (a part's name, a hairpin's end at the bar line) is not judged.
        assert_eq!(found(vec![line, tempo(20.2 - w, Role::Hairpin)]), 0);
    }

    #[test]
    fn heads_a_third_apart_touch_without_colliding() {
        let (b, e) = (bravura(), crate::font::emmentaler());
        let rules = |e: &Engraving, f| check(e, f).into_iter().map(|x| x.rule).collect::<Vec<_>>();
        // Emmentaler's heads are 1.088 sp high.
        for f in [b, e] {
            assert!(rules(&eng(vec![head(1.0, 2.0, 0), head(1.0, 1.0, 1)]), f).is_empty());
            assert!(rules(&eng(vec![head(1.0, 2.0, 0), head(1.0, 1.5, 1)]), f).contains(&"heads.overlap"));
        }
    }
}
