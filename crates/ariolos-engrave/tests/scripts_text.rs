//! Scripts, dynamics and texts, measured on the scene in both
//! fonts: every script name drawn as one glyph on its side, Emmentaler's from its own glyphs;
//! the dynamics set letter by letter with the font's spacing of each pair; styled text runs;
//! and the pins of what is drawn for two dynamics on one note, marks on rests and a text
//! without a side. Fixtures: `tests/fixtures/m8/scripts-*.ly`, `dynamics-letters.ly`,
//! `text-*.ly`, `two-dynamics.ly`, `marks-on-rests.ly`; each also passes the strict gate and
//! engraves (`crates/ariolos-lyimport/tests/coverage.rs`).

use std::path::PathBuf;

use ariolos_engrave::dump::item_bounds;
use ariolos_engrave::font::{emmentaler, MusicFont};
use ariolos_engrave::layout::marks::script_def;
use ariolos_engrave::layout::Options;
use ariolos_engrave::scene::{Engraving, Item, Role, Shape, System, TextStyle};
use ariolos_engrave::smufl::*;

fn fixture(name: &str) -> String {
    std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/m8").join(format!("{name}.ly")))
        .unwrap()
}

fn engrave_text(name: &str, src: &str, font: MusicFont) -> Engraving {
    let (eng, warnings) = ariolos_engrave::engrave_with_font(src, &Options::default(), font)
        .unwrap_or_else(|e| panic!("{name}: refused: {e}"));
    assert!(warnings.is_empty(), "{name}: {warnings:?}");
    eng
}

fn engrave(name: &str, font: MusicFont) -> Engraving {
    engrave_text(name, &fixture(name), font)
}

fn systems(eng: &Engraving) -> impl Iterator<Item = &System> {
    eng.pages.iter().flat_map(|p| p.systems.iter())
}

/// Every item with its system.
fn items(eng: &Engraving) -> impl Iterator<Item = (&System, &Item)> {
    systems(eng).flat_map(|s| s.items.iter().map(move |it| (s, it)))
}

/// A one-staff piece of one bar, `bar` in 4/4.
fn piece(bar: &str) -> String {
    format!(
        "\\version \"2.26.0\"\n\\language \"english\"\n\\header {{ tagline = ##f }}\n\
         mel.1 = {{ {bar} }}\n\
         mel = {{ \\clef treble \\key c \\major \\time 4/4 \\mel.1 | \\bar \"|.\" }}\n\
         \\score {{ \\new Staff \\with {{ midiInstrument = \"violin\" }} \\mel \\layout {{}} \\midi {{}} }}\n"
    )
}

/// Every script the front reads is drawn as the one glyph of its row, on the side asked for:
/// its home side (all of them above here, on a note with its stem down), and below when
/// written with `_`, clear of the staff lines. Emmentaler draws these scripts from its
/// own glyphs, not Bravura's.
#[test]
fn every_script_is_one_glyph_on_its_side() {
    for font in MusicFont::ALL {
        for &name in ariolos_engrave::script_names() {
            let d = script_def(name).unwrap();
            // The one spelling strict notation writes: `-.` for `\\staccato`, `\\fermata`.
            let (up, down) = match ariolos_score::vocab::abbreviation_for(name) {
                Some(a) => (format!("-{a}"), format!("_{a}")),
                None => (format!("\\{name}"), format!("_\\{name}")),
            };
            for (bar, below) in [(format!("c''1{up}"), false), (format!("c''1{down}"), true)] {
                let eng = engrave_text(name, &piece(&bar), font);
                let marks: Vec<(&System, &Item)> = items(&eng).filter(|(_, it)| it.role == Role::Articulation).collect();
                assert_eq!(marks.len(), 1, "{name} {font:?}: {bar}");
                let (s, it) = marks[0];
                assert_eq!(eng.address(&it.addr), "n:mel.1:0/m0", "{name}");
                let Shape::Glyph { code, .. } = it.shape else { panic!("{name}: not a glyph") };
                assert_eq!(code, if below { d.below } else { d.above }, "{name} {font:?}");
                let b = item_bounds(&it.shape, font.font());
                let head = s.items.iter().find(|h| h.role == Role::NoteHead).map(|h| item_bounds(&h.shape, font.font())).unwrap();
                let top = s.top_of(0).unwrap();
                // Beyond the head on its side; outside the staff lines unless it fits a space.
                let outside = d.fit == ariolos_engrave::layout::marks::Fit::Outside;
                if below {
                    assert!(b.y0 > head.y1 && (!outside || b.y0 > top + 4.0), "{name} {font:?}: below at {b:?}");
                } else {
                    assert!(b.y1 < head.y0 && (!outside || b.y1 < top), "{name} {font:?}: above at {b:?}");
                }
            }
        }
    }
    let e = emmentaler();
    for code in [
        ORNAMENT_TREMBLEMENT,
        ORNAMENT_HAYDN,
        ORNAMENT_TURN_SLASH,
        ORNAMENT_PRECOMP_APPOGG_TRILL,
        ORNAMENT_PRECOMP_SLIDE_TRILL_DANGLEBERT,
        ORNAMENT_PRECOMP_SLIDE_TRILL_BACH,
        ORNAMENT_PRECOMP_TRILL_SUFFIX_DANDRIEU,
        ORNAMENT_PRECOMP_TRILL_WITH_MORDENT,
        ORNAMENT_PRECOMP_MORDENT_UPPER_PREFIX,
        ORNAMENT_PRECOMP_INVERTED_MORDENT_UPPER_PREFIX,
        ORNAMENT_PRECOMP_TRILL_LOWER_SUFFIX,
        FERMATA_VERY_SHORT_ABOVE,
        FERMATA_SHORT_HENZE_BELOW,
        FERMATA_LONG_HENZE_ABOVE,
        CODA_SQUARE,
        BRASS_MUTE_OPEN,
        BRASS_MUTE_HALF_CLOSED,
    ] {
        assert!(!e.is_fallback(code), "U+{code:04X} drawn from Bravura");
    }
    assert_eq!(e.glyph_names(ORNAMENT_TREMBLEMENT), ["scripts.prallprall"]);
    assert_eq!(e.glyph_names(ORNAMENT_PRECOMP_TRILL_SUFFIX_DANDRIEU), ["scripts.prallup"]);
    assert_eq!(e.glyph_names(FERMATA_SHORT_HENZE_BELOW), ["scripts.dhenzeshortfermata"]);
    assert_eq!(e.glyph_names(CODA_SQUARE), ["scripts.varcoda"]);
    assert_eq!(e.glyph_names(BRASS_MUTE_HALF_CLOSED), ["scripts.halfopen"]);
}

/// The fixtures of the scripts: one glyph per script, with its mark's address; the fermatas on
/// whole-bar rests stand centred over the rest.
#[test]
fn script_fixtures_draw_each_script_once() {
    for font in MusicFont::ALL {
        for (name, count) in [("scripts-new", 24), ("scripts-turns", 10), ("scripts-fermatas", 11), ("scripts-varcoda", 4), ("scripts-open", 5)] {
            let eng = engrave(name, font);
            let marks: Vec<String> =
                items(&eng).filter(|(_, it)| it.role == Role::Articulation).map(|(_, it)| eng.address(&it.addr)).collect();
            assert_eq!(marks.len(), count, "{name} {font:?}");
            let unique: std::collections::BTreeSet<&String> = marks.iter().collect();
            assert_eq!(unique.len(), count, "{name} {font:?}: a script drawn twice");
        }
        let eng = engrave("scripts-fermatas", font);
        for (s, it) in items(&eng).filter(|(_, it)| it.role == Role::Articulation) {
            let a = eng.address(&it.addr);
            let Some(bar) = ["mel.3:0", "mel.4:0", "mel.5:0"].iter().find(|b| a.starts_with(&format!("n:{b}/"))) else { continue };
            let rest = s.items.iter().find(|r| r.role == Role::Rest && eng.address(&r.addr) == format!("n:{bar}")).expect("the rest");
            let (f, r) = (item_bounds(&it.shape, font.font()), item_bounds(&rest.shape, font.font()));
            assert!(((f.x0 + f.x1) / 2.0 - (r.x0 + r.x1) / 2.0).abs() < 0.01, "{a} {font:?}: {f:?} over {r:?}");
        }
    }
}

/// `\sp`, `\spp` and `\sff` are drawn letter by letter, each pair with the font's spacing:
/// Emmentaler's kerning (LilyPond's, `s` `p` set 0.348 apart), Bravura's as its `ff` glyph sets
/// two f.
#[test]
fn dynamics_without_a_glyph_take_the_fonts_spacing() {
    let letters = |font: MusicFont| -> Vec<Vec<(u32, f32)>> {
        let eng = engrave("dynamics-letters", font);
        let mut by_mark: Vec<(String, Vec<(u32, f32)>)> = Vec::new();
        for (_, it) in items(&eng).filter(|(_, it)| it.role == Role::Dynamic) {
            let Shape::Glyph { code, x, .. } = it.shape else { continue };
            let a = eng.address(&it.addr);
            match by_mark.iter_mut().find(|m| m.0 == a) {
                Some(m) => m.1.push((code, x)),
                None => by_mark.push((a, vec![(code, x)])),
            }
        }
        by_mark.sort_by(|a, b| a.0.cmp(&b.0));
        by_mark
            .into_iter()
            .map(|mut m| {
                m.1.sort_by(|a, b| a.1.total_cmp(&b.1));
                m.1
            })
            .collect()
    };
    let (s, p, f) = (DYNAMIC_SFORZANDO, DYNAMIC_PIANO, DYNAMIC_FORTE);
    for font in MusicFont::ALL {
        let ft = font.font();
        let marks = letters(font);
        let codes: Vec<Vec<u32>> = marks.iter().map(|m| m.iter().map(|l| l.0).collect()).collect();
        assert_eq!(codes, [vec![s, p], vec![s, p, p], vec![s, f, f], vec![s, f, f], vec![p]], "{font:?}");
        let step = |m: &[(u32, f32)], i: usize| m[i + 1].1 - m[i].1;
        let pp = ft.advance(DYNAMIC_PP) - 2.0 * ft.advance(p);
        let ff = ft.advance(DYNAMIC_FF) - 2.0 * ft.advance(f);
        // A pair the font sets in a glyph of its own is set as there.
        assert!((step(&marks[1], 1) - (ft.advance(p) + pp)).abs() < 0.01, "{font:?} pp");
        assert!((step(&marks[2], 1) - (ft.advance(f) + ff)).abs() < 0.01, "{font:?} ff");
        let sp = step(&marks[0], 0) - ft.advance(s);
        match font {
            MusicFont::Emmentaler => assert!((sp - 0.348).abs() < 0.01, "{sp}"),
            MusicFont::Bravura => assert!(sp.abs() < 0.01, "{sp}"),
        }
    }
}

/// Runs of one text: one scene text per run, in the style written, on one baseline from left
/// to right a word space apart, all with the one address of their mark.
#[test]
fn styled_runs_are_drawn_in_their_styles() {
    use TextStyle::{Bold, BoldItalic, Italic, Regular};
    let cases: &[(&str, &[(&str, TextStyle)])] = &[
        ("n:mel.1:0/m0", &[("Solo", Bold), ("dolce", Italic)]),
        ("n:mel.2:0/m1", &[("dolce", Italic), ("e", Regular), ("legato", Bold)]),
        ("n:mel.3:0/m0", &[("Tutti", Bold), ("div.", BoldItalic), ("a 2", Regular)]),
    ];
    for font in MusicFont::ALL {
        let eng = engrave("text-runs-mixed", font);
        for (addr, want) in cases {
            let mut texts: Vec<(&str, TextStyle, f32, f32, f32)> = items(&eng)
                .filter(|(_, it)| it.role == Role::Text && eng.address(&it.addr) == *addr)
                .map(|(_, it)| match &it.shape {
                    Shape::Text { text, style, x, y, .. } => {
                        let b = item_bounds(&it.shape, font.font());
                        (text.as_str(), *style, *x, *y, b.x1)
                    }
                    _ => panic!("{addr}: not a text"),
                })
                .collect();
            texts.sort_by(|a, b| a.2.total_cmp(&b.2));
            let got: Vec<(&str, TextStyle)> = texts.iter().map(|t| (t.0, t.1)).collect();
            assert_eq!(got, want.to_vec(), "{addr} {font:?}");
            for w in texts.windows(2) {
                assert_eq!(w[0].3, w[1].3, "{addr}: one baseline");
                let space = ariolos_engrave::text::measure(" ", 2.2, w[0].1);
                let end = w[0].2 + ariolos_engrave::text::measure(w[0].0, 2.2, w[0].1);
                assert!((w[1].2 - end - space).abs() < 0.01, "{addr} {font:?}: {w:?}");
            }
        }
        // The text that begins in italics stands in the dynamics' row, after its note's `\p`.
        let p = items(&eng).find(|(_, it)| it.role == Role::Dynamic).map(|(_, it)| item_bounds(&it.shape, font.font())).unwrap();
        let dolce = items(&eng)
            .find(|(_, it)| matches!(&it.shape, Shape::Text { text, .. } if text == "dolce") && eng.address(&it.addr) == "n:mel.2:0/m1")
            .map(|(_, it)| item_bounds(&it.shape, font.font()))
            .unwrap();
        assert!(dolce.x0 > p.x1 && dolce.y0 < p.y1 && dolce.y1 > p.y0, "{font:?}: {p:?} {dolce:?}");
    }
}

/// The styles of the other fixtures: bold, bold italic (`\bold \italic` and `\italic \bold`
/// alike), groups and `\line`, and a style that takes the next item only.
#[test]
fn styles_take_their_item() {
    use TextStyle::{Bold, BoldItalic, Italic, Regular};
    let cases: &[(&str, &[(&str, TextStyle)])] = &[
        ("text-bold", &[("Solo", Bold), ("Tutti", Bold), ("con sord.", Bold), ("Coda", Bold)]),
        ("text-bold-italic", &[("Lento", BoldItalic), ("Presto", BoldItalic), ("molto rit.", BoldItalic)]),
        ("text-italic-group", &[("molto espressivo", Italic), ("sempre più piano", Italic)]),
        ("text-italic-first", &[("a", Italic), ("b", Regular), ("poco", Italic), ("a poco", Regular)]),
        ("text-line", &[("Allegro", Bold), ("con brio", Italic), ("sempre legato", Italic)]),
        ("markup-bold", &[("marc.", Bold)]),
    ];
    for font in MusicFont::ALL {
        for (name, want) in cases {
            let eng = engrave(name, font);
            let mut texts: Vec<(String, f32, &str, TextStyle)> = items(&eng)
                .filter(|(_, it)| it.role == Role::Text)
                .filter_map(|(_, it)| match &it.shape {
                    Shape::Text { text, style, x, .. } => Some((eng.address(&it.addr), *x, text.as_str(), *style)),
                    _ => None,
                })
                .collect();
            texts.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
            let got: Vec<(&str, TextStyle)> = texts.iter().map(|t| (t.2, t.3)).collect();
            assert_eq!(got, want.to_vec(), "{name} {font:?}");
        }
    }
}

/// Pins of what is drawn: two dynamics on one note, both, in the order
/// written, side by side on one baseline; marks on rests and whole-bar rests in their roles; a
/// text without a side above the staff.
#[test]
fn dynamics_marks_on_rests_and_texts_without_a_side() {
    for font in MusicFont::ALL {
        let f = font.font();
        let eng = engrave("two-dynamics", font);
        for (note, want) in [("n:mel.1:0", [DYNAMIC_FORTE, DYNAMIC_PIANO]), ("n:mel.2:0", [DYNAMIC_SFORZANDO_1, DYNAMIC_PIANO]), ("n:mel.2:1", [DYNAMIC_PIANO, DYNAMIC_FORTE])] {
            let mut found: Vec<(String, u32, f32, f32, f32)> = items(&eng)
                .filter(|(_, it)| it.role == Role::Dynamic && eng.address(&it.addr).starts_with(&format!("{note}/")))
                .map(|(_, it)| {
                    let Shape::Glyph { code, y, .. } = it.shape else { panic!("{note}") };
                    let b = item_bounds(&it.shape, f);
                    (eng.address(&it.addr), code, y, b.x0, b.x1)
                })
                .collect();
            found.sort_by(|a, b| a.3.total_cmp(&b.3));
            let codes: Vec<u32> = found.iter().map(|d| d.1).collect();
            assert_eq!(codes, want, "{note} {font:?}");
            assert_eq!((found[0].0.as_str(), found[1].0.as_str()), (format!("{note}/m0").as_str(), format!("{note}/m1").as_str()));
            assert_eq!(found[0].2, found[1].2, "{note}: one baseline");
            assert!(found[1].3 > found[0].4, "{note} {font:?}: side by side");
        }

        let eng = engrave("marks-on-rests", font);
        let role_of = |a: &str| -> Vec<Role> {
            let mut r: Vec<Role> = items(&eng).filter(|(_, it)| eng.address(&it.addr) == a).map(|(_, it)| it.role).collect();
            r.dedup();
            r
        };
        assert_eq!(role_of("n:mel.1:0/m0"), [Role::Articulation], "R1 fermata");
        assert_eq!(role_of("n:mel.2:0/m0"), [Role::Articulation], "r4 fermata");
        assert_eq!(role_of("n:mel.2:1/m0"), [Role::Text], "r4 tacet");
        assert_eq!(role_of("n:mel.2:2/m0"), [Role::Dynamic], "r4 p");
        assert_eq!(role_of("n:mel.3:0/m0"), [Role::Text], "R1 solo");

        let eng = engrave("text-neutral", font);
        let mut texts = 0;
        for (s, it) in items(&eng).filter(|(_, it)| it.role == Role::Text) {
            texts += 1;
            let b = item_bounds(&it.shape, f);
            assert!(b.y1 < s.top_of(0).unwrap(), "{} {font:?}: below the top line", eng.address(&it.addr));
        }
        assert_eq!(texts, 3, "{font:?}");
    }
}

/// Ornaments of neighbouring notes stand in one row, 0.5 sp apart at least, and 0.3 sp clear of
/// the bar lines, in both fonts (Bravura's precomposed ornaments are 3 to 4 sp wide, wider than
/// a quarter's room): `marks::script_rods` gives them the room, so none climbs a row.
#[test]
fn ornaments_of_neighbouring_notes_stand_in_one_row() {
    for font in MusicFont::ALL {
        let f = font.font();
        let eng = engrave("scripts-new", font);
        for s in systems(&eng) {
            let top = s.top_of(0).unwrap();
            for above in [true, false] {
                let mut boxes: Vec<_> = s
                    .items
                    .iter()
                    .filter(|it| it.role == Role::Articulation)
                    .map(|it| item_bounds(&it.shape, f))
                    .filter(|b| (b.y1 < top) == above)
                    .collect();
                boxes.sort_by(|a, b| a.x0.total_cmp(&b.x0));
                let near = |b: &ariolos_engrave::scene::Rect| if above { b.y1 } else { b.y0 };
                for w in boxes.windows(2) {
                    assert!((near(&w[0]) - near(&w[1])).abs() < 0.01, "{font:?}: two rows {w:?}");
                    assert!(w[1].x0 - w[0].x1 > 0.5 - 0.01, "{font:?}: {w:?}");
                }
                // Clear of the closing bar line, and of the one before where the line does not
                // start with the measure.
                for b in &boxes {
                    let cx = (b.x0 + b.x1) / 2.0;
                    let (k, &(start, end)) = s.measure_x.iter().enumerate().find(|(_, m)| m.0 <= cx && cx < m.1).expect("in a measure");
                    assert!(b.x1 <= end - 0.3 + 0.01, "{font:?}: {b:?} before the bar line at {end}");
                    assert!(k == 0 || b.x0 >= start + 0.3 - 0.01, "{font:?}: {b:?} after the bar line at {start}");
                }
            }
        }
    }
}

/// Texts of neighbouring notes stand in one row with the room between them, not a row apart:
/// "pizz.", "arco" and "plain" on three quarters, "Solo" and "Tutti" on two halves.
#[test]
fn texts_of_neighbouring_notes_stand_in_one_row() {
    for font in MusicFont::ALL {
        let f = font.font();
        for (name, words) in [("markup-plain", ["pizz.", "arco", "plain"].as_slice()), ("text-bold", ["Solo", "Tutti"].as_slice())] {
            let eng = engrave(name, font);
            let found: Vec<(f32, ariolos_engrave::scene::Rect)> = words
                .iter()
                .map(|w| {
                    let (_, it) = items(&eng)
                        .find(|(_, it)| matches!(&it.shape, Shape::Text { text, .. } if text == w))
                        .unwrap_or_else(|| panic!("{name}: {w}"));
                    let Shape::Text { y, .. } = it.shape else { unreachable!() };
                    (y, item_bounds(&it.shape, f))
                })
                .collect();
            for w in found.windows(2) {
                assert_eq!(w[0].0, w[1].0, "{name} {font:?}: two rows");
                assert!(w[1].1.x0 - w[0].1.x1 > 1.0 - 0.05, "{name} {font:?}: {w:?}");
            }
        }
    }
}
