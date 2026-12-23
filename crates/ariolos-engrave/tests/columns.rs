//! Note columns, measured on the scene: accidental stacks (by glyph outlines, not boxes),
//! heads of several voices, dots, rests in voices, ledger lines, grace slashes.

use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;

use ariolos_engrave::checks::check;
use ariolos_engrave::dump::item_bounds;
use ariolos_engrave::font::Font;
use ariolos_engrave::layout::{columns, spacing, Options};
use ariolos_engrave::scene::{Engraving, EventPart, Item, PathCmd, Rect, Role, Shape, Target};
use ariolos_engrave::smufl::*;
use ariolos_engrave::{engrave, front, notation};

/// The font [`engrave`] lays out with ([`ariolos_engrave::DEFAULT_FONT`], Emmentaler).
fn font() -> &'static Font {
    ariolos_engrave::DEFAULT_FONT.font()
}

const HEAD: &str = "\\version \"2.26.0\"\n\\language \"english\"\n\\header { title = \"T\" tagline = ##f }\n";

/// A one-staff treble piece in 4/4 from bar bodies.
fn piece(bars: &[&str]) -> String {
    piece_with("treble", "c \\major", "4/4", bars)
}

/// A one-staff piece from bar bodies (bars `m.1`, `m.2`, ...) with this clef, key and time.
fn piece_with<S: AsRef<str>>(clef: &str, key: &str, time: &str, bars: &[S]) -> String {
    let mut s = String::from(HEAD);
    for (i, b) in bars.iter().enumerate() {
        s.push_str(&format!("m.{} = {{ {} }}\n", i + 1, b.as_ref()));
    }
    let refs: Vec<String> = (1..=bars.len()).map(|i| format!("\\m.{i}")).collect();
    s.push_str(&format!(
        "m = {{ \\clef {clef} \\key {key} \\time {time} {} | \\bar \"|.\" }}\n\\score {{ \\new Staff \\m \\layout {{}} \\midi {{}} }}\n",
        refs.join(" | ")
    ));
    s
}

fn engrave_ok(src: &str) -> Engraving {
    engrave(src, &Options::endless()).unwrap_or_else(|e| panic!("refused: {e}")).0
}

fn fixtures() -> Vec<PathBuf> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/m1");
    let mut out: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "ly"))
        .collect();
    out.sort();
    out
}

fn items(eng: &Engraving) -> Vec<&Item> {
    eng.pages.iter().flat_map(|p| p.systems.iter().flat_map(|s| s.items.iter())).collect()
}

fn id_of<'a>(eng: &'a Engraving, it: &Item) -> &'a str {
    it.element.map_or("", |e| eng.elements[e as usize].id.as_str())
}

/// Items of one role and element with their boxes, left to right.
fn of<'a>(eng: &'a Engraving, id: &str, role: Role) -> Vec<(&'a Item, Rect)> {
    let f = font();
    let mut v: Vec<(&Item, Rect)> = items(eng)
        .into_iter()
        .filter(|it| it.role == role && id_of(eng, it) == id)
        .map(|it| (it, item_bounds(&it.shape, f)))
        .collect();
    v.sort_by(|a, b| a.1.x0.total_cmp(&b.1.x0));
    v
}

fn glyph(it: &Item) -> (u32, f32, f32, f32) {
    match it.shape {
        Shape::Glyph { code, x, y, scale } => (code, x, y, scale),
        _ => panic!("not a glyph: {:?}", it.role),
    }
}

fn line(it: &Item) -> (f32, f32, f32, f32) {
    match it.shape {
        Shape::Line { x0, y0, x1, y1, .. } => (x0, y0, x1, y1),
        _ => panic!("not a line"),
    }
}

/// Top line of the staff of the first system.
fn staff_top(eng: &Engraving, staff: usize) -> f32 {
    eng.pages[0].systems[0].staff_tops[staff]
}

// ---- glyph outlines -----------------------------------------------------------------------

/// Closed polygons of a glyph drawn at (x, y), cubics flattened.
fn polygons(font: &Font, code: u32, x: f32, y: f32, scale: f32) -> Vec<Vec<(f32, f32)>> {
    let p = |px: f32, py: f32| (x + px * scale, y + py * scale);
    let mut out = Vec::new();
    let mut cur: Vec<(f32, f32)> = Vec::new();
    let mut last = (0.0f32, 0.0f32);
    for c in font.outline(code) {
        match c {
            PathCmd::Move(px, py) => {
                if cur.len() > 2 {
                    out.push(std::mem::take(&mut cur));
                }
                cur.clear();
                last = (px, py);
                cur.push(p(px, py));
            }
            PathCmd::Line(px, py) => {
                last = (px, py);
                cur.push(p(px, py));
            }
            PathCmd::Cubic(ax, ay, bx, by, px, py) => {
                for k in 1..=8 {
                    let t = k as f32 / 8.0;
                    let u = 1.0 - t;
                    let qx = u * u * u * last.0 + 3.0 * u * u * t * ax + 3.0 * u * t * t * bx + t * t * t * px;
                    let qy = u * u * u * last.1 + 3.0 * u * u * t * ay + 3.0 * u * t * t * by + t * t * t * py;
                    cur.push(p(qx, qy));
                }
                last = (px, py);
            }
            PathCmd::Close => {
                if cur.len() > 2 {
                    out.push(std::mem::take(&mut cur));
                }
                cur.clear();
            }
        }
    }
    if cur.len() > 2 {
        out.push(cur);
    }
    out
}

fn inside(polys: &[Vec<(f32, f32)>], (x, y): (f32, f32)) -> bool {
    let mut odd = false;
    for poly in polys {
        let n = poly.len();
        for i in 0..n {
            let (a, b) = (poly[i], poly[(i + 1) % n]);
            if (a.1 > y) != (b.1 > y) && x < a.0 + (y - a.1) * (b.0 - a.0) / (b.1 - a.1) {
                odd = !odd;
            }
        }
    }
    odd
}

/// Ink of the glyph item `a` meets ink of `b` (a glyph or a stroked line), sampled every
/// 0.02 sp where their boxes meet.
fn ink_meets(font: &Font, a: &Item, b: &Item) -> bool {
    let (ba, bb) = (item_bounds(&a.shape, font), item_bounds(&b.shape, font));
    let (x0, x1, y0, y1) = (ba.x0.max(bb.x0), ba.x1.min(bb.x1), ba.y0.max(bb.y0), ba.y1.min(bb.y1));
    if x1 <= x0 || y1 <= y0 {
        return false;
    }
    let (c, x, y, s) = glyph(a);
    let pa = polygons(font, c, x, y, s);
    let in_b: Box<dyn Fn((f32, f32)) -> bool> = match b.shape {
        Shape::Glyph { code, x, y, scale } => {
            let pb = polygons(font, code, x, y, scale);
            Box::new(move |p| inside(&pb, p))
        }
        _ => Box::new(move |(px, py)| px >= bb.x0 && px <= bb.x1 && py >= bb.y0 && py <= bb.y1),
    };
    let step = 0.02;
    let mut yy = y0 + step / 2.0;
    while yy < y1 {
        let mut xx = x0 + step / 2.0;
        while xx < x1 {
            if inside(&pa, (xx, yy)) && in_b((xx, yy)) {
                return true;
            }
            xx += step;
        }
        yy += step;
    }
    false
}

// ---- accidentals --------------------------------------------------------------------------

#[test]
fn the_outline_sampler_sees_ink() {
    // Bravura's sharp and flat (their geometry is what the probes are placed for).
    let f = ariolos_engrave::font::bravura();
    let g = |x: f32| Item { shape: Shape::Glyph { code: ACCIDENTAL_SHARP, x, y: 2.0, scale: 1.0 }, role: Role::Accidental, element: None, staff: Some(0), addr: Default::default() };
    assert!(ink_meets(f, &g(0.0), &g(0.05)));
    assert!(!ink_meets(f, &g(0.0), &g(1.05)));
    // A flat's open top right (its cut-out) holds no ink.
    let flat = Item { shape: Shape::Glyph { code: ACCIDENTAL_FLAT, x: 0.0, y: 2.0, scale: 1.0 }, role: Role::Accidental, element: None, staff: Some(0), addr: Default::default() };
    let probe = Item { shape: Shape::Line { x0: 0.35, y0: 0.6, x1: 0.85, y1: 0.6, width: 0.1 }, role: Role::LedgerLine, element: None, staff: Some(0), addr: Default::default() };
    assert!(!ink_meets(f, &flat, &probe));
}

#[test]
fn accidental_ink_never_meets_heads_signs_or_ledgers_on_any_fixture() {
    let f = font();
    let mut bad = Vec::new();
    for path in fixtures() {
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        let Ok(eng) = engrave(&std::fs::read_to_string(&path).unwrap(), &Options::endless()) else { continue };
        let eng = eng.0;
        for sys in eng.pages.iter().flat_map(|p| p.systems.iter()) {
            let accs: Vec<&Item> = sys.items.iter().filter(|i| i.role == Role::Accidental).collect();
            let others: Vec<&Item> = sys
                .items
                .iter()
                .filter(|i| matches!(i.role, Role::NoteHead | Role::LedgerLine | Role::Stem | Role::Flag))
                .collect();
            for (k, a) in accs.iter().enumerate() {
                for b in accs[k + 1..].iter().chain(others.iter()) {
                    if a.staff != b.staff {
                        continue;
                    }
                    // The same sign drawn for a head shared by two voices.
                    if b.role == Role::Accidental && item_bounds(&a.shape, f) == item_bounds(&b.shape, f) {
                        continue;
                    }
                    if ink_meets(f, a, b) {
                        bad.push(format!("{name}: {} accidental meets {:?} of {}", id_of(&eng, a), b.role, id_of(&eng, b)));
                    }
                }
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Left edge of an element's heads minus the left edge of its accidentals.
fn stack_width(eng: &Engraving, id: &str) -> f32 {
    let heads = of(eng, id, Role::NoteHead);
    let accs = of(eng, id, Role::Accidental);
    heads[0].1.x0 - accs[0].1.x0
}

#[test]
fn stacks_are_narrower_than_lilypond() {
    // Stack widths LilyPond 2.26 prints for tests/fixtures/m1/chord-accidental-stack.ly
    // (accidental left edge to the chord's left edge).
    let src = std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/m1/chord-accidental-stack.ly")).unwrap();
    let eng = engrave_ok(&src);
    // (element, LilyPond's width, how much narrower ours is at least) with the default font,
    // Emmentaler, the font LilyPond measured with: ours 1.43, 3.38, 2.76, 4.38, 1.22.
    for (id, lilypond, gain) in [("mel.1:0", 1.84, 0.35), ("mel.1:3", 3.8, 0.35), ("mel.2:1", 3.9, 1.0), ("mel.5:1", 4.69, 0.25), ("mel.6:1", 1.42, 0.15)] {
        let w = stack_width(&eng, id);
        assert!(w <= lilypond - gain, "{id}: {w} vs LilyPond {lilypond}");
    }
}

#[test]
fn flats_a_fourth_apart_tuck_into_the_cut_out() {
    // bf' and ef': the lower flat's bowl tucks under the upper flat's open top right, so the
    // two overlap horizontally instead of taking two columns.
    let eng = engrave_ok(&piece(&["<c' ef' g' bf'>1"]));
    let accs = of(&eng, "m.1:0", Role::Accidental);
    assert_eq!(accs.len(), 2);
    let (a, b) = (accs[0].1, accs[1].1);
    assert!(a.x1 > b.x0 + 0.3, "{a:?} {b:?}");
    assert!(stack_width(&eng, "m.1:0") < 1.6);
}

#[test]
fn a_clearly_narrower_order_beats_the_zigzag() {
    // Five flats a third apart: the zigzag needs about 3.5 sp; dovetailing them by their
    // cut-outs saves more than ACC_WIDTH_TOLERANCE, so the narrower order is taken.
    let eng = engrave_ok(&piece(&["<cf' ef' gf' bf' df''>1"]));
    let w = stack_width(&eng, "m.1:0");
    assert!(w < 3.0, "{w}");
    // Two signs a third apart: no order is narrower, the top one stays nearest.
    let eng = engrave_ok(&piece(&["<cs' es'>1"]));
    let accs = of(&eng, "m.1:0", Role::Accidental);
    assert!(glyph(accs[1].0).2 < glyph(accs[0].0).2, "the right sign is the upper one");
}

#[test]
fn signs_an_octave_apart_share_a_column() {
    let eng = engrave_ok(&piece(&["<bf bf' f''>2 <cs' fs' cs''>2"]));
    for id in ["m.1:0", "m.1:1"] {
        let accs = of(&eng, id, Role::Accidental);
        let top = staff_top(&eng, 0);
        let at = |pos: f32| accs.iter().find(|(it, _)| (glyph(it).2 - (top + 2.0 - pos / 2.0)).abs() < 1e-3).map(|a| a.1.x0);
        let (lo, hi) = if id == "m.1:0" { (-7.0, 0.0) } else { (-6.0, 1.0) };
        let (a, b) = (at(lo).unwrap(), at(hi).unwrap());
        assert!((a - b).abs() < 1e-3, "{id}: octave signs at {a} and {b}");
    }
}

#[test]
fn the_top_sign_stands_nearest_the_chord() {
    // Gould's zigzag: with equal widths, the highest sign goes nearest the heads.
    let eng = engrave_ok(&piece(&["<cs' e' gs'>1"]));
    let accs = of(&eng, "m.1:0", Role::Accidental);
    let (lo, hi) = if glyph(accs[0].0).2 > glyph(accs[1].0).2 { (accs[0].1, accs[1].1) } else { (accs[1].1, accs[0].1) };
    assert!(hi.x0 > lo.x0 + 0.5, "top {hi:?} bottom {lo:?}");
}

#[test]
fn split_unison_signs_follow_their_heads() {
    // e-flat and e in one chord: the flat (left head) left of the natural (right head).
    let eng = engrave_ok(&piece(&["<ef' e' g'>1"]));
    let accs = of(&eng, "m.1:0", Role::Accidental);
    assert_eq!(glyph(accs[0].0).0, ACCIDENTAL_FLAT);
    assert_eq!(glyph(accs[1].0).0, ACCIDENTAL_NATURAL);
}

#[test]
fn a_ledger_line_stays_visible_beside_an_accidental() {
    let eng = engrave_ok(&piece(&["cs'4 c'4 bf4 a4"]));
    let ledgers: Vec<&Item> = items(&eng).into_iter().filter(|i| i.role == Role::LedgerLine).collect();
    for id in ["m.1:0", "m.1:1", "m.1:2"] {
        let head = of(&eng, id, Role::NoteHead)[0].1;
        let acc = of(&eng, id, Role::Accidental)[0].1;
        let cy = (head.y0 + head.y1) / 2.0;
        // The ledger line at or next to the head.
        let l = ledgers
            .iter()
            .map(|l| line(l))
            .filter(|l| l.0 < head.x1 && l.2 > head.x0 && (l.1 - cy).abs() <= 0.5 + 1e-3)
            .min_by(|a, b| (a.1 - cy).abs().total_cmp(&(b.1 - cy).abs()))
            .unwrap_or_else(|| panic!("{id}: no ledger line"));
        assert!(head.x0 - l.0 >= columns::LEDGER_MIN_OVERHANG - 1e-3, "{id}: ledger reaches {} left of the head", head.x0 - l.0);
        assert!(l.0 - acc.x1 >= columns::LEDGER_ACC_GAP - 1e-3, "{id}: accidental ends {} before the ledger", l.0 - acc.x1);
    }
}

/// A pitch from its diatonic number (c' = 28) and alteration suffix (`s`, `f`, or none).
fn pitch_name(d: i32, alter: &str) -> String {
    let (o, s) = (d.div_euclid(7), d.rem_euclid(7));
    let marks = if o > 3 { "'".repeat((o - 3) as usize) } else { ",".repeat((3 - o) as usize) };
    format!("{}{alter}{marks}", ["c", "d", "e", "f", "g", "a", "b"][s as usize])
}

/// Ink bands of an accidental glyph item (its box less the SMuFL cut-outs), in its system.
fn sign_bands(it: &Item) -> Vec<Rect> {
    let (code, x, y, scale) = glyph(it);
    columns::glyph_bands(font(), code, scale).into_iter().map(|b| Rect::new(x + b.x0, y + b.y0, x + b.x1, y + b.y1)).collect()
}

/// Signs of `signs` (element ids) whose ink comes nearer a head of `heads` than
/// [`columns::ACC_HEAD_GAP`] across and [`columns::ACC_HEAD_VPAD`] above or below (the heads'
/// glyph boxes).
fn signs_near_heads(eng: &Engraving, signs: &[String], heads: &[String]) -> Vec<String> {
    const EPS: f32 = 1e-3;
    let (gap, vpad) = (columns::ACC_HEAD_GAP, columns::ACC_HEAD_VPAD);
    let mut out = Vec::new();
    for sid in signs {
        for (a, _) in of(eng, sid, Role::Accidental) {
            for b in sign_bands(a) {
                for hid in heads {
                    for (_, h) in of(eng, hid, Role::NoteHead) {
                        if b.x1 > h.x0 - gap + EPS && b.x0 < h.x1 + gap - EPS && b.y1 > h.y0 - vpad + EPS && b.y0 < h.y1 + vpad - EPS {
                            out.push(format!("a sign of {sid} at {b:?} touches the head of {hid} at {h:?}"));
                        }
                    }
                }
            }
        }
    }
    out
}

fn findings(eng: &Engraving) -> Vec<String> {
    check(eng, font()).iter().map(|f| f.to_string()).collect()
}

#[test]
fn signs_keep_clear_of_displaced_heads() {
    // D minor, stem down: g'' stands left of the stem, beside a''; the c-sharp's sharp must not
    // tuck under it with its top in the head's ink. LilyPond puts it left of g''.
    let eng = engrave_ok(&piece_with("treble", "d \\minor", "4/4", &["<d'' e'' g'' bf''>4 r4 <cs'' e'' g'' a''>4 r4"]));
    let heads = of(&eng, "m.1:2", Role::NoteHead);
    let g = heads.iter().min_by(|a, b| a.1.x0.total_cmp(&b.1.x0)).unwrap();
    let accs = of(&eng, "m.1:2", Role::Accidental);
    assert_eq!(accs.len(), 1);
    // Measured on the sign's outline: where it is under g'' (its cut-out corner may be), it
    // keeps the vertical white.
    for b in sign_bands(accs[0].0) {
        assert!(b.x1 <= g.1.x0 + 1e-3 || b.y0 >= g.1.y1 + columns::ACC_HEAD_VPAD - 1e-3, "sharp {b:?} under g'' {:?}", g.1);
    }
    assert!(!ink_meets(font(), accs[0].0, g.0));
    let ids = ["m.1:0".to_string(), "m.1:2".to_string()];
    assert_eq!(signs_near_heads(&eng, &ids, &ids), Vec::<String>::new());
    assert_eq!(findings(&eng), Vec::<String>::new());

    // Generated: a second in a chord, stem up (low) and down (high), and a signed note 2 to 5
    // steps below or above the displaced head of the second.
    let mut bars = Vec::new();
    for (low, displaced_above) in [(23, true), (25, true), (27, true), (35, false), (37, false), (39, false)] {
        // Stem up (low chords): the upper note of the second is displaced; stem down: the lower.
        let displaced = if displaced_above { low + 1 } else { low };
        for k in 2..=5 {
            for side in [-1, 1] {
                let q = displaced + side * k;
                if q == low || q == low + 1 {
                    continue;
                }
                for alter in ["s", "f"] {
                    let mut notes = [low, low + 1, q];
                    notes.sort_unstable();
                    let chord: Vec<String> = notes.iter().map(|&d| pitch_name(d, if d == q { alter } else { "" })).collect();
                    bars.push(format!("<{}>4 r2.", chord.join(" ")));
                }
            }
        }
    }
    let eng = engrave_ok(&piece(&bars.iter().map(String::as_str).collect::<Vec<_>>()));
    let mut bad = Vec::new();
    for i in 1..=bars.len() {
        let id = vec![format!("m.{i}:0")];
        assert!(!of(&eng, &id[0], Role::Accidental).is_empty(), "{}", bars[i - 1]);
        bad.extend(signs_near_heads(&eng, &id, &id).into_iter().map(|b| format!("{}: {b}", bars[i - 1])));
    }
    bad.extend(findings(&eng));
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

// ---- voices -------------------------------------------------------------------------------

fn stem_x(eng: &Engraving, id: &str) -> f32 {
    line(of(eng, id, Role::Stem)[0].0).0
}

#[test]
fn unisons_share_a_head_only_with_the_same_glyph_and_dots() {
    let eng = engrave_ok(&piece(&["<< { c''4 c''2 c''4 } \\\\ { c''4 c''4 c''2 } >>", "<< { c''4. c''8 c''2 } \\\\ { c''4. c''8 c''4 c''4 } >>"]));
    // Quarter and quarter: one place.
    let (a, b) = (of(&eng, "m.1:0", Role::NoteHead)[0].1, of(&eng, "m.1:3", Role::NoteHead)[0].1);
    assert!((a.x0 - b.x0).abs() < 1e-3, "{a:?} {b:?}");
    // Half (up) and quarter (down): side by side, up-stem head left, stems in one line.
    let (h, q) = (of(&eng, "m.1:1", Role::NoteHead)[0].1, of(&eng, "m.1:4", Role::NoteHead)[0].1);
    assert!(q.x0 >= h.x1 - 1e-3, "half {h:?} quarter {q:?}");
    assert!((stem_x(&eng, "m.1:4") - stem_x(&eng, "m.1:1")).abs() <= 0.15);
    // Dotted quarters in both voices: one head, one dot.
    let (a, b) = (of(&eng, "m.2:0", Role::NoteHead)[0].1, of(&eng, "m.2:3", Role::NoteHead)[0].1);
    assert!((a.x0 - b.x0).abs() < 1e-3);
    assert_eq!(of(&eng, "m.2:0", Role::Dot).len() + of(&eng, "m.2:3", Role::Dot).len(), 1);
}

#[test]
fn voices_a_second_apart_put_their_stems_in_line() {
    let eng = engrave_ok(&piece(&["<< { d''4 d''2 e''4 } \\\\ { c''4 c''2 d''4 } >>"]));
    for (up, down) in [("m.1:0", "m.1:3"), ("m.1:1", "m.1:4"), ("m.1:2", "m.1:5")] {
        let (u, d) = (of(&eng, up, Role::NoteHead)[0].1, of(&eng, down, Role::NoteHead)[0].1);
        assert!(u.x0 < d.x0 && d.x0 >= u.x1 - 1e-3, "{up} {u:?} {down} {d:?}");
        let gap = stem_x(&eng, down) - stem_x(&eng, up);
        assert!((0.0..=0.15).contains(&gap), "{up}: stems {gap} apart");
    }
}

#[test]
fn a_dotted_unison_stands_right() {
    // The up voice is dotted: it goes right of the down voice, so its dot is its own.
    let eng = engrave_ok(&piece(&["<< { a'4. b'8 a'2 } \\\\ { a'4 a'4 a'2 } >>"]));
    let (u, d) = (of(&eng, "m.1:0", Role::NoteHead)[0].1, of(&eng, "m.1:3", Role::NoteHead)[0].1);
    assert!(u.x0 >= d.x1 - 1e-3, "up {u:?} down {d:?}");
    let dot = of(&eng, "m.1:0", Role::Dot)[0].1;
    assert!(dot.x0 > u.x1 && dot.x0 - u.x1 < 0.5);
}

#[test]
fn crossed_voices_keep_stems_off_the_other_heads() {
    let eng = engrave_ok(&piece(&["<< { c''4 b'4 c''2 } \\\\ { e''4 d''4 e''2 } >>"]));
    let f = font();
    for (up, down) in [("m.1:0", "m.1:3"), ("m.1:1", "m.1:4"), ("m.1:2", "m.1:5")] {
        let (u, d) = (of(&eng, up, Role::NoteHead)[0].1, of(&eng, down, Role::NoteHead)[0].1);
        assert!(u.x0 >= d.x1 - 1e-3, "{up}: the up stem chord stands right");
        for (stem, head) in [(up, d), (down, u)] {
            let s = item_bounds(&of(&eng, stem, Role::Stem)[0].0.shape, f);
            assert!(s.overlap(&head) < 1e-4, "{stem}: stem through the other head");
        }
    }
}

fn centre(r: Rect) -> f32 {
    (r.y0 + r.y1) / 2.0
}

/// A stem of element `id` reaches into the height of the head `h` (its glyph box).
fn stem_reaches(eng: &Engraving, id: &str, h: Rect) -> bool {
    of(eng, id, Role::Stem).iter().any(|(_, s)| s.y1.min(h.y1) - s.y0.max(h.y0) > 0.01)
}

/// Stems that cross a head of another element.
fn stems_through_heads(eng: &Engraving) -> Vec<String> {
    let f = font();
    let all = items(eng);
    let mut out = Vec::new();
    for s in all.iter().filter(|i| i.role == Role::Stem) {
        let sb = item_bounds(&s.shape, f);
        for h in all.iter().filter(|i| i.role == Role::NoteHead && i.element != s.element) {
            if sb.overlap(&item_bounds(&h.shape, f)) > 1e-4 {
                out.push(format!("stem of {} through the head of {}", id_of(eng, s), id_of(eng, h)));
            }
        }
    }
    out
}

/// Crossed voices on one staff, one pair per bar: voice 1 (up) `lo` below voice 2 (down) `hi`,
/// with these durations (`4.`, `2..`, ...) and their bars filled with rests; with the element
/// ids of the two notes.
fn crossed_bars(cases: &[(String, String, &str, &str)]) -> (Vec<String>, Vec<(String, String)>) {
    let fill = |d: &str| match d {
        "1" => "",
        "2" => " r2",
        "2." => " r4",
        "2.." => " r8",
        "4" => " r4 r2",
        "4." => " r8 r2",
        "8" => " r8 r4 r2",
        "16" => " r16 r8 r4 r2",
        _ => panic!("{d}"),
    };
    let mut bars = Vec::new();
    let mut ids = Vec::new();
    for (k, (lo, hi, d1, d2)) in cases.iter().enumerate() {
        let first = format!("{lo}{d1}{}", fill(d1));
        bars.push(format!("<< {{ {first} }} \\\\ {{ {hi}{d2}{} }} >>", fill(d2)));
        let up_events = first.split_whitespace().count();
        ids.push((format!("m.{}:0", k + 1), format!("m.{}:{up_events}", k + 1)));
    }
    (bars, ids)
}

#[test]
fn crossed_voices_that_do_not_clash_share_a_column() {
    // D major: the natural of f' must not stand under the flat of b'.
    let eng = engrave_ok(&piece_with("treble", "d \\major", "4/4", &["<< { f'1 } \\\\ { bf'1 } >>", "<< { g'1 } \\\\ { b'1 } >>"]));
    for (u, d) in [("m.1:0", "m.1:1"), ("m.2:0", "m.2:1")] {
        let (hu, hd) = (of(&eng, u, Role::NoteHead)[0].1, of(&eng, d, Role::NoteHead)[0].1);
        assert!((hu.x0 - hd.x0).abs() < 1e-3, "{u} {hu:?} {d} {hd:?}");
    }
    let left = of(&eng, "m.1:0", Role::NoteHead)[0].1.x0;
    for (id, code) in [("m.1:0", ACCIDENTAL_NATURAL), ("m.1:1", ACCIDENTAL_FLAT)] {
        let a = of(&eng, id, Role::Accidental);
        assert_eq!(a.len(), 1, "{id}");
        assert_eq!(glyph(a[0].0).0, code, "{id}");
        assert!(a[0].1.x1 <= left - columns::ACC_HEAD_GAP + 1e-3, "{id}: {:?} not left of the heads at {left}", a[0].1);
    }
    assert_eq!(findings(&eng), Vec::<String>::new());

    // Generated unbeamed crossings: a pair shares the column exactly when no head is within a
    // second of the other and no stem reaches the other note.
    let mut cases = Vec::new();
    for base in [27, 30, 33, 36, 40] {
        for gap in 1..=10 {
            for (d1, d2) in [("1", "1"), ("2", "1"), ("4", "2")] {
                cases.push((pitch_name(base, ""), pitch_name(base + gap, ""), d1, d2));
            }
        }
    }
    let mut bad = Vec::new();
    for chunk in cases.chunks(50) {
        let (bars, ids) = crossed_bars(chunk);
        let eng = engrave_ok(&piece(&bars.iter().map(String::as_str).collect::<Vec<_>>()));
        for (bar, (u, d)) in bars.iter().zip(&ids) {
            let (hu, hd) = (of(&eng, u, Role::NoteHead)[0].1, of(&eng, d, Role::NoteHead)[0].1);
            let (cu, cd) = (centre(hu), centre(hd));
            let clash = (cu - cd).abs() <= 0.5 + 1e-3 || stem_reaches(&eng, u, hd) || stem_reaches(&eng, d, hu);
            let shared = (hu.x0 - hd.x0).abs() < 1e-3;
            if shared == clash {
                bad.push(format!("{bar}: shared {shared}, clash {clash}"));
            }
            if !shared && hu.x0 < hd.x1 - 0.01 {
                bad.push(format!("{bar}: the up chord is not right of the down chord"));
            }
        }
        bad.extend(stems_through_heads(&eng));
        bad.extend(findings(&eng));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn beamed_crossings_keep_the_shift() {
    // A beamed stem gets its length from the beam: the pair stays apart, so no up stem runs
    // through c''.
    let eng = engrave_ok(&piece(&["<< { f8 e8 e8 e8 r2 } \\\\ { c''8 g'8 g'8 g'8 r2 } >>"]));
    let (u, d) = (of(&eng, "m.1:0", Role::NoteHead)[0].1, of(&eng, "m.1:5", Role::NoteHead)[0].1);
    assert!(u.x0 >= d.x1 - 0.01, "up {u:?} down {d:?}");
    let stem = item_bounds(&of(&eng, "m.1:0", Role::Stem)[0].0.shape, font());
    assert!(stem.overlap(&d) < 1e-4, "{stem:?} through {d:?}");
}

/// Faults of a crossed pair, `u` (voice 1, up) below `d` (voice 2, down): with `u` right of
/// `d`, a sign of `u` that is not left of every head of `d` (a sign between two heads of one
/// moment makes it read as two notes in a row); a sign not left of its own head; a dot on a
/// sign; a ledger line that starts left of a sign at its height and runs into it.
fn crossed_pair_faults(eng: &Engraving, u: &str, d: &str) -> Vec<String> {
    const EPS: f32 = 1e-3;
    let mut out = Vec::new();
    let down: Vec<Rect> = of(eng, d, Role::NoteHead).into_iter().map(|h| h.1).collect();
    let up: Vec<Rect> = of(eng, u, Role::NoteHead).into_iter().map(|h| h.1).collect();
    let down_right = down.iter().map(|h| h.x1).fold(f32::NEG_INFINITY, f32::max);
    let down_left = down.iter().map(|h| h.x0).fold(f32::INFINITY, f32::min);
    let apart = up.iter().map(|h| h.x0).fold(f32::INFINITY, f32::min) > down_right - 0.05;
    let ledgers: Vec<(f32, f32, f32)> =
        items(eng).into_iter().filter(|i| i.role == Role::LedgerLine).map(line).map(|(x0, y, x1, _)| (x0, x1, y)).collect();
    let dots: Vec<Rect> = [u, d].iter().flat_map(|id| of(eng, id, Role::Dot)).map(|x| x.1).collect();
    for id in [u, d] {
        let heads = of(eng, id, Role::NoteHead);
        for (a, b) in of(eng, id, Role::Accidental) {
            let y = glyph(a).2;
            match heads.iter().find(|h| (glyph(h.0).2 - y).abs() < EPS) {
                Some(h) if b.x1 <= h.1.x0 + EPS => {}
                _ => out.push(format!("{id}: sign {b:?} not left of its own head")),
            }
            if id == u && apart && b.x1 > down_left + EPS {
                out.push(format!("{id}: sign {b:?} not left of the other chord ({down_left})"));
            }
            for dot in &dots {
                if dot.overlap(&b) > 1e-4 {
                    out.push(format!("{id}: a dot {dot:?} on the sign {b:?}"));
                }
            }
            for &(x0, x1, ly) in &ledgers {
                if ly > b.y0 && ly < b.y1 && x0 < b.x0 && x1 > b.x0 - columns::LEDGER_ACC_GAP + EPS {
                    out.push(format!("{id}: a ledger line {x0}..{x1} runs into the sign {b:?}"));
                }
            }
        }
    }
    out
}

#[test]
fn crossed_voices_put_signs_before_both_chords() {
    // (clef, key, time, bar, up, down): the up chord moves right of the down chord, and its
    // sign stands left of both chords, at its own head's height, never between them.
    let cases = [
        ("bass", "f \\major", "4/4", "<< { ef2 d2 } \\\\ { bf1 } >>", "m.1:0", "m.1:2"),
        ("treble", "g \\major", "2/2", "<< { gf'2 r2 } \\\\ { d''1 } >>", "m.1:0", "m.1:2"),
        ("treble", "e \\minor", "2/4", "<< { s4 f''4 } \\\\ { <bs'' c'''>4 <bs'' c'''>4 } >>", "m.1:1", "m.1:3"),
        // Above the staff: the ledger line stops before the sign.
        ("treble", "c \\major", "4/4", "<< { af''2. r4 } \\\\ { c'''2. r4 } >>", "m.1:0", "m.1:2"),
        // The down chord dotted.
        ("treble", "c \\major", "4/4", "<< { ef'4 r2. } \\\\ { bf'2. r4 } >>", "m.1:0", "m.1:2"),
        ("treble", "c \\major", "4/4", "<< { cs''4 r2. } \\\\ { <e'' g''>2. r4 } >>", "m.1:0", "m.1:2"),
    ];
    let mut bad = Vec::new();
    for (clef, key, time, bar, u, d) in cases {
        let eng = engrave_ok(&piece_with(clef, key, time, &[bar]));
        let accs = of(&eng, u, Role::Accidental);
        assert!(!accs.is_empty(), "{bar}");
        let other = of(&eng, d, Role::NoteHead);
        let left = other.iter().map(|h| h.1.x0).fold(f32::INFINITY, f32::min);
        let own = of(&eng, u, Role::NoteHead).iter().map(|h| h.1.x0).fold(f32::INFINITY, f32::min);
        assert!(own > left, "{bar}: the up chord stands right");
        for (_, a) in &accs {
            if a.x1 > left + 1e-3 {
                bad.push(format!("{bar}: sign {a:?} not left of the other chord ({left}), own head at {own}"));
            }
        }
        bad.extend(crossed_pair_faults(&eng, u, d).into_iter().map(|x| format!("{bar}: {x}")));
        bad.extend(findings(&eng).into_iter().map(|x| format!("{bar}: {x}")));
    }

    // Generated: crossings of a second to an eleventh with random signs, and with a dotted
    // down chord.
    let mut state = 0x2545_f491_4f6c_dd1du64;
    let mut pick = |n: u64| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state % n
    };
    let alter = |k: u64| ["", "s", "f"][k as usize];
    let mut cases = Vec::new();
    for base in [27, 30, 33, 36, 40] {
        for gap in 1..=10 {
            for (d1, d2) in [("4", "4"), ("2", "1"), ("1", "1"), ("4", "2"), ("8", "4")] {
                let (a1, a2) = (alter(1 + pick(2)), alter(pick(3)));
                cases.push((pitch_name(base, a1), pitch_name(base + gap, a2), d1, d2));
            }
        }
        for gap in 1..=8 {
            for (d1, d2) in [("4", "2."), ("8", "4."), ("4", "2.."), ("2", "2.")] {
                let (a1, a2) = (alter(1 + pick(2)), alter(pick(3)));
                cases.push((pitch_name(base, a1), pitch_name(base + gap, a2), d1, d2));
            }
        }
    }
    assert_eq!(cases.len(), 410);
    for chunk in cases.chunks(41) {
        let (bars, ids) = crossed_bars(chunk);
        let eng = engrave_ok(&piece(&bars.iter().map(String::as_str).collect::<Vec<_>>()));
        for (bar, (u, d)) in bars.iter().zip(&ids) {
            bad.extend(crossed_pair_faults(&eng, u, d).into_iter().map(|x| format!("{bar}: {x}")));
        }
        bad.extend(stems_through_heads(&eng));
        bad.extend(findings(&eng));
    }
    assert!(bad.is_empty(), "{} faults:\n{}", bad.len(), bad.join("\n"));
}

/// Heads the notation prints a sign for whose sign is not drawn, and signs drawn for heads it
/// prints none for, as `id/hk` (one stream `m`, bars `m.1`, `m.2`, ...).
fn signs_lost(src: &str, eng: &Engraving) -> Vec<String> {
    let (piece, _) = front::build(src).unwrap();
    let notated = notation::notate(&piece);
    let mut want = BTreeSet::new();
    for (k, mn) in notated.measures.iter().enumerate() {
        for vn in &mn.voices {
            for (ei, en) in vn.events.iter().enumerate() {
                let notation::Item::Chord(heads) = &en.item else { continue };
                for (hi, _) in heads.iter().enumerate().filter(|(_, h)| h.accidental.is_some()) {
                    want.insert(format!("m.{}:{ei}/h{hi}", k + 1));
                }
            }
        }
    }
    let got: BTreeSet<String> = items(eng)
        .into_iter()
        .filter(|i| i.role == Role::Accidental)
        .filter_map(|i| match i.addr.target {
            Target::Event { element, part: EventPart::Head(h) } => Some(format!("{}/h{h}", eng.elements[element as usize].id)),
            _ => None,
        })
        .collect();
    let lost = want.difference(&got).map(|s| format!("the sign of {s} is not drawn"));
    lost.chain(got.difference(&want).map(|s| format!("a sign of {s} is drawn, none printed"))).collect()
}

/// Signs at one height that stand out of the order of their heads: a reader takes the k-th
/// sign before heads at one height for the k-th head, so the sign of a head left of another's
/// must stand left of that one's sign.
fn signs_out_of_head_order(eng: &Engraving) -> Vec<String> {
    let f = font();
    let key = |it: &Item| match it.addr.target {
        Target::Event { element, part: EventPart::Head(h) } => Some((element, h)),
        _ => None,
    };
    let mut out = Vec::new();
    for sys in eng.pages.iter().flat_map(|p| p.systems.iter()) {
        let heads: HashMap<(u32, u16), Rect> =
            sys.items.iter().filter(|i| i.role == Role::NoteHead).filter_map(|i| Some((key(i)?, item_bounds(&i.shape, f)))).collect();
        let signs: Vec<((u32, u16), f32, f32)> = sys
            .items
            .iter()
            .filter(|i| i.role == Role::Accidental)
            .filter_map(|i| Some((key(i)?, item_bounds(&i.shape, f).x0, glyph(i).2)))
            .collect();
        for a in &signs {
            for b in &signs {
                let (Some(ha), Some(hb)) = (heads.get(&a.0), heads.get(&b.0)) else { continue };
                if (a.2 - b.2).abs() < 1e-3 && ha.x0 + 1e-3 < hb.x0 && a.1 >= b.1 {
                    out.push(format!("the sign of head {:?} stands right of the sign of head {:?}, right of it", a.0, b.0));
                }
            }
        }
    }
    out
}

/// A note or chord of (diatonic number, alteration suffix), each pitch once.
fn chord_of(v: &mut Vec<(i32, &str)>) -> String {
    v.sort_unstable();
    v.dedup();
    let names: Vec<String> = v.iter().map(|&(d, s)| pitch_name(d, s)).collect();
    if names.len() == 1 {
        names[0].clone()
    } else {
        format!("<{}>", names.join(" "))
    }
}

#[test]
fn every_printed_sign_is_drawn_in_the_order_of_its_heads() {
    // Chords where no stack order keeps a split unison's signs in the order of their heads:
    // every sign of the column must still be drawn, or the reader gets every pitch wrong.
    let cases = [
        ("ef \\major", "<< { <ds'' df'>1 } \\\\ { <df'' bs' as'>1 } >>"),
        ("a \\major", "<< { <e' fs' ff'>1 } \\\\ { <cs' d' cs''>8 d'8 d'4 d'2 } >>"),
        ("c \\major", "<< { <ff' f'>1 } \\\\ { <c' d'>1 } >>"),
        ("c \\major", "<< { <g' gs'>4 r2. } \\\\ { e''4 r2. } >>"),
        ("c \\major", "<< { <b' bs'>2 r2 } \\\\ { <bs c'>2 r2 } >>"),
        ("c \\major", "<< { <ef'' e''>1 } \\\\ { <a' b'>1 } >>"),
    ];
    let mut bad = Vec::new();
    for (key, bar) in cases {
        let src = piece_with("treble", key, "4/4", &[bar]);
        let eng = engrave_ok(&src);
        let found = signs_lost(&src, &eng).into_iter().chain(signs_out_of_head_order(&eng)).chain(findings(&eng));
        bad.extend(found.map(|x| format!("{bar}: {x}")));
    }

    // Generated: one line struck with two alterations in two voices (in one chord too), more
    // signed notes around it, crossing or not.
    let mut state = 0x9e37_79b9_7f4a_7c15u64;
    let mut pick = |n: u64| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state % n
    };
    let alters = ["", "s", "f"];
    for key in ["c \\major", "d \\major", "bf \\major", "a \\major", "ef \\major"] {
        for _ in 0..2 {
            let mut bars = Vec::new();
            for _ in 0..50 {
                let line = 28 + pick(10) as i32;
                let a = pick(3) as usize;
                let b = (a + 1 + pick(2) as usize) % 3;
                let (mut v1, mut v2) = (vec![(line, alters[a])], vec![(line, alters[b])]);
                for _ in 0..pick(3) {
                    v1.push((26 + pick(15) as i32, alters[pick(3) as usize]));
                }
                for _ in 0..pick(3) {
                    v2.push((26 + pick(15) as i32, alters[pick(3) as usize]));
                }
                if pick(10) < 3 {
                    v1.push((line, alters[b]));
                }
                let (c1, c2) = (chord_of(&mut v1), chord_of(&mut v2));
                let (d, rest) = [("1", ""), ("2", " r2"), ("4", " r2."), ("8", " r8 r4 r2")][pick(4) as usize];
                bars.push(format!("<< {{ {c1}{d}{rest} }} \\\\ {{ {c2}{d}{rest} }} >>"));
            }
            let src = piece_with("treble", key, "4/4", &bars);
            let eng = engrave_ok(&src);
            bad.extend(signs_lost(&src, &eng).into_iter().map(|x| format!("{key}: {x}")));
            bad.extend(signs_out_of_head_order(&eng).into_iter().map(|x| format!("{key}: {x}")));
            bad.extend(check(&eng, font()).into_iter().filter(|x| x.rule == "accidental.head").map(|x| format!("{key}: {x}")));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The boxes of a note's stem, flag and heads, moved by `dx`.
fn note_boxes(eng: &Engraving, id: &str, dx: f32) -> [Vec<Rect>; 3] {
    let of_role = |role: Role| of(eng, id, role).into_iter().map(|(_, b)| b.translate(dx, 0.0)).collect::<Vec<Rect>>();
    [of_role(Role::Stem), of_role(Role::Flag), of_role(Role::NoteHead)]
}

/// How deep a flag of one note reaches into the stem, a head or the flag of the other (the
/// least of the two overlaps of the boxes; negative when apart), with the up note `u` moved by
/// `dx`.
fn flag_reach(eng: &Engraving, u: &str, d: &str, dx: f32) -> f32 {
    let (a, b) = (note_boxes(eng, u, dx), note_boxes(eng, d, 0.0));
    let depth = |p: &Rect, q: &Rect| (p.x1.min(q.x1) - p.x0.max(q.x0)).min(p.y1.min(q.y1) - p.y0.max(q.y0));
    let mut deepest = f32::NEG_INFINITY;
    for (flags, other) in [(&a[1], &b), (&b[1], &a)] {
        for fl in flags {
            for r in other.iter().flatten() {
                deepest = deepest.max(depth(fl, r));
            }
        }
    }
    deepest
}

#[test]
fn crossed_flags_keep_off_the_other_stem() {
    // C major: in one column e''8's flag would run into the up stem of c'8, so c'8 moves right
    // (as in LilyPond 2.26); quarters there share the column.
    let eng = engrave_ok(&piece(&["<< { c'8 r8 r4 c'16 r16 r8 r4 } \\\\ { e''8 r8 r4 f''16 r16 r8 r4 } >>", "<< { c'4 r4 r2 } \\\\ { e''4 r4 r2 } >>"]));
    for (u, d) in [("m.1:0", "m.1:7"), ("m.1:3", "m.1:10")] {
        let (hu, hd) = (of(&eng, u, Role::NoteHead)[0].1, of(&eng, d, Role::NoteHead)[0].1);
        assert!(hu.x0 >= hd.x1 - 0.01, "{u} {hu:?} {d} {hd:?}");
        assert!(flag_reach(&eng, u, d, 0.0) <= 0.0, "{u}: a flag meets the other note");
    }
    let (hu, hd) = (of(&eng, "m.2:0", Role::NoteHead)[0].1, of(&eng, "m.2:3", Role::NoteHead)[0].1);
    assert!((hu.x0 - hd.x0).abs() < 1e-3, "quarters {hu:?} {hd:?}");
    assert_eq!(findings(&eng), Vec::<String>::new());

    // Generated flagged crossings: a pair shares the column exactly when, standing there, no
    // head is within a second of the other, no stem reaches the other note and no flag meets
    // the other's stem, heads or flag.
    let mut cases = Vec::new();
    for base in [27, 30, 33] {
        for gap in 1..=12 {
            for (d1, d2) in [("8", "8"), ("16", "16"), ("8", "4"), ("4", "8"), ("16", "8")] {
                cases.push((pitch_name(base, ""), pitch_name(base + gap, ""), d1, d2));
            }
        }
    }
    let mut bad = Vec::new();
    for chunk in cases.chunks(45) {
        let (bars, ids) = crossed_bars(chunk);
        let eng = engrave_ok(&piece(&bars.iter().map(String::as_str).collect::<Vec<_>>()));
        for (bar, (u, d)) in bars.iter().zip(&ids) {
            let (hu, hd) = (of(&eng, u, Role::NoteHead)[0].1, of(&eng, d, Role::NoteHead)[0].1);
            let shared = (hu.x0 - hd.x0).abs() < 1e-3;
            // Where they would stand in one column.
            let reach = flag_reach(&eng, u, d, hd.x0 - hu.x0);
            if (reach - 0.01).abs() < 0.01 {
                continue;
            }
            let clash = (centre(hu) - centre(hd)).abs() <= 0.5 + 1e-3 || stem_reaches(&eng, u, hd) || stem_reaches(&eng, d, hu) || reach > 0.01;
            if shared == clash {
                bad.push(format!("{bar}: shared {shared}, clash {clash} (flag {reach:.3})"));
            }
            if !shared && (hu.x0 < hd.x1 - 0.01 || flag_reach(&eng, u, d, 0.0) > 0.01) {
                bad.push(format!("{bar}: apart, but the up note is not clear of the down note"));
            }
        }
        bad.extend(stems_through_heads(&eng));
        bad.extend(findings(&eng));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Heads of a system that come nearer the next bar line of their staff than
/// [`spacing::NOTE_BAR_MIN`].
fn heads_at_bar_lines(eng: &Engraving) -> Vec<String> {
    let f = font();
    let mut out = Vec::new();
    for sys in eng.pages.iter().flat_map(|p| p.systems.iter()) {
        let bars: Vec<(Option<u16>, f32)> =
            sys.items.iter().filter(|i| i.role == Role::BarLine).map(|i| (i.staff, item_bounds(&i.shape, f).x0)).collect();
        for h in sys.items.iter().filter(|i| i.role == Role::NoteHead) {
            let b = item_bounds(&h.shape, f);
            let next = bars.iter().filter(|(s, x)| *s == h.staff && *x > b.x0).map(|b| b.1).fold(f32::INFINITY, f32::min);
            if b.x1 + spacing::NOTE_BAR_MIN > next + 1e-3 {
                out.push(format!("the head of {} ends at {:.2}, the bar line starts at {next:.2}", id_of(eng, h), b.x1));
            }
        }
    }
    out
}

#[test]
fn a_shifted_chord_keeps_its_room_to_the_bar_line() {
    // A-flat major 2/2: the flute's crossed chord moves right for its signs and the bar's last
    // column holds only the oboe, whose head must keep clear of the bar line.
    let two = |fl: &str, ob: &str| {
        format!(
            "{HEAD}fl.1 = {{ {fl} }}\nob.1 = {{ {ob} }}\n\
             flPart = {{ \\clef treble \\key af \\major \\time 2/2 \\fl.1 | \\bar \"|.\" }}\n\
             obPart = {{ \\clef treble \\key af \\major \\time 2/2 \\ob.1 | \\bar \"|.\" }}\n\
             \\score {{ << \\new Staff \\flPart \\new Staff \\obPart >> \\layout {{}} }}\n"
        )
    };
    let mut bad = Vec::new();
    // (before the chord, its duration, after it): a whole bar of 2/2 with the oboe's last
    // note after the chord.
    let bars = [("2.", "4", ""), ("2 r8", "4.", ""), ("2.", "8", " r8")];
    for chord in ["<g' gs'>", "<f' fs'>", "<e' ef'>", "<a' as'>", "<g' a'>", "<d' fs'>"] {
        for ((lead, last, fill), ob) in bars.iter().zip(["f'8 b'4. r4. d''8", "r2 r8 r8 r8 e''8", "r2 r4. d''16 d''16"]).chain([(&bars[0], "r2 r4 r16 d''16 r8")]) {
            let fl = format!("<< {{ g''{lead} {chord}{last}{fill} }} \\\\ {{ a''{lead} a'{last}{fill} }} >>");
            let src = two(&fl, ob);
            for opts in [Options::endless(), Options::default()] {
                let eng = engrave(&src, &opts).unwrap_or_else(|e| panic!("{fl}: {e}")).0;
                bad.extend(heads_at_bar_lines(&eng).into_iter().map(|x| format!("{fl} / {ob}: {x}")));
                bad.extend(check(&eng, font()).into_iter().filter(|x| matches!(x.rule, "head.barline" | "accidental.head")).map(|x| format!("{fl} / {ob}: {x}")));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn inner_voices_move_out_from_the_outer_ones() {
    let src = std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/m1/columns-four-voices.ly")).unwrap();
    let eng = engrave_ok(&src);
    let f = font();
    // Bar 1, beat 1: voice 1 e'', voice 2 c'', voice 3 g', voice 4 e' (events 0, 2, 4, 6).
    let (v1, v2, v3, v4) = ("mel.1:0", "mel.1:2", "mel.1:4", "mel.1:6");
    assert!(stem_x(&eng, v3) - stem_x(&eng, v1) >= columns::SAME_STEM_GAP - 1e-3, "voice 3 right of voice 1");
    assert!(stem_x(&eng, v2) - stem_x(&eng, v4) >= columns::SAME_STEM_GAP - 1e-3, "voice 4 left of voice 2");
    // No stem crosses another voice's head anywhere in the piece.
    let all = items(&eng);
    for s in all.iter().filter(|i| i.role == Role::Stem) {
        let sb = item_bounds(&s.shape, f);
        for h in all.iter().filter(|i| i.role == Role::NoteHead && i.element != s.element) {
            let hb = item_bounds(&h.shape, f);
            assert!(sb.overlap(&hb) < 1e-3, "stem of {} through head of {}", id_of(&eng, s), id_of(&eng, h));
        }
    }
}

// ---- dots ---------------------------------------------------------------------------------

#[test]
fn a_crossed_voice_cannot_steal_a_chords_dots() {
    use ariolos_engrave::font::MusicFont;
    let src = include_str!("fixtures/m4/dot-beside-crossed-note.ly");
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        let (eng, _) = ariolos_engrave::engrave_with_font(src, &Options::default(), font).unwrap();
        let bounds = |id: &str, role| {
            items(&eng).into_iter().filter(|i| i.role == role && id_of(&eng, i) == id)
                .map(|i| item_bounds(&i.shape, font.font())).collect::<Vec<_>>()
        };
        let dots = bounds("lo.1:0", Role::Dot);
        let chord = bounds("lo.1:0", Role::NoteHead);
        let other = bounds("up.1:0", Role::NoteHead)[0];
        assert_eq!((chord.len(), dots.len()), (3, 3));
        assert!(dots.iter().all(|d| d.x1 < other.x0 && chord.iter().all(|h| h.x1 < d.x0)), "{font:?}");
        // Both dotted in bar two, so all four dots share one column.
        let upper = bounds("up.2:0", Role::Dot)[0];
        let lower = bounds("lo.2:0", Role::Dot);
        assert_eq!(lower.len(), 3);
        assert!(lower.iter().all(|d| (d.x0 - upper.x0).abs() < 1e-4));
    }
}

#[test]
fn dots_sit_in_spaces_and_never_meet_on_any_fixture() {
    let f = font();
    let mut bad = Vec::new();
    for path in fixtures() {
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        let Ok(eng) = engrave(&std::fs::read_to_string(&path).unwrap(), &Options::endless()) else { continue };
        let eng = eng.0;
        for sys in eng.pages.iter().flat_map(|p| p.systems.iter()) {
            let dots: Vec<&Item> = sys.items.iter().filter(|i| i.role == Role::Dot).collect();
            for d in &dots {
                let (_, _, y, _) = glyph(d);
                let top = sys.staff_tops[d.staff.unwrap_or(0) as usize];
                let spaces = y - top;
                if (spaces - spaces.floor() - 0.5).abs() > 1e-3 {
                    bad.push(format!("{name}: dot of {} on a line ({spaces})", id_of(&eng, d)));
                }
            }
            for (k, a) in dots.iter().enumerate() {
                for b in &dots[k + 1..] {
                    if a.staff == b.staff && item_bounds(&a.shape, f).overlap(&item_bounds(&b.shape, f)) > 1e-4 {
                        bad.push(format!("{name}: dots of {} and {} meet", id_of(&eng, a), id_of(&eng, b)));
                    }
                }
            }
            // A dot never meets a flag (LilyPond issue 39 family).
            for d in &dots {
                for fl in sys.items.iter().filter(|i| i.role == Role::Flag && i.staff == d.staff) {
                    if ink_meets(f, d, fl) {
                        bad.push(format!("{name}: dot of {} meets the flag of {}", id_of(&eng, d), id_of(&eng, fl)));
                    }
                }
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn dots_of_a_column_share_one_x() {
    // A chord's dots, and the dots of two dotted voices in one column.
    let eng = engrave_ok(&piece(&["<c' e' g'>2. r4", "<< { <g' b'>2. g'4 } \\\\ { <d' f'>2. e'4 } >>"]));
    let xs = |ids: &[&str]| -> Vec<f32> { ids.iter().flat_map(|id| of(&eng, id, Role::Dot)).map(|d| d.1.x0).collect() };
    for group in [vec!["m.1:0"], vec!["m.2:0", "m.2:2"]] {
        let v = xs(&group);
        assert!(v.len() >= 3, "{group:?}: {v:?}");
        assert!(v.iter().all(|x| (x - v[0]).abs() < 1e-3), "{group:?}: {v:?}");
    }
}

// ---- rests --------------------------------------------------------------------------------

#[test]
fn rests_in_voices_clear_the_other_voice_by_whole_spaces() {
    let src = std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/m1/columns-voice-rests.ly")).unwrap();
    let eng = engrave_ok(&src);
    let f = font();
    let top = staff_top(&eng, 0);
    let all = items(&eng);
    for r in all.iter().filter(|i| i.role == Role::Rest) {
        let rb = item_bounds(&r.shape, f);
        let (code, _, y, _) = glyph(r);
        // Whole spaces from the voice's default (2 sp above or below the middle line): the
        // glyph origin stays on a line.
        let lines = y - top;
        assert!((lines - lines.round()).abs() < 1e-3, "{}: rest origin off the lines ({lines})", id_of(&eng, r));
        for h in all.iter().filter(|i| matches!(i.role, Role::NoteHead | Role::Stem) && i.element != r.element) {
            let hb = item_bounds(&h.shape, f);
            if hb.x1 > rb.x0 && hb.x0 < rb.x1 {
                let gap = (hb.y0 - rb.y1).max(rb.y0 - hb.y1);
                assert!(gap >= columns::REST_CLEARANCE - 0.01 || hb.x1 <= rb.x0 + 0.05 || hb.x0 >= rb.x1 - 0.05,
                    "{} {:?} too near {:?} of {} (gap {gap})", id_of(&eng, r), code, h.role, id_of(&eng, h));
            }
        }
        // Whole and half rests outside the staff carry their ledger line.
        let outside = y < top - 0.5 || y > top + 4.5;
        if matches!(code, REST_WHOLE | REST_HALF) {
            assert!(!outside, "{}: plain rest glyph outside the staff", id_of(&eng, r));
        }
    }
    // Bar 4: the whole rest above high notes hangs from a ledger line; bar 5 below low ones.
    let r4 = of(&eng, "mel.4:0", Role::Rest)[0].0;
    let r5 = of(&eng, "mel.5:4", Role::Rest)[0].0;
    assert_eq!(glyph(r4).0, columns::REST_WHOLE_LEGER);
    assert_eq!(glyph(r5).0, columns::REST_WHOLE_LEGER);
}

#[test]
fn a_whole_bar_rest_in_a_voice_moves_off_the_notes() {
    // LilyPond 2.26 leaves this rest on the top line, through the g'' and a'' heads.
    let eng = engrave_ok(&piece(&["<< { R1 } \\\\ { f''4 g''4 a''4 g''4 } >>"]));
    let rest = of(&eng, "m.1:0", Role::Rest)[0];
    assert_eq!(glyph(rest.0).0, columns::REST_WHOLE_LEGER);
    for id in ["m.1:1", "m.1:2", "m.1:3", "m.1:4"] {
        let h = of(&eng, id, Role::NoteHead)[0].1;
        assert!(h.y0 - rest.1.y1 >= columns::REST_CLEARANCE - 0.01, "{id}: {h:?} under {:?}", rest.1);
    }
}

// ---- ledger lines and graces --------------------------------------------------------------

#[test]
fn ledger_lines_are_merged_and_apart_on_any_fixture() {
    let mut bad = Vec::new();
    for path in fixtures() {
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        let Ok(eng) = engrave(&std::fs::read_to_string(&path).unwrap(), &Options::endless()) else { continue };
        let eng = eng.0;
        for sys in eng.pages.iter().flat_map(|p| p.systems.iter()) {
            let mut ls: Vec<(f32, f32, f32)> = sys
                .items
                .iter()
                .filter(|i| i.role == Role::LedgerLine)
                .map(line)
                .map(|(x0, y, x1, _)| (y, x0, x1))
                .collect();
            ls.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
            for w in ls.windows(2) {
                let (a, b) = (w[0], w[1]);
                if (a.0 - b.0).abs() < 1e-3 && b.1 - a.2 < 0.2 {
                    bad.push(format!("{name}: ledger lines at y {:.2} only {:.2} apart", a.0, b.1 - a.2));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn acciaccatura_gets_a_slash_through_its_flag() {
    let src = piece(&["\\acciaccatura { d''8 } c''2 \\grace { e''8 } d''2"]);
    let (piece, _) = front::build(&src).unwrap();
    let notated = notation::notate(&piece);
    let f = font();
    let mc = columns::measure_columns(&piece, 0, &notated.measures[0], f);
    let graces: Vec<&columns::NoteLayout> = mc.columns.iter().filter(|c| c.grace > 0).flat_map(|c| c.notes.iter()).collect();
    assert_eq!(graces.len(), 2);
    let (acc, plain) = (graces[0], graces[1]);
    assert!(plain.slash.is_none());
    let s = acc.slash.expect("slash");
    let stem = acc.stem.unwrap();
    // It rises to the right across the stem, below the stem end.
    assert!(s.x0 < stem.x && s.x1 > stem.x && s.y1 < s.y0, "{s:?} {stem:?}");
    assert!(s.y1 > stem.tip_y.min(stem.base_y));
    assert!((acc.scale - columns::GRACE_SCALE).abs() < 1e-6);
}
