//! Slurs and tuplets measured on the engraved scene of the curve fixtures
//! (`tests/fixtures/m2/curves-*.ly`) and of small pieces: every fixture passes the checks,
//! every slur is drawn once per system it crosses, slurs clear the notes between their ends,
//! keep their ends near their notes (also over leaps) and off the staff lines, curve to the
//! side the rules give, broken slurs reach the line ends, slurs and ties never touch (also
//! where both break at one line end), marks at slur ends keep their place (also where the
//! slur breaks beside them); tuplet
//! numbers sit at a constant distance from their beams (corners included), brackets stay
//! outside the staff, nothing they draw touches a note. The slur invariants also run over every
//! construct fixture of the crate (`construct_fixtures_keep_their_curves_clear`) and over
//! generated constructs (`generated_slurs_keep_clear`: slurs over steps and leaps, onto signs
//! and chords with signs, from and onto tied notes, in two clefs, loose and tight), in both
//! music fonts.
//!
//! Everything is laid out with the default music font (Emmentaler) and measured with the same
//! font; the clearance tests also run with Bravura (a box of one font's glyph says nothing
//! about the other's).

use std::path::PathBuf;

use ariolos_engrave::checks::check;
use ariolos_engrave::dump::item_bounds;
use ariolos_engrave::font::{bravura, transform_path, Font};
use ariolos_engrave::ir::{Mark, Piece};
use ariolos_engrave::layout::slurs::{self, Slur};
use ariolos_engrave::layout::{self, Options};
use ariolos_engrave::notation::{self, Dir, Notated};
use ariolos_engrave::scene::{Engraving, Item, PathCmd, Rect, Role, Shape, System};
use ariolos_engrave::{dump, front};

fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/m2")
}

/// The curve fixtures: (name, source).
fn curve_fixtures() -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = std::fs::read_dir(fixture_dir())
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "ly"))
        .filter(|p| p.file_stem().is_some_and(|s| s.to_string_lossy().starts_with("curves-")))
        .map(|p| (p.file_stem().unwrap().to_string_lossy().into_owned(), std::fs::read_to_string(&p).unwrap()))
        .collect();
    out.sort();
    assert!(out.len() >= 10, "curve fixtures missing: {}", out.len());
    out
}

struct Engraved {
    piece: Piece,
    notated: Notated,
    eng: Engraving,
}

/// The music font the tests lay out and measure with (the default, Emmentaler).
fn music_font() -> &'static Font {
    ariolos_engrave::DEFAULT_FONT.font()
}

/// Both music fonts, for the clearance tests.
fn both_fonts() -> [&'static Font; 2] {
    [music_font(), bravura()]
}

fn engrave(src: &str, opts: &Options) -> Engraved {
    engrave_with(src, opts, music_font())
}

fn engrave_with(src: &str, opts: &Options, font: &Font) -> Engraved {
    let (piece, _) = front::build(src).unwrap_or_else(|e| panic!("refused: {e}"));
    let notated = notation::notate(&piece);
    let eng = layout::layout(&piece, &notated, font, opts);
    Engraved { piece, notated, eng }
}

fn fixture(name: &str) -> Engraved {
    let src = std::fs::read_to_string(fixture_dir().join(format!("{name}.ly"))).unwrap();
    engrave(&src, &Options::default())
}

fn systems(eng: &Engraving) -> Vec<&System> {
    eng.pages.iter().flat_map(|p| p.systems.iter()).collect()
}

/// Element index of an event.
fn element_of(e: &Engraved, r: slurs::EvRef) -> Option<u32> {
    let id = e.piece.measures[r.measure].voices[r.voice].events[r.event].src.id();
    e.eng.elements.iter().position(|el| el.id == id).map(|i| i as u32)
}

/// The outer and inner curves of a crescent path, each sampled from its first end to its
/// second (outer: start to end; inner: end to start, as drawn).
type Edge = Vec<(f32, f32)>;

fn crescent(cmds: &[PathCmd]) -> (Edge, Edge) {
    let mut curves = Vec::new();
    let mut cur = (0.0, 0.0);
    for c in cmds {
        match *c {
            PathCmd::Move(x, y) | PathCmd::Line(x, y) => cur = (x, y),
            PathCmd::Cubic(a, b, c2, d2, x, y) => {
                let p = [cur, (a, b), (c2, d2), (x, y)];
                let pts: Vec<(f32, f32)> = (0..=48)
                    .map(|i| {
                        let t = i as f32 / 48.0;
                        let u = 1.0 - t;
                        let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
                        (0..4).fold((0.0, 0.0), |acc, k| (acc.0 + w[k] * p[k].0, acc.1 + w[k] * p[k].1))
                    })
                    .collect();
                curves.push(pts);
                cur = (x, y);
            }
            PathCmd::Close => {}
        }
    }
    assert_eq!(curves.len(), 2, "a slur is two curves: {cmds:?}");
    let inner = curves.pop().unwrap();
    let outer = curves.pop().unwrap();
    (outer, inner)
}

/// y of a sampled curve at x (linear between samples), if x is inside it.
fn y_at(curve: &[(f32, f32)], x: f32) -> Option<f32> {
    curve.windows(2).find_map(|w| {
        let (a, b) = (w[0], w[1]);
        let (lo, hi) = if a.0 <= b.0 { (a, b) } else { (b, a) };
        (x >= lo.0 && x <= hi.0).then(|| if hi.0 - lo.0 < 1e-6 { lo.1 } else { lo.1 + (hi.1 - lo.1) * (x - lo.0) / (hi.0 - lo.0) })
    })
}

/// Ends of a slur piece (centre of each end) and its sampled curves.
struct Piece2 {
    start: (f32, f32),
    end: (f32, f32),
    outer: Vec<(f32, f32)>,
    inner: Vec<(f32, f32)>,
}

fn slur_piece(it: &Item) -> Piece2 {
    let Shape::Path { cmds } = &it.shape else { panic!("a slur is a path") };
    let (outer, inner) = crescent(cmds);
    let mid = |a: (f32, f32), b: (f32, f32)| ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
    let start = mid(outer[0], *inner.last().unwrap());
    let end = mid(*outer.last().unwrap(), inner[0]);
    Piece2 { start, end, outer, inner }
}

/// Vertical white between a box and a slur at x; negative when they overlap there.
fn white_at(p: &Piece2, b: &Rect, x: f32) -> Option<f32> {
    let (yo, yi) = (y_at(&p.outer, x)?, y_at(&p.inner, x)?);
    let (top, bottom) = (yo.min(yi), yo.max(yi));
    Some(if b.y1 <= top {
        top - b.y1
    } else if b.y0 >= bottom {
        b.y0 - bottom
    } else {
        -(b.y1.min(bottom) - b.y0.max(top))
    })
}

fn staff_of(it: &Item) -> usize {
    usize::from(it.staff.unwrap_or(0))
}

#[test]
fn every_curve_fixture_engraves_and_passes_the_checks() {
    let f = music_font();
    for (name, src) in curve_fixtures() {
        for opts in [Options::default(), Options::endless()] {
            let e = engrave(&src, &opts);
            let findings = check(&e.eng, f);
            assert!(findings.is_empty(), "{name}: {}", findings[0]);
        }
    }
}

#[test]
fn every_slur_is_drawn_once_per_system_it_crosses() {
    for (name, src) in curve_fixtures() {
        let e = engrave(&src, &Options::default());
        let all = slurs::collect(&e.piece, &e.notated);
        let written = e.piece.measures.iter().flat_map(|m| &m.voices).flat_map(|v| &v.events).filter(|ev| ev.marks.iter().any(|m| matches!(m, Mark::SlurStart { .. }))).count();
        assert_eq!(all.iter().filter(|s| !s.grace).count(), written, "{name}: every ( is closed and found");
        let sys = systems(&e.eng);
        let expected: usize = all
            .iter()
            .map(|s| sys.iter().filter(|y| y.first_measure <= s.end.measure && y.last_measure >= s.start.measure).count())
            .sum();
        let drawn = sys.iter().flat_map(|y| &y.items).filter(|it| it.role == Role::Slur).count();
        assert_eq!(drawn, expected, "{name}");
        // Each piece belongs to its slur's first note and to that note's staff.
        for y in &sys {
            for it in y.items.iter().filter(|it| it.role == Role::Slur) {
                let el = it.element.expect("a slur carries its start note's element");
                assert!(all.iter().any(|s| element_of(&e, s.start) == Some(el) && s.staff == staff_of(it)), "{name}: slur of element {el}");
            }
        }
    }
}

#[test]
fn slurs_clear_the_notes_between_their_ends() {
    for f in both_fonts() {
        for (name, src) in curve_fixtures() {
            let found = slur_note_touches(&name, &engrave_with(&src, &Options::default(), f).eng, f);
            assert!(found.is_empty(), "{}: {}", f.name(), found.join("\n"));
        }
    }
}

/// White a slur keeps from an accidental's outline (`slurs::clearance` 0.3, less the fit's
/// sampling of the outline).
const ACCIDENTAL_WHITE: f32 = 0.25;

/// White a slur keeps from an accidental's outline in any direction: a slur that climbs past
/// a sign steeply keeps [`ACCIDENTAL_WHITE`] straight above it and still runs along its side
/// (`slurs::CORNER_REACH`, `slurs::SIGN_ASIDE`).
const ACCIDENTAL_BESIDE: f32 = 0.2;

/// The places where a slur piece comes nearer than 0.12 sp to the heads, stems, flags, dots,
/// rests, tuplet numbers and beams between its ends, or nearer than [`ACCIDENTAL_WHITE`] to an
/// accidental (straight above or below it; [`ACCIDENTAL_BESIDE`] in any direction), measured
/// with the font the engraving was laid out with: heads as ovals, accidentals and beams by
/// their outlines, the rest by their boxes.
fn slur_note_touches(name: &str, eng: &Engraving, f: &Font) -> Vec<String> {
    let mut found = Vec::new();
    {
        for y in systems(eng) {
            for it in y.items.iter().filter(|it| it.role == Role::Slur) {
                let p = slur_piece(it);
                let (x0, x1) = (p.start.0.min(p.end.0), p.start.0.max(p.end.0));
                for o in &y.items {
                    if o.staff != it.staff
                        || !matches!(o.role, Role::NoteHead | Role::Stem | Role::Flag | Role::Accidental | Role::Dot | Role::Rest | Role::Tuplet)
                    {
                        continue;
                    }
                    let b = item_bounds(&o.shape, f);
                    let cx = (b.x0 + b.x1) / 2.0;
                    // The end notes' own ink lies at the ends.
                    if cx < x0 + 0.7 || cx > x1 - 0.7 {
                        continue;
                    }
                    // Accidentals keep the heads' white (0.3 sp, measured on the outline), less
                    // the fit's sampling.
                    let limit = if o.role == Role::Accidental { ACCIDENTAL_WHITE } else { 0.12 };
                    let n = if o.role == Role::Accidental { 12 } else { 4 };
                    if o.role == Role::Accidental {
                        let near = glyph_points(f, &o.shape).iter().map(|&q| curve_dist(q, &p.outer).min(curve_dist(q, &p.inner))).fold(f32::INFINITY, f32::min);
                        if near < ACCIDENTAL_BESIDE {
                            found.push(format!("{name}: slur of {:?} {:?} to {:?} passes a sign at x {cx:.2} at {near:.2}", it.element.map(|e2| &eng.elements[e2 as usize].id), p.start, p.end));
                        }
                    }
                    for k in 0..=n {
                        let x = b.x0 + (b.x1 - b.x0) * k as f32 / n as f32;
                        // A notehead is an oval: its edge at x, not its box; an accidental its
                        // outline at x.
                        let ob = if o.role == Role::NoteHead {
                            let (cy, rx) = ((b.y0 + b.y1) / 2.0, (b.x1 - b.x0) / 2.0);
                            let half = (b.y1 - b.y0) / 2.0 * (1.0 - ((x - cx) / rx).powi(2)).max(0.0).sqrt();
                            Rect::new(x, cy - half, x, cy + half)
                        } else if o.role == Role::Accidental {
                            let Some((lo, hi)) = glyph_span_at(f, &o.shape, x) else { continue };
                            Rect::new(x, lo, x, hi)
                        } else {
                            b
                        };
                        if let Some(w) = white_at(&p, &ob, x) {
                            if w < limit {
                                found.push(format!("{name}: slur of {:?} {:?} to {:?} touches {:?} at x {x:.2} (white {w:.2})", it.element.map(|e2| &eng.elements[e2 as usize].id), p.start, p.end, o.role));
                                break;
                            }
                        }
                    }
                }
                // Beams: their exact outline.
                for o in y.items.iter().filter(|o| o.role == Role::Beam && o.staff == it.staff) {
                    let Shape::Polygon { points } = &o.shape else { continue };
                    for k in 0..=8 {
                        let bx0 = points.iter().map(|p| p.0).fold(f32::INFINITY, f32::min);
                        let bx1 = points.iter().map(|p| p.0).fold(f32::NEG_INFINITY, f32::max);
                        let x = bx0 + (bx1 - bx0) * k as f32 / 8.0;
                        if x < x0 + 0.7 || x > x1 - 0.7 {
                            continue;
                        }
                        let ys: Vec<f32> = points
                            .windows(2)
                            .chain(std::iter::once(&[points[points.len() - 1], points[0]][..]))
                            .filter_map(|w| y_at(&[w[0], w[1]], x))
                            .collect();
                        if ys.len() < 2 {
                            continue;
                        }
                        let b = Rect::new(x, ys.iter().copied().fold(f32::INFINITY, f32::min), x, ys.iter().copied().fold(f32::NEG_INFINITY, f32::max));
                        if let Some(w) = white_at(&p, &b, x) {
                            if w < 0.12 {
                                found.push(format!("{name}: slur {:?} to {:?} touches a beam at x {x:.2} (white {w:.2})", p.start, p.end));
                                break;
                            }
                        }
                    }
                }
            }
        }
    }
    found
}

/// Distance from a point to a sampled curve (its segments).
fn curve_dist(q: (f32, f32), curve: &[(f32, f32)]) -> f32 {
    curve
        .windows(2)
        .map(|w| {
            let (a, b) = (w[0], w[1]);
            let (vx, vy) = (b.0 - a.0, b.1 - a.1);
            let len2 = vx * vx + vy * vy;
            let t = if len2 < 1e-12 { 0.0 } else { (((q.0 - a.0) * vx + (q.1 - a.1) * vy) / len2).clamp(0.0, 1.0) };
            ((a.0 + t * vx - q.0).powi(2) + (a.1 + t * vy - q.1).powi(2)).sqrt()
        })
        .fold(f32::INFINITY, f32::min)
}

/// Points on a glyph's outline, at most 0.05 sp apart.
fn glyph_points(f: &Font, shape: &Shape) -> Vec<(f32, f32)> {
    let mut out = Vec::new();
    for poly in glyph_contours(f, shape) {
        for k in 0..poly.len() {
            let (a, b) = (poly[k], poly[(k + 1) % poly.len()]);
            let n = (((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt() / 0.05).ceil().max(1.0) as usize;
            out.extend((0..n).map(|i| (a.0 + (b.0 - a.0) * i as f32 / n as f32, a.1 + (b.1 - a.1) * i as f32 / n as f32)));
        }
    }
    out
}

/// The ink of a glyph at x (all its contours), from its outline: highest and lowest y.
fn glyph_span_at(f: &Font, shape: &Shape, x: f32) -> Option<(f32, f32)> {
    let contours = glyph_contours(f, shape);
    let mut span: Option<(f32, f32)> = None;
    for poly in &contours {
        for k in 0..poly.len() {
            let (p, q) = (poly[k], poly[(k + 1) % poly.len()]);
            let (lo, hi) = if p.0 <= q.0 { (p, q) } else { (q, p) };
            if x < lo.0 || x > hi.0 {
                continue;
            }
            let ys = if hi.0 - lo.0 < 1e-6 { [lo.1, hi.1] } else { let y = lo.1 + (hi.1 - lo.1) * (x - lo.0) / (hi.0 - lo.0); [y, y] };
            for y in ys {
                span = Some(span.map_or((y, y), |(a, b)| (a.min(y), b.max(y))));
            }
        }
    }
    span
}

/// The contours of a glyph as polygons, each cubic in 24 steps.
fn glyph_contours(f: &Font, shape: &Shape) -> Vec<Vec<(f32, f32)>> {
    let &Shape::Glyph { code, x: gx, y: gy, scale } = shape else { return Vec::new() };
    let cmds = transform_path(&f.outline(code), scale, scale, gx, gy);
    let mut contours: Vec<Vec<(f32, f32)>> = Vec::new();
    let mut cur = (0.0, 0.0);
    for c in &cmds {
        match *c {
            PathCmd::Move(px, py) => {
                contours.push(vec![(px, py)]);
                cur = (px, py);
            }
            PathCmd::Line(px, py) => {
                if let Some(c) = contours.last_mut() {
                    c.push((px, py));
                }
                cur = (px, py);
            }
            PathCmd::Cubic(a, b, c2, d, px, py) => {
                for i in 1..=24 {
                    let t = i as f32 / 24.0;
                    let u = 1.0 - t;
                    let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
                    if let Some(c) = contours.last_mut() {
                        c.push((w[0] * cur.0 + w[1] * a + w[2] * c2 + w[3] * px, w[0] * cur.1 + w[1] * b + w[2] * d + w[3] * py));
                    }
                }
                cur = (px, py);
            }
            PathCmd::Close => {}
        }
    }
    contours
}

/// Distance from a point to a box.
fn dist(p: (f32, f32), b: &Rect) -> f32 {
    let dx = (b.x0 - p.0).max(0.0).max(p.0 - b.x1);
    let dy = (b.y0 - p.1).max(0.0).max(p.1 - b.y1);
    (dx * dx + dy * dy).sqrt()
}

#[test]
fn slur_ends_stay_near_their_notes_even_over_leaps() {
    // LilyPond lifts the ends of a slur over a leap up to 6 sp off their heads; these stay
    // within 1.35 sp of the note's ink (head, stem or beam end): 0.3 off the note, plus at most
    // 0.9 over an accidental beside the end (`END_LIFT_MAX`) or a little more for the curve to
    // clear the end note's own sign. A slur leaping onto a note with a sign starts at its first note
    // (`curves-slur-leap-signs`), not spaces above it beside the sign. An end that stands
    // beyond its note's marks (`curves-slur-marks`) is measured from them.
    let f = music_font();
    for (name, src) in curve_fixtures() {
        let e = engrave(&src, &Options::default());
        let all = slurs::collect(&e.piece, &e.notated);
        for y in systems(&e.eng) {
            for it in y.items.iter().filter(|it| it.role == Role::Slur) {
                let p = slur_piece(it);
                let Some(s) = all.iter().find(|s| element_of(&e, s.start) == it.element && s.staff == staff_of(it)) else { continue };
                for (r, at) in [(s.start, p.start), (s.end, p.end)] {
                    if r.measure < y.first_measure || r.measure > y.last_measure {
                        continue;
                    }
                    let el = element_of(&e, r);
                    let ink: Vec<Rect> = y
                        .items
                        .iter()
                        .filter(|o| o.element == el && el.is_some() && matches!(o.role, Role::NoteHead | Role::Stem | Role::Rest | Role::Articulation))
                        .map(|o| item_bounds(&o.shape, f))
                        .collect();
                    let d = ink.iter().map(|b| dist(at, b)).fold(f32::INFINITY, f32::min);
                    // Several slurs of a fixture may start on one element; any of them near is fine.
                    assert!(d <= 1.35, "{name}: slur end {at:?} is {d:.2} sp from its note {}", e.piece.measures[r.measure].voices[r.voice].events[r.event].src.id());
                }
            }
        }
    }
}

#[test]
fn marks_at_slur_ends_keep_their_place_at_the_note() {
    // An accent, marcato, staccato or fingering on the first or last note of a slur stands
    // within 2.6 sp of its note's ink, however steeply the slur leaves the note: where the
    // slur would push it farther (`slurs::MARK_PUSH`), the slur's end stands beyond the mark.
    // Without that rule the marks of bars 1 to 6 stand 3.5 to 6 sp off, above the hump.
    let f = music_font();
    let e = fixture("curves-slur-marks");
    let all = slurs::collect(&e.piece, &e.notated);
    let (mut marks, mut beyond) = (0, 0);
    for y in systems(&e.eng) {
        for s in &all {
            let Some(it) = y.items.iter().find(|it| it.role == Role::Slur && it.element == element_of(&e, s.start)) else { continue };
            let p = slur_piece(it);
            for (r, at) in [(s.start, p.start), (s.end, p.end)] {
                let el = element_of(&e, r);
                let boxes = |roles: &[Role]| -> Vec<Rect> {
                    y.items.iter().filter(|o| o.element == el && roles.contains(&o.role)).map(|o| item_bounds(&o.shape, f)).collect()
                };
                let note = boxes(&[Role::NoteHead, Role::Stem]);
                let id = e.piece.measures[r.measure].voices[r.voice].events[r.event].src.id();
                for m in boxes(&[Role::Articulation]) {
                    let centre = ((m.x0 + m.x1) / 2.0, (m.y0 + m.y1) / 2.0);
                    let d = note.iter().map(|b| dist(centre, b)).fold(f32::INFINITY, f32::min) - (m.y1 - m.y0) / 2.0;
                    assert!(d <= 2.6, "{id}: its mark stands {d:.2} sp from the note");
                    marks += 1;
                    // The end beyond the mark keeps white from it and stays next to it.
                    if note.iter().map(|b| dist(at, b)).fold(f32::INFINITY, f32::min) > 1.35 {
                        let gap = dist(at, &m);
                        assert!((0.2..=1.0).contains(&gap), "{id}: the slur's end is {gap:.2} sp from the mark");
                        beyond += 1;
                    }
                }
            }
        }
    }
    assert!(marks >= 16 && beyond >= 8, "{marks} marks on slur ends, {beyond} ends beyond a mark");
}

#[test]
fn no_slur_pushes_a_mark_at_its_end_more_than_two_spaces() {
    // The rule itself (`slurs::MARK_PUSH`, 1.9), measured against the same music engraved
    // without its slurs, where every mark stands at its own place: no mark on a slur's first or
    // last note stands more than 2 sp farther out. `curves-slur-marks` and
    // `curves-slur-marks-breaks` (an accented note at every bar line, a tenth from the note
    // across it, so that wherever a line breaks, a slur's piece leaves an accented note at the
    // line's end or reaches one at the next line's start, as steeply as a whole slur would).
    // Both fonts, four staff sizes, so that lines end on both kinds of bar.
    let [mut ends, mut line_end, mut line_start] = [0; 3];
    for name in ["curves-slur-marks", "curves-slur-marks-breaks"] {
        let src = std::fs::read_to_string(fixture_dir().join(format!("{name}.ly"))).unwrap();
        // Strict notation has parentheses only as slurs (and in comments).
        let bare = src.replace(['(', ')'], "");
        for f in both_fonts() {
            for mm in [1.75, 2.0, 2.3, 2.6] {
                let opts = Options { staff_space_mm: mm, ..Options::default() };
                let (e, b) = (engrave_with(&src, &opts, f), engrave_with(&bare, &opts, f));
                let firsts = |eng: &Engraving| systems(eng).iter().map(|y| y.first_measure).collect::<Vec<_>>();
                assert_eq!(firsts(&e.eng), firsts(&b.eng), "{name}: the slurs moved the line breaks");
                // Every articulation's box with its element, in drawing order.
                let marks = |eng: &Engraving| -> Vec<(Option<u32>, Rect)> {
                    systems(eng).iter().flat_map(|y| &y.items).filter(|it| it.role == Role::Articulation).map(|it| (it.element, item_bounds(&it.shape, f))).collect()
                };
                let (with, without) = (marks(&e.eng), marks(&b.eng));
                for s in slurs::collect(&e.piece, &e.notated) {
                    for r in [s.start, s.end] {
                        let el = element_of(&e, r);
                        let here: Vec<&Rect> = with.iter().filter(|m| m.0 == el).map(|m| &m.1).collect();
                        let free: Vec<&Rect> = without.iter().filter(|m| m.0 == el).map(|m| &m.1).collect();
                        assert_eq!(here.len(), free.len(), "{name}: marks of one note");
                        let y = systems(&e.eng).into_iter().find(|y| (y.first_measure..=y.last_measure).contains(&r.measure)).expect("a system");
                        let broken = if r == s.start { s.end.measure > y.last_measure } else { s.start.measure < y.first_measure };
                        let id = e.piece.measures[r.measure].voices[r.voice].events[r.event].src.id();
                        for (m, m0) in here.iter().zip(&free) {
                            let push = (m.y0 - m0.y0).abs();
                            assert!(push <= 2.0, "{name} ({} {mm} mm): the slur pushes the mark of {id} {push:.2} sp", f.name());
                            ends += 1;
                            match (broken, r == s.start) {
                                (true, true) => line_end += 1,
                                (true, false) => line_start += 1,
                                _ => {}
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(ends >= 200 && line_end >= 8 && line_start >= 8, "{ends} marks on slur ends, {line_end} at a line's end, {line_start} at a line's start");
}

#[test]
fn slur_directions_follow_stems_and_voices() {
    let e = fixture("curves-slur-steps");
    let dirs: Vec<Dir> = slurs::collect(&e.piece, &e.notated).iter().map(|s| s.dir).collect();
    // Stems up: below; stems down: above; mixed: above; stems up twice; half notes down; mixed.
    assert_eq!(&dirs[..7], &[Dir::Down, Dir::Up, Dir::Up, Dir::Up, Dir::Down, Dir::Down, Dir::Up]);
    let e = fixture("curves-slur-voices");
    for s in slurs::collect(&e.piece, &e.notated) {
        let ev = &e.piece.measures[s.start.measure].voices[s.start.voice].events[s.start.event];
        let stream = &ev.src.stream;
        let want = match (stream.as_str(), ev.sub) {
            ("sop", _) | (_, 1) => Some(Dir::Up),
            ("alt", _) | (_, 2) => Some(Dir::Down),
            _ => None,
        };
        if let Some(w) = want {
            assert_eq!(s.dir, w, "{}", ev.src.id());
        }
    }
    // The drawn curve bulges to its side.
    for (name, src) in curve_fixtures() {
        let e = engrave(&src, &Options::default());
        let all = slurs::collect(&e.piece, &e.notated);
        for y in systems(&e.eng) {
            for it in y.items.iter().filter(|it| it.role == Role::Slur) {
                let p = slur_piece(it);
                let Some(s) = all.iter().find(|s| element_of(&e, s.start) == it.element) else { continue };
                let mx = (p.start.0 + p.end.0) / 2.0;
                let chord = (p.start.1 + p.end.1) / 2.0;
                let mid = y_at(&p.outer, mx).unwrap();
                let sign = if s.dir == Dir::Up { -1.0 } else { 1.0 };
                assert!(sign * (mid - chord) > 0.1, "{name}: slur {:?} {:?} bulges the wrong way", p.start, s.dir);
            }
        }
    }
}

#[test]
fn slur_ends_and_middles_keep_off_the_staff_lines() {
    let d = music_font().defaults();
    for (name, src) in curve_fixtures() {
        let e = engrave(&src, &Options::default());
        for y in systems(&e.eng) {
            for it in y.items.iter().filter(|it| it.role == Role::Slur) {
                let top = y.staff_tops[staff_of(it)];
                let p = slur_piece(it);
                for (x, yy) in [p.start, p.end] {
                    let rel = yy - top;
                    if !(-0.2..=4.2).contains(&rel) {
                        continue;
                    }
                    let white = (0..=4).map(|l| (rel - l as f32).abs()).fold(f32::INFINITY, f32::min) - 0.065 - d.slur_endpoint_thickness / 2.0;
                    assert!(white >= 0.1 - 1e-3, "{name}: slur end at ({x:.2}, {rel:.2}) is {white:.2} from a staff line");
                }
            }
        }
    }
}

#[test]
fn broken_slurs_run_to_the_line_ends() {
    let e = fixture("curves-slur-bars");
    let all = slurs::collect(&e.piece, &e.notated);
    let sys = systems(&e.eng);
    let mut broken = 0;
    for s in &all {
        let spanned: Vec<&&System> = sys.iter().filter(|y| y.first_measure <= s.end.measure && y.last_measure >= s.start.measure).collect();
        if spanned.len() < 2 {
            continue;
        }
        broken += 1;
        for (k, y) in spanned.iter().enumerate() {
            let line_end = y.items.iter().filter(|it| it.role == Role::StaffLine).map(|it| item_bounds(&it.shape, music_font()).x1).fold(0.0, f32::max);
            let el = element_of(&e, s.start);
            let it = y.items.iter().find(|it| it.role == Role::Slur && it.element == el).expect("a piece in every system");
            let p = slur_piece(it);
            if k + 1 < spanned.len() {
                assert!(line_end - p.end.0 < 1.0, "the first piece reaches the line end: {} of {line_end}", p.end.0);
            }
            if k > 0 {
                // The continuation starts after the clef and key, before the first note.
                let first_head = y.items.iter().filter(|it| it.role == Role::NoteHead).map(|it| item_bounds(&it.shape, music_font()).x0).fold(f32::INFINITY, f32::min);
                assert!(p.start.0 < first_head, "the continuation starts before the first note");
            }
            // An open end leaves the line level or rising outwards, never turning back towards
            // the notes as if it ended there.
            let s_sign = if s.dir == Dir::Up { -1.0 } else { 1.0 };
            if k + 1 < spanned.len() {
                let n = p.outer.len();
                let slope = (p.outer[n - 1].1 - p.outer[n - 4].1) * s_sign;
                assert!(slope > -0.05, "the open end turns back: {slope}");
            }
        }
    }
    assert!(broken >= 1, "the fixture breaks a slur at a line end: {broken}");
}

#[test]
fn a_grace_slur_ends_at_the_main_note() {
    let src = "\\version \"2.26.0\"\n\\language \"english\"\n\\header { title = \"T\" tagline = ##f }\n\
        m.1 = { \\acciaccatura a'8 bf'8 a'8 bf'8 d''8 d''2 }\n\
        m = { \\clef treble \\key c \\major \\time 4/4 \\m.1 | \\bar \"|.\" }\n\
        \\score { \\new Staff \\m \\layout {} \\midi {} }\n";
    let e = engrave(src, &Options::default());
    let all: Vec<Slur> = slurs::collect(&e.piece, &e.notated);
    assert_eq!(all.len(), 1);
    assert!(all[0].grace && all[0].dir == Dir::Down);
    let y = systems(&e.eng)[0];
    let it = y.items.iter().find(|it| it.role == Role::Slur).unwrap();
    let p = slur_piece(it);
    // Ends before the main note's down stem, beside its head: short, never under the beam.
    let main_stem = y.items.iter().find(|o| o.role == Role::Stem && o.element == element_of(&e, all[0].end)).unwrap();
    let sb = item_bounds(&main_stem.shape, music_font());
    assert!(p.end.0 < sb.x0 && p.end.0 - p.start.0 < 3.0, "{:?} {:?}", p.end, sb);
}

/// The tuplet numbers of a system (italic text, one item per number).
fn tuplet_glyphs(y: &System) -> Vec<&Item> {
    y.items.iter().filter(|it| it.role == Role::Tuplet && matches!(it.shape, Shape::Text { .. })).collect()
}

#[test]
fn tuplet_numbers_sit_at_one_distance_from_their_beams() {
    let f = music_font();
    let e = fixture("curves-tuplets");
    let mut gaps = Vec::new();
    for y in systems(&e.eng) {
        for g in tuplet_glyphs(y) {
            let b = item_bounds(&g.shape, f);
            let cx = (b.x0 + b.x1) / 2.0;
            // The nearest beam polygon under or over the number, at its centre.
            let mut best: Option<f32> = None;
            for o in y.items.iter().filter(|o| o.role == Role::Beam && o.staff == g.staff) {
                let Shape::Polygon { points } = &o.shape else { continue };
                let ys: Vec<f32> = points
                    .windows(2)
                    .chain(std::iter::once(&[points[points.len() - 1], points[0]][..]))
                    .filter_map(|w| y_at(&[w[0], w[1]], cx))
                    .collect();
                if ys.len() < 2 {
                    continue;
                }
                let (top, bottom) = (ys.iter().copied().fold(f32::INFINITY, f32::min), ys.iter().copied().fold(f32::NEG_INFINITY, f32::max));
                let gap = if b.y1 <= top { top - b.y1 } else if b.y0 >= bottom { b.y0 - bottom } else { -1.0 };
                best = Some(best.map_or(gap, |m| m.min(gap)));
            }
            if let Some(gap) = best.filter(|&g| g < 1.5) {
                gaps.push(gap);
            }
        }
    }
    assert!(gaps.len() >= 12, "beamed tuplets in the fixture: {}", gaps.len());
    let (lo, hi) = (gaps.iter().copied().fold(f32::INFINITY, f32::min), gaps.iter().copied().fold(f32::NEG_INFINITY, f32::max));
    assert!(lo >= 0.25 && hi <= 0.6 && hi - lo <= 0.15, "number to beam: {lo:.2} .. {hi:.2}");
}

#[test]
fn tuplets_are_complete_and_touch_nothing() {
    let f = music_font();
    for name in ["curves-tuplets", "curves-tuplets-slurs"] {
        let e = fixture(name);
        let tuplets: Vec<(usize, &notation::TupletNotation)> = e
            .notated
            .measures
            .iter()
            .enumerate()
            .flat_map(|(k, m)| m.voices.iter().flat_map(move |v| v.tuplets.iter().map(move |t| (k, t))))
            .collect();
        let numbers = tuplets.len();
        let brackets = tuplets.iter().filter(|(_, t)| t.bracket).count();
        let sys = systems(&e.eng);
        let glyphs: usize = sys.iter().map(|y| tuplet_glyphs(y).len()).sum();
        let lines: usize = sys.iter().flat_map(|y| &y.items).filter(|it| it.role == Role::Tuplet && matches!(it.shape, Shape::Line { .. })).count();
        assert_eq!(glyphs, numbers, "{name}: one number per tuplet");
        assert_eq!(lines, 4 * brackets, "{name}: two line pieces and two hooks per bracket");
        for y in &sys {
            for t in y.items.iter().filter(|it| it.role == Role::Tuplet) {
                // Sample the item (lines along their length) against all note ink and slurs.
                let pts: Vec<(f32, f32)> = match &t.shape {
                    Shape::Line { x0, y0, x1, y1, .. } => (0..=10).map(|k| k as f32 / 10.0).map(|u| (x0 + (x1 - x0) * u, y0 + (y1 - y0) * u)).collect(),
                    _ => {
                        let b = item_bounds(&t.shape, f);
                        vec![(b.x0, b.y0), (b.x1, b.y0), (b.x0, b.y1), (b.x1, b.y1), ((b.x0 + b.x1) / 2.0, (b.y0 + b.y1) / 2.0)]
                    }
                };
                for o in &y.items {
                    if o.staff != t.staff || !matches!(o.role, Role::NoteHead | Role::Stem | Role::Flag | Role::Accidental | Role::Dot | Role::Rest | Role::Beam | Role::Slur) {
                        continue;
                    }
                    let b = item_bounds(&o.shape, f);
                    if o.role == Role::Slur {
                        // A slur goes around the number: compare with its curves.
                        let p = slur_piece(o);
                        for &(x, yy) in &pts {
                            if let Some(w) = white_at(&p, &Rect::new(x, yy, x, yy), x) {
                                assert!(w >= 0.1, "{name}: tuplet touches a slur at ({x:.2}, {yy:.2})");
                            }
                        }
                        continue;
                    }
                    if o.role == Role::Beam {
                        continue; // checked by the distance test
                    }
                    for &(x, yy) in &pts {
                        let inside = x > b.x0 + 0.02 && x < b.x1 - 0.02 && yy > b.y0 + 0.02 && yy < b.y1 - 0.02;
                        assert!(!inside, "{name}: tuplet {:?} inside {:?} at ({x:.2}, {yy:.2})", t.shape, o.role);
                    }
                }
                // Brackets stay outside the staff.
                if let Shape::Line { y0, y1, .. } = t.shape {
                    let top = y.staff_tops[staff_of(t)];
                    for yy in [y0, y1] {
                        let rel = yy - top;
                        assert!(!(-0.2..=4.2).contains(&rel), "{name}: bracket inside the staff at {rel:.2}");
                    }
                }
            }
        }
    }
}

#[test]
fn engraving_is_deterministic() {
    let f = music_font();
    for (name, src) in curve_fixtures() {
        let a = dump::dump(&engrave(&src, &Options::default()).eng, f);
        let b = dump::dump(&engrave(&src, &Options::default()).eng, f);
        assert!(a == b, "{name}");
    }
}

/// The two bands (outer and inner curve) of a crescent path: y range at x, if x is inside.
fn band_at(p: &Piece2, x: f32) -> Option<(f32, f32)> {
    let (yo, yi) = (y_at(&p.outer, x)?, y_at(&p.inner, x)?);
    Some((yo.min(yi), yo.max(yi)))
}

#[test]
fn slurs_and_ties_never_touch() {
    for f in both_fonts() {
        for (name, src) in curve_fixtures() {
            let found = slur_tie_touches(&name, &engrave_with(&src, &Options::default(), f).eng);
            assert!(found.is_empty(), "{}: {}", f.name(), found.join("\n"));
        }
    }
}

#[test]
fn a_slur_end_on_a_note_tied_on_both_sides_stands_over_the_note() {
    // One tie into the note and one out of it, on the slur's side (`curves-slur-tie-start`,
    // bars 17 to 22): the slur's end takes no step along x, which would bring it to the other
    // tie. It stands between the two tie ends, outside both.
    let e = fixture("curves-slur-tie-start");
    let mut seen = 0;
    for y in systems(&e.eng) {
        let ties: Vec<(Option<u16>, Piece2)> = y.items.iter().filter(|it| it.role == Role::Tie).map(|it| (it.staff, slur_piece(it))).collect();
        for it in y.items.iter().filter(|it| it.role == Role::Slur) {
            let p = slur_piece(it);
            for end in [p.start, p.end] {
                let near = |q: (f32, f32)| (q.0 - end.0).abs() < 1.2 && (q.1 - end.1).abs() < 1.2;
                // A tie that ends before this end and one that starts after it.
                let into = ties.iter().filter(|(st, _)| *st == it.staff).map(|(_, t)| t.end).find(|&q| near(q) && q.0 < end.0);
                let out = ties.iter().filter(|(st, _)| *st == it.staff).map(|(_, t)| t.start).find(|&q| near(q) && q.0 > end.0);
                let (Some(a), Some(b)) = (into, out) else { continue };
                seen += 1;
                assert!((end.0 - (a.0 + b.0) / 2.0).abs() <= 0.15, "the slur end {end:?} is not midway between the tie ends {a:?} and {b:?}");
                let bulge = p.outer[p.outer.len() / 2].1 - (p.start.1 + p.end.1) / 2.0;
                assert!((end.1 - a.1) * bulge > 0.0 && (end.1 - b.1) * bulge > 0.0, "the slur end {end:?} is not outside the ties {a:?} {b:?}");
            }
        }
    }
    assert!(seen >= 6, "{seen} slur ends on notes tied on both sides");
}

#[test]
fn broken_slurs_keep_clear_of_ties_broken_with_them() {
    // A slur and a tie leave one note on the same side and the line breaks right after it
    // (`curves-slur-tie-breaks`: at every bar line, also on a note tied on both sides). Both
    // open ends stand at the line's edge, so only height parts them: the slur's end keeps the
    // 0.5 sp of every slur end from a tie end (`slurs::TIE_END_GAP`), at the line's end and at
    // the next line's start, so the two never read as one forked curve.
    // Both fonts, four staff sizes.
    let src = std::fs::read_to_string(fixture_dir().join("curves-slur-tie-breaks.ly")).unwrap();
    let (mut open, mut found) = (0, Vec::new());
    for f in both_fonts() {
        for mm in [1.75, 2.0, 2.3, 2.6] {
            let eng = engrave_with(&src, &Options { staff_space_mm: mm, ..Options::default() }, f).eng;
            found.extend(slur_tie_touches(&format!("{} {mm} mm", f.name()), &eng));
            for y in systems(&eng) {
                let ties: Vec<(Option<u16>, Piece2)> = y.items.iter().filter(|it| it.role == Role::Tie).map(|it| (it.staff, slur_piece(it))).collect();
                for it in y.items.iter().filter(|it| it.role == Role::Slur) {
                    let p = slur_piece(it);
                    // An open end of the slur beside an open end of a tie: the same x.
                    let beside = |e: (f32, f32)| ties.iter().filter(|(st, _)| *st == it.staff).any(|(_, t)| [t.start, t.end].iter().any(|q| (q.0 - e.0).abs() < 0.05 && (q.1 - e.1).abs() < 1.5));
                    open += [p.start, p.end].into_iter().filter(|&e| beside(e)).count();
                }
            }
        }
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
    assert!(open >= 40, "{open} open slur ends beside an open tie end");
}

/// Gould: a tie inside a slur keeps clear of it; a slur end at a tied note steps away from the
/// tie's end. Every slur piece against every tie of its staff and system, sampled every 0.05 sp
/// where both exist, plus the distance between their ends: the places where they come too near.
fn slur_tie_touches(name: &str, eng: &Engraving) -> Vec<String> {
    let mut found = Vec::new();
    {
        for y in systems(eng) {
            let ties: Vec<(Option<u16>, Piece2)> = y.items.iter().filter(|it| it.role == Role::Tie).map(|it| (it.staff, slur_piece(it))).collect();
            for it in y.items.iter().filter(|it| it.role == Role::Slur) {
                let p = slur_piece(it);
                for (staff, t) in ties.iter().filter(|(st, _)| *st == it.staff) {
                    let (a, b) = (p.start.0.min(p.end.0).max(t.start.0.min(t.end.0)), p.start.0.max(p.end.0).min(t.start.0.max(t.end.0)));
                    let mut x = a;
                    while x <= b {
                        if let (Some(sb), Some(tb)) = (band_at(&p, x), band_at(t, x)) {
                            let white = (tb.0 - sb.1).max(sb.0 - tb.1);
                            if white < 0.1 {
                                found.push(format!("{name}: slur {:?} {:?} and tie {:?} {:?} (staff {staff:?}) at x {x:.2}: white {white:.2}", p.start, p.end, t.start, t.end));
                                break;
                            }
                        }
                        x += 0.05;
                    }
                    for se in [p.start, p.end] {
                        for te in [t.start, t.end] {
                            let d = ((se.0 - te.0).powi(2) + (se.1 - te.1).powi(2)).sqrt();
                            if d < 0.5 {
                                found.push(format!("{name}: slur end {se:?} is {d:.2} from the tie end {te:?}"));
                            }
                        }
                    }
                }
            }
        }
    }
    found
}

#[test]
fn tuplet_numbers_clear_steep_beams_at_their_corners() {
    // Under a steep beam the number's nearer corner keeps at least 0.2 sp of white (the
    // centre keeps the usual 0.35); the number never moves away from its beam by more than the
    // slope needs (checked by the distance test above).
    let f = music_font();
    for name in ["curves-tuplets", "curves-tuplets-slurs"] {
        let e = fixture(name);
        for y in systems(&e.eng) {
            for g in tuplet_glyphs(y) {
                let b = item_bounds(&g.shape, f);
                for o in y.items.iter().filter(|o| o.role == Role::Beam && o.staff == g.staff) {
                    let Shape::Polygon { points } = &o.shape else { continue };
                    for k in 0..=6 {
                        let x = b.x0 + (b.x1 - b.x0) * k as f32 / 6.0;
                        let ys: Vec<f32> = points
                            .windows(2)
                            .chain(std::iter::once(&[points[points.len() - 1], points[0]][..]))
                            .filter_map(|w| y_at(&[w[0], w[1]], x))
                            .collect();
                        if ys.len() < 2 {
                            continue;
                        }
                        let (top, bottom) = (ys.iter().copied().fold(f32::INFINITY, f32::min), ys.iter().copied().fold(f32::NEG_INFINITY, f32::max));
                        let white = (top - b.y1).max(b.y0 - bottom);
                        assert!(white >= 0.2 - 1e-3, "{name}: tuplet number at x {x:.2} is {white:.2} from a beam");
                    }
                }
            }
        }
    }
}

/// Every construct fixture of the crate: (folder/name, source).
fn construct_fixtures() -> Vec<(String, String)> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let mut out = Vec::new();
    for d in ["m1", "m2", "m3", "m4", "m7"] {
        for p in std::fs::read_dir(root.join(d)).unwrap().filter_map(|e| e.ok().map(|e| e.path())) {
            if p.extension().is_some_and(|x| x == "ly") {
                out.push((format!("{d}/{}", p.file_stem().unwrap().to_string_lossy()), std::fs::read_to_string(&p).unwrap()));
            }
        }
    }
    out.sort();
    assert!(out.len() >= 100, "construct fixtures missing: {}", out.len());
    out
}

#[test]
fn construct_fixtures_keep_their_curves_clear() {
    // The slur invariants (a slur clears the notes between its ends; slurs and ties never
    // touch, their ends keep 0.5 sp) over every construct fixture of the crate, not only the
    // curve fixtures, in both music fonts and in parallel.
    let fixtures = construct_fixtures();
    let jobs: Vec<(&(String, String), &'static Font)> = fixtures.iter().flat_map(|x| both_fonts().map(|f| (x, f))).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).min(jobs.len().max(1));
    let mut results: Vec<(String, usize, Vec<String>)> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                let (jobs, next) = (&jobs, &next);
                scope.spawn(move || {
                    let mut out = Vec::new();
                    while let Some(&((name, src), f)) = jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                        // A fixture of a construct the front end refuses on purpose has no curves.
                        let Ok((piece, _)) = front::build(src) else { continue };
                        let notated = notation::notate(&piece);
                        let eng = layout::layout(&piece, &notated, f, &Options::default());
                        let name = format!("{name} ({})", f.name());
                        let mut found = slur_note_touches(&name, &eng, f);
                        found.extend(slur_tie_touches(&name, &eng));
                        let slurs = systems(&eng).iter().flat_map(|y| &y.items).filter(|it| it.role == Role::Slur).count();
                        out.push((name, slurs, found));
                    }
                    out
                })
            })
            .collect();
        handles.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    results.sort_by(|a, b| a.0.cmp(&b.0));
    let mut all = Vec::new();
    let mut slurs = 0;
    for (_, n, found) in results {
        slurs += n;
        all.extend(found);
    }
    assert!(slurs >= 340, "only {slurs} slur pieces in the construct fixtures");
    assert!(all.is_empty(), "{} places:\n{}", all.len(), all.join("\n"));
}

/// The bars of the generated constructs, one per pitch `p` of a staff: `u` the step above,
/// `d` and `dd` one and two steps below, `t` and `q` the third and the fifth above, `lo` the
/// staff's lowest pitch; `:s` and `:f` sharpen and flatten.
const SWEEP: [(&str, &str); 14] = [
    ("a tie into the slur's first note", "{p}2~ {p}4( {d}4)"),
    ("slur and tie start on one note", "{p}4~( {p}4 {d}4 {dd}4)"),
    ("the slur ends where a tie starts", "{u}4( {p}4)~ {p}2"),
    ("the slur ends on a tie's end", "{u}4( {p}4~ {p}4) r4"),
    ("the slur starts on a note tied on both sides", "{p}4~ {p}4~( {p}4 {d}4)"),
    ("the slur ends on a note tied on both sides", "{u}4( {p}4~ {p}4)~ {p}4"),
    ("a tie inside the slur", "{u}4( {p}4~ {p}4 {d}4)"),
    ("a tied chord, then a slur", "<{p} {t}>2~ <{p} {t}>4( {d}4)"),
    ("a slur onto a tied chord", "{d}4( <{p} {t}>4)~ <{p} {t}>2"),
    ("steps", "{p}4( {u}4 {t}4 {u}4)"),
    ("a step onto a sign", "{p}4( {u:s}4) {p}4( {u:f}4)"),
    ("a leap onto a sign", "{lo}4( {p:f}4) {lo}8( {p:s}8) r4"),
    ("a leap onto a chord with signs", "{lo}4( <{p:f} {t:f} {q:f}>4) {lo}4( <{p:s} {t:s} {q:s}>4)"),
    ("signs inside the slur", "{p}8( {u:f}8 {t:s}8 {u}8 {p}2)"),
];

/// A piano score of one [`SWEEP`] pattern: a bar per pitch, over two octaves of each staff.
fn sweep_source(pattern: &str) -> String {
    let scale = |octaves: [&'static str; 3]| -> Vec<(char, &'static str)> {
        octaves.iter().enumerate().flat_map(|(k, &o)| "cdefgab".chars().take(if k < 2 { 7 } else { 2 }).map(move |n| (n, o))).collect()
    };
    let bars = |sc: &[(char, &str)]| -> Vec<String> {
        (2..sc.len() - 4)
            .map(|i| {
                let mut out = String::new();
                let mut rest = pattern;
                while let Some(a) = rest.find('{') {
                    let b = a + rest[a..].find('}').expect("a closed key");
                    out.push_str(&rest[..a]);
                    let (key, acc) = rest[a + 1..b].split_once(':').unwrap_or((&rest[a + 1..b], ""));
                    let (n, o) = match key {
                        "p" => sc[i],
                        "u" => sc[i + 1],
                        "d" => sc[i - 1],
                        "dd" => sc[i - 2],
                        "t" => sc[i + 2],
                        "q" => sc[i + 4],
                        "lo" => sc[0],
                        _ => panic!("key {key}"),
                    };
                    out.push_str(&format!("{n}{acc}{o}"));
                    rest = &rest[b + 1..];
                }
                out + rest
            })
            .collect()
    };
    let (up, lo) = (bars(&scale(["'", "''", "'''"])), bars(&scale([",", "", "'"])));
    let defs = |var: &str, bars: &[String]| bars.iter().enumerate().map(|(k, b)| format!("{var}.{} = {{ {b} }}\n", k + 1)).collect::<String>();
    let seq = |var: &str, n: usize| (1..=n).map(|k| format!("\\{var}.{k} | ")).collect::<String>();
    format!(
        "\\version \"2.26.0\"\n\\language \"english\"\n\\header {{ title = \"Sweep\" tagline = ##f }}\n{}{}\
         rightHand = {{ \\clef treble \\key c \\major \\time 4/4 {}\\bar \"|.\" }}\n\
         leftHand = {{ \\clef bass \\key c \\major \\time 4/4 {}\\bar \"|.\" }}\n\
         \\score {{ \\new PianoStaff << \\new Staff = \"upper\" \\rightHand \\new Staff = \"lower\" \\leftHand >> \\layout {{}} }}\n",
        defs("up", &up),
        defs("lo", &lo),
        seq("up", up.len()),
        seq("lo", lo.len())
    )
}

#[test]
fn generated_slurs_keep_clear() {
    // The breadth the construct fixtures lack: every pattern of `SWEEP` on every pitch of two
    // staves, in both music fonts, at the default staff size and at a large one (fewer staff
    // spaces to the line: tight spacing). A slur clears the notes and signs between its ends
    // and keeps off every tie; its ends keep 0.5 sp from the ends of ties.
    let mut slurs = 0;
    let mut all = Vec::new();
    for (name, pattern) in SWEEP {
        let src = sweep_source(pattern);
        for f in both_fonts() {
            for (width, mm) in [("loose", 1.75), ("tight", 2.6)] {
                let eng = engrave_with(&src, &Options { staff_space_mm: mm, ..Options::default() }, f).eng;
                let name = format!("{name} ({}, {width})", f.name());
                let n = systems(&eng).iter().flat_map(|y| &y.items).filter(|it| it.role == Role::Slur).count();
                assert!(n >= 20, "{name}: {n} slur pieces");
                slurs += n;
                all.extend(slur_note_touches(&name, &eng, f));
                all.extend(slur_tie_touches(&name, &eng));
            }
        }
    }
    assert!(slurs >= 1300, "only {slurs} slur pieces");
    assert!(all.is_empty(), "{} places:\n{}", all.len(), all.join("\n"));
}
