//! Signs of heads that share a line and octave with another alteration, and signs of crossed
//! voices. A head tied in beside a struck head of another alteration: both print their sign,
//! within a line and at a line start; two tied heads of different alterations print theirs
//! where they start a line. A tie ends before the signs of its end head. The signs of a chord
//! moved right of the other voice's chord stand left of both chords, and a tie into the other
//! chord ends before them. The ties of two crossed voices take the sides of a chord's ties, so
//! they never cross and their stubs at a line start stand apart before the sign; a tie that
//! runs between the heads of its chord moves its end past the other voice's head beside it and
//! that head's dot, and ends before a sign there, keeping its length, counted after its own
//! chord's dots. Where only one of two crossed voices ties, the tie curves away from the other
//! voice's head, every tie of a tied chord alike, and starts after or ends before that head's
//! stem where it stays attached: the half of a tie broken at a line end or start moves only
//! past a stem right after its head or dot and otherwise keeps its path from its head, with its
//! least length. Where both crossed voices tie, chords too, no two ties meet and none touches
//! another voice's head, whole or broken at a line.
//! Fixtures: `tests/fixtures/m4/accidental-tied-*.ly`, `tests/fixtures/m4/tie-crossed-voices.ly`,
//! `tests/fixtures/m4/tie-crossed-chords.ly`, `tests/fixtures/m4/tie-crossed-dots-signs.ly`,
//! `tests/fixtures/m4/tie-dotted-chord-sign.ly`, `tests/fixtures/m4/tie-crossed-one-voice.ly`,
//! `tests/fixtures/m4/tie-crossed-line-end.ly`, `tests/fixtures/m4/tie-crossed-second-chord.ly`,
//! `tests/fixtures/m7/combine-crossed-sign.ly`.

use std::path::PathBuf;

use ariolos_engrave::app::{self, Display, Request};
use ariolos_engrave::checks::check;
use ariolos_engrave::combine::Spec;
use ariolos_engrave::dump::item_bounds;
use ariolos_engrave::font::{transform_path, Font};
use ariolos_engrave::front;
use ariolos_engrave::layout::{self, Options, PageSetup, View};
use ariolos_engrave::notation;
use ariolos_engrave::scene::{Engraving, Item, PathCmd, Rect, Role, Shape, System};
use ariolos_engrave::smufl::{ACCIDENTAL_FLAT, ACCIDENTAL_NATURAL, ACCIDENTAL_SHARP};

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

/// Items of one role and element in a system.
fn of<'a>(eng: &Engraving, sys: &'a System, id: &str, role: Role) -> Vec<&'a Item> {
    sys.items.iter().filter(|i| i.role == role && i.element.is_some_and(|e| eng.elements[e as usize].id == id)).collect()
}

/// The one sign of a single note: glyph code and box.
fn sign(eng: &Engraving, sys: &System, id: &str) -> Option<(u32, Rect)> {
    let signs = of(eng, sys, id, Role::Accidental);
    assert!(signs.len() <= 1, "{id}: {} signs", signs.len());
    signs.first().map(|i| match i.shape {
        Shape::Glyph { code, .. } => (code, bounds(i)),
        _ => panic!("{id}: a sign that is no glyph"),
    })
}

fn head(eng: &Engraving, sys: &System, id: &str) -> Rect {
    let heads = of(eng, sys, id, Role::NoteHead);
    assert_eq!(heads.len(), 1, "{id}");
    bounds(heads[0])
}

/// Two single notes of one moment on one line: each prints the sign asked for, the signs stand
/// left of both heads, in the order of their heads and apart.
fn assert_pair(eng: &Engraving, sys: &System, a: (&str, u32), b: (&str, u32)) -> f32 {
    let (sa, sb) = (sign(eng, sys, a.0), sign(eng, sys, b.0));
    let (Some((ca, ra)), Some((cb, rb))) = (sa, sb) else { panic!("{} and {}: signs {sa:?} and {sb:?}", a.0, b.0) };
    assert_eq!((ca, cb), (a.1, b.1), "{} and {}: wrong signs", a.0, b.0);
    let (ha, hb) = (head(eng, sys, a.0), head(eng, sys, b.0));
    let heads_left = ha.x0.min(hb.x0);
    assert!(ra.x1 <= heads_left + 1e-3 && rb.x1 <= heads_left + 1e-3, "{} and {}: a sign right of a head", a.0, b.0);
    let (first, second) = if ha.x0 <= hb.x0 { (ra, rb) } else { (rb, ra) };
    assert!(first.x1 <= second.x0 + 1e-3, "{} and {}: signs {ra:?} {rb:?} out of the order of heads {ha:?} {hb:?}", a.0, b.0);
    ra.x0.min(rb.x0)
}

/// The piece of a tie that ends at the head of `to` in this system ends before `signs_left`.
fn assert_tie_stops(eng: &Engraving, sys: &System, from: &str, to: &str, signs_left: f32) {
    let end = head(eng, sys, to).x0;
    let tie = of(eng, sys, from, Role::Tie)
        .into_iter()
        .chain(of(eng, sys, to, Role::Tie))
        .map(bounds)
        .filter(|t| t.x1 <= end + 0.5)
        .max_by(|a, b| a.x1.total_cmp(&b.x1))
        .unwrap_or_else(|| panic!("no tie into {to}"));
    assert!(tie.x1 <= signs_left + 0.01, "{to}: tie {tie:?} runs into the signs at {signs_left}");
    assert!(tie.x1 - tie.x0 > 0.5, "{to}: tie {tie:?} too short");
}

/// The system that holds an element.
fn system_of<'a>(eng: &'a Engraving, id: &str) -> &'a System {
    systems(eng).into_iter().find(|s| !of(eng, s, id, Role::NoteHead).is_empty()).unwrap_or_else(|| panic!("no head of {id}"))
}

#[test]
fn a_tied_head_beside_a_struck_head_of_another_alteration_prints_its_sign() {
    let src = fixture("m4/accidental-tied-beside-struck");
    // (tied head, its sign, struck head, its sign, where the tie starts).
    let pairs = [
        ("up.1:1", ACCIDENTAL_NATURAL, "lo.1:1", ACCIDENTAL_FLAT, "up.1:0"),
        ("up.2:1", ACCIDENTAL_FLAT, "lo.2:1", ACCIDENTAL_NATURAL, "up.2:0"),
        ("up.4:0", ACCIDENTAL_NATURAL, "lo.4:0", ACCIDENTAL_SHARP, "up.3:1"),
    ];
    for opts in views() {
        let eng = engrave(&src, &opts);
        for (tied, tied_sign, struck, struck_sign, from) in pairs {
            let sys = system_of(&eng, tied);
            let left = assert_pair(&eng, sys, (tied, tied_sign), (struck, struck_sign));
            assert_tie_stops(&eng, sys, from, tied, left);
        }
        // A tied head beside a struck head on another line prints none.
        let sys = system_of(&eng, "up.5:0");
        assert_eq!(sign(&eng, sys, "up.5:0"), None);
        assert_eq!(sign(&eng, sys, "lo.5:0"), None);
    }
}

#[test]
fn tied_heads_of_different_alterations_print_their_signs_at_a_line_start() {
    let src = fixture("m4/accidental-tied-line-start");
    let (mut struck_starts, mut tied_starts, mut within) = (0, 0, 0);
    for opts in views() {
        let eng = engrave(&src, &opts);
        for sys in systems(&eng) {
            for k in sys.first_measure..=sys.last_measure {
                let (up, lo) = (format!("up.{}:0", k + 1), format!("lo.{}:0", k + 1));
                let starts_line = k == sys.first_measure;
                match k + 1 {
                    // A struck c beside c-flat tied over the bar line: both signs, wherever the bar stands.
                    2..=7 => {
                        let left = assert_pair(&eng, sys, (&up, ACCIDENTAL_NATURAL), (&lo, ACCIDENTAL_FLAT));
                        assert_tie_stops(&eng, sys, &format!("lo.{k}:5"), &lo, left);
                        struck_starts += usize::from(starts_line);
                    }
                    // c-sharp and c both tied over the bar line: both signs where the bar starts a line, none within one.
                    9..=12 if starts_line => {
                        let left = assert_pair(&eng, sys, (&up, ACCIDENTAL_SHARP), (&lo, ACCIDENTAL_NATURAL));
                        assert_tie_stops(&eng, sys, &format!("up.{k}:5"), &up, left);
                        tied_starts += 1;
                    }
                    9..=12 => {
                        assert_eq!((sign(&eng, sys, &up), sign(&eng, sys, &lo)), (None, None), "bar {}", k + 1);
                        within += 1;
                    }
                    _ => {}
                }
            }
        }
    }
    assert!(struck_starts >= 4 && tied_starts >= 4 && within >= 4, "{struck_starts} and {tied_starts} line starts, {within} within a line");
}

#[test]
fn the_signs_of_crossed_players_on_a_combined_staff_stand_left_of_both_heads() {
    let src = fixture("m7/combine-crossed-sign");
    // (first player, second player above it, signs of the moment).
    let moments = [("oba.1:1", "obb.1:1", 1), ("oba.2:0", "obb.2:0", 1), ("oba.2:2", "obb.2:1", 1), ("oba.2:3", "obb.2:2", 1), ("oba.3:0", "obb.3:0", 2), ("oba.3:1", "obb.3:1", 1), ("oba.4:0", "obb.4:0", 1), ("oba.5:2", "obb.5:1", 1)];
    for endless in [false, true] {
        let display = Display { combine: Some(Spec { auto: true, ..Spec::default() }), endless, ..Display::default() };
        let eng = app::engrave(&src, &Request { display: Some(display), ..Request::default() }).unwrap().engraving;
        let findings = check(&eng, font());
        assert!(findings.is_empty(), "{}", findings[0]);
        for (first, second, count) in moments {
            let sys = system_of(&eng, first);
            let (a, b) = (head(&eng, sys, first), head(&eng, sys, second));
            // The first player's head, stem up, stands right of the second's: side by side.
            assert!(a.x0 >= b.x1 - 0.2, "{first}: heads {a:?} {b:?} not side by side");
            let signs: Vec<Rect> =
                of(&eng, sys, first, Role::Accidental).into_iter().chain(of(&eng, sys, second, Role::Accidental)).map(bounds).collect();
            assert_eq!(signs.len(), count, "{first}");
            for s in signs {
                assert!(s.x1 <= b.x0 + 1e-3, "{first}: sign {s:?} not left of both heads {b:?} {a:?}");
            }
        }
        // The second player alone is dotted: its dot stands between the heads, beside its own,
        // not right of the first player's undotted note.
        let sys = system_of(&eng, "oba.4:0");
        let (a, b) = (head(&eng, sys, "oba.4:0"), head(&eng, sys, "obb.4:0"));
        let dots = of(&eng, sys, "obb.4:0", Role::Dot);
        assert_eq!(dots.len(), 1);
        let dot = bounds(dots[0]);
        assert!(dot.x0 >= b.x1 && dot.x1 <= a.x0, "dot {dot:?} not between the heads {b:?} {a:?}");
        // The tie into the second player's head ends before the first player's sign, which
        // stands left of both heads in its path.
        let sys = system_of(&eng, "oba.5:2");
        let (_, flat) = sign(&eng, sys, "oba.5:2").unwrap();
        assert_tie_stops(&eng, sys, "obb.5:0", "obb.5:1", flat.x0);
    }
}

/// The box around the pieces of the ties drawn for an element in a system; `None` without one.
fn tie(eng: &Engraving, sys: &System, id: &str) -> Option<Rect> {
    of(eng, sys, id, Role::Tie).into_iter().map(bounds).reduce(|a, b| Rect { x0: a.x0.min(b.x0), y0: a.y0.min(b.y0), x1: a.x1.max(b.x1), y1: a.y1.max(b.y1) })
}

/// The ties drawn for `upper` (the higher head) and `lower` in a system stand apart: the upper
/// head's above its head's middle, the lower head's below its own, with white between them.
fn assert_ties_apart(eng: &Engraving, sys: &System, upper: (&str, &str), lower: (&str, &str), view: &View) -> (Rect, Rect) {
    let (Some(a), Some(b)) = (tie(eng, sys, upper.0), tie(eng, sys, lower.0)) else { panic!("{view:?}: no ties of {} and {}", upper.0, lower.0) };
    let (ha, hb) = (head(eng, system_of(eng, upper.1), upper.1), head(eng, system_of(eng, lower.1), lower.1));
    assert!(a.y1 < (ha.y0 + ha.y1) / 2.0, "{view:?}: {}: tie {a:?} not above its head {ha:?}", upper.0);
    assert!(b.y0 > (hb.y0 + hb.y1) / 2.0, "{view:?}: {}: tie {b:?} not below its head {hb:?}", lower.0);
    assert!(a.y1 + 0.3 <= b.y0, "{view:?}: ties of {} and {} meet: {a:?} {b:?}", upper.0, lower.0);
    (a, b)
}

#[test]
fn ties_of_crossed_voices_never_cross() {
    let src = fixture("m4/tie-crossed-voices");
    let mut line_starts = 0;
    for opts in views() {
        let eng = engrave(&src, &opts);
        let view = &opts.view;
        // Bars 1 to 7: b-flat (first voice, stems up) under d, tied inside the bar and over the
        // bar line.
        for bar in 1..=7 {
            let id = |voice: &str, bar: usize, event: usize| format!("{voice}.{bar}:{event}");
            for event in [2, 3] {
                let (lo, up) = (id("lo", bar, event), id("up", bar, event));
                assert_ties_apart(&eng, system_of(&eng, &up), (&lo, &lo), (&up, &up), view);
            }
            // Where the next bar starts a line: two stubs, apart, each ending before the flat.
            let (lo, up) = (id("lo", bar + 1, 0), id("up", bar + 1, 0));
            let sys = system_of(&eng, &up);
            if sys.first_measure != bar {
                assert!(tie(&eng, sys, &up).is_none() && tie(&eng, sys, &lo).is_none(), "{view:?}: bar {}: a stub within a line", bar + 1);
                continue;
            }
            line_starts += 1;
            let (a, b) = assert_ties_apart(&eng, sys, (&lo, &lo), (&up, &up), view);
            let (code, flat) = sign(&eng, sys, &up).unwrap_or_else(|| panic!("{view:?}: {up}: no sign at the line start"));
            assert_eq!(code, ACCIDENTAL_FLAT);
            for (stub, what) in [(a, &lo), (b, &up)] {
                assert!(stub.x1 <= flat.x0 + 0.01, "{view:?}: {what}: stub {stub:?} runs into the flat {flat:?}");
                assert!(stub.x1 - stub.x0 > 0.5, "{view:?}: {what}: stub {stub:?} too short");
            }
        }
        // A second and a fifth apart: the same.
        for bar in [9, 10] {
            let (lo, up) = (format!("lo.{bar}:0"), format!("up.{bar}:0"));
            assert_ties_apart(&eng, system_of(&eng, &up), (&lo, &lo), (&up, &up), view);
        }
        // An octave apart the ties do not meet, and voices that are not crossed have nothing
        // to change: each tie on its voice's side (the first voice's above).
        for bar in [11, 12] {
            let (lo, up) = (format!("lo.{bar}:0"), format!("up.{bar}:0"));
            let sys = system_of(&eng, &up);
            let (a, b) = (tie(&eng, sys, &up).unwrap(), tie(&eng, sys, &lo).unwrap());
            let (ha, hb) = (head(&eng, sys, &up), head(&eng, sys, &lo));
            assert!(a.y1 < (ha.y0 + ha.y1) / 2.0, "{view:?}: {up}: tie {a:?} not above its head {ha:?}");
            assert!(b.y0 > (hb.y0 + hb.y1) / 2.0, "{view:?}: {lo}: tie {b:?} not below its head {hb:?}");
        }
        // Bar 13: the first voice ties both heads of its chord, which turn down together.
        let sys = system_of(&eng, "up.13:0");
        let of = |at: &str| addressed(&eng, sys, at, Role::Tie);
        let (g, bf, d) = (of("n:up.13:0/t0"), of("n:up.13:0/t1"), of("n:lo.13:0/t0"));
        assert!(d.y1 + 0.3 <= bf.y0 && bf.y1 + 0.3 <= g.y0, "{view:?}: bar 13: {d:?} {bf:?} {g:?}");
        // No two ties of one bar lie on each other.
        for sys in systems(&eng) {
            let ties: Vec<(String, Rect)> = sys
                .items
                .iter()
                .filter(|i| i.role == Role::Tie)
                .map(|i| (eng.address(&i.addr).split(':').nth(1).and_then(|s| s.split('.').nth(1)).unwrap_or("").to_string(), bounds(i)))
                .collect();
            for (i, (bar_a, a)) in ties.iter().enumerate() {
                for (bar_b, b) in &ties[i + 1..] {
                    assert!(bar_a != bar_b || !lie_on_each_other(*a, *b), "{view:?}: bar {bar_a}: ties {a:?} and {b:?} lie on each other");
                }
            }
        }
    }
    assert!(line_starts >= 4, "{line_starts} line starts");
}

/// The box of the item of a role at an address (`n:up.13:0/h1`) in a system.
fn addressed(eng: &Engraving, sys: &System, addr: &str, role: Role) -> Rect {
    let items: Vec<&Item> = sys.items.iter().filter(|i| i.role == role && eng.address(&i.addr) == addr).collect();
    assert_eq!(items.len(), 1, "{addr}: {role:?}");
    bounds(items[0])
}

/// Whether two ties lie on each other: the span they share is most (three quarters) of the
/// shorter one, and their boxes meet in height. Two ties that cross, their ends a head apart,
/// share less; the ties of a chord stand in spaces of their own.
fn lie_on_each_other(a: Rect, b: Rect) -> bool {
    let shared = a.x1.min(b.x1) - a.x0.max(b.x0);
    shared > 0.75 * (a.x1 - a.x0).min(b.x1 - b.x0) && a.y0 < b.y1 && b.y0 < a.y1
}

/// The contours of a path, flattened: cubics in short chords.
fn contours(cmds: &[PathCmd]) -> Vec<Vec<(f32, f32)>> {
    let mut out: Vec<Vec<(f32, f32)>> = Vec::new();
    let mut at = (0.0, 0.0);
    for c in cmds {
        match *c {
            PathCmd::Move(x, y) => {
                out.push(vec![(x, y)]);
                at = (x, y);
            }
            PathCmd::Line(x, y) => {
                out.last_mut().unwrap().push((x, y));
                at = (x, y);
            }
            PathCmd::Cubic(x1, y1, x2, y2, x, y) => {
                for i in 1..=48 {
                    let t = i as f32 / 48.0;
                    let u = 1.0 - t;
                    let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
                    out.last_mut().unwrap().push((a * at.0 + b * x1 + c * x2 + d * x, a * at.1 + b * y1 + c * y2 + d * y));
                }
                at = (x, y);
            }
            PathCmd::Close => {}
        }
    }
    out
}

/// The ink outline of a drawn tie or head.
fn outline(it: &Item) -> Vec<Vec<(f32, f32)>> {
    match &it.shape {
        Shape::Path { cmds } => contours(cmds),
        Shape::Glyph { code, x, y, scale } => contours(&transform_path(&font().outline(*code), *scale, *scale, *x, *y)),
        // A stem or other line: the rectangle of its stroke.
        &Shape::Line { x0, y0, x1, y1, width } => {
            let len = (x1 - x0).hypot(y1 - y0).max(1e-6);
            let (nx, ny) = (-(y1 - y0) / len * width / 2.0, (x1 - x0) / len * width / 2.0);
            vec![vec![(x0 + nx, y0 + ny), (x1 + nx, y1 + ny), (x1 - nx, y1 - ny), (x0 - nx, y0 - ny)]]
        }
        _ => panic!("no outline"),
    }
}

/// Whether a point lies in the ink of contours (even-odd).
fn in_ink(p: (f32, f32), ink: &[Vec<(f32, f32)>]) -> bool {
    let mut inside = false;
    for c in ink {
        for k in 0..c.len() {
            let (a, b) = (c[k], c[(k + 1) % c.len()]);
            if (a.1 > p.1) != (b.1 > p.1) && p.0 < a.0 + (p.1 - a.1) * (b.0 - a.0) / (b.1 - a.1) {
                inside = !inside;
            }
        }
    }
    inside
}

/// The white between two outlines: 0 where they touch or one's points lie in the other's ink.
fn white_between(a: &[Vec<(f32, f32)>], b: &[Vec<(f32, f32)>]) -> f32 {
    let mut least = f32::INFINITY;
    for (p, q) in [(a, b), (b, a)] {
        for &pt in p.iter().flatten() {
            if in_ink(pt, q) {
                return 0.0;
            }
            for c in q {
                for k in 0..c.len() {
                    let (s, e) = (c[k], c[(k + 1) % c.len()]);
                    let (dx, dy) = (e.0 - s.0, e.1 - s.1);
                    let len = dx * dx + dy * dy;
                    let t = if len == 0.0 { 0.0 } else { (((pt.0 - s.0) * dx + (pt.1 - s.1) * dy) / len).clamp(0.0, 1.0) };
                    least = least.min((pt.0 - s.0 - t * dx).hypot(pt.1 - s.1 - t * dy));
                }
            }
        }
    }
    least
}

#[test]
fn a_tie_in_a_chord_of_crossed_voices_keeps_clear_of_the_other_voices_heads() {
    let src = fixture("m4/tie-crossed-chords");
    // The ties where the other voice's head stands beside the tie's end: inside a bar, and
    // over the bar line (it may break at the line's end).
    let within = ["lo.1:0", "lo.2:0", "lo.2:2", "up.3:0", "lo.8:0", "lo.9:0", "lo.9:2", "up.10:0"];
    let over_bar = ["lo.4:1", "lo.11:1"];
    for opts in views() {
        let eng = engrave(&src, &opts);
        let view = &opts.view;
        let voice = |it: &Item| it.element.map(|e| eng.elements[e as usize].id.split('.').next().unwrap_or("").to_string());
        let mut checked = Vec::new();
        for sys in systems(&eng) {
            let heads: Vec<&Item> = sys.items.iter().filter(|i| i.role == Role::NoteHead).collect();
            for t in sys.items.iter().filter(|i| i.role == Role::Tie) {
                let tie_ink = outline(t);
                let tb = bounds(t);
                for h in heads.iter().filter(|h| voice(h) != voice(t)) {
                    let hb = bounds(h);
                    if hb.x1 < tb.x0 - 1.0 || hb.x0 > tb.x1 + 1.0 {
                        continue;
                    }
                    let white = white_between(&tie_ink, &outline(h));
                    let (ti, hi) = (eng.address(&t.addr), eng.address(&h.addr));
                    assert!(white >= 0.12, "{view:?}: the tie {ti} {tb:?} {white:.3} from the head {hi} {hb:?}");
                }
                let id = t.element.map(|e| eng.elements[e as usize].id.clone()).unwrap_or_default();
                // Inside a bar the spacing keeps such a tie its least length.
                if within.contains(&id.as_str()) {
                    assert!(tb.x1 - tb.x0 >= 1.1, "{view:?}: the tie of {id} {tb:?} too short");
                }
                checked.push(id);
            }
        }
        for id in within.iter().chain(&over_bar) {
            assert!(checked.iter().any(|c| c == id), "{view:?}: no tie of {id}");
        }
    }
}

#[test]
fn a_tie_between_the_heads_of_its_chord_keeps_clear_of_dots_and_signs_at_its_ends() {
    let src = fixture("m4/tie-crossed-dots-signs");
    // The ties whose end moves past another note's head, dot or sign, by the event they start
    // from in bars 1 to 5 (6 to 10 repeat them), with the least length each keeps in its bar:
    // the spacing's least tie length, or the room before a sign in its path.
    let moved = [("lo.1:0", 1.1), ("up.2:0", 1.1), ("lo.2:0", 1.1), ("up.4:0", 0.8), ("up.5:0", 1.1)];
    for opts in views() {
        let eng = engrave(&src, &opts);
        let view = &opts.view;
        let id = |it: &Item| it.element.map(|e| eng.elements[e as usize].id.clone()).unwrap_or_default();
        let voice = |it: &Item| id(it).split('.').next().unwrap_or("").to_string();
        let mut checked = 0;
        for sys in systems(&eng) {
            // The other voice's heads, every dot and every sign.
            let ink: Vec<&Item> = sys.items.iter().filter(|i| matches!(i.role, Role::NoteHead | Role::Dot | Role::Accidental)).collect();
            for t in sys.items.iter().filter(|i| i.role == Role::Tie) {
                let tie_ink = outline(t);
                let tb = bounds(t);
                for o in ink.iter().filter(|o| o.role != Role::NoteHead || voice(o) != voice(t)) {
                    let ob = bounds(o);
                    if ob.x1 < tb.x0 - 1.0 || ob.x0 > tb.x1 + 1.0 || ob.y1 < tb.y0 - 1.0 || ob.y0 > tb.y1 + 1.0 {
                        continue;
                    }
                    let white = white_between(&tie_ink, &outline(o));
                    let (ti, oi) = (eng.address(&t.addr), eng.address(&o.addr));
                    assert!(white >= 0.1, "{view:?}: the tie {ti} {tb:?} {white:.3} from the {:?} {oi} {ob:?}", o.role);
                }
                let tid = id(t);
                let Some((voice, rest)) = tid.split_once('.') else { continue };
                let Some((bar, event)) = rest.split_once(':').and_then(|(b, e)| b.parse::<usize>().ok().map(|b| (b, e))) else { continue };
                let first = format!("{voice}.{}:{event}", (bar - 1) % 5 + 1);
                if let Some(&(_, least)) = moved.iter().find(|m| m.0 == first) {
                    assert!(tb.x1 - tb.x0 >= least, "{view:?}: the tie of {tid} {tb:?} shorter than {least}");
                    checked += 1;
                }
            }
        }
        assert_eq!(checked, 2 * moved.len(), "{view:?}: ties checked");
    }
}

/// The least length of a tie (`ties::MIN_LENGTH`), less rounding.
const MIN_TIE: f32 = 1.15;

#[test]
fn a_tie_from_a_dotted_chord_before_a_sign_keeps_its_least_length_after_the_dots() {
    let src = fixture("m4/tie-dotted-chord-sign");
    let mut runs: Vec<Options> = views().into();
    runs.extend([2.2, 2.6].map(|mm| Options { staff_space_mm: mm, ..Options::default() }));
    for opts in runs {
        let eng = engrave(&src, &opts);
        let what = format!("{:?} at {} mm", opts.view, opts.staff_space_mm);
        let mut checked = 0;
        for sys in systems(&eng) {
            let ink: Vec<&Item> = sys.items.iter().filter(|i| matches!(i.role, Role::Dot | Role::Accidental)).collect();
            for t in sys.items.iter().filter(|i| i.role == Role::Tie) {
                let tb = bounds(t);
                let ti = eng.address(&t.addr);
                // It starts after its chord's dots and ends before the sign, its least length
                // between them.
                assert!(tb.x1 - tb.x0 >= MIN_TIE, "{what}: the tie {ti} {tb:?} shorter than {MIN_TIE}");
                let tie_ink = outline(t);
                for o in ink.iter().filter(|o| {
                    let ob = bounds(o);
                    ob.x1 >= tb.x0 - 1.0 && ob.x0 <= tb.x1 + 1.0 && ob.y1 >= tb.y0 - 1.0 && ob.y0 <= tb.y1 + 1.0
                }) {
                    // Never touching its chord's dots; the sign keeps the tie's end gap.
                    let least = if o.role == Role::Dot { 0.05 } else { 0.1 };
                    let white = white_between(&tie_ink, &outline(o));
                    assert!(white >= least, "{what}: the tie {ti} {tb:?} {white:.3} from the {:?} {}", o.role, eng.address(&o.addr));
                }
                checked += 1;
            }
        }
        assert_eq!(checked, 11, "{what}: ties checked");
    }
}

/// Whether a drawn tie curves up: its ends lie nearer the bottom of its box than the top.
fn curves_up(it: &Item) -> bool {
    let Shape::Path { cmds } = &it.shape else { panic!("a tie that is no path") };
    let Some(&PathCmd::Move(_, y)) = cmds.first() else { panic!("a tie that starts with no move") };
    let b = bounds(it);
    y - b.y0 > b.y1 - y
}

#[test]
fn a_tie_of_crossed_voices_where_one_voice_ties_curves_away_from_the_other_head() {
    let src = fixture("m4/tie-crossed-one-voice");
    // The ties by the event they start from, and whether they curve up: the upper head of the
    // crossed pair ties above, the lower one below, every tie of a chord alike (bars 12 to
    // 16); an octave apart (bar 9) the voice's side.
    let ties = [
        ("lo.1:0", true),
        ("lo.2:0", true),
        ("lo.3:0", true),
        ("lo.4:0", true),
        ("up.5:0", false),
        ("up.6:0", false),
        ("lo.7:0", true),
        ("lo.8:0", true),
        ("lo.9:0", false),
        ("lo.10:1", true),
        ("lo.12:0", true),
        ("lo.13:0", true),
        ("lo.14:0", true),
        ("up.15:0", false),
        ("lo.16:0", true),
    ];
    let mut runs: Vec<Options> = views().into();
    runs.extend([2.6, 3.0].map(|mm| Options { staff_space_mm: mm, ..Options::default() }));
    for opts in runs {
        let eng = engrave(&src, &opts);
        let view = format!("{:?} at {} mm", opts.view, opts.staff_space_mm);
        let id = |it: &Item| it.element.map(|e| eng.elements[e as usize].id.clone()).unwrap_or_default();
        let voice = |it: &Item| id(it).split('.').next().unwrap_or("").to_string();
        let mut checked = Vec::new();
        for sys in systems(&eng) {
            // The other voice's heads and stems (every stem of this fixture beside a tie stands
            // at its start or end), and every sign.
            let ink: Vec<&Item> = sys.items.iter().filter(|i| matches!(i.role, Role::NoteHead | Role::Stem | Role::Accidental)).collect();
            for t in sys.items.iter().filter(|i| i.role == Role::Tie) {
                // The half of the tie over the bar line (bar 10) after a break belongs to its
                // end note.
                let tid = match id(t) {
                    end if end == "lo.11:0" => "lo.10:1".to_string(),
                    other => other,
                };
                let &(_, up) = ties.iter().find(|x| x.0 == tid).unwrap_or_else(|| panic!("{view}: a tie of {tid} not listed"));
                assert_eq!(curves_up(t), up, "{view}: the tie of {tid} curves the wrong way");
                let tie_ink = outline(t);
                let tb = bounds(t);
                // Its least length (1.2), or the room before a sign less the gap before it; the
                // halves of the tie broken at the line's end (bar 10) too: the one at the line's
                // end keeps its path from its head, never a stub after the other voice's stem.
                assert!(tb.x1 - tb.x0 >= 1.0, "{view}: the tie of {tid} {tb:?} too short");
                let line_end = tid == "lo.10:1" && of(&eng, sys, "lo.11:0", Role::NoteHead).is_empty();
                for o in ink.iter().filter(|o| o.role == Role::Accidental || voice(o) != voice(t)) {
                    let ob = bounds(o);
                    if ob.x1 < tb.x0 - 1.0 || ob.x0 > tb.x1 + 1.0 || ob.y1 < tb.y0 - 1.0 || ob.y0 > tb.y1 + 1.0 {
                        continue;
                    }
                    let white = white_between(&tie_ink, &outline(o));
                    // That half crosses the other voice's stem beside its head, and starts at it.
                    if line_end && o.role == Role::Stem {
                        let h = head(&eng, sys, "lo.10:1");
                        assert!(tb.x0 - h.x1 <= 0.5, "{view}: the half of {tid} {tb:?} at the line's end away from its head {h:?}");
                        continue;
                    }
                    assert!(white >= 0.1, "{view}: the tie of {tid} {tb:?} {white:.3} from the {:?} {}", o.role, eng.address(&o.addr));
                }
                checked.push(tid);
            }
        }
        for (tid, _) in ties {
            assert!(checked.iter().any(|c| c == tid), "{view}: no tie of {tid}");
        }
    }
}

#[test]
fn a_tie_half_of_crossed_voices_at_a_line_end_stays_at_its_head() {
    let src = fixture("m4/tie-crossed-line-end");
    let mut runs: Vec<Options> = views().into();
    runs.extend([2.2, 2.6, 3.0].map(|mm| Options { staff_space_mm: mm, ..Options::default() }));
    // Every tie runs over a bar line from a bar's last note to the next bar's first. Halves at
    // a line's end and start counted by kind (bars 1 to 6, 7 to 12, 13 to 18, 19 to 24, 25 to
    // 30), and the whole ties that start after, or end before, the other voice's stem.
    let (mut ends, mut starts, mut moved) = ([0; 5], [0; 5], 0);
    for opts in runs {
        let eng = engrave(&src, &opts);
        let what = format!("{:?} at {} mm", opts.view, opts.staff_space_mm);
        for sys in systems(&eng) {
            let ink: Vec<&Item> = sys.items.iter().filter(|i| matches!(i.role, Role::NoteHead | Role::Stem)).collect();
            for t in sys.items.iter().filter(|i| i.role == Role::Tie) {
                let at = eng.address(&t.addr);
                let (event, head) = at.strip_prefix("n:").and_then(|a| a.split_once("/t")).unwrap_or_else(|| panic!("{what}: tie {at}"));
                let (voice, bar) = event.split_once(':').and_then(|(v, _)| v.split_once('.')).unwrap_or_else(|| panic!("{what}: tie {at}"));
                let bar: usize = bar.parse().unwrap();
                let find = |role: Role, addr: String| sys.items.iter().find(|i| i.role == role && eng.address(&i.addr) == addr).map(bounds);
                let (a, b) = (find(Role::NoteHead, format!("n:{event}/h{head}")), find(Role::NoteHead, format!("n:{voice}.{}:0/h{head}", bar + 1)));
                // Where the tie leaves its note: after its head, or after its dot.
                let from = a.map(|a| find(Role::Dot, format!("n:{event}")).map_or(a.x1, |d| d.x1.max(a.x1)));
                let tb = bounds(t);
                let kind = ((bar - 1) / 6).min(4);
                // Its least length where the other voice's stem stands beside its head: whole,
                // or the half at that head (at a line's end, or at its start in bars 19 to 24,
                // from the line's start before the first note); no stub after a stem. The other
                // halves get the room the spacing leaves them.
                let least = match (a.is_some(), b.is_some()) {
                    (true, true) => MIN_TIE,
                    (true, false) if kind != 3 => MIN_TIE,
                    (false, true) if kind == 3 => 1.0,
                    _ => 0.0,
                };
                assert!(tb.x1 - tb.x0 >= least, "{what}: the tie {at} {tb:?} shorter than {least}");
                let tie_ink = outline(t);
                let mut crosses = false;
                for o in ink.iter().filter(|o| eng.address(&o.addr).strip_prefix("n:").is_some_and(|e| !e.starts_with(voice))) {
                    let ob = bounds(o);
                    if ob.x1 < tb.x0 - 1.0 || ob.x0 > tb.x1 + 1.0 || ob.y1 < tb.y0 - 1.0 || ob.y0 > tb.y1 + 1.0 {
                        continue;
                    }
                    let white = white_between(&tie_ink, &outline(o));
                    match o.role {
                        Role::NoteHead => assert!(white >= 0.1, "{what}: the tie {at} {tb:?} {white:.3} from the head {}", eng.address(&o.addr)),
                        _ => crosses |= white < 0.1,
                    }
                }
                // Attached: a half stays at its one head, moved at most past a stem right at
                // its end (less than a head's width, 1.0); a whole tie crosses the other voice's
                // stem only where it keeps its path from both its heads.
                match (from, b) {
                    (Some(from), None) => {
                        assert!(tb.x0 - from < 1.0, "{what}: the half of {at} {tb:?} at the line's end away from its note, which ends at {from}");
                        // After the dot (bars 25 to 30) it starts after the other voice's stem.
                        assert!(kind < 4 || !crosses, "{what}: the half of {at} {tb:?} crosses the stem right after its dot");
                        ends[kind] += 1;
                    }
                    (None, Some(b)) => {
                        assert!(b.x0 - tb.x1 < 1.0, "{what}: the half of {at} {tb:?} at the line's start away from its head {b:?}");
                        starts[kind] += 1;
                    }
                    (Some(from), Some(b)) if crosses => {
                        assert!(tb.x0 - from <= 0.5 && b.x0 - tb.x1 <= 0.5, "{what}: the tie {at} {tb:?} crosses a stem away from its heads")
                    }
                    (Some(_), Some(_)) => moved += 1,
                    (None, None) => panic!("{what}: the tie {at} has no head"),
                }
            }
        }
    }
    assert!(ends.iter().all(|&n| n >= 4) && starts.iter().all(|&n| n >= 4) && moved >= 100, "line ends {ends:?}, line starts {starts:?}, {moved} past a stem");
}

#[test]
fn ties_of_crossed_voices_a_second_from_a_chord_run_through_no_head() {
    let src = fixture("m4/tie-crossed-second-chord");
    let mut runs: Vec<Options> = views().into();
    runs.extend([2.2, 2.6, 3.0].map(|mm| Options { staff_space_mm: mm, ..Options::default() }));
    // Both voices tie, the first a chord: its ties turn down and the second voice's up, whole or
    // broken at a line.
    let mut checked = 0;
    for opts in runs {
        let eng = engrave(&src, &opts);
        let what = format!("{:?} at {} mm", opts.view, opts.staff_space_mm);
        let all = systems(&eng);
        for sys in all.iter() {
            let heads: Vec<&Item> = sys.items.iter().filter(|i| i.role == Role::NoteHead).collect();
            let ties: Vec<&Item> = sys.items.iter().filter(|i| i.role == Role::Tie).collect();
            for t in &ties {
                let at = eng.address(&t.addr);
                let voice = at.strip_prefix("n:").and_then(|a| a.split('.').next()).unwrap_or_else(|| panic!("{what}: tie {at}"));
                let (tb, tie_ink) = (bounds(t), outline(t));
                for h in heads.iter().filter(|h| eng.address(&h.addr).strip_prefix("n:").is_some_and(|a| !a.starts_with(&format!("{voice}.")))) {
                    let hb = bounds(h);
                    assert!(!through(&tie_ink, hb), "{what}: the tie {at} {tb:?} runs through the head {} {hb:?}", eng.address(&h.addr));
                }
                checked += 1;
            }
            // Nor do two ties lie on each other.
            for (i, a) in ties.iter().enumerate() {
                for b in &ties[i + 1..] {
                    let (ab, bb) = (bounds(a), bounds(b));
                    assert!(!lie_on_each_other(ab, bb), "{what}: ties {} {ab:?} and {} {bb:?} lie on each other", eng.address(&a.addr), eng.address(&b.addr));
                }
            }
        }
    }
    // Each of the 21 ties, whole or in two halves, in each of the nine runs.
    assert!(checked >= 9 * 21, "{checked} ties checked");
}

/// Whether a tie (its outline) runs through a head (its box): a point of the tie's outline lies
/// in the head's inner part, the ellipse of its box shrunk to three quarters. A tie over the
/// head's edge stays outside it.
fn through(tie: &[Vec<(f32, f32)>], head: Rect) -> bool {
    let (cx, cy) = ((head.x0 + head.x1) / 2.0, (head.y0 + head.y1) / 2.0);
    let (rx, ry) = (0.375 * (head.x1 - head.x0), 0.375 * (head.y1 - head.y0));
    tie.iter().flatten().any(|&(x, y)| ((x - cx) / rx).powi(2) + ((y - cy) / ry).powi(2) < 1.0)
}

#[test]
fn ties_of_crossed_voices_part_and_touch_no_other_head() {
    // Voices crossed by a second to a fifth, single notes and chords, chains, whole ties and
    // halves at line ends and starts: the ties of the lower heads curve down, those of the
    // upper heads up, so no two meet and none runs through or over another voice's head, or
    // starts on a dot.
    let files = [
        "tie-chain-crossed-voices",
        "tie-crossed-chord-line-start-sign",
        "tie-crossed-dotted-rhythm",
        "tie-crossed-second-chord",
        "tie-crossed-second-chord-line-end",
        "tie-crossed-second-chord-line-start",
        "tie-crossed-second-chord-on-each-other",
    ];
    let mut runs: Vec<Options> = views().into();
    runs.extend([1.4, 2.2, 3.0].map(|mm| Options { staff_space_mm: mm, ..Options::default() }));
    for file in files {
        let src = fixture(&format!("m4/{file}"));
        for opts in &runs {
            let eng = engrave(&src, opts);
            let what = format!("{file}, {:?} at {} mm", opts.view, opts.staff_space_mm);
            let mut checked = 0;
            for sys in systems(&eng) {
                let heads: Vec<&Item> = sys.items.iter().filter(|i| i.role == Role::NoteHead).collect();
                let ties: Vec<(&Item, Rect, Vec<Vec<(f32, f32)>>)> = sys.items.iter().filter(|i| i.role == Role::Tie).map(|t| (t, bounds(t), outline(t))).collect();
                let dots: Vec<&Item> = sys.items.iter().filter(|i| i.role == Role::Dot).collect();
                let near = |a: Rect, b: Rect| a.x0 < b.x1 + 0.5 && b.x0 < a.x1 + 0.5 && a.y0 < b.y1 + 0.5 && b.y0 < a.y1 + 0.5;
                for (i, (t, tb, ink)) in ties.iter().enumerate() {
                    let at = eng.address(&t.addr);
                    for h in heads.iter().filter(|h| near(*tb, bounds(h))) {
                        let own = eng.address(&h.addr).split('.').next() == at.split('.').next();
                        let white = white_between(ink, &outline(h));
                        assert!(white >= if own { 0.0 } else { 0.05 } && !through(ink, bounds(h)), "{what}: the tie {at} {tb:?} {white:.3} from the head {}", eng.address(&h.addr));
                    }
                    for dot in dots.iter().filter(|dot| near(*tb, bounds(dot))) {
                        let white = white_between(ink, &outline(dot));
                        assert!(white >= 0.05, "{what}: the tie {at} {tb:?} {white:.3} from the dot {:?}", bounds(dot));
                    }
                    for (o, ob, other) in ties[i + 1..].iter().filter(|(_, ob, _)| near(*tb, *ob)) {
                        let white = white_between(ink, other);
                        assert!(white >= 0.05, "{what}: the ties {at} {tb:?} and {} {ob:?} are {white:.3} apart", eng.address(&o.addr));
                    }
                    checked += 1;
                }
            }
            assert!(checked >= 7, "{what}: {checked} ties");
        }
    }
}
