//! Note-level features: clef and tempo changes inside a bar, grace notes,
//! tremolos and arpeggios. Every `tests/fixtures/m2/notes-*.ly` fixture engraves and passes the
//! checks; the engraving rules are measured on the scene.

use std::collections::HashMap;
use std::path::PathBuf;

use ariolos_engrave::checks::check;
use ariolos_engrave::dump::item_bounds;
use ariolos_engrave::font::{Anchor, Font};
use ariolos_engrave::ir::{ClefChange, EventKind, Tempo, TempoRate};
use ariolos_engrave::layout::columns::{
    tremolo_glyph, ARPEGGIO_BELOW, ARPEGGIO_PAD, CLEF_NOTE_GAP, GRACE_SCALE, TREMOLO_HEAD_CLEAR, TREMOLO_STEMLESS_GAP,
    TREMOLO_TIP_CLEAR, WIGGLE_ARPEGGIATO_UP,
};
use ariolos_engrave::layout::spacing::{CLEF_BEFORE, COLUMN_PAD, GRACE_MAIN_PAD, GRACE_PAD};
use ariolos_engrave::layout::stems::FLAG_UP_REACH;
use ariolos_engrave::layout::system::{TREMOLO_BEAM_GAP, TREMOLO_STEMLESS_LENGTH};
use ariolos_engrave::layout::{self, Options};
use ariolos_engrave::scene::{Engraving, Item, Rect, Role, Shape};
use ariolos_engrave::smufl::*;
use ariolos_engrave::{engrave, front, notation};

/// The font [`engrave`] lays out with ([`ariolos_engrave::DEFAULT_FONT`], Emmentaler).
fn font() -> &'static Font {
    ariolos_engrave::DEFAULT_FONT.font()
}

const EPS: f32 = 0.01;

fn fixtures() -> Vec<(String, String)> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/m2");
    let mut out: Vec<(String, String)> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "ly"))
        .filter(|p| p.file_stem().is_some_and(|s| s.to_string_lossy().starts_with("notes-")))
        .map(|p| (p.file_stem().unwrap().to_string_lossy().into_owned(), std::fs::read_to_string(&p).unwrap()))
        .collect();
    out.sort();
    out
}

fn fixture(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/{name}.ly"));
    std::fs::read_to_string(path).unwrap()
}

/// One drawn item with its box in page coordinates and the y of its staff's top line.
#[derive(Debug, Clone)]
struct Drawn {
    item: Item,
    b: Rect,
    system: usize,
    staff_top: f32,
    origin: (f32, f32),
}

/// Every item of every system.
struct Scene {
    eng: Engraving,
    items: Vec<Drawn>,
}

impl Scene {
    fn new(src: &str) -> Scene {
        Scene::with(src, &Options::default())
    }

    fn with(src: &str, opts: &Options) -> Scene {
        let eng = engrave(src, opts).unwrap_or_else(|e| panic!("refused: {e}")).0;
        let f = font();
        let mut items = Vec::new();
        let mut sno = 0;
        for p in &eng.pages {
            for s in &p.systems {
                for it in &s.items {
                    let b = item_bounds(&it.shape, f).translate(s.origin.0, s.origin.1);
                    let top = it.staff.and_then(|st| s.staff_tops.get(st as usize)).copied().unwrap_or(0.0) + s.origin.1;
                    items.push(Drawn { item: it.clone(), b, system: sno, staff_top: top, origin: s.origin });
                }
                sno += 1;
            }
        }
        Scene { eng, items }
    }

    fn id(&self, it: &Item) -> Option<&str> {
        it.element.and_then(|e| self.eng.elements.get(e as usize)).map(|e| e.id.as_str())
    }

    /// Items of one element with a role.
    fn of(&self, id: &str, role: Role) -> Vec<&Drawn> {
        self.items.iter().filter(|d| d.item.role == role && self.id(&d.item) == Some(id)).collect()
    }

    fn one(&self, id: &str, role: Role) -> &Drawn {
        let v = self.of(id, role);
        assert_eq!(v.len(), 1, "{id}: {} items of {role:?}", v.len());
        v[0]
    }

    /// The union of an element's items with the given roles.
    fn ink(&self, id: &str, roles: &[Role]) -> Rect {
        self.items
            .iter()
            .filter(|d| roles.contains(&d.item.role) && self.id(&d.item) == Some(id))
            .map(|d| d.b)
            .reduce(|a, b| a.union(&b))
            .unwrap_or_else(|| panic!("{id}: nothing of {roles:?}"))
    }

    fn with_role(&self, role: Role) -> Vec<&Drawn> {
        self.items.iter().filter(|d| d.item.role == role).collect()
    }

    /// Ink of the staff of `d` in its system (note items, ledger lines, clefs), left and right
    /// of `d`'s box: the nearest white to each side.
    fn white_beside(&self, d: &Drawn, roles: &[Role]) -> (f32, f32) {
        let (mut left, mut right) = (f32::INFINITY, f32::INFINITY);
        for o in &self.items {
            if o.system != d.system || o.item.staff != d.item.staff || !roles.contains(&o.item.role) {
                continue;
            }
            if std::ptr::eq(&o.item, &d.item) || o.item == d.item {
                continue;
            }
            if o.b.x1 <= d.b.x0 + EPS {
                left = left.min(d.b.x0 - o.b.x1);
            } else if o.b.x0 >= d.b.x1 - EPS {
                right = right.min(o.b.x0 - d.b.x1);
            }
        }
        (left, right)
    }
}

/// Things printed for notes, which a clef, arpeggio or tremolo must keep clear of.
const NOTE_INK: &[Role] =
    &[Role::NoteHead, Role::Accidental, Role::Stem, Role::Flag, Role::Dot, Role::Rest, Role::LedgerLine, Role::Clef];

fn glyph(it: &Item) -> (u32, f32, f32, f32) {
    match it.shape {
        Shape::Glyph { code, x, y, scale } => (code, x, y, scale),
        _ => panic!("not a glyph: {it:?}"),
    }
}

/// A line item in page coordinates: x0, y0, x1, y1, width.
fn line(d: &Drawn) -> (f32, f32, f32, f32, f32) {
    let (ox, oy) = d.origin;
    match d.item.shape {
        Shape::Line { x0, y0, x1, y1, width } => (x0 + ox, y0 + oy, x1 + ox, y1 + oy, width),
        _ => panic!("not a line: {:?}", d.item),
    }
}

/// Staff position of a head's centre (steps from the middle line, up).
fn pos(d: &Drawn) -> f32 {
    let c = (d.b.y0 + d.b.y1) / 2.0 - d.staff_top;
    (2.0 - c) * 2.0
}

fn heads<'a>(s: &'a Scene, id: &str) -> Vec<&'a Drawn> {
    s.of(id, Role::NoteHead)
}

/// Head box union of an element.
fn head_box(s: &Scene, id: &str) -> Rect {
    s.ink(id, &[Role::NoteHead])
}

// ------------------------------------------------------------------------------------------
// All fixtures
// ------------------------------------------------------------------------------------------

#[test]
fn every_notes_fixture_engraves_and_passes_the_checks() {
    let f = font();
    let all = fixtures();
    assert!(all.len() >= 5, "{} fixtures", all.len());
    for (name, src) in all {
        let (piece, _) = front::build(&src).unwrap_or_else(|e| panic!("{name}: refused: {e}"));
        let notated = notation::notate(&piece);
        for opts in [Options::default(), Options::endless()] {
            let eng = layout::layout(&piece, &notated, f, &opts);
            let findings = check(&eng, f);
            assert!(findings.is_empty(), "{name} ({:?}): {}", opts.view, findings[0]);
            // Every chord event shows exactly its heads.
            let mut count: HashMap<String, usize> = HashMap::new();
            for p in &eng.pages {
                for s in &p.systems {
                    for it in s.items.iter().filter(|i| i.role == Role::NoteHead) {
                        let id = eng.elements[it.element.unwrap() as usize].id.clone();
                        *count.entry(id).or_default() += 1;
                    }
                }
            }
            for m in &piece.measures {
                for vm in &m.voices {
                    for e in &vm.events {
                        if let EventKind::Chord(h) = &e.kind {
                            assert_eq!(count.get(&e.src.id()).copied().unwrap_or(0), h.len(), "{name}: {}", e.src.id());
                        }
                    }
                }
            }
        }
    }
}

/// Clef changes, tremolo strokes and arpeggios overlap no head, accidental, flag or other clef;
/// tremolo strokes and arpeggios also stay off beams and ledger lines.
#[test]
fn new_items_touch_no_note() {
    for (name, src) in fixtures() {
        for opts in [Options::default(), Options::endless()] {
            let s = Scene::with(&src, &opts);
            let new: Vec<&Drawn> = s
                .items
                .iter()
                .filter(|d| d.item.role == Role::Other || (d.item.role == Role::Clef && clef_change_glyph(&d.item)))
                .collect();
            for d in new {
                for o in &s.items {
                    if o.system != d.system || o.item.staff != d.item.staff || o.item == d.item {
                        continue;
                    }
                    if o.item.role == Role::Beam {
                        let r = d.b.translate(-o.origin.0, -o.origin.1);
                        assert!(!polygon_hits(&o.item, &r), "{name}: {:?} of {:?} on a beam", d.item.role, s.id(&d.item));
                        continue;
                    }
                    let guarded = matches!(
                        o.item.role,
                        Role::NoteHead | Role::Accidental | Role::Flag | Role::Clef | Role::LedgerLine | Role::Dot
                    );
                    // A stroke sits on its own stem; everything else stays apart.
                    let own_stem = o.item.role == Role::Stem && o.item.element == d.item.element;
                    if guarded || (o.item.role == Role::Stem && !own_stem && d.item.role != Role::Other) {
                        assert!(
                            d.b.overlap(&o.b) < 1e-4,
                            "{name}: {:?} of {:?} overlaps {:?} of {:?}",
                            d.item.role,
                            s.id(&d.item),
                            o.item.role,
                            s.id(&o.item)
                        );
                    }
                }
            }
        }
    }
}

// ------------------------------------------------------------------------------------------
// Clef and tempo changes inside a bar
// ------------------------------------------------------------------------------------------

fn clef_change_glyph(it: &Item) -> bool {
    matches!(it.shape, Shape::Glyph { code: G_CLEF_CHANGE | F_CLEF_CHANGE | C_CLEF_CHANGE, .. })
}

#[test]
fn clef_changes_stand_before_their_note_at_the_change_size() {
    let src = fixture("m2/notes-clef-changes");
    let (piece, _) = front::build(&src).unwrap();
    let changes: Vec<&ClefChange> = piece.measures.iter().flat_map(|m| &m.clef_changes).collect();
    // lower 1, 2, 3, 4 (three), upper 5, 6.
    assert_eq!(changes.len(), 8);
    for opts in [Options::default(), Options::endless()] {
        let s = Scene::with(&src, &opts);
        let small: Vec<&Drawn> = s.with_role(Role::Clef).into_iter().filter(|d| clef_change_glyph(&d.item)).collect();
        assert_eq!(small.len(), changes.len());
        for c in &small {
            let (_, _, _, scale) = glyph(&c.item);
            assert_eq!(scale, 1.0, "the SMuFL change glyph is already small");
            let (left, right) = s.white_beside(c, NOTE_INK);
            // Close to the note it precedes, farther from the one before.
            assert!((right - CLEF_NOTE_GAP).abs() < 0.05, "white after the clef {right}");
            assert!(left >= CLEF_BEFORE - EPS && left > right, "white before the clef {left}");
        }
    }
    // The fonts' own change clefs: Bravura's are two thirds of the full clefs (gClefChange
    // 4.65 sp high, gClef 7.02 sp), Emmentaler's (LilyPond's) 0.82 (6.0 and 7.32 sp).
    for (f, ratio) in [(ariolos_engrave::font::bravura(), 0.66), (ariolos_engrave::font::emmentaler(), 0.82)] {
        let h = |c| f.bbox(c).map(|b| b.y1 - b.y0).unwrap();
        assert!((h(G_CLEF_CHANGE) / h(G_CLEF) - ratio).abs() < 0.02, "{}", f.name());
    }
}

#[test]
fn notes_after_a_clef_change_use_the_new_clef() {
    let s = Scene::new(&fixture("m2/notes-clef-changes"));
    // lower.1 = { c4 e4 \clef treble g'4 fs'4 }: g' on the treble staff's second line.
    assert_eq!(pos(heads(&s, "lower.1:1")[0]), 1.0); // e in bass
    assert_eq!(pos(heads(&s, "lower.1:2")[0]), -2.0); // g' in treble
    // upper.5 = { c'''2 \clef bass c'4 bf4 }: c' on the bass staff's first ledger line above.
    assert_eq!(pos(heads(&s, "upper.5:1")[0]), 6.0);
    // upper.6 starts in bass (the clef carries over the bar line) and goes back to treble.
    assert_eq!(pos(heads(&s, "upper.6:0")[0]), 4.0); // a, top line of the bass staff
    assert_eq!(pos(heads(&s, "upper.6:2")[0]), 4.0); // f'', top line of the treble staff
}

#[test]
fn a_clef_change_adds_its_width_to_the_rhythmic_space() {
    // At natural width (the endless view) the quarter after a clef stands the clef's width
    // plus its gap farther than the quarter before it. All stems up: no optical correction.
    let s = Scene::with(&piece(&["c'4 d'4 \\clef bass c4 d4", "e4 f4 g4 a4"], "treble"), &Options::endless());
    let x = |id: &str| head_box(&s, id).x0;
    let plain = x("m.1:1") - x("m.1:0");
    let with_clef = x("m.1:2") - x("m.1:1");
    let clef = s.with_role(Role::Clef).into_iter().find(|d| clef_change_glyph(&d.item)).unwrap();
    assert!(clef.b.x0 > x("m.1:1") && clef.b.x1 < x("m.1:2"));
    let block = clef.b.x1 - clef.b.x0 + CLEF_NOTE_GAP;
    assert!((with_clef - plain - block).abs() < 0.02, "{with_clef} - {plain} vs {block}");
    // The next bar starts in bass with no clef at the bar line.
    assert_eq!(s.with_role(Role::Clef).len(), 2);
    assert_eq!(pos(heads(&s, "m.2:0")[0]), 1.0);
}

const HEAD: &str = "\\version \"2.26.0\"\n\\language \"english\"\n\\header { title = \"T\" tagline = ##f }\n";

/// A one-staff piece from bar bodies (bars `m.1`, `m.2`, ...) in 4/4.
fn piece(bars: &[&str], clef: &str) -> String {
    let mut s = String::from(HEAD);
    for (i, b) in bars.iter().enumerate() {
        s.push_str(&format!("m.{} = {{ {b} }}\n", i + 1));
    }
    let refs: Vec<String> = (1..=bars.len()).map(|i| format!("\\m.{i}")).collect();
    s.push_str(&format!(
        "m = {{ \\clef {clef} \\key c \\major \\time 4/4 {} | \\bar \"|.\" }}\n\\score {{ \\new Staff \\m \\layout {{}} \\midi {{}} }}\n",
        refs.join(" | ")
    ));
    s
}

#[test]
fn tempo_changes_inside_a_bar_reach_the_ir() {
    let (piece, _) = front::build(&fixture("m2/notes-tempo-mid-bar")).unwrap();
    let bpm = |t: &Tempo| match t.beat {
        Some((_, TempoRate::One(n))) => n,
        _ => 0,
    };
    let t: Vec<Vec<(String, u32)>> = piece
        .measures
        .iter()
        .map(|m| m.tempo_changes.iter().map(|(at, t)| (format!("{at:?}"), bpm(t))).collect())
        .collect();
    assert_eq!(t[0], vec![(format!("{:?}", ariolos_score::frac::Frac::new(1, 2).unwrap()), 96)]);
    assert_eq!(t[1], vec![(format!("{:?}", ariolos_score::frac::Frac::new(5, 8).unwrap()), 72)]);
    assert!(t[2].is_empty() && piece.measures[2].tempo.as_ref().is_some_and(|x| bpm(x) == 60));
    assert_eq!(piece.measures[1].tempo_changes[0].1.text.as_deref(), Some("Meno mosso"));
}

#[test]
fn the_mid_bar_clef_fixture_engraves() {
    let src = fixture("m1/clef-mid-bar");
    let f = font();
    for opts in [Options::default(), Options::endless()] {
        let eng = engrave(&src, &opts).unwrap_or_else(|e| panic!("refused: {e}")).0;
        let findings = check(&eng, f);
        assert!(findings.is_empty(), "{}", findings[0]);
    }
    let s = Scene::new(&src);
    let codes: Vec<u32> = s.with_role(Role::Clef).iter().map(|d| glyph(&d.item).0).filter(|c| [G_CLEF_CHANGE, F_CLEF_CHANGE, C_CLEF_CHANGE].contains(c)).collect();
    assert_eq!(codes, vec![F_CLEF_CHANGE, G_CLEF_CHANGE, F_CLEF_CHANGE, C_CLEF_CHANGE, G_CLEF_CHANGE]);
}

// ------------------------------------------------------------------------------------------
// Grace notes
// ------------------------------------------------------------------------------------------

#[test]
fn grace_notes_are_small_with_stems_up_and_close_before_their_note() {
    let s = Scene::with(&fixture("m2/notes-grace"), &Options::endless());
    let d = font().defaults();
    // upper.1 = { \grace { d''8 } c''4 \acciaccatura { fs''8 } g''4 \appoggiatura { bf'8 } a'4 \grace { g'16 } f'4 }
    for (grace, main) in [("upper.1:0", "upper.1:1"), ("upper.1:2", "upper.1:3"), ("upper.1:4", "upper.1:5"), ("upper.1:6", "upper.1:7")] {
        let h = s.one(grace, Role::NoteHead);
        assert!((glyph(&h.item).3 - GRACE_SCALE).abs() < 1e-6);
        let st = s.one(grace, Role::Stem);
        let (_, y0, _, y1, w) = line(st);
        assert!((w - d.stem_thickness * GRACE_SCALE).abs() < 1e-4);
        assert!(y0.min(y1) < h.b.y0, "{grace}: stem up");
        let flag = s.one(grace, Role::Flag);
        assert!(glyph(&flag.item).3 == GRACE_SCALE);
        // The flag keeps its whole length: its curl ends no lower than on a full-size note.
        assert!(flag.b.y1 <= (h.b.y0 + h.b.y1) / 2.0 + FLAG_UP_REACH * GRACE_SCALE + EPS, "{grace}: flag reaches the head");
        // White between the grace's ink and its note's: the grace-to-main pad at natural width.
        let gi = s.ink(grace, &[Role::NoteHead, Role::Stem, Role::Flag, Role::Accidental, Role::GraceSlash]);
        let mi = s.ink(main, &[Role::NoteHead, Role::Accidental, Role::Stem]);
        let white = mi.x0 - gi.x1;
        assert!((GRACE_MAIN_PAD - EPS..GRACE_MAIN_PAD + 0.5).contains(&white), "{grace}: {white}");
    }
    // Grace to grace: upper.2 = { \grace { c''16 d''16 } e''4 ... }.
    let white = head_box(&s, "upper.2:1").x0 - head_box(&s, "upper.2:0").x1;
    assert!((GRACE_PAD - EPS..1.0).contains(&white), "{white}");
    // The grace accidental is small: upper.2:5 = cs''16.
    assert_eq!(glyph(&s.one("upper.2:5", Role::Accidental).item).3, GRACE_SCALE);
    // Beamed graces have beams of grace thickness.
    let st = s.one("upper.2:0", Role::Stem);
    let beam = s
        .with_role(Role::Beam)
        .into_iter()
        .find(|b| b.b.x0 <= line(st).0 + EPS && b.b.x1 >= line(st).0 - EPS && b.item.staff == st.item.staff)
        .unwrap();
    let Shape::Polygon { points } = &beam.item.shape else { panic!() };
    assert!(((points[3].1 - points[0].1).abs() - d.beam_thickness * GRACE_SCALE).abs() < 1e-3);
}

#[test]
fn acciaccaturas_are_slashed_single_and_beamed() {
    let s = Scene::new(&fixture("m2/notes-grace"));
    let crosses = |id: &str| -> bool {
        let st = s.one(id, Role::Stem);
        let (sx, sy0, _, sy1, _) = line(st);
        s.of(id, Role::GraceSlash).iter().any(|sl| {
            let (x0, y0, x1, y1, _) = line(sl);
            // The slash's line passes the stem's x within the stem's length.
            let (xa, xb) = (x0.min(x1), x0.max(x1));
            if !(xa < sx && sx < xb) {
                return false;
            }
            let y = y0 + (y1 - y0) * (sx - x0) / (x1 - x0);
            y > sy0.min(sy1) && y < sy0.max(sy1)
        })
    };
    // Single: upper.1:2 (fs''8), lower.3:1 (b,8); beamed: upper.2:3 (first of a' b' cs'').
    for id in ["upper.1:2", "upper.4:0", "lower.3:1", "upper.2:3"] {
        assert!(crosses(id), "{id} has no slash through its stem");
    }
    // Only the first stem of the beamed group, and no slash for \grace and \appoggiatura.
    for id in ["upper.2:4", "upper.2:5", "upper.1:0", "upper.1:4", "upper.2:0", "upper.2:7"] {
        assert!(s.of(id, Role::GraceSlash).is_empty(), "{id}");
    }
    // The beamed slash stays between head and beams.
    let sl = s.one("upper.2:3", Role::GraceSlash);
    let head = s.one("upper.2:3", Role::NoteHead);
    assert!(sl.b.y1 <= head.b.y0 + EPS, "slash reaches into the head");
    for b in s.with_role(Role::Beam) {
        assert!(!polygon_hits(&b.item, &sl.b.translate(-b.origin.0, -b.origin.1)), "slash on a beam");
    }
}

/// Whether a beam polygon reaches into a box (sampled along its length).
fn polygon_hits(beam: &Item, r: &Rect) -> bool {
    let Shape::Polygon { points } = &beam.shape else { return false };
    let (o0, o1, i1, i0) = (points[0], points[1], points[2], points[3]);
    (0..=20).any(|k| {
        let f = k as f32 / 20.0;
        let x = o0.0 + f * (o1.0 - o0.0);
        let ya = o0.1 + f * (o1.1 - o0.1);
        let yb = i0.1 + f * (i1.1 - i0.1);
        x > r.x0 && x < r.x1 && ya.max(yb) > r.y0 && ya.min(yb) < r.y1
    })
}

// ------------------------------------------------------------------------------------------
// Tremolos
// ------------------------------------------------------------------------------------------

fn strokes<'a>(s: &'a Scene, id: &str) -> (u32, &'a Drawn) {
    let d = s.one(id, Role::Other);
    (glyph(&d.item).0, d)
}

#[test]
fn single_note_tremolos_have_the_right_strokes_on_the_stem() {
    let s = Scene::new(&fixture("m2/notes-tremolo"));
    // log2(division) - 2, less the note's flags or beams.
    for (id, n) in [
        ("mel.1:0", 3),
        ("mel.1:1", 2),
        ("mel.1:2", 1),
        ("mel.1:3", 3),
        ("mel.2:0", 3),
        ("mel.2:1", 2),
        ("mel.3:0", 3),
        ("mel.4:0", 2),
        ("mel.4:4", 1),
        ("mel.4:8", 1),
        ("mel.8:4", 3),
    ] {
        let (code, d) = strokes(&s, id);
        assert_eq!(code, tremolo_glyph(n), "{id}");
        let head = head_box(&s, id);
        if let Some(st) = s.of(id, Role::Stem).first() {
            // Centred on the stem, clear of the head by the head clearance, inside the stem.
            let (sx, y0, _, y1, _) = line(st);
            assert!(((d.b.x0 + d.b.x1) / 2.0 - sx).abs() < 0.05, "{id}: off the stem");
            let up = y1 < y0;
            let (near_head, tip) = if up { (head.y0, y0.min(y1)) } else { (head.y1, y0.max(y1)) };
            let white = if up { near_head - d.b.y1 } else { d.b.y0 - near_head };
            let half = (head.y1 - head.y0) / 2.0;
            assert!(white >= TREMOLO_HEAD_CLEAR - half - EPS, "{id}: {white} from the head");
            // Towards the stem end, as LilyPond sets them: the tip clearance from an unflagged,
            // unbeamed stem's end.
            let to_tip = if up { d.b.y0 - tip } else { tip - d.b.y1 };
            let free = s.of(id, Role::Flag).is_empty() && !beamed(&s, st);
            assert!(to_tip >= TREMOLO_TIP_CLEAR - EPS && (!free || to_tip <= TREMOLO_TIP_CLEAR + EPS), "{id}: {to_tip} to the end");
        } else {
            // Stemless: centred over the head, a gap above it.
            assert!(((d.b.x0 + d.b.x1) / 2.0 - (head.x0 + head.x1) / 2.0).abs() < 0.05, "{id}");
            assert!((head.y0 - d.b.y1 - TREMOLO_STEMLESS_GAP).abs() < 0.05, "{id}: {}", head.y0 - d.b.y1);
        }
    }
    // c''4:32 (three strokes, stem down): the stem grows only as much as the strokes need, to
    // 3.65 sp from the head's centre (LilyPond 3.63, measured).
    let (_, y0, _, y1, _) = line(s.one("mel.1:0", Role::Stem));
    let head = head_box(&s, "mel.1:0");
    let len = y0.max(y1) - (head.y0 + head.y1) / 2.0;
    assert!((len - 3.63).abs() < 0.06, "c''4:32 stem {len}");
    // A sixteenth with a sixteenth tremolo has no strokes; nothing else is marked.
    assert_eq!(s.with_role(Role::Other).len(), 11 + 4 + 2);
}

/// The stem ends on a beam.
fn beamed(s: &Scene, st: &Drawn) -> bool {
    let (x, y0, _, y1, _) = line(st);
    s.with_role(Role::Beam).iter().any(|b| b.b.x0 <= x + EPS && b.b.x1 >= x - EPS && (b.b.y0 - y0.min(y1)).abs() < 0.6)
}

#[test]
fn two_note_tremolos_float_their_beams_between_the_stems() {
    let s = Scene::new(&fixture("m2/notes-tremolo"));
    let d = font().defaults();
    let beams_between = |x0: f32, x1: f32, staff_sys: usize| -> Vec<Rect> {
        s.with_role(Role::Beam).into_iter().filter(|b| b.system == staff_sys && b.b.x0 >= x0 - 0.2 && b.b.x1 <= x1 + 0.2).map(|b| b.b).collect()
    };
    // (first, second, beams, beams joining the stems)
    for (a, b, n, attached) in [
        ("mel.5:0", "mel.5:1", 2, 0),
        ("mel.5:2", "mel.5:3", 2, 0),
        ("mel.7:0", "mel.7:1", 2, 0),
        ("mel.7:2", "mel.7:3", 3, 0),
        ("mel.8:0", "mel.8:1", 3, 0),
        ("mel.8:2", "mel.8:3", 3, 0),
        ("mel.4:9", "mel.4:10", 3, 1),
    ] {
        let (sa, sb) = (s.one(a, Role::Stem), s.one(b, Role::Stem));
        let (xa, ya0, _, ya1, _) = line(sa);
        let (xb, yb0, _, yb1, _) = line(sb);
        assert_eq!(ya1 < ya0, yb1 < yb0, "{a}: one stem direction");
        let found = beams_between(xa, xb, sa.system);
        assert_eq!(found.len(), n, "{a}: {found:?}");
        let joined = found.iter().filter(|r| r.x0 <= xa + EPS && r.x1 >= xb - EPS).count();
        assert_eq!(joined, attached, "{a}");
        for r in found.iter().filter(|r| r.x0 > xa + EPS) {
            let t = d.stem_thickness / 2.0;
            assert!(r.x0 - (xa + t) >= TREMOLO_BEAM_GAP - EPS && (xb - t) - r.x1 >= TREMOLO_BEAM_GAP - EPS, "{a}: {r:?}");
        }
    }
    // Whole notes: short beams centred between the heads.
    let (ha, hb) = (head_box(&s, "mel.6:0"), head_box(&s, "mel.6:1"));
    let sys = s.one("mel.6:0", Role::NoteHead).system;
    let found = beams_between(ha.x1, hb.x0, sys);
    assert_eq!(found.len(), 2);
    for r in found {
        assert!(r.x0 >= ha.x1 + TREMOLO_BEAM_GAP - EPS && r.x1 <= hb.x0 - TREMOLO_BEAM_GAP + EPS);
        assert!(r.x1 - r.x0 <= TREMOLO_STEMLESS_LENGTH + EPS);
        assert!(((r.x0 + r.x1) / 2.0 - (ha.x1 + hb.x0) / 2.0).abs() < 0.05);
    }
    assert!(s.of("mel.6:0", Role::Stem).is_empty() && s.of("mel.6:1", Role::Stem).is_empty());
}

// ------------------------------------------------------------------------------------------
// Arpeggios
// ------------------------------------------------------------------------------------------

#[test]
fn arpeggios_stand_left_of_their_chord_and_span_it() {
    let src = fixture("m2/notes-arpeggio");
    let (piece, _) = front::build(&src).unwrap();
    let marked: Vec<String> = piece
        .measures
        .iter()
        .flat_map(|m| m.voices.iter().flat_map(|v| v.events.iter()))
        .filter(|e| e.marks.iter().any(|m| matches!(m, ariolos_engrave::ir::Mark::Arpeggio)))
        .map(|e| e.src.id())
        .collect();
    assert_eq!(marked.len(), 16);
    for opts in [Options::default(), Options::endless()] {
        let s = Scene::with(&src, &opts);
        for id in &marked {
            let a = s.one(id, Role::Other);
            assert!(matches!(a.item.shape, Shape::Path { .. }));
            let chord = s.ink(id, &[Role::NoteHead, Role::Accidental]);
            let heads = head_box(&s, id);
            // Left of the chord and its accidentals by the pad (ledger lines count too).
            let (_, right) = s.white_beside(a, &[Role::NoteHead, Role::Accidental, Role::LedgerLine]);
            assert!(chord.x0 - a.b.x1 >= ARPEGGIO_PAD - EPS, "{id}");
            assert!(right >= ARPEGGIO_PAD - EPS, "{id}: {right}");
            // LilyPond's length: whole segments from ARPEGGIO_BELOW under the lowest head's
            // centre up to the first that reaches the highest head's centre; the wiggle's ink
            // overhangs its segments at both ends.
            let centres: Vec<f32> = s.of(id, Role::NoteHead).iter().map(|h| (h.b.y0 + h.b.y1) / 2.0).collect();
            let (high, low) = centres.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), &c| (a.min(c), b.max(c)));
            let w = font().bbox(WIGGLE_ARPEGGIATO_UP).unwrap();
            let repeat = font().anchor(WIGGLE_ARPEGGIATO_UP, Anchor::RepeatOffset).map_or(1.02, |p| p.0);
            assert!((a.b.y1 - (low + ARPEGGIO_BELOW - w.x0)).abs() < 0.05, "{id}: bottom {} for {low}", a.b.y1);
            assert!(a.b.y0 + w.x1 - repeat <= high + 0.05 && a.b.y0 + w.x1 > high - 0.05, "{id}: top {} for {high}", a.b.y0);
            assert!(a.b.y0 <= heads.y0 + 0.6 && a.b.y1 >= heads.y1, "{id}: {:?} over {heads:?}", a.b);
            // Clear of whatever stands before it on its staff.
            let (left, _) = s.white_beside(a, NOTE_INK);
            assert!(left >= COLUMN_PAD - EPS, "{id}: {left}");
        }
    }
}
