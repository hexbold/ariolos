//! One section per rule.
//!
//! - Slurs and accidentals: a slur keeps the heads' white from an accidental, measured on the
//!   sign's outline; next to a slur end at a note it passes over the whole sign (its box).
//! - Percussion clef: pitched notes and the key signature sit as LilyPond 2.26 sets them on a
//!   percussion clef, as on an alto clef (`tests/fixtures/m3/percussion-clef.ly`).

use std::path::PathBuf;

use ariolos_engrave::dump::item_bounds;
use ariolos_engrave::font::{bravura, transform_path, Font};
use ariolos_engrave::layout::{self, Options};
use ariolos_engrave::scene::{Engraving, Item, PathCmd, Role, Shape};
use ariolos_engrave::{front, notation};

fn engrave_with(src: &str, font: &Font) -> Engraving {
    let (piece, _) = front::build(src).unwrap_or_else(|e| panic!("refused: {e}"));
    let notated = notation::notate(&piece);
    layout::layout(&piece, &notated, font, &Options::default())
}

fn both_fonts() -> [&'static Font; 2] {
    [ariolos_engrave::DEFAULT_FONT.font(), bravura()]
}

// ------------------------------------------------------------------------------------------
// Slurs and accidentals
// ------------------------------------------------------------------------------------------

/// A flat right after the start, a sharp before the end and a flat inside (above), a slur
/// ending at a flatted note (above), sharps and flats under a slur below, two short slurs.
const SLURS_OVER_SIGNS: &str = "\\version \"2.26.0\"\n\\language \"english\"\n\\header { title = \"T\" tagline = ##f }\n\
    m.1 = { c''8( ef''8 c''8 a'8 fs'4) r4 }\n\
    m.2 = { bf''8( c'''8 bf''8 df'''8) r2 }\n\
    m.3 = { e'8( fs'8 g'8 bf'8 a'4) r4 }\n\
    m.4 = { c''8( ef''8) d''8( cs''8) b'2 }\n\
    m = { \\clef treble \\key c \\major \\time 4/4 \\m.1 | \\m.2 | \\m.3 | \\m.4 | \\bar \"|.\" }\n\
    \\score { \\new Staff \\m \\layout {} \\midi {} }\n";

/// The two curves of a slur's crescent, each sampled.
type Crescent = [Vec<(f32, f32)>; 2];

fn crescent(cmds: &[PathCmd]) -> Crescent {
    let mut curves = Vec::new();
    let mut cur = (0.0, 0.0);
    for c in cmds {
        match *c {
            PathCmd::Move(x, y) | PathCmd::Line(x, y) => cur = (x, y),
            PathCmd::Cubic(a, b, c2, d, x, y) => {
                let p = [cur, (a, b), (c2, d), (x, y)];
                curves.push(
                    (0..=64)
                        .map(|i| {
                            let t = i as f32 / 64.0;
                            let u = 1.0 - t;
                            let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
                            (0..4).fold((0.0, 0.0), |acc, k| (acc.0 + w[k] * p[k].0, acc.1 + w[k] * p[k].1))
                        })
                        .collect::<Vec<_>>(),
                );
                cur = (x, y);
            }
            PathCmd::Close => {}
        }
    }
    assert_eq!(curves.len(), 2, "a slur is two curves");
    [curves.remove(0), curves.remove(0)]
}

fn y_at(curve: &[(f32, f32)], x: f32) -> Option<f32> {
    curve.windows(2).find_map(|w| {
        let (lo, hi) = if w[0].0 <= w[1].0 { (w[0], w[1]) } else { (w[1], w[0]) };
        (x >= lo.0 && x <= hi.0).then(|| if hi.0 - lo.0 < 1e-6 { lo.1 } else { lo.1 + (hi.1 - lo.1) * (x - lo.0) / (hi.0 - lo.0) })
    })
}

/// White between a slur and the vertical span `lo..hi` at x (negative: overlap).
fn white(slur: &Crescent, x: f32, lo: f32, hi: f32) -> Option<f32> {
    let (a, b) = (y_at(&slur[0], x)?, y_at(&slur[1], x)?);
    let (top, bottom) = (a.min(b), a.max(b));
    Some(if hi <= top { top - hi } else if lo >= bottom { lo - bottom } else { -(hi.min(bottom) - lo.max(top)) })
}

/// The ink of a glyph at x, from its outline (all contours): highest and lowest y.
fn glyph_span_at(f: &Font, shape: &Shape, x: f32) -> Option<(f32, f32)> {
    let &Shape::Glyph { code, x: gx, y: gy, scale } = shape else { return None };
    let mut polys: Vec<Vec<(f32, f32)>> = Vec::new();
    let mut cur = (0.0, 0.0);
    for c in transform_path(&f.outline(code), scale, scale, gx, gy) {
        match c {
            PathCmd::Move(px, py) => {
                polys.push(vec![(px, py)]);
                cur = (px, py);
            }
            PathCmd::Line(px, py) => {
                polys.last_mut()?.push((px, py));
                cur = (px, py);
            }
            PathCmd::Cubic(a, b, c2, d, px, py) => {
                for i in 1..=24 {
                    let t = i as f32 / 24.0;
                    let u = 1.0 - t;
                    let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
                    polys.last_mut()?.push((w[0] * cur.0 + w[1] * a + w[2] * c2 + w[3] * px, w[0] * cur.1 + w[1] * b + w[2] * d + w[3] * py));
                }
                cur = (px, py);
            }
            PathCmd::Close => {}
        }
    }
    let mut span: Option<(f32, f32)> = None;
    for poly in &polys {
        for k in 0..poly.len() {
            let (p, q) = (poly[k], poly[(k + 1) % poly.len()]);
            let (lo, hi) = if p.0 <= q.0 { (p, q) } else { (q, p) };
            if x < lo.0 || x > hi.0 {
                continue;
            }
            for y in if hi.0 - lo.0 < 1e-6 { [lo.1, hi.1] } else { [lo.1 + (hi.1 - lo.1) * (x - lo.0) / (hi.0 - lo.0); 2] } {
                span = Some(span.map_or((y, y), |(a, b)| (a.min(y), b.max(y))));
            }
        }
    }
    span
}

/// Every (slur, accidental) pair where the accidental's centre lies at least 0.7 sp inside the
/// slur's ends: the slur's curves, its ends' x, the accidental.
fn slurs_over_accidentals(eng: &Engraving, f: &Font) -> Vec<(Crescent, (f32, f32), Item)> {
    let mut out = Vec::new();
    for y in eng.pages.iter().flat_map(|p| &p.systems) {
        for it in y.items.iter().filter(|it| it.role == Role::Slur) {
            let Shape::Path { cmds } = &it.shape else { continue };
            let c = crescent(cmds);
            let (x0, x1) = (c[0][0].0, c[0][c[0].len() - 1].0);
            for o in y.items.iter().filter(|o| o.role == Role::Accidental && o.staff == it.staff) {
                let b = item_bounds(&o.shape, f);
                let cx = (b.x0 + b.x1) / 2.0;
                if cx > x0 + 0.7 && cx < x1 - 0.7 {
                    out.push((c.clone(), (x0, x1), o.clone()));
                }
            }
        }
    }
    out
}

#[test]
fn slurs_keep_the_heads_white_from_accidentals() {
    // slurs::clearance gives accidentals the heads' 0.3 sp, measured on the outline (the fit
    // samples the outline, so a little less here).
    for f in both_fonts() {
        let eng = engrave_with(SLURS_OVER_SIGNS, f);
        let pairs = slurs_over_accidentals(&eng, f);
        assert!(pairs.len() >= 5, "{}: slurs over accidentals in the source: {}", f.name(), pairs.len());
        for (slur, _, acc) in &pairs {
            let b = item_bounds(&acc.shape, f);
            for k in 0..=24 {
                let x = b.x0 + (b.x1 - b.x0) * k as f32 / 24.0;
                let Some((lo, hi)) = glyph_span_at(f, &acc.shape, x) else { continue };
                if let Some(w) = white(slur, x, lo, hi) {
                    assert!(w >= 0.25, "{}: a slur passes {w:.2} sp from an accidental at x {x:.2}", f.name());
                }
            }
        }
    }
}

#[test]
fn a_slur_end_next_to_its_accidental_passes_over_the_whole_sign() {
    // bf''8( c'''8 bf''8 df'''8): the slur ends at the flatted note. Measured on the flat's
    // outline alone, the end would stay at the head and the curve drop steeply into the notch
    // between the flat's stem and the head (a hook); it passes over the sign's box instead,
    // as LilyPond's ends do, with the heads' white.
    for f in both_fonts() {
        let eng = engrave_with(SLURS_OVER_SIGNS, f);
        let pairs = slurs_over_accidentals(&eng, f);
        // The flat of df''': the accidental nearest the end of the bar-2 slur, above the staff.
        let (slur, (_, x1), acc) = pairs
            .iter()
            .filter(|(_, (_, x1), acc)| {
                let b = item_bounds(&acc.shape, f);
                b.y1 < 0.5 && x1 - b.x1 < 2.0
            })
            .min_by(|a, b| item_bounds(&a.2.shape, f).y0.total_cmp(&item_bounds(&b.2.shape, f).y0))
            .unwrap_or_else(|| panic!("{}: no slur ending next to a flat above the staff", f.name()));
        let b = item_bounds(&acc.shape, f);
        assert!(b.x1 < *x1, "{}: the flat lies before the slur's end", f.name());
        for k in 0..=8 {
            let x = b.x0 + (b.x1 - b.x0) * k as f32 / 8.0;
            let w = white(slur, x, b.y0, b.y1).expect("the slur spans the flat");
            assert!(w >= 0.25, "{}: the slur end drops to {w:.2} sp over the flat's box at x {x:.2}", f.name());
        }
    }
}

// ------------------------------------------------------------------------------------------
// Percussion clef
// ------------------------------------------------------------------------------------------

#[test]
fn pitched_notes_on_a_percussion_clef_sit_as_lilypond_sets_them() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/m3/percussion-clef.ly");
    let src = std::fs::read_to_string(path).unwrap();
    let f = ariolos_engrave::DEFAULT_FONT.font();
    let eng = engrave_with(&src, f);
    let sys = &eng.pages[0].systems[0];
    let top = sys.staff_tops[0];
    // Staff position of a single head (steps from the middle line, up positive).
    let pos_of = |id: &str| -> i32 {
        let heads: Vec<f32> = sys
            .items
            .iter()
            .filter(|it| it.role == Role::NoteHead && it.element.is_some_and(|e| eng.elements[e as usize].id == id))
            .filter_map(|it| match it.shape {
                Shape::Glyph { y, .. } => Some(y),
                _ => None,
            })
            .collect();
        assert_eq!(heads.len(), 1, "{id}");
        ((2.0 - (heads[0] - top)) * 2.0).round() as i32
    };
    // LilyPond 2.26 (grob dump of the fixture): middle C on the middle line.
    let want = [
        ("mel.1:0", 0), // c'
        ("mel.1:1", 1), // d'
        ("mel.1:2", 2), // e'
        ("mel.1:3", -1), // b
        ("mel.2:0", -2), // a
        ("mel.2:1", -3), // g
        ("mel.2:2", 7), // c''
        ("mel.2:3", 10), // f''
        ("mel.4:0", -7), // c
        ("mel.4:1", 14), // c'''
        // Bar 5 on a treble clef, the same notes as bar 1.
        ("mel.5:0", -6),
        ("mel.5:3", -7),
        // Back on the percussion clef.
        ("mel.6:0", 3), // f'
        ("mel.6:3", 0), // c'
    ];
    for (id, pos) in want {
        assert_eq!(pos_of(id), pos, "{id}");
    }
    // The key signature as on an alto clef: G major's sharp on F4, a space above the middle line.
    let key: Vec<f32> = sys
        .items
        .iter()
        .filter(|it| it.role == Role::KeySignature && it.staff == Some(0))
        .filter_map(|it| match it.shape {
            Shape::Glyph { y, .. } => Some(((2.0 - (y - top)) * 2.0).round()),
            _ => None,
        })
        .collect();
    assert_eq!(key.first().copied(), Some(3.0), "G major's sharp: {key:?}");
    // And it checks clean, paged and endless.
    for opts in [Options::default(), Options::endless()] {
        let (piece, _) = front::build(&src).unwrap();
        let e = layout::layout(&piece, &notation::notate(&piece), f, &opts);
        let findings = ariolos_engrave::checks::check(&e, f);
        assert!(findings.is_empty(), "{}", findings[0]);
    }
}
