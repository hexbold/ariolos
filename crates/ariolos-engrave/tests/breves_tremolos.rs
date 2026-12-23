//! Constructs the strict gate accepts because they are drawn right: breves and tremolo forms,
//! measured on the scene in both fonts.
//! Fixtures: `tests/fixtures/m8/`; every one of them also passes the strict gate and engraves
//! (`crates/ariolos-lyimport/tests/coverage.rs`).

use std::collections::BTreeMap;
use std::path::PathBuf;

use ariolos_engrave::font::MusicFont;
use ariolos_engrave::layout::Options;
use ariolos_engrave::scene::{Engraving, Role, Shape};
use ariolos_engrave::smufl::*;

fn fixture(name: &str) -> String {
    std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/m8").join(format!("{name}.ly")))
        .unwrap()
}

fn engrave(name: &str, font: MusicFont) -> Engraving {
    let (eng, warnings) = ariolos_engrave::engrave_with_font(&fixture(name), &Options::default(), font)
        .unwrap_or_else(|e| panic!("{name}: refused: {e}"));
    assert!(warnings.is_empty(), "{name}: {warnings:?}");
    eng
}

/// Every item with its element id (`mel.3:2`), role and shape.
fn items(eng: &Engraving) -> Vec<(Option<&str>, Role, &Shape)> {
    eng.pages
        .iter()
        .flat_map(|p| p.systems.iter())
        .flat_map(|s| s.items.iter())
        .map(|it| (it.element.map(|e| eng.elements[e as usize].id.as_str()), it.role, &it.shape))
        .collect()
}

fn glyphs(eng: &Engraving, role: Role) -> Vec<u32> {
    items(eng)
        .into_iter()
        .filter(|(_, r, _)| *r == role)
        .filter_map(|(_, _, s)| match s {
            Shape::Glyph { code, .. } => Some(*code),
            _ => None,
        })
        .collect()
}

fn count(v: &[u32], code: u32) -> usize {
    v.iter().filter(|c| **c == code).count()
}

#[test]
fn breves_are_double_whole_notes_and_rests() {
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        let eng = engrave("breve", font);
        let heads = glyphs(&eng, Role::NoteHead);
        // c''\breve, c''\breve~, the chord <c'' e''>\breve. (two heads); the whole note tied to.
        assert_eq!(count(&heads, NOTEHEAD_DOUBLE_WHOLE), 4, "{font:?}: {heads:x?}");
        assert_eq!(count(&heads, NOTEHEAD_WHOLE), 2, "{font:?}: {heads:x?}");
        // r\breve in 6/2 and R\breve in 2/1.
        let rests = glyphs(&eng, Role::Rest);
        assert_eq!(count(&rests, REST_DOUBLE_WHOLE), 2, "{font:?}: {rests:x?}");
        // One dot for each head of the dotted chord.
        assert_eq!(count(&glyphs(&eng, Role::Dot), AUGMENTATION_DOT), 2, "{font:?}");
    }
}

/// Head glyphs, dots and strokes of each tremolo event: (element, head glyph, heads, dots per
/// head, strokes). Strokes are the stroke glyph of a one-note tremolo, or the beams of a pair.
fn tremolo_events(eng: &Engraving) -> BTreeMap<String, (u32, usize, usize, u32)> {
    let mut out: BTreeMap<String, (u32, usize, usize, u32)> = BTreeMap::new();
    for (id, role, shape) in items(eng) {
        let Some(id) = id else { continue };
        let e = out.entry(id.to_string()).or_insert((0, 0, 0, 0));
        match (role, shape) {
            (Role::NoteHead, Shape::Glyph { code, .. }) => {
                e.0 = *code;
                e.1 += 1;
            }
            (Role::Dot, _) => e.2 += 1,
            (Role::Other, Shape::Glyph { code, .. }) if (TREMOLO_1..=TREMOLO_5).contains(code) => {
                e.3 = code - TREMOLO_1 + 1;
            }
            _ => {}
        }
    }
    out
}

#[test]
fn tremolos_print_their_value_and_strokes() {
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        let eng = engrave("tremolo-forms", font);
        let ev = tremolo_events(&eng);
        // One note: the written value, a stroke per flag of the division less the note's own.
        for (id, head, heads, strokes) in [
            ("mel.1:0", NOTEHEAD_BLACK, 1, 2),
            ("mel.1:1", NOTEHEAD_BLACK, 1, 3),
            ("mel.1:2", NOTEHEAD_HALF, 1, 1),
            ("mel.2:0", NOTEHEAD_HALF, 2, 2),
            // \repeat tremolo 8 { c''16 }: one half note with sixteenth strokes.
            ("mel.2:1", NOTEHEAD_HALF, 1, 2),
        ] {
            let got = ev.get(id).unwrap_or_else(|| panic!("{font:?}: no {id} in {ev:?}"));
            assert_eq!((got.0, got.1, got.3), (head, heads, strokes), "{font:?} {id}");
        }
        // Two notes: each shows the whole tremolo's value (two half notes for a half), joined
        // by the beams of the division.
        let beams = |a: &str, b: &str| {
            let xs = |id: &str| -> Vec<f32> {
                items(&eng)
                    .into_iter()
                    .filter(|(e, r, _)| *e == Some(id) && *r == Role::NoteHead)
                    .filter_map(|(_, _, s)| match s {
                        Shape::Glyph { x, .. } => Some(*x),
                        _ => None,
                    })
                    .collect()
            };
            let (xa, xb) = (xs(a)[0], xs(b)[0]);
            items(&eng)
                .into_iter()
                .filter(|(_, r, _)| *r == Role::Beam)
                .filter(|(_, _, s)| match s {
                    Shape::Polygon { points } => {
                        let mid = points.iter().map(|p| p.0).sum::<f32>() / points.len() as f32;
                        mid > xa && mid < xb + 1.5
                    }
                    _ => false,
                })
                .count()
        };
        for (a, b, head, heads, dots, n) in [
            ("mel.3:0", "mel.3:1", NOTEHEAD_HALF, 1, 0, 2),
            ("mel.3:2", "mel.3:3", NOTEHEAD_BLACK, 1, 0, 2),
            ("mel.3:4", "mel.3:5", NOTEHEAD_BLACK, 1, 0, 3),
            ("mel.4:0", "mel.4:1", NOTEHEAD_WHOLE, 2, 0, 2),
            // \repeat tremolo 7 { c''16 e''16 }: seven eighths, two double-dotted halves.
            ("mel.5:0", "mel.5:1", NOTEHEAD_HALF, 1, 2, 2),
        ] {
            for id in [a, b] {
                let got = ev.get(id).unwrap_or_else(|| panic!("{font:?}: no {id} in {ev:?}"));
                assert_eq!((got.0, got.1, got.2), (head, heads, dots * heads), "{font:?} {id}");
            }
            assert_eq!(beams(a, b), n, "{font:?} {a}");
        }
    }
}
