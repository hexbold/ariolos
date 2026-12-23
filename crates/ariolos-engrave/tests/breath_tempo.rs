//! Breath marks, caesuras, text-only tempo marks and tempo ranges,
//! measured on the scene in both fonts. Fixtures: `tests/fixtures/m8/breathe*.ly`,
//! `caesura*.ly`, `tempo-text*.ly`, `tempo-range*.ly`; each also passes the strict gate and
//! engraves (`crates/ariolos-lyimport/tests/coverage.rs`).

use std::collections::BTreeMap;
use std::path::PathBuf;

use ariolos_engrave::dump::item_bounds;
use ariolos_engrave::font::{Font, MusicFont};
use ariolos_engrave::layout::Options;
use ariolos_engrave::scene::{Engraving, Item, Rect, Role, Shape, System, TextStyle};
use ariolos_engrave::smufl::{BREATH_MARK_COMMA, CAESURA};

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

fn systems(eng: &Engraving) -> impl Iterator<Item = &System> {
    eng.pages.iter().flat_map(|p| p.systems.iter())
}

fn breath_signs(s: &System) -> impl Iterator<Item = &Item> {
    s.items.iter().filter(|it| matches!(it.shape, Shape::Glyph { code, .. } if code == BREATH_MARK_COMMA || code == CAESURA))
}

/// How far the caesura reaches below the top staff line (`marks.rs CAESURA_BELOW`).
const CAESURA_BELOW: f32 = 0.8;

/// The comma stands on the top line of its note's staff and the caesura cuts through it, each
/// with its right edge 1.0 sp before the leftmost ink of the next column on that staff (a
/// ledger line included), or
/// 1.5 sp before the bar line where it ends its bar (also at a line's end). Two voices of one
/// staff with a sign at one moment draw one: one `Role::Articulation` per staff and moment,
/// with the mark's address.
#[test]
fn a_breath_mark_stands_on_the_top_line_before_the_next_note() {
    // (fixture, signs, the sign's mark index on its event)
    let fixtures = [
        ("breathe", 1, 0),
        ("caesura", 1, 0),
        ("breathe-barline", 2, 0),
        ("caesura-barline", 3, 0),
        ("breathe-two-voices", 3, 0),
        ("breathe-tight", 5, 0),
        ("breathe-after-rest", 4, 0),
        ("breathe-piano", 4, 0),
        ("breathe-line-end", 16, 0),
        ("breathe-tempo", 3, 0),
        ("breathe-after-scripts", 5, 1),
    ];
    for font in MusicFont::ALL {
        let f = font.font();
        for (name, count, mark) in fixtures {
            let eng = engrave(name, font);
            let mut seen = 0;
            for s in systems(&eng) {
                for b in breath_signs(s) {
                    seen += 1;
                    let at = format!("{name} {font:?} {}", eng.address(&b.addr));
                    assert_eq!(b.role, Role::Articulation, "{at}");
                    assert!(eng.address(&b.addr).ends_with(&format!("/m{mark}")), "{at}");
                    let staff = b.staff.expect("on a staff");
                    let top = s.top_of(usize::from(staff)).expect("shown");
                    let Shape::Glyph { code, y, .. } = b.shape else { unreachable!() };
                    let below = if code == CAESURA { CAESURA_BELOW } else { 0.0 };
                    assert!((y - (top + below)).abs() < 0.01, "{at}: origin {y}, top line {top}");
                    let bx = item_bounds(&b.shape, f);
                    let next = s
                        .items
                        .iter()
                        .filter(|it| it.staff == Some(staff) && matches!(it.role, Role::NoteHead | Role::Accidental | Role::Rest | Role::LedgerLine))
                        .map(|it| item_bounds(&it.shape, f).x0)
                        .filter(|&x| x > bx.x1)
                        .fold(f32::INFINITY, f32::min);
                    let bar = s.measure_x.iter().map(|m| m.1).filter(|&x| x > bx.x1).fold(f32::INFINITY, f32::min);
                    let (want, from) = if next < bar { (next - 1.0, "next note") } else { (bar - 1.5, "bar line") };
                    assert!((bx.x1 - want).abs() < 0.05, "{at}: right edge {} sp, {from} wants {want}", bx.x1);
                }
            }
            assert_eq!(seen, count, "{name} {font:?}");
        }
    }
}

/// Least white beside a breath mark for a word above the staff (`marks.rs BREATH_WORD_GAP`).
const BREATH_WORD_GAP: f32 = 1.2;

/// A text, tempo or rehearsal mark above the staff never stands beside a breath mark at its
/// height, where the comma reads as its punctuation ("Andante ,", "♩ = 80, Più mosso"): one
/// within [`BREATH_WORD_GAP`] of it sideways stands above it. And the ink before the sign, the
/// fermatas and ornaments above the note before it included, keeps 0.4 sp from it.
#[test]
fn a_breath_mark_keeps_words_above_it_and_scripts_before_it_apart() {
    for font in MusicFont::ALL {
        let f = font.font();
        let eng = engrave("breathe-tempo", font);
        let mut words = 0;
        for s in systems(&eng) {
            let signs: Vec<Rect> = breath_signs(s).map(|b| item_bounds(&b.shape, f)).collect();
            for it in s.items.iter().filter(|it| matches!(it.role, Role::Text | Role::Tempo | Role::RehearsalMark)) {
                let r = item_bounds(&it.shape, f);
                for b in signs.iter().filter(|b| r.x0 < b.x1 + BREATH_WORD_GAP && r.x1 > b.x0 - BREATH_WORD_GAP) {
                    words += 1;
                    let at = format!("breathe-tempo {font:?} {}", eng.address(&it.addr));
                    assert!(r.y1 <= b.y0 - 0.4, "{at}: ink bottom {} beside a sign with its top at {}", r.y1, b.y0);
                }
            }
        }
        // "Andante" and "Più mosso" beside the signs of bars 1 and 2, the mark's box at bar 4.
        assert!(words >= 3, "{font:?}: {words}");
        let eng = engrave("breathe-after-scripts", font);
        for s in systems(&eng) {
            let signs: Vec<&Item> = breath_signs(s).collect();
            for b in &signs {
                let bx = item_bounds(&b.shape, f);
                let at = format!("breathe-after-scripts {font:?} {}", eng.address(&b.addr));
                for it in s.items.iter().filter(|it| it.staff == b.staff && it.role == Role::Articulation) {
                    let r = item_bounds(&it.shape, f);
                    let level = r.y0 < bx.y1 && r.y1 > bx.y0;
                    if level && r.x0 < bx.x0 && !signs.iter().any(|x| std::ptr::eq(*x, it)) {
                        assert!(bx.x0 - r.x1 >= 0.4 - 0.02, "{at}: {} sp after {}", bx.x0 - r.x1, eng.address(&it.addr));
                    }
                }
            }
        }
    }
}

/// A tempo mark: the boxes of its items (whether each is a bold word) and its texts.
type TempoMark = (Vec<(Rect, bool)>, Vec<(String, TextStyle)>);

/// The tempo marks of a fixture, by address.
fn tempo_marks(eng: &Engraving, f: &Font) -> BTreeMap<String, TempoMark> {
    let mut out: BTreeMap<String, TempoMark> = BTreeMap::new();
    for s in systems(eng) {
        for it in s.items.iter().filter(|it| it.role == Role::Tempo) {
            let e = out.entry(eng.address(&it.addr)).or_default();
            let word = matches!(it.shape, Shape::Text { style: TextStyle::Bold, .. });
            e.0.push((item_bounds(&it.shape, f), word));
            if let Shape::Text { text, style, .. } = &it.shape {
                e.1.push((text.clone(), *style));
            }
        }
    }
    out
}

/// `\tempo "Andante"`: the words in bold, nothing else, where a tempo with a number prints its
/// words, at the bar's start or inside it.
#[test]
fn a_tempo_text_alone_is_its_words_in_bold() {
    let bold = |w: &str| vec![(w.to_string(), TextStyle::Bold)];
    for font in MusicFont::ALL {
        let f = font.font();
        let marks = tempo_marks(&engrave("tempo-text", font), f);
        assert_eq!(marks.into_iter().map(|(a, m)| (a, m.1)).collect::<Vec<_>>(), [("m:1/tempo".to_string(), bold("Andante"))]);
        let eng = engrave("tempo-text-mid", font);
        let marks = tempo_marks(&eng, f);
        let got: Vec<_> = marks.iter().map(|(a, m)| (a.as_str(), m.1.clone())).collect();
        assert_eq!(got, [("m:1/tempo", bold("Andante")), ("m:1/tempo.0", bold("Più mosso"))], "{font:?}");
        // The change inside the bar starts at its note, d''2 on the second half.
        let s = systems(&eng).next().unwrap();
        let d = s
            .items
            .iter()
            .filter(|it| it.role == Role::NoteHead)
            .map(|it| item_bounds(&it.shape, f).x0)
            .fold(Vec::new(), |mut v, x| {
                v.push(x);
                v
            });
        let x0 = marks["m:1/tempo.0"].0.iter().map(|b| b.0.x0).fold(f32::INFINITY, f32::min);
        assert!((x0 - d[1]).abs() < 0.01, "{font:?}: {x0} {d:?}");
        let marks = tempo_marks(&engrave("tempo-text-with-mark", font), f);
        assert_eq!(marks["m:2/tempo"].1, bold("Andante"));
        assert_eq!(marks["m:3/tempo"].1, bold("Lento"));
    }
}

/// `\tempo 4 = 60-70`: "♩ = 60 – 70", the en dash set apart by the text font's narrowest
/// space (TeX Gyre Schola has no thin space: the word space); with a word, in brackets.
#[test]
fn a_tempo_range_reads_lower_dash_higher() {
    let regular = |w: &str| (w.to_string(), TextStyle::Regular);
    for font in MusicFont::ALL {
        let f = font.font();
        let marks = tempo_marks(&engrave("tempo-range", font), f);
        assert_eq!(marks["m:1/tempo"].1, [regular("= 60 \u{2013} 70")], "{font:?}");
        let marks = tempo_marks(&engrave("tempo-range-text", font), f);
        assert_eq!(
            marks["m:1/tempo"].1,
            [("Andante".to_string(), TextStyle::Bold), regular("("), regular("= 60 \u{2013} 70)")],
            "{font:?}"
        );
        assert_eq!(marks["m:2/tempo.0"].1, [regular("= 40 \u{2013} 46")], "{font:?}");
    }
}

/// A tempo's words and another tempo mark side by side at one height keep at least 0.8 sp
/// apart (1 sp in one row); nearer, one stands above the other, so they never read as one
/// phrase ("Meno mosso a tempo"). Each word, note and bracket of a mark keeps its own place (a
/// note of the mark above may stand over the words of the one below).
#[test]
fn neighbouring_tempo_marks_never_stand_side_by_side() {
    let names = [
        "tempo-text",
        "tempo-text-mid",
        "tempo-text-wide",
        "tempo-text-with-mark",
        "tempo-text-change",
        "tempo-range",
        "tempo-range-text",
    ];
    for font in MusicFont::ALL {
        let f = font.font();
        for name in names {
            let marks: Vec<(String, Vec<(Rect, bool)>)> =
                tempo_marks(&engrave(name, font), f).into_iter().map(|(a, m)| (a, m.0)).collect();
            for (i, (a, xs)) in marks.iter().enumerate() {
                for (b, ys) in &marks[i + 1..] {
                    for (x, xw) in xs {
                        for (y, yw) in ys {
                            let level = (xw | yw) && x.y0 < y.y1 && y.y0 < x.y1;
                            let gap = (y.x0 - x.x1).max(x.x0 - y.x1);
                            assert!(!level || gap >= 0.8 - 0.01, "{name} {font:?}: {a} {x:?} and {b} {y:?}, {gap} apart");
                        }
                    }
                }
            }
        }
    }
}
