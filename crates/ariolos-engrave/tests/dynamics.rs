//! Dynamics and hairpins at the edges of a bar. A dynamic in a gap that bar lines run through
//! (piano staff, bracketed group) keeps clear of them and stays centred on its note. A swell
//! (two hairpins with no dynamic at the joint) sits on one row with a small gap. A hairpin into
//! the next bar's first dynamic keeps its least length, ends before that dynamic, on one row.
//! A swell on short spacers under a held note keeps its row and its gap, too, its bar at the
//! end of the bar or line, and the dynamic that ends it keeps the row; so does a hairpin on
//! such a spacer after a dynamic, which starts after it, whichever `<< \\ >>` branch the
//! source writes first; a hairpin into the dynamic of another branch ends before it on its row.
//! A hairpin on a spacer at the column of another branch's dynamic gets its least length and
//! gaps between that dynamic and the next, on their row, on squeezed lines too.
//! Fixtures: `tests/fixtures/m4/dynamic-span-bar-*.ly`, `tests/fixtures/m4/hairpin-swell.ly`,
//! `tests/fixtures/m4/hairpin-swell-spacers.ly`, `tests/fixtures/m4/hairpin-swell-spacers-ends.ly`,
//! `tests/fixtures/m4/hairpin-after-spacer-dynamic.ly`, `tests/fixtures/m4/hairpin-into-next-bar.ly`,
//! `tests/fixtures/m4/hairpin-joint-other-branch.ly`, `tests/fixtures/m7/combine-swell.ly`.

use std::path::PathBuf;

use ariolos_engrave::app::{self, Display, Request};
use ariolos_engrave::checks::check;
use ariolos_engrave::combine::Spec;
use ariolos_engrave::dump::item_bounds;
use ariolos_engrave::font::Font;
use ariolos_engrave::front;
use ariolos_engrave::layout::{self, Options, PageSetup, View};
use ariolos_engrave::notation;
use ariolos_engrave::scene::{Engraving, Item, Rect, Role, System};

/// The least distance of a dynamic from a bar line through its gap, less rounding.
const BAR_PAD: f32 = 0.29;
/// The least length of a hairpin, less rounding.
const MIN_LEN: f32 = 1.49;
/// The least gap between a hairpin and the dynamic it ends at, less rounding.
const MIN_GAP: f32 = 0.55;
/// The least gap between a hairpin and the left edge of the bar line it stops at: 0.6 from the
/// line's middle, less half a thin bar line and rounding.
const BAR_GAP: f32 = 0.45;

fn font() -> &'static Font {
    ariolos_engrave::DEFAULT_FONT.font()
}

fn fixture(name: &str) -> String {
    std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(format!("{name}.ly"))).unwrap()
}

fn page(width_mm: f32) -> Options {
    Options { view: View::Pages(PageSetup { width_mm, ..PageSetup::default() }), ..Options::default() }
}

/// Pages of several widths and the strip: breaks fall before different bars.
fn views() -> [Options; 6] {
    [Options::default(), page(180.0), page(150.0), page(120.0), page(100.0), Options::endless()]
}

fn engrave(src: &str, opts: &Options) -> Engraving {
    let (piece, _) = front::build(src).unwrap_or_else(|e| panic!("refused: {e}"));
    let eng = layout::layout(&piece, &notation::notate(&piece), font(), opts);
    let findings = check(&eng, font());
    assert!(findings.is_empty(), "{:?}: {}", opts.view, findings[0]);
    eng
}

fn systems(eng: &Engraving) -> Vec<&System> {
    eng.pages.iter().flat_map(|p| p.systems.iter()).collect()
}

fn bounds(it: &Item) -> Rect {
    item_bounds(&it.shape, font())
}

fn id_of<'a>(eng: &'a Engraving, it: &Item) -> Option<&'a str> {
    it.element.map(|e| eng.elements[e as usize].id.as_str())
}

/// The box around the items of one role and element in a system; `None` without one.
fn union(eng: &Engraving, sys: &System, id: &str, role: Role) -> Option<Rect> {
    sys.items.iter().filter(|i| i.role == role && id_of(eng, i) == Some(id)).map(bounds).reduce(|a, b| Rect {
        x0: a.x0.min(b.x0),
        y0: a.y0.min(b.y0),
        x1: a.x1.max(b.x1),
        y1: a.y1.max(b.y1),
    })
}

/// The system that shows the element, and the element's box of `role` there.
fn find<'a>(eng: &'a Engraving, id: &str, role: Role) -> (&'a System, Rect) {
    let found: Vec<(&System, Rect)> = systems(eng).into_iter().filter_map(|s| union(eng, s, id, role).map(|r| (s, r))).collect();
    assert_eq!(found.len(), 1, "{id}: {role:?} in {} systems", found.len());
    found[0]
}

/// Every dynamic of the engraving keeps [`BAR_PAD`] from each bar line that passes its height.
/// Returns how many dynamics had such a bar line beside them.
fn assert_clear_of_bar_lines(eng: &Engraving, view: &View) -> usize {
    let mut beside = 0;
    for sys in systems(eng) {
        let bars: Vec<Rect> = sys.items.iter().filter(|i| i.role == Role::BarLine).map(bounds).collect();
        for d in sys.items.iter().filter(|i| i.role == Role::Dynamic) {
            let b = bounds(d);
            let crossing: Vec<&Rect> = bars.iter().filter(|l| l.y0 < b.y1 && b.y0 < l.y1).collect();
            beside += usize::from(!crossing.is_empty());
            for l in crossing {
                let gap = (l.x0 - b.x1).max(b.x0 - l.x1);
                assert!(gap >= BAR_PAD, "{view:?}: dynamic of {:?} at {:.2}..{:.2}, bar line at {:.2}..{:.2}", id_of(eng, d), b.x0, b.x1, l.x0, l.x1);
            }
        }
    }
    beside
}

/// The dynamic of a note stands centred under the note's heads.
fn assert_centred(eng: &Engraving, id: &str, view: &View) {
    let (sys, d) = find(eng, id, Role::Dynamic);
    let h = union(eng, sys, id, Role::NoteHead).unwrap_or_else(|| panic!("{id}: no head"));
    let (dc, hc) = ((d.x0 + d.x1) / 2.0, (h.x0 + h.x1) / 2.0);
    assert!((dc - hc).abs() < 0.3, "{view:?}: {id}: dynamic centred at {dc:.2}, heads at {hc:.2}");
}

#[test]
fn dynamic_in_a_piano_staff_keeps_clear_of_the_bar_lines() {
    let src = fixture("m4/dynamic-span-bar-piano");
    for opts in views() {
        let eng = engrave(&src, &opts);
        let beside = assert_clear_of_bar_lines(&eng, &opts.view);
        assert_eq!(beside, 6, "{:?}: the six dynamics stand in the gap the bar lines run through", opts.view);
        // The bar gives the room: the dynamics of notes stay on their notes.
        for id in ["upper.2:0", "upper.3:0", "upper.4:4", "upper.6:0"] {
            assert_centred(&eng, id, &opts.view);
        }
    }
}

#[test]
fn dynamic_in_a_bracketed_group_keeps_clear_of_the_bar_lines() {
    let src = fixture("m4/dynamic-span-bar-group");
    for opts in views() {
        let eng = engrave(&src, &opts);
        // Only the upper staff's dynamic has bar lines at its height.
        assert_eq!(assert_clear_of_bar_lines(&eng, &opts.view), 1, "{:?}", opts.view);
        assert_centred(&eng, "vna.2:0", &opts.view);
        assert_centred(&eng, "vc.2:0", &opts.view);
    }
}

/// Two hairpins that meet at a note: one row, the second starts a little after the first ends.
fn assert_joint(eng: &Engraving, first: &str, second: &str, view: &View) {
    let (sys, a) = find(eng, first, Role::Hairpin);
    let b = union(eng, sys, second, Role::Hairpin).unwrap_or_else(|| panic!("{view:?}: {second} not on the line of {first}"));
    let (ya, yb) = ((a.y0 + a.y1) / 2.0, (b.y0 + b.y1) / 2.0);
    assert!((ya - yb).abs() < 0.01, "{view:?}: {first} at y {ya:.2}, {second} at y {yb:.2}");
    let gap = b.x0 - a.x1;
    assert!((0.3..=1.0).contains(&gap), "{view:?}: {first} ends at {:.2}, {second} starts at {:.2}", a.x1, b.x0);
    assert!(a.x1 - a.x0 >= MIN_LEN && b.x1 - b.x0 >= MIN_LEN, "{view:?}: {first} and {second} too short");
}

#[test]
fn swell_sits_on_one_row_with_a_gap_at_the_joint() {
    let src = fixture("m4/hairpin-swell");
    for opts in views() {
        let eng = engrave(&src, &opts);
        // Bar 1 plain, bar 2 with the first hairpin ended by `\!` at the joint.
        assert_joint(&eng, "fl.1:0", "fl.1:2", &opts.view);
        assert_joint(&eng, "fl.2:0", "fl.2:2", &opts.view);
        // The second hairpin starts at its note either way.
        for id in ["fl.1:2", "fl.2:2"] {
            let (sys, pin) = find(&eng, id, Role::Hairpin);
            let head = union(&eng, sys, id, Role::NoteHead).unwrap();
            assert!((pin.x0 - head.x0).abs() < 0.3, "{:?}: {id}: hairpin from {:.2}, note at {:.2}", opts.view, pin.x0, head.x0);
        }
    }
}

/// The box of the hairpin that the event `id` starts (a spacer has no element: by its
/// address), and the system it is drawn in.
fn hairpin_of<'a>(eng: &'a Engraving, id: &str) -> (&'a System, Rect) {
    let mine = |i: &&Item| i.role == Role::Hairpin && eng.address(&i.addr).starts_with(&format!("n:{id}/"));
    let found: Vec<(&System, Rect)> = systems(eng)
        .into_iter()
        .filter_map(|s| s.items.iter().filter(mine).map(bounds).reduce(|a, b| Rect { x0: a.x0.min(b.x0), y0: a.y0.min(b.y0), x1: a.x1.max(b.x1), y1: a.y1.max(b.y1) }).map(|r| (s, r)))
        .collect();
    assert_eq!(found.len(), 1, "{id}: hairpin in {} systems", found.len());
    found[0]
}

#[test]
fn swell_on_spacers_under_a_held_note_keeps_its_row_and_gap() {
    let src = fixture("m4/hairpin-swell-spacers");
    let mut stretched = 0;
    for opts in views() {
        let eng = engrave(&src, &opts);
        let view = &opts.view;
        for bar in (1..=17).filter(|b| b % 2 == 1 || b % 4 == 0) {
            // Event 0 is the held note, events 1 and 2 the spacers of the two hairpins.
            let (first, second) = (format!("fl.{bar}:1"), format!("fl.{bar}:2"));
            let ((sys, a), (sys_b, b)) = (hairpin_of(&eng, &first), hairpin_of(&eng, &second));
            assert!(std::ptr::eq(sys, sys_b), "{view:?}: bar {bar}: the swell on two lines");
            let (ya, yb) = ((a.y0 + a.y1) / 2.0, (b.y0 + b.y1) / 2.0);
            assert!((ya - yb).abs() < 0.01, "{view:?}: bar {bar}: hairpins at y {ya:.2} and {yb:.2}");
            let gap = b.x0 - a.x1;
            assert!((gap - 0.6).abs() < 0.05, "{view:?}: bar {bar}: first ends at {:.2}, second starts at {:.2}", a.x1, b.x0);
            assert!(a.x1 - a.x0 >= MIN_LEN && b.x1 - b.x0 >= MIN_LEN, "{view:?}: bar {bar}: a hairpin too short");
            // The first at its least length: the case with no room between the spacers.
            stretched += usize::from(a.x1 - a.x0 < MIN_LEN + 0.25);
            // No other hairpin or dynamic lies over either hairpin.
            let prefix = |id: &str| format!("n:{id}/");
            for it in sys.items.iter().filter(|i| matches!(i.role, Role::Hairpin | Role::Dynamic)) {
                let addr = eng.address(&it.addr);
                if addr.starts_with(&prefix(&first)) || addr.starts_with(&prefix(&second)) {
                    continue;
                }
                let r = bounds(it);
                for pin in [a, b] {
                    let clear = r.x1 <= pin.x0 || pin.x1 <= r.x0 || r.y1 <= pin.y0 || pin.y1 <= r.y0;
                    assert!(clear, "{view:?}: bar {bar}: {addr} at {r:?} over the hairpin {pin:?}");
                }
            }
        }
    }
    assert!(stretched >= 20, "{stretched} swells with the first hairpin at its least length");
}

/// Swells on spacers at the ends of their room (`m4/hairpin-swell-spacers-ends.ly`): (bar, the
/// spacers that start the two hairpins, the end dynamic when one ends the swell).
const SWELL_ENDS: [(usize, usize, usize, Option<&str>); 12] = [
    (1, 1, 2, Some("fl.1:3")),
    (3, 1, 2, Some("fl.3:3")),
    (4, 2, 3, Some("fl.5:0")),
    (6, 4, 5, None),
    (7, 1, 2, None),
    (8, 2, 3, None),
    (10, 1, 2, Some("fl.10:3")),
    (12, 1, 2, Some("fl.12:3")),
    (13, 2, 3, Some("fl.14:0")),
    (15, 4, 5, None),
    (16, 1, 2, None),
    (17, 2, 3, None),
];

#[test]
fn swell_on_spacers_keeps_its_bar_and_its_end_dynamic_keeps_the_row() {
    let src = fixture("m4/hairpin-swell-spacers-ends");
    let mut line_ends = 0;
    for opts in views() {
        let eng = engrave(&src, &opts);
        let view = &opts.view;
        for (bar, one, two, end) in SWELL_ENDS {
            let (first, second) = (format!("fl.{bar}:{one}"), format!("fl.{bar}:{two}"));
            let ((sys, a), (sys_b, b)) = (hairpin_of(&eng, &first), hairpin_of(&eng, &second));
            assert!(std::ptr::eq(sys, sys_b), "{view:?}: bar {bar}: the swell on two lines");
            let (ya, yb) = ((a.y0 + a.y1) / 2.0, (b.y0 + b.y1) / 2.0);
            assert!((ya - yb).abs() < 0.01, "{view:?}: bar {bar}: hairpins at y {ya:.2} and {yb:.2}");
            let gap = b.x0 - a.x1;
            assert!((gap - 0.6).abs() < 0.05, "{view:?}: bar {bar}: first ends at {:.2}, second starts at {:.2}", a.x1, b.x0);
            assert!(a.x1 - a.x0 >= MIN_LEN && b.x1 - b.x0 >= MIN_LEN, "{view:?}: bar {bar}: a hairpin too short");
            // Inside its bar: the second ends before the bar line, also at a line's end.
            let (start, bar_line) = sys.measure_x[bar - 1 - sys.first_measure];
            assert!(a.x0 >= start, "{view:?}: bar {bar}: the swell starts at {:.2}, the bar at {start:.2}", a.x0);
            assert!(b.x1 <= bar_line - BAR_GAP, "{view:?}: bar {bar}: the swell ends at {:.2}, the bar line at {bar_line:.2}", b.x1);
            line_ends += usize::from(sys.last_measure == bar - 1);
            // A swell after another keeps its own beats: it starts at its held note.
            if one == 1 {
                let head = union(&eng, sys, &format!("fl.{bar}:0"), Role::NoteHead).unwrap();
                assert!((a.x0 - head.x0).abs() < 0.3, "{view:?}: bar {bar}: the swell from {:.2}, its note at {:.2}", a.x0, head.x0);
            }
            // The end dynamic on the hairpins' row, after them, where the line shows it.
            let Some(d) = end.and_then(|id| union(&eng, sys, id, Role::Dynamic)) else { continue };
            assert!(d.y0 < yb && yb < d.y1, "{view:?}: bar {bar}: hairpins at y {yb:.2}, the end dynamic at {:.2}..{:.2}", d.y0, d.y1);
            assert!(d.x0 >= b.x1 + MIN_GAP, "{view:?}: bar {bar}: the swell ends at {:.2}, the dynamic starts at {:.2}", b.x1, d.x0);
        }
    }
    assert!(line_ends >= 2, "{line_ends} swells end a line");
}

#[test]
fn swell_of_two_combined_parts_is_drawn_once_on_one_row() {
    let src = fixture("m7/combine-swell");
    for endless in [false, true] {
        let display = Display { combine: Some(Spec { auto: true, ..Spec::default() }), endless, ..Display::default() };
        let eng = app::engrave(&src, &Request { display: Some(display), ..Request::default() }).unwrap().engraving;
        let findings = check(&eng, font());
        assert!(findings.is_empty(), "endless {endless}: {}", findings[0]);
        // Two lines a hairpin: the four hairpins of one part, none of the other drawn again.
        let pins: Vec<Rect> = systems(&eng).iter().flat_map(|s| s.items.iter()).filter(|i| i.role == Role::Hairpin).map(bounds).collect();
        assert_eq!(pins.len(), 8, "endless {endless}");
        // (left, right, top, bottom) of each hairpin, its two lines taken together.
        let mut spans: Vec<(f32, f32, f32, f32)> = Vec::new();
        for r in &pins {
            match spans.iter_mut().find(|s| (s.0 - r.x0).abs() < 0.01 && (s.1 - r.x1).abs() < 0.01) {
                Some(s) => (s.2, s.3) = (s.2.min(r.y0), s.3.max(r.y1)),
                None => spans.push((r.x0, r.x1, r.y0, r.y1)),
            }
        }
        spans.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert_eq!(spans.len(), 4, "endless {endless}: {spans:?}");
        for pair in spans.chunks(2) {
            let gap = pair[1].0 - pair[0].1;
            assert!((0.3..=1.0).contains(&gap), "endless {endless}: hairpins {pair:?}");
            let (ya, yb) = ((pair[0].2 + pair[0].3) / 2.0, (pair[1].2 + pair[1].3) / 2.0);
            assert!((ya - yb).abs() < 0.01, "endless {endless}: hairpins {pair:?}");
        }
    }
}

#[test]
fn hairpin_into_the_next_bars_dynamic_keeps_its_length_and_row() {
    let src = fixture("m4/hairpin-into-next-bar");
    for opts in views() {
        let eng = engrave(&src, &opts);
        for (from, to) in [("fl.2:0", "fl.3:0"), ("fl.4:2", "fl.5:0")] {
            let (sys, pin) = find(&eng, from, Role::Hairpin);
            assert!(pin.x1 - pin.x0 >= MIN_LEN, "{:?}: {from}: hairpin {:.2} long", opts.view, pin.x1 - pin.x0);
            let start = union(&eng, sys, from, Role::Dynamic).unwrap();
            assert!(pin.x0 >= start.x1 + 0.3, "{:?}: {from}: hairpin from {:.2}, its dynamic to {:.2}", opts.view, pin.x0, start.x1);
            // The end dynamic, where the line shows it.
            let Some(end) = union(&eng, sys, to, Role::Dynamic) else { continue };
            assert!(pin.x1 <= end.x0 - 0.3, "{:?}: {from}: hairpin to {:.2}, end dynamic from {:.2}", opts.view, pin.x1, end.x0);
            let mid = (pin.y0 + pin.y1) / 2.0;
            for (what, d) in [("start", start), ("end", end)] {
                assert!(d.y0 < mid && mid < d.y1, "{:?}: {from}: hairpin at y {mid:.2}, {what} dynamic at {:.2}..{:.2}", opts.view, d.y0, d.y1);
            }
            assert!((start.y1 - end.y1).abs() < 0.6, "{:?}: {from}: dynamics at {:.2} and {:.2}", opts.view, start.y1, end.y1);
        }
    }
}

/// A dynamic, then a hairpin on a later short spacer under a held note
/// (`m4/hairpin-after-spacer-dynamic.ly`): (bar, the event of the dynamic, the spacer that
/// starts the hairpin, the dynamic that ends it when one does).
const AFTER_DYNAMIC: [(usize, &str, &str, Option<&str>); 16] = [
    (1, "fl.1:1", "fl.1:2", Some("fl.2:0")),
    (3, "fl.3:1", "fl.3:2", None),
    (5, "fl.5:1", "fl.5:2", Some("fl.5:3")),
    (6, "fl.6:1", "fl.6:2", Some("fl.6:4")),
    (7, "fl.7:2", "fl.7:3", Some("fl.8:0")),
    (9, "fl.9:2", "fl.9:3", Some("fl.10:0")),
    (11, "fl.11:0", "fl.11:2", Some("fl.12:0")),
    (13, "fl.13:0", "fl.13:2", Some("fl.14:0")),
    (15, "fl.15:0", "fl.15:1", Some("fl.15:3")),
    (17, "fl.17:3", "fl.17:0", Some("fl.17:2")),
    (18, "fl.18:3", "fl.18:1", Some("fl.19:0")),
    (21, "fl.21:0", "fl.21:1", Some("fl.22:2")),
    (22, "fl.22:2", "fl.22:0", Some("fl.23:0")),
    (25, "fl.25:2", "fl.25:0", Some("fl.26:0")),
    (27, "fl.27:0", "fl.27:1", Some("fl.28:2")),
    (28, "fl.28:2", "fl.28:0", Some("fl.29:0")),
];

/// A hairpin on a spacer that ends at the dynamic of another branch at the moment the next
/// hairpin starts (`\< f \>`, bars 20 to 28): (the spacer that starts it, the dynamic).
const INTO_DYNAMIC: [(&str, &str); 4] = [("fl.20:1", "fl.21:0"), ("fl.21:1", "fl.22:2"), ("fl.24:0", "fl.25:2"), ("fl.27:1", "fl.28:2")];

/// The box of the items of `role` addressed to the marks of event `id` in a system.
fn marks_of(eng: &Engraving, sys: &System, id: &str, role: Role) -> Option<Rect> {
    let prefix = format!("n:{id}/");
    sys.items.iter().filter(|i| i.role == role && eng.address(&i.addr).starts_with(&prefix)).map(bounds).reduce(|a, b| Rect {
        x0: a.x0.min(b.x0),
        y0: a.y0.min(b.y0),
        x1: a.x1.max(b.x1),
        y1: a.y1.max(b.y1),
    })
}

/// A hairpin that event `start` starts in bar `bar` after the dynamic of event `before`: after
/// that dynamic, on its row, inside its bar; where the line shows its end, at least its least
/// length and, with the dynamic `end` ending it, on that dynamic's row before it. Returns
/// whether the hairpin is broken at a line end.
fn assert_after_dynamic(eng: &Engraving, what: &str, bar: usize, before: &str, start: &str, end: Option<&str>) -> bool {
    // The hairpin's piece on the line of its start.
    let (sys, pin) = systems(eng)
        .into_iter()
        .find_map(|s| marks_of(eng, s, start, Role::Hairpin).map(|r| (s, r)))
        .unwrap_or_else(|| panic!("{what}: bar {bar}: no hairpin"));
    let d = marks_of(eng, sys, before, Role::Dynamic).unwrap_or_else(|| panic!("{what}: bar {bar}: no dynamic on the hairpin's line"));
    // After the dynamic, on its row, inside the bar.
    assert!(pin.x0 >= d.x1 + MIN_GAP, "{what}: bar {bar}: the dynamic ends at {:.2}, the hairpin starts at {:.2}", d.x1, pin.x0);
    let mid = (pin.y0 + pin.y1) / 2.0;
    assert!(d.y0 < mid && mid < d.y1, "{what}: bar {bar}: hairpin at y {mid:.2}, the dynamic at {:.2}..{:.2}", d.y0, d.y1);
    let (bar_start, _) = sys.measure_x[bar - 1 - sys.first_measure];
    assert!(pin.x0 >= bar_start, "{what}: bar {bar}: the hairpin starts at {:.2}, the bar at {bar_start:.2}", pin.x0);
    let broken = sys.last_measure < bar - 1 + usize::from(end.is_some_and(|e| !e.starts_with(&format!("fl.{bar}:"))));
    if broken {
        return true;
    }
    assert!(pin.x1 - pin.x0 >= MIN_LEN, "{what}: bar {bar}: the hairpin {:.2} long", pin.x1 - pin.x0);
    // The dynamic that ends it on the same row, after it.
    if let Some(e) = end.and_then(|id| marks_of(eng, sys, id, Role::Dynamic)) {
        assert!(e.y0 < mid && mid < e.y1, "{what}: bar {bar}: hairpin at y {mid:.2}, the end dynamic at {:.2}..{:.2}", e.y0, e.y1);
        assert!(e.x0 >= pin.x1 + MIN_GAP, "{what}: bar {bar}: the hairpin ends at {:.2}, the dynamic starts at {:.2}", pin.x1, e.x0);
    }
    false
}

#[test]
fn hairpin_after_a_dynamic_on_spacers_keeps_its_row() {
    let src = fixture("m4/hairpin-after-spacer-dynamic");
    let mut line_ends = 0;
    for opts in views() {
        let eng = engrave(&src, &opts);
        let view = &opts.view;
        let what = format!("{view:?}");
        for (bar, before, start, end) in AFTER_DYNAMIC {
            line_ends += usize::from(assert_after_dynamic(&eng, &what, bar, before, start, end));
        }
        for (start, at) in INTO_DYNAMIC {
            // On the dynamic's line: before it, on its row.
            let (sys, d) = systems(&eng)
                .into_iter()
                .find_map(|s| marks_of(&eng, s, at, Role::Dynamic).map(|r| (s, r)))
                .unwrap_or_else(|| panic!("{view:?}: {at}: no dynamic"));
            let Some(pin) = marks_of(&eng, sys, start, Role::Hairpin) else { continue };
            let mid = (pin.y0 + pin.y1) / 2.0;
            assert!(d.y0 < mid && mid < d.y1, "{view:?}: {start}: hairpin at y {mid:.2}, the dynamic {at} at {:.2}..{:.2}", d.y0, d.y1);
            assert!(d.x0 >= pin.x1 + MIN_GAP, "{view:?}: {start}: the hairpin ends at {:.2}, the dynamic {at} starts at {:.2}", pin.x1, d.x0);
        }
    }
    assert!(line_ends >= 1, "{line_ends} hairpins broken at a line end");
}

/// Hairpins on spacers at the columns of the other `<< \\ >>` branch's dynamics
/// (`m4/hairpin-joint-other-branch.ly`): (bar, the dynamic at the spacer's column, the spacer
/// that starts the hairpin, the dynamic that ends it).
const JOINTS: [(usize, &str, &str, &str); 16] = [
    (1, "fl.1:0", "fl.1:3", "fl.1:1"),
    (1, "fl.1:1", "fl.1:4", "fl.1:2"),
    (2, "fl.2:3", "fl.2:0", "fl.2:4"),
    (2, "fl.2:4", "fl.2:1", "fl.2:5"),
    (3, "fl.3:0", "fl.3:3", "fl.3:1"),
    (3, "fl.3:1", "fl.3:4", "fl.3:2"),
    (4, "fl.4:3", "fl.4:0", "fl.4:4"),
    (4, "fl.4:4", "fl.4:1", "fl.4:5"),
    (6, "fl.6:0", "fl.6:2", "fl.6:1"),
    (6, "fl.6:1", "fl.6:3", "fl.7:0"),
    (9, "fl.9:2", "fl.9:0", "fl.9:3"),
    (9, "fl.9:3", "fl.9:1", "fl.10:0"),
    (12, "fl.12:0", "fl.12:2", "fl.12:1"),
    (12, "fl.12:1", "fl.12:4", "fl.13:0"),
    (15, "fl.15:3", "fl.15:0", "fl.15:4"),
    (15, "fl.15:4", "fl.15:2", "fl.16:0"),
];

#[test]
fn hairpin_on_a_spacer_beside_another_branchs_dynamic_gets_its_room() {
    let src = fixture("m4/hairpin-joint-other-branch");
    let mut runs: Vec<Options> = views().into();
    // Larger staff sizes squeeze the lines of sixteenths around the joints.
    runs.extend([2.2, 2.6, 3.0].map(|mm| Options { staff_space_mm: mm, ..Options::default() }));
    let mut whole = 0;
    for opts in runs {
        let eng = engrave(&src, &opts);
        let what = format!("{:?} at {} mm", opts.view, opts.staff_space_mm);
        for (bar, before, start, end) in JOINTS {
            whole += usize::from(!assert_after_dynamic(&eng, &what, bar, before, start, Some(end)));
        }
    }
    assert!(whole >= 9 * 12, "{whole} hairpins checked whole");
}
