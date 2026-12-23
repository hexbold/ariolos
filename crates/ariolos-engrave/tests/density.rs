//! Horizontal density against LilyPond's: the gaps that would make songs and orchestral scores
//! looser than LilyPond's, asserted on the scene in staff spaces.
//! - Syllable rods add no air at natural width: words that rule the spacing stand exactly the
//!   word gap apart, as on LilyPond's natural lines.
//! - Every hyphen stays visible at natural width, at least as long as the hyphen gap allows.
//! - Bar line to the first note: a plain head 0.9 after the bar line whatever ledger lines stick
//!   out; an accidental 0.6 after it (LilyPond's measured distances).
//! - Header and changes to the first note: LilyPond's distances from the time or key signature.

use ariolos_engrave::dump::item_bounds;
use ariolos_engrave::font::Font;
use ariolos_engrave::layout::lyrics::{self, HYPHEN_GAP, WORD_GAP};
use ariolos_engrave::layout::spacing::{BAR_ACCIDENTAL, BAR_NOTE, CHANGE_TAIL_TIME, HEADER_TAIL, HEADER_TAIL_TIME};
use ariolos_engrave::layout::Options;
use ariolos_engrave::scene::{Engraving, Item, Rect, Role, Shape, System};
use ariolos_engrave::engrave;

const EPS: f32 = 0.02;

fn font() -> &'static Font {
    ariolos_engrave::DEFAULT_FONT.font()
}

const HEAD: &str = "\\version \"2.26.0\"\n\\language \"english\"\n\\header { title = \"T\" tagline = ##f }\n";

/// A one-staff piece from bar bodies (bars `m.1`, `m.2`, ...), with optional lyrics on it.
fn piece(bars: &[&str], key: &str, time: &str, words: Option<&str>) -> String {
    let mut s = String::from(HEAD);
    for (i, b) in bars.iter().enumerate() {
        s.push_str(&format!("m.{} = {{ {b} }}\n", i + 1));
    }
    let refs: Vec<String> = (1..=bars.len()).map(|i| format!("\\m.{i}")).collect();
    s.push_str(&format!("m = {{ \\clef treble \\key {key} \\time {time} {} | \\bar \"|.\" }}\n", refs.join(" | ")));
    match words {
        Some(w) => s.push_str(&format!(
            "verseOne = \\lyricmode {{ {w} }}\n\\score {{ << \\new Staff \\with {{ midiInstrument = \"choir aahs\" }} \
             << \\new Voice = \"mel\" \\m >> \\new Lyrics \\lyricsto \"mel\" \\verseOne >> \\layout {{}} \\midi {{}} }}\n"
        )),
        None => s.push_str("\\score { \\new Staff \\m \\layout {} \\midi {} }\n"),
    }
    s
}

fn engrave_ok(src: &str, opts: &Options) -> Engraving {
    engrave(src, opts).unwrap_or_else(|e| panic!("refused: {e}")).0
}

fn systems(eng: &Engraving) -> impl Iterator<Item = &System> {
    eng.pages.iter().flat_map(|p| p.systems.iter())
}

fn bounds(it: &Item) -> Rect {
    item_bounds(&it.shape, font())
}

/// Leftmost head box of an event (`m.2:0`) in a system.
fn head(eng: &Engraving, sys: &System, id: &str) -> Option<Rect> {
    sys.items
        .iter()
        .filter(|it| it.role == Role::NoteHead && it.element.is_some_and(|e| eng.elements[e as usize].id == id))
        .map(bounds)
        .min_by(|a, b| a.x0.total_cmp(&b.x0))
}

/// Right edges of the bar lines of a system, left to right (pieces of one bar line merged).
fn bar_ends(sys: &System) -> Vec<f32> {
    let mut v: Vec<Rect> = sys.items.iter().filter(|it| it.role == Role::BarLine).map(bounds).collect();
    v.sort_by(|a, b| a.x0.total_cmp(&b.x0));
    let mut out: Vec<(f32, f32)> = Vec::new();
    for r in v {
        match out.last_mut() {
            Some(last) if r.x0 - last.1 < 0.7 => last.1 = last.1.max(r.x1),
            _ => out.push((r.x0, r.x1)),
        }
    }
    out.into_iter().map(|b| b.1).collect()
}

/// The right edge of the nearest bar line left of `x`.
fn bar_before(sys: &System, x: f32) -> f32 {
    bar_ends(sys).into_iter().filter(|&b| b <= x + 1e-3).fold(f32::NEG_INFINITY, f32::max)
}

/// Syllables of a system with the element id of their note, left to right.
fn syllables(eng: &Engraving, sys: &System) -> Vec<(String, String, Rect)> {
    let mut out: Vec<(String, String, Rect)> = sys
        .items
        .iter()
        .filter(|it| it.role == Role::Lyric)
        .filter_map(|it| match &it.shape {
            Shape::Text { text, .. } => Some((text.clone(), eng.elements[it.element? as usize].id.clone(), bounds(it))),
            _ => None,
        })
        .collect();
    out.sort_by(|a, b| a.2.x0.total_cmp(&b.2.x0));
    out
}

#[test]
fn syllable_rods_add_no_air_at_natural_width() {
    // Long words on quarters and eighths: every gap between the words of a bar is ruled by the
    // words, so at natural width each pair stands exactly the word gap apart (LilyPond's
    // natural lines: 0.45).
    let bars = ["g'4 a'4 g'4 a'4", "g'8 a'8 g'8 a'8 g'8 a'8 g'8 a'8", "g'4 a'4 g'2"];
    let words = "Strengthened wonderful remembering everything \
                 Strengthened wonderful remembering everything beautiful thoroughly gathering \
                 afterwards Strengthened wonderful remembering";
    let eng = engrave_ok(&piece(&bars, "c \\major", "4/4", Some(words)), &Options::endless());
    let sys = systems(&eng).next().unwrap();
    let syl = syllables(&eng, sys);
    assert_eq!(syl.len(), 15);
    let mut checked = 0;
    for w in syl.windows(2) {
        let bar = |id: &str| id.split(':').next().unwrap().to_string();
        if bar(&w[0].1) != bar(&w[1].1) {
            continue;
        }
        let gap = w[1].2.x0 - w[0].2.x1;
        assert!((gap - WORD_GAP).abs() < EPS, "\"{}\" to \"{}\": {gap:.3} (word gap {WORD_GAP})", w[0].0, w[1].0);
        checked += 1;
    }
    assert_eq!(checked, 12);
}

#[test]
fn hyphens_stay_visible_at_natural_width() {
    // Tight words on eighths: the hyphen gaps are as narrow as the spacing allows, and every
    // hyphen is still drawn, at least as long as the hyphen gap less its padding.
    let bars = ["g'8 a'8 g'8 a'8 g'8 a'8 g'8 a'8", "g'8 a'8 g'8 a'8 g'2"];
    let words = "Twin -- kle won -- der fa -- ding ev -- er pret -- ty mo -- ment";
    let eng = engrave_ok(&piece(&bars, "c \\major", "4/4", Some(words)), &Options::endless());
    let sys = systems(&eng).next().unwrap();
    let syl = syllables(&eng, sys);
    let hyphens: Vec<Rect> = sys
        .items
        .iter()
        .filter(|it| it.role == Role::Lyric && matches!(it.shape, Shape::Line { .. }))
        .map(bounds)
        .collect();
    assert_eq!(hyphens.len(), 6, "every hyphen drawn");
    for pair in syl.chunks(2) {
        let gap = pair[1].2.x0 - pair[0].2.x1;
        assert!(gap >= HYPHEN_GAP - EPS, "\"{}-{}\": {gap:.3}", pair[0].0, pair[1].0);
        let h = hyphens.iter().find(|h| h.x0 > pair[0].2.x1 - EPS && h.x1 < pair[1].2.x0 + EPS);
        let h = h.unwrap_or_else(|| panic!("no hyphen in \"{}-{}\"", pair[0].0, pair[1].0));
        assert!(h.x1 - h.x0 >= HYPHEN_GAP - 2.0 * lyrics::hyphen().pad - EPS, "hyphen {:.3} long", h.x1 - h.x0);
    }
}

#[test]
fn ledger_lines_do_not_push_the_first_note_from_the_bar_line() {
    // c' (a ledger line) and g' (none) open bars 2 and 3, both stems up: the head stands
    // BAR_NOTE after the bar line either way (LilyPond 0.9), the ledger line closer.
    let bars = ["g'4 g'4 g'4 g'4", "c'4 g'4 g'4 g'4", "g'4 g'4 g'4 g'4"];
    let eng = engrave_ok(&piece(&bars, "c \\major", "4/4", None), &Options::endless());
    let sys = systems(&eng).next().unwrap();
    for id in ["m.2:0", "m.3:0"] {
        let h = head(&eng, sys, id).unwrap();
        let gap = h.x0 - bar_before(sys, h.x0);
        assert!((gap - BAR_NOTE).abs() < EPS, "{id}: head {gap:.3} after the bar line");
    }
    let h = head(&eng, sys, "m.2:0").unwrap();
    let bar = bar_before(sys, h.x0);
    let ledger = sys.items.iter().filter(|it| it.role == Role::LedgerLine).map(bounds).find(|l| l.x0 > bar).unwrap();
    assert!(ledger.x0 - bar > 0.4 && ledger.x0 < h.x0, "ledger line {:.3} after the bar line", ledger.x0 - bar);
}

#[test]
fn an_accidental_keeps_lilyponds_distance_from_the_bar_line() {
    // Stems up (no optical correction at the bar line).
    let bars = ["g'4 g'4 g'4 g'4", "fs'4 g'4 g'4 g'4", "af'4 g'4 g'4 g'4"];
    let eng = engrave_ok(&piece(&bars, "c \\major", "4/4", None), &Options::endless());
    let sys = systems(&eng).next().unwrap();
    let mut accidentals: Vec<Rect> = sys.items.iter().filter(|it| it.role == Role::Accidental).map(bounds).collect();
    accidentals.sort_by(|a, b| a.x0.total_cmp(&b.x0));
    assert_eq!(accidentals.len(), 2);
    for a in accidentals {
        let gap = a.x0 - bar_before(sys, a.x0);
        assert!((gap - BAR_ACCIDENTAL).abs() < EPS, "accidental {gap:.3} after the bar line");
    }
}

#[test]
fn headers_and_changes_keep_lilyponds_distance_to_the_first_note() {
    // Stems up, no ledger lines, no accidentals: plain heads.
    let glyph_right = |sys: &System, role: Role, before: f32| -> f32 {
        sys.items.iter().filter(|it| it.role == role).map(bounds).filter(|b| b.x1 <= before).fold(f32::NEG_INFINITY, |m, b| m.max(b.x1))
    };
    // Line start with a time signature (LilyPond 2.0) and a time change inside the line.
    let src = piece(&["g'4 g'4 g'4 g'4", "g'4 g'4 g'4", "g'4 g'4 g'4"], "c \\major", "4/4", None)
        .replace("\\m.2 |", "\\time 3/4 \\m.2 |");
    let eng = engrave_ok(&src, &Options::endless());
    let sys = systems(&eng).next().unwrap();
    let first = head(&eng, sys, "m.1:0").unwrap();
    let gap = first.x0 - glyph_right(sys, Role::TimeSignature, first.x0);
    assert!((gap - (HEADER_TAIL_TIME + BAR_NOTE)).abs() < EPS && (gap - 2.0).abs() < 0.05, "time signature to the first note {gap:.3}");
    let changed = head(&eng, sys, "m.2:0").unwrap();
    let gap = changed.x0 - glyph_right(sys, Role::TimeSignature, changed.x0);
    assert!((gap - (CHANGE_TAIL_TIME + BAR_NOTE)).abs() < EPS, "time change to the note {gap:.3}");

    // A later system starts with clef and key signature (LilyPond 2.43 to 2.50).
    let bars: Vec<String> = (0..24).map(|_| "g'4 g'4 g'4 g'4".to_string()).collect();
    let bars: Vec<&str> = bars.iter().map(|s| s.as_str()).collect();
    let eng = engrave_ok(&piece(&bars, "g \\major", "4/4", None), &Options::default());
    let all: Vec<&System> = systems(&eng).collect();
    assert!(all.len() > 1);
    for sys in &all[1..] {
        let first = sys.items.iter().filter(|it| it.role == Role::NoteHead).map(bounds).min_by(|a, b| a.x0.total_cmp(&b.x0)).unwrap();
        let gap = first.x0 - glyph_right(sys, Role::KeySignature, first.x0);
        // Justified lines move the nearly rigid lead-in by a little (0.1 per unit of force).
        assert!((gap - (HEADER_TAIL + BAR_NOTE)).abs() < 0.1, "key signature to the first note {gap:.3}");
    }
}
