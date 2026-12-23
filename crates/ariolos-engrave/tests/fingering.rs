//! Fingerings and finger changes (`layout/marks.rs`) on the two fixtures `m4/3.3-finger-changes`
//! and `m4/3.3-fingering-piano` and on short generated sources, in both music fonts: a change is
//! digit, dash, digit on one baseline with one address and its gaps by ink, on the head column;
//! forced sides hold; a chord's fingerings read top-down from the highest note; other scripts
//! keep their order around a change; marks never overlap, neighbours of a change keep the room of
//! a dash or step outward, and no change meets a bar line between staves; a grace note's change
//! scales with it; the change and the tie after it have source positions and one click target.

use std::collections::BTreeMap;
use std::path::PathBuf;

use ariolos_engrave::app::{self, Engraved};
use ariolos_engrave::checks::check;
use ariolos_engrave::dump::item_bounds;
use ariolos_engrave::font::MusicFont;
use ariolos_engrave::ir::{EventKind, Mark, Piece, Side};
use ariolos_engrave::layout::fit::Fit;
use ariolos_engrave::layout::paper::Paper;
use ariolos_engrave::layout::visibility::HideEmpty;
use ariolos_engrave::layout::{self, Options, View};
use ariolos_engrave::scene::{Engraving, Item, Rect, Role, Shape};
use ariolos_engrave::smufl::{ARTIC_STACCATO_ABOVE, FERMATA_ABOVE};
use ariolos_engrave::source::Lines;
use ariolos_engrave::{engrave_with_font, front, notation};

const DASH: u32 = 0xED22;
const CHANGES: &str = "3.3-finger-changes";
const PIANO: &str = "3.3-fingering-piano";

fn source(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/m4").join(format!("{name}.ly"));
    std::fs::read_to_string(path).unwrap()
}

/// One staff of one 4/4 bar.
fn one_bar(bar: &str) -> String {
    format!(
        "\\version \"2.26.0\"\n\\language \"english\"\n\\header {{ tagline = ##f }}\nm.1 = {{ {bar} }}\nm = {{ \\clef treble \\key c \\major \\time 4/4 \\m.1 | \\bar \"|.\" }}\n\\score {{ \\new Staff \\m \\layout {{}} }}\n"
    )
}

/// A piano of two bars, the first written here: two voices on the upper staff, one on the lower.
fn piano_bars(upper: &str, voice_two: &str, lower: &str) -> String {
    format!(
        "\\version \"2.26.0\"\n\\language \"english\"\n\\header {{ tagline = ##f }}\n\
         sop.1 = {{ {upper} }}\nalt.1 = {{ {voice_two} }}\nlh.1 = {{ {lower} }}\n\
         sop.2 = {{ c''2 d''2 }}\nalt.2 = {{ e'2 f'2 }}\nlh.2 = {{ c2 d2 }}\n\
         sop = {{ \\voiceOne \\clef treble \\key c \\major \\time 4/4 \\sop.1 | \\sop.2 | \\bar \"|.\" }}\n\
         alt = {{ \\voiceTwo \\clef treble \\key c \\major \\time 4/4 \\alt.1 | \\alt.2 | \\bar \"|.\" }}\n\
         lh = {{ \\clef bass \\key c \\major \\time 4/4 \\lh.1 | \\lh.2 | \\bar \"|.\" }}\n\
         \\score {{ \\new PianoStaff << \\new Staff << \\new Voice \\sop \\new Voice \\alt >> \\new Staff \\lh >> \\layout {{}} }}\n"
    )
}

fn engraved(src: &str, font: MusicFont) -> Engraving {
    engrave_with_font(src, &Options::default(), font).unwrap_or_else(|e| panic!("refused: {e}")).0
}

fn piece(src: &str) -> Piece {
    front::build(src).unwrap_or_else(|e| panic!("refused: {e}")).0
}

/// The finger a glyph stands for.
fn digit(code: u32) -> Option<u8> {
    match code {
        0xED10..=0xED15 => Some((code - 0xED10) as u8),
        0xED24..=0xED27 => Some((code - 0xED24) as u8 + 6),
        _ => None,
    }
}

struct Glyph {
    code: u32,
    y: f32,
    scale: f32,
    ink: Rect,
}

/// A fingering as drawn: the glyphs of one address, left to right.
struct Drawn {
    addr: String,
    element: String,
    glyphs: Vec<Glyph>,
    ink: Rect,
}

impl Drawn {
    /// "4-5", "3".
    fn text(&self) -> String {
        let digits: Vec<String> = self.glyphs.iter().filter_map(|g| digit(g.code)).map(|d| d.to_string()).collect();
        digits.join("-")
    }

    fn fingers(&self) -> Vec<u8> {
        self.glyphs.iter().filter_map(|g| digit(g.code)).collect()
    }

    fn cx(&self) -> f32 {
        (self.ink.x0 + self.ink.x1) / 2.0
    }
}

fn items(eng: &Engraving) -> impl Iterator<Item = &Item> {
    eng.pages.iter().flat_map(|p| p.systems.iter().flat_map(|s| s.items.iter()))
}

fn id(eng: &Engraving, it: &Item) -> String {
    it.element.map_or(String::new(), |e| eng.elements[e as usize].id.clone())
}

/// Every fingering of a one-page engraving, by address.
fn fingerings(eng: &Engraving, font: MusicFont) -> Vec<Drawn> {
    assert_eq!(eng.pages.len(), 1);
    assert_eq!(eng.pages[0].systems.len(), 1);
    drawn_in(eng, items(eng), font)
}

/// The fingerings among `its`, by address.
fn drawn_in<'e>(eng: &Engraving, its: impl Iterator<Item = &'e Item>, font: MusicFont) -> Vec<Drawn> {
    let mut by_addr: BTreeMap<String, Drawn> = BTreeMap::new();
    for it in its {
        let Shape::Glyph { code, y, scale, .. } = it.shape else { continue };
        if it.role != Role::Articulation || !(digit(code).is_some() || code == DASH) {
            continue;
        }
        let ink = item_bounds(&it.shape, font.font());
        let addr = eng.address(&it.addr);
        let d = by_addr.entry(addr.clone()).or_insert_with(|| Drawn { addr, element: id(eng, it), glyphs: Vec::new(), ink });
        assert_eq!(d.element, id(eng, it), "one address, one note");
        d.ink = d.ink.union(&ink);
        d.glyphs.push(Glyph { code, y, scale, ink });
    }
    let mut out: Vec<Drawn> = by_addr.into_values().collect();
    for d in &mut out {
        d.glyphs.sort_by(|a, b| a.ink.x0.total_cmp(&b.ink.x0));
    }
    out
}

fn each_fixture(mut f: impl FnMut(MusicFont, &str, &str, &Engraving, Vec<Drawn>)) {
    for font in MusicFont::ALL {
        for name in [CHANGES, PIANO] {
            let src = source(name);
            let eng = engraved(&src, font);
            let drawn = fingerings(&eng, font);
            f(font, name, &src, &eng, drawn);
        }
    }
}

/// The fingerings of an event, by address.
fn on<'d>(drawn: &'d [Drawn], element: &str) -> Vec<&'d Drawn> {
    drawn.iter().filter(|d| d.element == element).collect()
}

/// (ink of the event's heads or its rest, stem as (x, top, bottom)).
fn note_of(eng: &Engraving, font: MusicFont, element: &str) -> (Rect, Option<(f32, f32, f32)>) {
    let mut ink: Option<Rect> = None;
    let mut stem = None;
    for it in items(eng).filter(|it| id(eng, it) == element) {
        match (it.role, &it.shape) {
            (Role::NoteHead | Role::Rest, s) => {
                let b = item_bounds(s, font.font());
                ink = Some(ink.map_or(b, |i| i.union(&b)));
            }
            (Role::Stem, Shape::Line { x0, y0, y1, .. }) => stem = Some((*x0, y0.min(*y1), y0.max(*y1))),
            _ => {}
        }
    }
    (ink.unwrap_or_else(|| panic!("{element} has no head or rest")), stem)
}

#[test]
fn every_fingering_is_drawn_once_with_its_fingers() {
    each_fixture(|font, name, src, eng, drawn| {
        let piece = piece(src);
        let mut expected = BTreeMap::new();
        for vm in piece.measures.iter().flat_map(|m| m.voices.iter()) {
            for e in &vm.events {
                for (k, m) in e.marks.iter().enumerate() {
                    if let Mark::Fingering { fingers, .. } = m {
                        expected.insert(format!("n:{}/m{k}", e.src.id()), fingers.clone());
                    }
                }
            }
        }
        let got: BTreeMap<String, Vec<u8>> = drawn.iter().map(|d| (d.addr.clone(), d.fingers())).collect();
        assert_eq!(got, expected, "{font:?} {name}");
        let changes = drawn.iter().filter(|d| d.fingers().len() > 1).count();
        assert_eq!(changes, if name == CHANGES { 21 } else { 5 }, "{font:?} {name}");
        assert!(check(eng, font.font()).is_empty(), "{font:?} {name}: {:?}", check(eng, font.font()));
    });
}

#[test]
fn a_change_is_digit_dash_digit_on_one_baseline() {
    each_fixture(|font, name, _, _, drawn| {
        for d in drawn.iter().filter(|d| d.glyphs.len() > 1) {
            let what = format!("{font:?} {name} {}", d.addr);
            assert_eq!(d.glyphs.len(), 3, "{what}");
            let (a, dash, b) = (&d.glyphs[0], &d.glyphs[1], &d.glyphs[2]);
            assert!(digit(a.code).is_some() && dash.code == DASH && digit(b.code).is_some(), "{what}");
            assert!(d.glyphs.iter().all(|g| g.y == a.y && g.scale == a.scale), "{what}");
            // The dash stands between the inks; the gaps at full size.
            for gap in [(dash.ink.x0 - a.ink.x1) / a.scale, (b.ink.x0 - dash.ink.x1) / a.scale] {
                assert!((0.05..=0.15).contains(&gap), "{what}: gap {gap:.3}");
            }
            // Within the digits' height.
            let (top, bottom) = (a.ink.y0.min(b.ink.y0), a.ink.y1.max(b.ink.y1));
            assert!(dash.ink.y0 > top && dash.ink.y1 < bottom, "{what}");
        }
    });
}

#[test]
fn longer_changes_alternate_digits_and_dashes() {
    for font in MusicFont::ALL {
        let src = one_bar(r#"c''2\finger "1-2-3" e''2\finger "5-4-3-2-1""#);
        let eng = engraved(&src, font);
        let drawn = fingerings(&eng, font);
        let texts: Vec<String> = drawn.iter().map(Drawn::text).collect();
        assert_eq!(texts, ["1-2-3", "5-4-3-2-1"], "{font:?}");
        for d in &drawn {
            let is_dash: Vec<bool> = d.glyphs.iter().map(|g| g.code == DASH).collect();
            assert!(is_dash.iter().enumerate().all(|(i, &dash)| dash == (i % 2 == 1)), "{font:?} {}", d.addr);
        }
    }
}

/// A change stands on the head column, with the fingerings stacked with it; a digit alone stands
/// on its note's heads, or on the stem when that points to its side.
#[test]
fn a_fingering_is_centred_on_its_note() {
    each_fixture(|font, name, _, eng, drawn| {
        for d in &drawn {
            let (head, stem) = note_of(eng, font, &d.element);
            let above = d.ink.y1 < head.y0;
            let same_side = |o: &&Drawn| o.element == d.element && (o.ink.y1 < head.y0) == above;
            let heads = (head.x0 + head.x1) / 2.0;
            let on_stem = stem.filter(|s| if above { s.1 < head.y0 } else { s.2 > head.y1 });
            let want = if drawn.iter().filter(same_side).any(|o| o.fingers().len() > 1) { heads } else { on_stem.map_or(heads, |s| s.0) };
            assert!((d.cx() - want).abs() <= 0.1, "{font:?} {name} {}: centre {:.2}, note {want:.2}", d.addr, d.cx());
        }
    });
}

/// The x of the heads of an event, left to right, with their ink centres.
fn head_centres(eng: &Engraving, font: MusicFont, element: &str) -> Vec<f32> {
    let mut out: Vec<f32> = items(eng)
        .filter(|it| it.role == Role::NoteHead && id(eng, it) == element)
        .map(|it| {
            let b = item_bounds(&it.shape, font.font());
            (b.x0 + b.x1) / 2.0
        })
        .collect();
    out.sort_by(f32::total_cmp);
    out
}

#[test]
fn a_change_on_the_stem_side_stands_on_the_heads_and_its_stack_with_it() {
    for font in MusicFont::ALL {
        // Stems up, all marks above: a digit alone would stand on the stem.
        let bar = r#"c'4^\finger "4-5" <c' e'\finger "3-4" g'-5>4^3 <g' a'>2^\finger "1-2""#;
        let eng = engraved(&one_bar(bar), font);
        let drawn = fingerings(&eng, font);
        let single = on(&drawn, "m.1:0")[0];
        assert!((single.cx() - head_centres(&eng, font, "m.1:0")[0]).abs() <= 0.1, "{font:?}");
        let (head, stem) = note_of(&eng, font, "m.1:0");
        assert!(stem.unwrap().0 > (head.x0 + head.x1) / 2.0 + 0.3, "{font:?}: the stem is at the right");
        // One column for all of the chord's stack.
        let stack = on(&drawn, "m.1:1");
        assert_eq!(stack.len(), 3, "{font:?}");
        let centre = head_centres(&eng, font, "m.1:1")[0];
        assert!(stack.iter().all(|d| (d.cx() - centre).abs() <= 0.1), "{font:?}");
        // A second: the main column, not the displaced head right of the stem.
        let second = head_centres(&eng, font, "m.1:2");
        assert_eq!(second.len(), 2, "{font:?}");
        assert!((on(&drawn, "m.1:2")[0].cx() - second[0]).abs() <= 0.1, "{font:?}");
    }
}

#[test]
fn forced_sides_hold_for_digits_and_changes() {
    each_fixture(|font, name, src, eng, drawn| {
        let piece = piece(src);
        let mut forced = 0;
        for vm in piece.measures.iter().flat_map(|m| m.voices.iter()) {
            for e in &vm.events {
                for (k, m) in e.marks.iter().enumerate() {
                    let Mark::Fingering { side, .. } = m else { continue };
                    if *side == Side::Auto {
                        continue;
                    }
                    forced += 1;
                    let addr = format!("n:{}/m{k}", e.src.id());
                    let d = drawn.iter().find(|d| d.addr == addr).unwrap();
                    let (head, _) = note_of(eng, font, &d.element);
                    match side {
                        Side::Above => assert!(d.ink.y1 < head.y0, "{font:?} {name} {addr} not above"),
                        _ => assert!(d.ink.y0 > head.y1, "{font:?} {name} {addr} not below"),
                    }
                }
            }
        }
        assert_eq!(forced, if name == CHANGES { 4 } else { 3 }, "{font:?} {name}");
    });
}

#[test]
fn the_voices_and_hands_keep_their_sides() {
    for font in MusicFont::ALL {
        let eng = engraved(&source(PIANO), font);
        let drawn = fingerings(&eng, font);
        let sys = &eng.pages[0].systems[0];
        let (upper, lower) = (sys.staff_tops[0], sys.staff_tops[1]);
        for d in &drawn {
            let (head, _) = note_of(&eng, font, &d.element);
            let above = d.ink.y1 < head.y0;
            match d.element.split('.').next().unwrap() {
                // `c''4_1` in the right hand and `c4^1` in the left are forced.
                "sop" if d.element == "sop.1:4" => assert!(!above, "{font:?} {}", d.addr),
                "sop" => assert!(above && d.ink.y1 < upper + 4.0, "{font:?} {}", d.addr),
                "alt" => assert!(!above, "{font:?} {}", d.addr),
                _ if d.element == "lh.2:0" || d.element == "lh.3:4" => assert!(above, "{font:?} {}", d.addr),
                _ => assert!(d.ink.y0 > lower + 4.0, "{font:?} {}: below the left hand", d.addr),
            }
        }
    }
}

/// The fingerings on `element`, top down.
fn top_down(drawn: &[Drawn], element: &str) -> Vec<String> {
    let mut mine = on(drawn, element);
    mine.sort_by(|a, b| a.ink.y0.total_cmp(&b.ink.y0));
    mine.iter().map(|d| d.text()).collect()
}

#[test]
fn chord_fingerings_read_from_the_top_note_down() {
    for font in MusicFont::ALL {
        let piano = fingerings(&engraved(&source(PIANO), font), font);
        // Above the right hand, written low to high and out of order.
        assert_eq!(top_down(&piano, "sop.2:0"), ["5", "2", "1"], "{font:?}");
        assert_eq!(top_down(&piano, "sop.2:1"), ["5", "3", "1"], "{font:?}");
        // Below the left hand, written low to high and high to low.
        assert_eq!(top_down(&piano, "lh.1:0"), ["1", "5"], "{font:?}");
        assert_eq!(top_down(&piano, "lh.1:1"), ["1-2", "5"], "{font:?}");
        let changes = fingerings(&engraved(&source(CHANGES), font), font);
        assert_eq!(top_down(&changes, "mel.3:0"), ["5", "3-4"], "{font:?}");
    }
}

#[test]
fn equal_staff_positions_order_by_alteration_and_a_whole_chord_stands_outward() {
    for font in MusicFont::ALL {
        // Written against the order: source order alone would read the other way round.
        let bar = r#"<cs''-2 c''-1>4 <c''_1 cs''_2>4 <c'' e''-2>4-5 <c'' e''_2>4_5"#;
        let drawn = fingerings(&engraved(&one_bar(bar), font), font);
        assert_eq!(top_down(&drawn, "m.1:0"), ["2", "1"], "{font:?} above");
        assert_eq!(top_down(&drawn, "m.1:1"), ["2", "1"], "{font:?} below");
        assert_eq!(top_down(&drawn, "m.1:2"), ["5", "2"], "{font:?} whole chord above");
        assert_eq!(top_down(&drawn, "m.1:3"), ["2", "5"], "{font:?} whole chord below");
    }
}

#[test]
fn staccato_stands_nearer_and_a_fermata_farther_than_a_change() {
    for font in MusicFont::ALL {
        let eng = engraved(&source(CHANGES), font);
        let drawn = fingerings(&eng, font);
        let glyph = |element: &str, code: u32| {
            let it = items(&eng).find(|it| id(&eng, it) == element && matches!(it.shape, Shape::Glyph { code: c, .. } if c == code));
            item_bounds(&it.unwrap_or_else(|| panic!("{element}: no U+{code:04X}")).shape, font.font())
        };
        let (plain, both) = (on(&drawn, "mel.2:0")[0], on(&drawn, "mel.2:1")[0]);
        assert!(glyph("mel.2:0", ARTIC_STACCATO_ABOVE).y0 > plain.ink.y1, "{font:?}");
        assert!(glyph("mel.2:1", ARTIC_STACCATO_ABOVE).y0 > both.ink.y1, "{font:?}");
        assert!(glyph("mel.2:1", FERMATA_ABOVE).y1 < both.ink.y0, "{font:?}");
    }
}

#[test]
fn marks_of_different_notes_never_overlap() {
    for font in MusicFont::ALL {
        let mut sources = vec![source(CHANGES), source(PIANO)];
        sources.extend(dense_bars());
        // Long changes beside accents, which stand as near to their notes.
        sources.push(one_bar(&r#"c''16\finger "3-4-5" d''16-> c''16\finger "1-2-3" d''16-> "#.repeat(4)));
        for (k, src) in sources.iter().enumerate() {
            let eng = engraved(src, font);
            // Every script of the system by address: the sixteenths' changes step outward.
            let mut by_addr: BTreeMap<String, Rect> = BTreeMap::new();
            for it in items(&eng).filter(|it| it.role == Role::Articulation) {
                let b = item_bounds(&it.shape, font.font());
                by_addr.entry(eng.address(&it.addr)).and_modify(|r| *r = r.union(&b)).or_insert(b);
            }
            let boxes: Vec<(&String, &Rect)> = by_addr.iter().collect();
            for (i, a) in boxes.iter().enumerate() {
                for b in &boxes[i + 1..] {
                    assert!(a.1.overlap(b.1) <= 0.0, "{font:?} source {k}: {} and {}", a.0, b.0);
                }
            }
        }
    }
}

/// (white between two boxes along the line, whether they share a baseline's height).
fn beside(a: &Rect, b: &Rect) -> (f32, bool) {
    ((b.x0 - a.x1).max(a.x0 - b.x1), a.y0 < b.y1 && b.y0 < a.y1)
}

/// Four neighbouring changes on sixteenths.
const SIXTEENTHS: &str = r#"c''16\finger "4-5" d''16\finger "1-2" c''16\finger "3-4" d''16\finger "2-1" "#;

/// Bars with changes on every note, and digits among the changes on either side of them.
fn dense_bars() -> [String; 3] {
    [
        one_bar(&SIXTEENTHS.repeat(4)),
        one_bar(r#"c''8\finger "4-5" d''8\finger "1-2" e''8\finger "3-4" f''8\finger "2-1" g''8\finger "4-5" f''8\finger "1-2" e''8\finger "3-4" d''8\finger "2-1""#),
        one_bar(&r#"c''32-1 d''32\finger "2-3" e''32-4 f''32\finger "5-4" "#.repeat(8)),
    ]
}

#[test]
fn a_change_keeps_the_room_of_a_dash_from_its_neighbours_or_steps_outward() {
    for font in MusicFont::ALL {
        let mut sources = dense_bars().to_vec();
        sources.push(source(CHANGES));
        sources.push(source(PIANO));
        for (k, src) in sources.iter().enumerate() {
            let drawn = fingerings(&engraved(src, font), font);
            for (i, a) in drawn.iter().enumerate() {
                for b in &drawn[i + 1..] {
                    let changes = a.fingers().len() > 1 || b.fingers().len() > 1;
                    let (gap, level) = beside(&a.ink, &b.ink);
                    if changes && level && a.element != b.element {
                        assert!(gap >= 0.45, "{font:?} source {k}: {} and {} are {gap:.2} apart", a.addr, b.addr);
                    }
                }
            }
        }
    }
}

#[test]
fn neighbouring_changes_on_sixteenths_step_outward_and_never_overlap() {
    for font in MusicFont::ALL {
        let eng = engraved(&dense_bars()[0], font);
        let drawn = fingerings(&eng, font);
        assert_eq!(drawn.len(), 16, "{font:?}");
        let mut x_order: Vec<&Drawn> = drawn.iter().collect();
        x_order.sort_by(|a, b| a.ink.x0.total_cmp(&b.ink.x0));
        let stepped = x_order.windows(2).filter(|p| p[0].glyphs[0].y != p[1].glyphs[0].y).count();
        assert_eq!(stepped, 15, "{font:?}: every neighbour steps");
        for (i, a) in drawn.iter().enumerate() {
            for b in &drawn[i + 1..] {
                assert!(a.ink.overlap(&b.ink) <= 0.0, "{font:?}: {} and {}", a.addr, b.addr);
            }
        }
    }
}

/// Every fingering clear of every bar line of its system, a change with room; on every page
/// and system.
fn clear_of_bar_lines(eng: &Engraving, font: MusicFont, what: &str) {
    let mut changes = 0;
    for sys in eng.pages.iter().flat_map(|p| p.systems.iter()) {
        let lines: Vec<Rect> = sys.items.iter().filter(|it| it.role == Role::BarLine).map(|it| item_bounds(&it.shape, font.font())).collect();
        assert!(!lines.is_empty(), "{what}");
        for d in drawn_in(eng, sys.items.iter(), font) {
            changes += usize::from(d.fingers().len() > 1);
            for line in &lines {
                let (gap, level) = beside(&d.ink, line);
                let room = if d.fingers().len() > 1 { 0.25 } else { 0.0 };
                assert!(!level || gap >= room, "{font:?} {what} {}: {gap:.2} from a bar line", d.addr);
            }
        }
    }
    assert!(changes > 0, "{what}");
}

#[test]
fn changes_keep_clear_of_the_bar_lines_between_staves() {
    for font in MusicFont::ALL {
        clear_of_bar_lines(&engraved(&source(PIANO), font), font, PIANO);
        // The second bar's downbeat and the first bar's last note, a change of two fingers and
        // the longest there is, voice 2 below the upper staff, the left hand above its staff.
        for change in [r#""5-4""#, r#""1-2-3-4-5""#] {
            let src = piano_bars(
                "c''4 d''4 e''4 f''4",
                "e'4 f'4 g'4 a'4",
                &format!("c8 d8 e8 f8 g8 a8 b8 f,8^\\finger {change}"),
            );
            clear_of_bar_lines(&engraved(&src, font), font, change);
            let src = src.replace("alt.2 = { e'2", &format!("alt.2 = {{ e'2\\finger {change}"));
            clear_of_bar_lines(&engraved(&src, font), font, change);
        }
    }
}

/// A piano in `time` whose left hand writes `bar` in each of `bars` bars, the change above it
/// in the gap between the hands.
fn narrow_bars(time: &str, rh: &str, bar: &str, bars: usize) -> String {
    let mut defs = String::new();
    let (mut upper, mut lower) = (String::new(), String::new());
    for b in 1..=bars {
        defs += &format!("rh.{b} = {{ {rh} }}\nlh.{b} = {{ {bar} }}\n");
        upper += &format!("\\rh.{b} | ");
        lower += &format!("\\lh.{b} | ");
    }
    format!(
        "\\version \"2.26.0\"\n\\language \"english\"\n\\header {{ tagline = ##f }}\n{defs}\
         rh = {{ \\clef treble \\key c \\major \\time {time} {upper}\\bar \"|.\" }}\n\
         lh = {{ \\clef bass \\key c \\major \\time {time} {lower}\\bar \"|.\" }}\n\
         \\score {{ \\new PianoStaff << \\new Staff \\rh \\new Staff \\lh >> \\layout {{}} }}\n"
    )
}

/// A change wider than its bar between joined staves: the spacing gives it the room, so no bar
/// line runs through it, at natural width, squeezed onto A3 and in the endless strip.
#[test]
fn a_change_wider_than_its_bar_gets_the_room_between_the_bar_lines() {
    let five = r#"^\finger "1-2-3-4-5""#;
    let sources = [
        ("1/8", narrow_bars("1/8", "c''8", &format!("c8{five}"), 3)),
        ("1/8 three", narrow_bars("1/8", "c''8", r#"c8^\finger "1-2-3""#, 12)),
        ("1/4", narrow_bars("1/4", "c''4", &format!("c4{five}"), 12)),
        ("2/8", narrow_bars("2/8", "c''8 d''8", &format!("c8{five} d8{five}"), 8)),
        ("2/8 four", narrow_bars("2/8", "c''8 d''8", r#"c8^\finger "1-2-3-4" d8^\finger "4-3-2-1""#, 8)),
        // Voice 2 of the right hand, below.
        ("1/8 below", narrow_bars("1/8", r#"c'8_\finger "1-2-3-4-5""#, "c8", 6)),
    ];
    let a3 = Options { view: View::Pages(Paper::A3.setup()), fit: Some(Fit::default()), ..Options::default() };
    for font in MusicFont::ALL {
        for (what, src) in &sources {
            for (mode, opts) in [("pages", Options::default()), ("endless", Options::endless()), ("a3 fit", a3.clone())] {
                let eng = engrave_with_font(src, &opts, font).unwrap_or_else(|e| panic!("refused: {e}")).0;
                clear_of_bar_lines(&eng, font, &format!("{what} {mode}"));
            }
        }
    }
}

/// A StaffGroup of two violins, the first resting throughout, the second with a long change on
/// the first note of bar 2: hiding the resting staff leaves no bar line above the second.
fn hidden_neighbour(bars: usize, change_bar: usize) -> String {
    let mut defs = String::new();
    let (mut one, mut two) = (String::new(), String::new());
    for b in 1..=bars {
        let first = if b == change_bar { r#"g'16\finger "1-2-3-4-5""# } else { "g'16" };
        defs += &format!("vone.{b} = {{ R1 }}\nvtwo.{b} = {{ {first} a'16 b'16 c''16 {} }}\n", "g'16 a'16 b'16 c''16 ".repeat(3));
        one += &format!("\\vone.{b} | ");
        two += &format!("\\vtwo.{b} | ");
    }
    format!(
        "\\version \"2.26.0\"\n\\language \"english\"\n\\header {{ tagline = ##f }}\n{defs}\
         vone = {{ \\clef treble \\key c \\major \\time 4/4 {one}\\bar \"|.\" }}\n\
         vtwo = {{ \\clef treble \\key c \\major \\time 4/4 {two}\\bar \"|.\" }}\n\
         \\score {{ \\new StaffGroup << \\new Staff \\vone \\new Staff \\vtwo >> \\layout {{}} }}\n"
    )
}

#[test]
fn a_change_stays_on_its_head_beside_a_hidden_staff() {
    for font in MusicFont::ALL {
        for (mode, bars, change_bar) in [(HideEmpty::All, 2, 2), (HideEmpty::AfterFirst, 16, 13)] {
            let src = hidden_neighbour(bars, change_bar);
            let opts = Options { hide_empty: mode, ..Options::default() };
            let eng = engrave_with_font(&src, &opts, font).unwrap_or_else(|e| panic!("refused: {e}")).0;
            let element = format!("vtwo.{change_bar}:0");
            let sys = eng.pages.iter().flat_map(|p| p.systems.iter()).find(|s| s.items.iter().any(|it| id(&eng, it) == element)).unwrap();
            assert_eq!(sys.staves, [1], "{font:?} {mode:?}: only the second violin");
            let drawn = drawn_in(&eng, sys.items.iter(), font);
            let d = on(&drawn, &element)[0];
            let head = sys.items.iter().find(|it| it.role == Role::NoteHead && id(&eng, it) == element).unwrap();
            let b = item_bounds(&head.shape, font.font());
            assert!((d.cx() - (b.x0 + b.x1) / 2.0).abs() <= 0.1, "{font:?} {mode:?}: centre {:.2}, head {:.2}", d.cx(), (b.x0 + b.x1) / 2.0);
        }
    }
}

/// The fingerings of `elements`, top down.
fn top_down_of(drawn: &[Drawn], elements: &[&str]) -> Vec<String> {
    let mut mine: Vec<&Drawn> = drawn.iter().filter(|d| elements.contains(&d.element.as_str())).collect();
    mine.sort_by(|a, b| a.ink.y0.total_cmp(&b.ink.y0));
    mine.iter().map(|d| d.text()).collect()
}

/// One staff, two or three voices of one bar each.
fn voices(parts: &[(&str, &str, &str)]) -> String {
    let mut defs = String::new();
    let mut news = String::new();
    for (name, command, bar) in parts {
        defs += &format!("{name}.1 = {{ {bar} }}\n{name} = {{ {command} \\clef treble \\key c \\major \\time 4/4 \\{name}.1 | \\bar \"|.\" }}\n");
        news += &format!("\\new Voice \\{name} ");
    }
    format!("\\version \"2.26.0\"\n\\language \"english\"\n\\header {{ tagline = ##f }}\n{defs}\\score {{ \\new Staff << {news}>> \\layout {{}} }}\n")
}

/// The voices of one moment with fingerings on one side read by pitch, top number for the top
/// note, whatever the order of the voices: changes and digits, above and below, forced or the
/// voice's own side.
#[test]
fn the_fingerings_of_voices_at_one_moment_read_by_pitch() {
    for font in MusicFont::ALL {
        let src = voices(&[
            ("up", "\\voiceOne", r#"e''4^\finger "1-2" e''4^4 e''4_\finger "1-2" e''4_4"#),
            ("dn", "\\voiceTwo", r#"c''4^\finger "4-5" c''4^2 c''4_\finger "4-5" c''4_2"#),
        ]);
        let drawn = fingerings(&engraved(&src, font), font);
        for (k, want) in [(0, ["1-2", "4-5"]), (1, ["4", "2"]), (2, ["1-2", "4-5"]), (3, ["4", "2"])] {
            let (up, dn) = (format!("up.1:{k}"), format!("dn.1:{k}"));
            assert_eq!(top_down_of(&drawn, &[&up, &dn]), want, "{font:?} note {k}");
        }
        // Voice three's own side is up, as voice one's.
        let src = voices(&[
            ("one", "\\voiceOne", r#"e''2-4 e''2\finger "1-2""#),
            ("three", "\\voiceThree", r#"c''2-2 c''2\finger "4-5""#),
            ("two", "\\voiceTwo", "g'2 g'2"),
        ]);
        let eng = engraved(&src, font);
        let drawn = fingerings(&eng, font);
        assert_eq!(top_down_of(&drawn, &["one.1:0", "three.1:0"]), ["4", "2"], "{font:?}");
        assert_eq!(top_down_of(&drawn, &["one.1:1", "three.1:1"]), ["1-2", "4-5"], "{font:?}");
        assert!(check(&eng, font.font()).is_empty(), "{font:?}: {:?}", check(&eng, font.font()));
    }
}

#[test]
fn a_change_stays_on_its_head_where_no_bar_line_reaches_it() {
    for font in MusicFont::ALL {
        // Above the top staff and below the bottom one, on a bar's first note.
        let piano = piano_bars("c''4 d''4 e''4 f''4", "e'4 f'4 g'4 a'4", "c4 d4 e4 f4");
        for (from, to, element) in [
            ("sop.2 = { c''2", r#"sop.2 = { c''2^\finger "1-2-3-4-5""#, "sop.2:0"),
            ("lh.2 = { c2", r#"lh.2 = { c2_\finger "1-2-3-4-5""#, "lh.2:0"),
        ] {
            let eng = engraved(&piano.replace(from, to), font);
            let drawn = fingerings(&eng, font);
            let d = on(&drawn, element)[0];
            assert!((d.cx() - head_centres(&eng, font, element)[0]).abs() <= 0.1, "{font:?} {element}");
        }
    }
}

#[test]
fn a_grace_notes_change_scales_with_it() {
    for font in MusicFont::ALL {
        let eng = engraved(&source(CHANGES), font);
        let drawn = fingerings(&eng, font);
        let grace = on(&drawn, "mel.4:0")[0];
        let full = on(&drawn, "mel.1:0")[0];
        assert_eq!((grace.text(), full.text()), ("4-5".to_string(), "4-5".to_string()));
        let head = items(&eng).find(|it| it.role == Role::NoteHead && id(&eng, it) == "mel.4:0").unwrap();
        let Shape::Glyph { scale, .. } = head.shape else { panic!("a head is a glyph") };
        assert!(scale < 1.0, "{font:?}");
        assert!(grace.glyphs.iter().all(|g| g.scale == scale), "{font:?}");
        let width = |d: &Drawn| d.ink.x1 - d.ink.x0;
        assert!((width(grace) - scale * width(full)).abs() < 0.03, "{font:?}: {} and {}", width(grace), width(full));
    }
}

#[test]
fn a_change_on_a_rest_is_drawn_over_it() {
    for font in MusicFont::ALL {
        let eng = engraved(&source(CHANGES), font);
        let drawn = fingerings(&eng, font);
        let d = on(&drawn, "mel.4:2")[0];
        assert_eq!(d.text(), "3-1", "{font:?}");
        let (rest, _) = note_of(&eng, font, "mel.4:2");
        assert!(d.ink.y1 < rest.y0, "{font:?}");
        assert!((d.cx() - (rest.x0 + rest.x1) / 2.0).abs() <= 0.1, "{font:?}");
    }
}

/// The text of `src` from code point `offset`.
fn at(src: &str, offset: usize) -> String {
    src.chars().skip(offset).take(16).collect()
}

#[test]
fn a_change_and_the_tie_after_it_have_source_positions() {
    for bar in [
        r#"c''2\finger "4-5" ~ c''2"#,
        r#"c''2\finger"4-5"~ c''2"#,
        r#"c''2^\finger "4-5"~ c''2"#,
        r#"c''2^ \finger "4-5"~ c''2"#,
        r#"c''2_\finger "4-5"~ c''2"#,
        r#"c''2-\finger "4-5"~ c''2"#,
        r#"c''2\finger 3~ c''2"#,
        r#"c''2\finger3~ c''2"#,
        r#"c''2^\finger3~ c''2"#,
        r#"c''2\finger "3" ~ c''2"#,
    ] {
        let src = one_bar(bar);
        let (_, _, map) = front::build_with_sources(&src).unwrap();
        let ev = &map.events["m.1:0"];
        let mark = ev.marks[0].unwrap_or_else(|| panic!("{bar}: the change has no position"));
        assert!(at(&src, mark).trim_start_matches(['^', '_', '-', ' ']).starts_with("\\finger"), "{bar}: {}", at(&src, mark));
        let tie = ev.ties[0].unwrap_or_else(|| panic!("{bar}: the tie has no position"));
        assert!(at(&src, tie).starts_with('~'), "{bar}: {}", at(&src, tie));
    }
}

#[test]
fn chord_changes_have_positions_on_their_members_and_the_chord() {
    let src = one_bar(r#"<c'' e''\finger "3-4" g''-5>2 <c'' e''>2\finger "1-2""#);
    let (piece, _, map) = front::build_with_sources(&src).unwrap();
    let events = &piece.measures[0].voices[0].events;
    assert!(matches!(&events[0].kind, EventKind::Chord(h) if h.len() == 3));
    let first = &map.events["m.1:0"];
    assert!(at(&src, first.marks[0].unwrap()).starts_with("\\finger \"3-4\""));
    assert!(at(&src, first.marks[1].unwrap()).starts_with("-5"));
    let second = &map.events["m.1:1"];
    assert!(at(&src, second.marks[0].unwrap()).starts_with("\\finger \"1-2\""));
    // A bare digit on a member: the mark and the tie after it.
    let src = one_bar(r#"<c''\finger 2~ e''>2 <c'' e''>2"#);
    let (_, _, map) = front::build_with_sources(&src).unwrap();
    let first = &map.events["m.1:0"];
    assert!(at(&src, first.marks[0].unwrap()).starts_with("\\finger 2"));
    assert!(at(&src, first.ties[0].unwrap()).starts_with('~'));
}

#[test]
fn a_change_is_one_click_target_around_all_its_glyphs() {
    let src = source(CHANGES);
    let (piece, _, map) = front::build_with_sources(&src).unwrap();
    let font = MusicFont::Emmentaler;
    let notated = notation::notate(&piece);
    let eng = layout::layout(&piece, &notated, font.font(), &Options::default());
    let (w, h) = (eng.pages[0].width, eng.pages[0].height);
    let origin = eng.pages[0].systems[0].origin;
    let drawn = fingerings(&eng, font);
    let e = Engraved { engraving: eng, warnings: Vec::new(), sources: map, pickup: false, font };
    let lines = Lines::new(&src);
    let anchors = e.anchors(0, &lines);
    for d in drawn.iter().filter(|d| d.glyphs.len() > 1) {
        let mine: Vec<&app::Anchor> = anchors.iter().filter(|a| a.addr == d.addr).collect();
        assert_eq!(mine.len(), 1, "{}", d.addr);
        let r = mine[0].rect;
        let near = |a: f32, b: f32| (a - b).abs() < 1e-4;
        assert!(near(r.x0, (d.ink.x0 + origin.0) / w) && near(r.x1, (d.ink.x1 + origin.0) / w), "{}", d.addr);
        assert!(near(r.y0, (d.ink.y0 + origin.1) / h) && near(r.y1, (d.ink.y1 + origin.1) / h), "{}", d.addr);
    }
}

#[test]
fn the_dash_is_the_fonts_own_and_the_digits_are_bravuras() {
    let emmentaler = MusicFont::Emmentaler.font();
    assert_eq!(emmentaler.glyph_names(DASH), ["hyphen"]);
    // LilyPond's hyphen in a fingering: 0.37 x 0.13 sp, 0.31 to 0.44 above the baseline.
    let b = emmentaler.bbox(DASH).unwrap();
    for (got, want) in [(b.x1 - b.x0, 0.37), (b.y1 - b.y0, 0.13), (-b.y1, 0.31), (-b.y0, 0.44)] {
        assert!((got - want).abs() < 0.01, "{b:?}");
    }
    assert!(emmentaler.is_fallback(0xED14) && !emmentaler.is_fallback(DASH));
    assert!(MusicFont::Bravura.font().has_glyph(DASH));
}
