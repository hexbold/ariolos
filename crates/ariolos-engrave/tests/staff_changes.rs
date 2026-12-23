//! Voices that move between the staves of a piano staff (`\change Staff`), measured on the
//! engraved scene in both music fonts: beams, slurs and glissandi reach the notes of both staves
//! at every distance of the staves, and marks stand with the hand they belong to.

use ariolos_engrave::dump::item_bounds;
use ariolos_engrave::font::MusicFont;
use ariolos_engrave::layout::{Options, PageSetup, View};
use ariolos_engrave::scene::{Engraving, Item, PathCmd, Rect, Role, Shape, System};

const FONTS: [MusicFont; 2] = [MusicFont::Emmentaler, MusicFont::Bravura];

/// A piano score of `bars` (upper hand, lower hand); `<L>` and `<U>` stand for the changes to
/// the lower and the upper staff.
fn piano(bars: &[(&str, &str)]) -> String {
    let (mut cells, mut lists) = (String::new(), [String::new(), String::new()]);
    for (h, hand) in ["upper", "lower"].into_iter().enumerate() {
        for (i, bar) in bars.iter().enumerate() {
            let music = [bar.0, bar.1][h]
                .replace("<L>", r#"\change Staff = "lower""#)
                .replace("<U>", r#"\change Staff = "upper""#);
            cells += &format!("{hand}.{} = {{ {music} }}\n", i + 1);
            lists[h] += &format!("\\{hand}.{} | ", i + 1);
        }
    }
    format!(
        r#"\version "2.26.0"
\language "english"
\header {{ tagline = ##f }}
{cells}upper = {{ \clef treble \key c \major \time 4/4 {}}}
lower = {{ \clef bass \key c \major \time 4/4 {}}}
\score {{
  \new PianoStaff \with {{ midiInstrument = "acoustic grand" }} <<
    \new Staff = "upper" \upper
    \new Staff = "lower" \lower
  >>
  \layout {{}} \midi {{}}
}}"#,
        lists[0], lists[1]
    )
}

fn engrave(bars: &[(&str, &str)], width_mm: f32, font: MusicFont) -> Engraving {
    let opts = Options { view: View::Pages(PageSetup { width_mm, ..Default::default() }), ..Default::default() };
    let (e, warnings) = ariolos_engrave::engrave_with_font(&piano(bars), &opts, font).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    e
}

fn systems(e: &Engraving) -> Vec<&System> {
    e.pages.iter().flat_map(|p| &p.systems).collect()
}

fn of(sys: &System, role: Role) -> Vec<&Item> {
    sys.items.iter().filter(|i| i.role == role).collect()
}

fn bounds(i: &Item, font: MusicFont) -> Rect {
    item_bounds(&i.shape, font.font())
}

/// The heads of a system from left to right.
fn heads(sys: &System, font: MusicFont) -> Vec<Rect> {
    let mut all: Vec<Rect> = of(sys, Role::NoteHead).into_iter().map(|i| bounds(i, font)).collect();
    all.sort_by(|a, b| a.x0.total_cmp(&b.x0));
    all
}

/// The two ends of a curve.
fn ends(i: &Item) -> ((f32, f32), (f32, f32)) {
    let Shape::Path { cmds } = &i.shape else { panic!("expected a curve") };
    let points: Vec<(f32, f32)> = cmds
        .iter()
        .filter_map(|c| match *c {
            PathCmd::Move(x, y) | PathCmd::Line(x, y) | PathCmd::Cubic(_, _, _, _, x, y) => Some((x, y)),
            PathCmd::Close => None,
        })
        .collect();
    let by = |a: &&(f32, f32), b: &&(f32, f32)| a.0.total_cmp(&b.0);
    (*points.iter().min_by(by).unwrap(), *points.iter().max_by(by).unwrap())
}

/// Dynamics with a deep chord under the upper staff push the staves apart.
const WIDE: (&str, &str) = (r"<c' a>1\ff", "<c' e' g'>1");

#[test]
fn every_stem_reaches_its_beam_at_any_distance_of_the_staves() {
    let run = ("c''8 g'8 <L> e8 c8 <U> c''2", "s1");
    for font in FONTS {
        let mut distances = Vec::new();
        for bars in [vec![run], vec![run, WIDE]] {
            let e = engrave(&bars, 210.0, font);
            let sys = systems(&e)[0];
            distances.push(sys.staff_tops[1] - sys.staff_tops[0]);
            let beams = of(sys, Role::Beam);
            assert_eq!(beams.len(), 1);
            let Shape::Polygon { points } = &beams[0].shape else { panic!("expected a beam") };
            let b = bounds(beams[0], font);
            assert!(b.y0 > sys.staff_tops[0] + 4.0 && b.y1 < sys.staff_tops[1], "between the staves: {b:?}");
            let mut stems = 0;
            for s in of(sys, Role::Stem) {
                let Shape::Line { x0, y0, y1, .. } = s.shape else { panic!("expected a line") };
                if x0 < b.x0 - 0.01 || x0 > b.x1 + 0.01 {
                    continue;
                }
                stems += 1;
                let slope = (points[1].1 - points[0].1) / (points[1].0 - points[0].0);
                let top = points[0].1 + slope * (x0 - points[0].0);
                let thick = points[3].1 - points[0].1;
                let (hi, lo) = (y0.min(y1), y0.max(y1));
                assert!(hi < top + thick + 0.02 && lo > top - 0.02, "the stem at {x0} ({hi}..{lo}) meets the beam at {top}");
            }
            assert_eq!(stems, 4);
        }
        assert!(distances[1] > distances[0] + 0.5, "{distances:?}");
    }
}

#[test]
fn a_slur_over_both_staves_ends_at_its_notes_at_any_distance() {
    for font in FONTS {
        for (bar, last) in [
            ("c''2( <L> c4 g4) <U>", 2),
            ("<L> c4( e4 <U> g'4 c''4)", 3),
            ("c''2( <L> g2) <U>", 1),
        ] {
            for more in [None, Some(WIDE)] {
                let bars: Vec<_> = std::iter::once((bar, "s1")).chain(more).collect();
                let e = engrave(&bars, 210.0, font);
                let sys = systems(&e)[0];
                let slurs = of(sys, Role::Slur);
                assert_eq!(slurs.len(), 1, "{bar}");
                let (a, b) = ends(slurs[0]);
                let h = heads(sys, font);
                // Over its head, or at the end of the stem on that side (an octave long).
                for (end, head) in [(a, h[0]), (b, h[last])] {
                    assert!(end.0 > head.x0 - 1.0 && end.0 < head.x1 + 1.0, "{bar}: {end:?} {head:?}");
                    assert!(end.1 < head.y0 + 0.5 && end.1 > head.y0 - 5.0, "{bar}: {end:?} {head:?}");
                }
            }
        }
    }
}

#[test]
fn a_grace_slur_reaches_the_main_note_on_the_other_staff() {
    for font in FONTS {
        let e = engrave(&[(r"\acciaccatura { d''8 } <L> g2 <U> c''2", "s1")], 210.0, font);
        let sys = systems(&e)[0];
        let slurs = of(sys, Role::Slur);
        assert_eq!(slurs.len(), 1);
        let (a, b) = ends(slurs[0]);
        let h = heads(sys, font);
        assert!(a.1 > h[0].y1 - 0.2 && a.1 < h[0].y1 + 1.0, "{a:?} {:?}", h[0]);
        assert!(b.1 < h[1].y0 + 0.2 && b.1 > h[1].y0 - 1.0, "{b:?} {:?}", h[1]);
        assert!(b.0 > h[1].x0 - 0.3 && b.0 < h[1].x1, "{b:?} {:?}", h[1]);
    }
}

#[test]
fn a_slur_over_both_staves_goes_on_after_a_line_break() {
    let bars = [("c''4 <L> c4( e4 g4 <U>", "c,1"), ("c''1)", "c,1")];
    for font in FONTS {
        let e = engrave(&bars, 75.0, font);
        let all = systems(&e);
        assert_eq!(all.len(), 2);
        let (first, second) = (of(all[0], Role::Slur), of(all[1], Role::Slur));
        assert_eq!((first.len(), second.len()), (1, 1));
        // The first piece stays with the lower staff, the second stands over the upper one's note.
        let (a, b) = ends(first[0]);
        assert!(a.1 > all[0].staff_tops[0] + 4.0 && b.1 > all[0].staff_tops[0] + 4.0, "{a:?} {b:?}");
        let (_, b) = ends(second[0]);
        assert!(b.1 < all[1].staff_tops[0] + 1.5, "{b:?}");
    }
}

#[test]
fn a_glissando_runs_from_staff_to_staff() {
    for font in FONTS {
        let e = engrave(&[(r"c''2\glissando <L> c2 <U>", "s1")], 210.0, font);
        let sys = systems(&e)[0];
        let lines = of(sys, Role::Glissando);
        assert_eq!(lines.len(), 1);
        let Shape::Line { x0, y0, x1, y1, .. } = lines[0].shape else { panic!("expected a line") };
        let h = heads(sys, font);
        assert!(x0 > h[0].x1 && x1 < h[1].x0 && y0 > h[0].y0 && y1 < h[1].y1 && y1 - y0 > 3.0, "{:?}", lines[0].shape);
    }
}

#[test]
fn a_tuplet_number_between_the_staves_is_clear_of_the_heads() {
    for font in FONTS {
        for bar in [
            r"\tuplet 6/4 { c''16 g'16 e'16 <L> c16 e16 g16 } <U> c''4 c''2",
            r"\tuplet 6/4 { c''16 g'16 d'16 <L> c16 e16 a16 } <U> c''4 c''2",
            r"\tuplet 3/2 { c''8 g'8 <L> e8 } <U> c''4 c''2",
        ] {
            let e = engrave(&[(bar, "s1")], 210.0, font);
            let sys = systems(&e)[0];
            let numbers = of(sys, Role::Tuplet);
            assert_eq!(numbers.len(), 1, "{bar}");
            let n = bounds(numbers[0], font);
            for h in heads(sys, font) {
                assert!(n.x1 < h.x0 || n.x0 > h.x1 || n.y1 < h.y0 || n.y0 > h.y1, "{font:?} {bar}: {n:?} on {h:?}");
            }
        }
    }
}

#[test]
fn fingerings_and_texts_stand_with_the_note_and_dynamics_with_the_hand() {
    for font in FONTS {
        let e = engrave(&[(r#"c''4 <L> c4-2^"sotto" g4\sf <U> c''4"#, "s1")], 210.0, font);
        let sys = systems(&e)[0];
        let (upper, lower) = (sys.staff_tops[0], sys.staff_tops[1]);
        let between = |b: Rect| b.y0 > upper + 4.0 && b.y1 < lower + 0.5;
        let text = bounds(of(sys, Role::Text)[0], font);
        assert!(between(text), "{text:?}");
        let dynamic = bounds(of(sys, Role::Dynamic)[0], font);
        assert!(between(dynamic), "{dynamic:?}");
        // The right hand's finger stands over its note, nearer to it than the text.
        let c = heads(sys, font)[1];
        let fingers = of(sys, Role::Articulation);
        assert_eq!(fingers.len(), 1);
        let finger = bounds(fingers[0], font);
        assert!(finger.y1 < c.y0 && finger.y0 > text.y1 - 0.2, "{finger:?} {text:?} {c:?}");

        // Under a beam between the staves the fingerings keep to the side of the heads.
        let e = engrave(&[("c''8-5 g'8-3 <L> e8-2 c8-1 <U> c''2", "s1")], 210.0, font);
        let sys = systems(&e)[0];
        let beam = bounds(of(sys, Role::Beam)[0], font);
        let mut fingers: Vec<Rect> = of(sys, Role::Articulation).into_iter().map(|i| bounds(i, font)).collect();
        fingers.sort_by(|a, b| a.x0.total_cmp(&b.x0));
        assert_eq!(fingers.iter().map(|f| f.y1 < beam.y0).collect::<Vec<_>>(), [true, true, false, false]);
    }
}

#[test]
fn close_notes_keep_their_stems_apart_under_a_beam_between_the_staves() {
    // Sixteenths from the lower to the upper staff: the stems stand on the near sides of the heads.
    for font in FONTS {
        let e = engrave(&[("<L> c16 <U> e''16 <L> c16 <U> e''16 g'4 g'4 g'4", "s1")], 210.0, font);
        for sys in systems(&e) {
            let mut stems: Vec<f32> = of(sys, Role::Stem).iter().map(|i| bounds(i, font).x0).collect();
            stems.sort_by(f32::total_cmp);
            for w in stems[..4].windows(2) {
                assert!(w[1] - w[0] > 1.9, "{font:?}: stems {} and {} meet", w[0], w[1]);
            }
        }
    }
}

#[test]
fn marks_keep_to_the_head_when_the_stem_runs_to_the_other_staff() {
    for font in FONTS {
        // The lower hand has a voice of its own, so the visitor is the upper of two voices there.
        let e = engrave(&[("<L> e8-. <U> g'8 g'4 g'4 g'4", "c,1")], 210.0, font);
        let sys = systems(&e)[0];
        let dot = of(sys, Role::Articulation)[0];
        let head = of(sys, Role::NoteHead).into_iter().find(|h| h.element == dot.element).unwrap();
        assert!(bounds(dot, font).y0 > bounds(head, font).y1, "{font:?}: the dot stands at the beam");
        // Never between the two voices: here the free side holds the other hand's note.
        let e = engrave(&[("g''4 g'4 g'4 g'4", "<U> b'8-3 <L> g8 <U> r2. <L>")], 210.0, font);
        let sys = systems(&e)[0];
        let finger = of(sys, Role::Articulation)[0];
        let head = of(sys, Role::NoteHead).into_iter().find(|h| h.element == finger.element).unwrap();
        assert!(bounds(finger, font).y0 > bounds(head, font).y0, "{font:?}: the fingering stands at the other hand's note");
    }
}

#[test]
fn the_fixtures_engrave_and_pass_the_checks() {
    for name in ["beams", "marks"] {
        let path = format!("{}/tests/fixtures/m8/staff-changes-{name}.ly", env!("CARGO_MANIFEST_DIR"));
        let src = std::fs::read_to_string(&path).unwrap();
        for font in FONTS {
            let (e, warnings) = ariolos_engrave::engrave_with_font(&src, &Options::default(), font).unwrap();
            assert!(warnings.is_empty(), "{name} {font:?}: {warnings:?}");
            let found = ariolos_engrave::checks::check(&e, font.font());
            assert!(found.is_empty(), "{name} {font:?}: {found:?}");
        }
    }
}
