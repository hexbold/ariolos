//! Small correctness cases: the portato's dot next to the head in both
//! fonts, pedal marks written on the notes of an ordinary voice, the x-order check after
//! spacers, the element of a hairpin's piece after a line break.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ariolos_engrave::checks::check;
use ariolos_engrave::dump::item_bounds;
use ariolos_engrave::font::{path_bounds, MusicFont};
use ariolos_engrave::layout::Options;
use ariolos_engrave::scene::{Engraving, PathCmd, Rect, Role, Shape, System};
use ariolos_engrave::smufl::*;
use ariolos_engrave::{engrave, engrave_with_font};

fn m4(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/m4").join(format!("{name}.ly"));
    std::fs::read_to_string(path).unwrap()
}

fn one_staff(bars: &[&str], clef: &str) -> String {
    let defs: String = bars.iter().enumerate().map(|(i, b)| format!("m.{} = {{ {b} }}\n", i + 1)).collect();
    let refs: String = (1..=bars.len()).map(|n| format!("\\m.{n} | ")).collect();
    format!(
        "\\version \"2.26.0\"\n\\language \"english\"\n\\header {{ title = \"T\" tagline = ##f }}\n{defs}\
         m = {{ \\clef {clef} \\key c \\major \\time 4/4 {refs}\\bar \"|.\" }}\n\
         \\score {{ \\new Staff \\m \\layout {{}} \\midi {{}} }}\n"
    )
}

fn systems(eng: &Engraving) -> impl Iterator<Item = &System> {
    eng.pages.iter().flat_map(|p| p.systems.iter())
}

/// Boxes of the contours of a path, one per `Move`.
fn contours(cmds: &[PathCmd]) -> Vec<Rect> {
    let mut out = Vec::new();
    let mut cur: Vec<PathCmd> = Vec::new();
    for c in cmds {
        if matches!(c, PathCmd::Move(..)) && !cur.is_empty() {
            out.extend(path_bounds(&cur));
            cur.clear();
        }
        cur.push(*c);
    }
    out.extend(path_bounds(&cur));
    out
}

#[test]
fn a_portatos_dot_stands_next_to_the_head_in_both_fonts() {
    // Above and below a note in the staff, below a low note, above a high one.
    let src = one_staff(&["c''4^_ c''4__ f'4^_ a''4__"], "treble");
    for choice in [MusicFont::Emmentaler, MusicFont::Bravura] {
        let font = choice.font();
        let (eng, _) = engrave_with_font(&src, &Options::default(), choice).expect("engraves");
        let sys = systems(&eng).next().unwrap();
        let mut sides = BTreeSet::new();
        for it in &sys.items {
            let Shape::Glyph { code, x, y, scale } = it.shape else { continue };
            if it.role != Role::Articulation || !matches!(code, ARTIC_TENUTO_STACCATO_ABOVE | ARTIC_TENUTO_STACCATO_BELOW) {
                continue;
            }
            let head = sys
                .items
                .iter()
                .find(|h| h.role == Role::NoteHead && h.element == it.element)
                .map(|h| item_bounds(&h.shape, font))
                .expect("the portato's note has a head");
            let head_y = (head.y0 + head.y1) / 2.0;
            // The line is the widest contour, the dot the rest.
            let parts: Vec<Rect> = contours(&font.outline(code)).into_iter().map(|r| Rect { x0: r.x0 * scale + x, y0: r.y0 * scale + y, x1: r.x1 * scale + x, y1: r.y1 * scale + y }).collect();
            assert!(parts.len() >= 2, "{choice:?}: portato outline in {} contours", parts.len());
            let line = parts.iter().copied().max_by(|a, b| (a.x1 - a.x0).total_cmp(&(b.x1 - b.x0))).unwrap();
            let dot: Vec<Rect> = parts.iter().copied().filter(|r| *r != line).collect();
            let dot = dot.iter().skip(1).fold(dot[0], |a, b| a.union(b));
            let (line_y, dot_y) = ((line.y0 + line.y1) / 2.0, (dot.y0 + dot.y1) / 2.0);
            let above = code == ARTIC_TENUTO_STACCATO_ABOVE;
            assert_eq!(above, line_y < head_y, "{choice:?}: portato on the wrong side of its head");
            assert!(
                (dot_y - head_y).abs() < (line_y - head_y).abs(),
                "{choice:?} {}: the dot ({dot_y:.2}) is further from the head ({head_y:.2}) than the line ({line_y:.2})",
                if above { "above" } else { "below" }
            );
            sides.insert(above);
        }
        assert_eq!(sides.len(), 2, "{choice:?}: portatos on both sides");
    }
}

/// Horizontal pedal lines (y, x0, x1) and "Ped." glyphs (x, y) of a system.
type PedalMarks = (Vec<(f32, f32, f32)>, Vec<(f32, f32)>);

/// Horizontal pedal lines of a system (y, x0, x1) and the "Ped." glyphs (x, y).
fn pedal_marks(sys: &System) -> PedalMarks {
    let mut lines = Vec::new();
    let mut peds = Vec::new();
    for it in &sys.items {
        match it.shape {
            Shape::Line { x0, y0, x1, y1, .. } if it.role == Role::Other && it.element.is_none() && (y0 - y1).abs() < 1e-4 => {
                lines.push((y0, x0.min(x1), x0.max(x1)))
            }
            Shape::Glyph { code, x, y, .. } if code == KEYBOARD_PEDAL_PED => peds.push((x, y)),
            _ => {}
        }
    }
    (lines, peds)
}

#[test]
fn pedal_marks_on_the_notes_of_a_voice_are_drawn() {
    let font = ariolos_engrave::DEFAULT_FONT.font();
    let (eng, _) = engrave(&m4("3.3-pedal-on-notes"), &Options::default()).expect("engraves");
    assert!(check(&eng, font).is_empty(), "{:?}", check(&eng, font));
    let sys: Vec<&System> = systems(&eng).collect();
    assert_eq!(sys.len(), 1);
    let s = sys[0];
    let (lines, peds) = pedal_marks(s);
    // "Ped." at the first depression and again after the release in bar 3.
    assert_eq!(peds.len(), 2, "Ped. glyphs {peds:?}");
    // One baseline, below the lower staff and below the whole note under it.
    let ys: BTreeSet<i32> = lines.iter().map(|l| (l.0 * 100.0).round() as i32).chain(peds.iter().map(|p| (p.1 * 100.0).round() as i32)).collect();
    assert_eq!(ys.len(), 1, "pedal marks on {ys:?}");
    let y = lines[0].0;
    let lowest_head = s.items.iter().filter(|it| it.role == Role::NoteHead && it.staff == Some(1)).map(|it| item_bounds(&it.shape, font).y1).fold(0.0, f32::max);
    assert!(y > s.staff_tops[1] + 4.0 && y > lowest_head, "pedal line at {y:.2}");
    // Two changes (notches up to the hook height) and a release hook: three ends of rising
    // segments above the line.
    let rises = s
        .items
        .iter()
        .filter(|it| it.role == Role::Other && it.element.is_none())
        .filter(|it| matches!(it.shape, Shape::Line { y0, y1, .. } if (y0 - y1).abs() > 0.5 && y0.min(y1) < y - 0.5))
        .count();
    assert!(rises >= 4, "{rises} sloped or upright pieces: two notches of two legs, a hook");
    // The pedal held under the last whole note runs to the final bar line.
    let end = lines.iter().map(|l| l.2).fold(0.0, f32::max);
    let bars: Vec<Rect> = s.items.iter().filter(|it| it.role == Role::BarLine).map(|it| item_bounds(&it.shape, font)).collect();
    let right = bars.iter().map(|b| b.x1).fold(0.0, f32::max);
    // The final bar line's thin and thick lines.
    let final_bar = bars.iter().filter(|b| b.x0 > right - 2.0).map(|b| b.x0).fold(f32::INFINITY, f32::min);
    assert!((end - final_bar).abs() < 0.1, "the held pedal ends at {end:.2}, the final bar line starts at {final_bar:.2}");

    // On the upper staff: below that staff.
    let src = m4("3.3-pedal-on-notes").replace("upper.1 = { e''4 d''4", "upper.1 = { e''4\\sustainOn d''4\\sustainOff");
    let (eng, _) = engrave(&src, &Options::default()).expect("engraves");
    let s = systems(&eng).next().unwrap();
    let (_, peds) = pedal_marks(s);
    assert_eq!(peds.len(), 3);
    assert!(peds.iter().any(|p| p.1 > s.staff_tops[0] + 4.0 && p.1 < s.staff_tops[1]), "a Ped. between the staves: {peds:?}");
}

#[test]
fn branches_after_spacers_keep_the_x_order_check_quiet() {
    let font = ariolos_engrave::DEFAULT_FONT.font();
    for opts in [Options::default(), Options::endless()] {
        let (eng, _) = engrave(&m4("3.6-poly-spacers"), &opts).expect("engraves");
        let found = check(&eng, font);
        assert!(found.is_empty(), "{found:?}");
    }
}

#[test]
fn every_m4_fixture_the_engraver_reads_passes_the_checks() {
    let font = ariolos_engrave::DEFAULT_FONT.font();
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/m4");
    let mut read = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|x| x != "ly") {
            continue;
        }
        let src = std::fs::read_to_string(&path).unwrap();
        // A fixture the front end refuses is skipped.
        let Ok((eng, _)) = engrave(&src, &Options::default()) else { continue };
        read += 1;
        let found = check(&eng, font);
        assert!(found.is_empty(), "{}: {found:?}", path.display());
    }
    assert!(read >= 10, "{read} m4 fixtures engraved");
}

#[test]
fn a_hairpins_piece_after_a_line_break_belongs_to_its_note() {
    // A crescendo from the first note over sixteen bars crosses every line end.
    let mut bars = vec!["c'4\\p\\< d'4 e'4 f'4".to_string()];
    bars.extend((2..=15).map(|_| "g'4 a'4 g'4 a'4".to_string()));
    bars.push("c''1\\f".to_string());
    let refs: Vec<&str> = bars.iter().map(String::as_str).collect();
    let (eng, _) = engrave(&one_staff(&refs, "treble"), &Options::default()).expect("engraves");
    let sys: Vec<&System> = systems(&eng).collect();
    assert!(sys.len() >= 2);
    for (k, s) in sys.iter().enumerate() {
        let ids: BTreeSet<&str> = s
            .items
            .iter()
            .filter(|it| it.role == Role::Hairpin)
            .map(|it| it.element.map_or("-", |e| eng.elements[e as usize].id.as_str()))
            .collect();
        assert_eq!(ids, BTreeSet::from(["m.1:0"]), "system {k}: hairpin pieces of {ids:?}");
    }
}
