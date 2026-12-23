//! Accents, fermatas and ornaments keep their place at the note: an accent beside the next
//! note's sign steps aside by a hair instead of over the sign (`marks::step_aside`), and a
//! slur that leaps up from a note with a fermata or an ornament starts beyond the mark instead
//! of pushing it over its hump (`slurs::ORNAMENT_PUSH`). A hairpin runs to the end of its note
//! where another voice's dynamic at that moment stands on another row (`marks::lengthen`). Both
//! fonts, several staff sizes.

use std::collections::BTreeMap;

use ariolos_engrave::dump::item_bounds;
use ariolos_engrave::engrave_with_font;
use ariolos_engrave::font::MusicFont;
use ariolos_engrave::scene::Rect;
use ariolos_engrave::layout::Options;
use ariolos_engrave::scene::Role;

/// The mark and the head of every note that has a mark, by note, for every font and size.
fn marked(name: &str, check: impl Fn(&BTreeMap<String, (Rect, Rect)>, &str)) {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/m4/{name}.ly"));
    let src = std::fs::read_to_string(path).unwrap();
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        for mm in [1.4, 1.6, 1.75, 1.9, 2.2, 2.6] {
            let (eng, _) = engrave_with_font(&src, &Options { staff_space_mm: mm, ..Options::default() }, font).unwrap();
            let mut notes = BTreeMap::new();
            for s in eng.pages.iter().flat_map(|p| &p.systems) {
                let of = |role: Role| s.items.iter().filter(move |it| it.role == role);
                for m in of(Role::Articulation) {
                    let head = of(Role::NoteHead).find(|h| h.element == m.element).expect("a head");
                    let id = eng.elements[m.element.unwrap() as usize].id.clone();
                    notes.insert(id, (item_bounds(&m.shape, font.font()), item_bounds(&head.shape, font.font())));
                }
            }
            check(&notes, &format!("{name}, {font:?} {mm} mm"));
        }
    }
}

#[test]
fn an_accent_beside_the_next_sign_keeps_its_height() {
    marked("accent-beside-next-sign", |notes, at| {
        assert_eq!(notes.len(), 3, "{at}");
        for (id, (mark, head)) in notes {
            let white = head.y0 - mark.y1;
            assert!((0.0..2.0).contains(&white), "{at}: the accent of {id} stands {white:.2} above its head");
            let aside = (mark.x0 + mark.x1 - head.x0 - head.x1) / 2.0;
            assert!(aside.abs() < 0.3, "{at}: the accent of {id} stands {aside:.2} beside its head");
        }
    });
}

#[test]
fn a_fermata_under_a_leaping_slur_stays_at_its_note() {
    marked("fermata-slur-leap", |notes, at| {
        assert_eq!(notes.len(), 4, "{at}");
        for (id, (mark, head)) in notes {
            let white = head.y0 - mark.y1;
            assert!((0.0..4.0).contains(&white), "{at}: the mark of {id} stands {white:.2} above its head");
        }
    });
}

#[test]
fn a_hairpin_stops_only_before_a_dynamic_on_its_own_row() {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/m4/hairpin-other-row.ly");
    let src = std::fs::read_to_string(path).unwrap();
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        for mm in [1.4, 1.6, 1.75, 1.9, 2.2, 2.6] {
            let (eng, _) = engrave_with_font(&src, &Options { staff_space_mm: mm, ..Options::default() }, font).unwrap();
            let at = format!("{font:?} {mm} mm");
            let mut long = 0;
            for s in eng.pages.iter().flat_map(|p| &p.systems) {
                let of = |role: Role| s.items.iter().filter(move |it| it.role == role).map(|it| (eng.elements[it.element.unwrap() as usize].id.clone(), item_bounds(&it.shape, font.font())));
                let dynamics: Vec<(String, Rect)> = of(Role::Dynamic).collect();
                let mut hairpins: BTreeMap<String, Rect> = BTreeMap::new();
                for (id, b) in of(Role::Hairpin) {
                    let whole = hairpins.get(&id).map_or(b, |a| a.union(&b));
                    hairpins.insert(id, whole);
                }
                for (id, h) in &hairpins {
                    for (other, d) in &dynamics {
                        let apart = h.x1 + 0.3 <= d.x0 || d.x1 + 0.3 <= h.x0 || h.y1 + 0.3 <= d.y0 || d.y1 + 0.3 <= h.y0;
                        assert!(apart, "{at}: the hairpin of {id} {h:?} meets the dynamic of {other} {d:?}");
                    }
                }
                // Bar 2: the lower voice's hairpin ends at its f', over the upper voice's ff.
                let Some(h) = hairpins.get("fl.2:3") else { continue };
                let (_, end) = of(Role::NoteHead).find(|(id, _)| id == "fl.2:4").expect("its last note");
                assert!((h.x1 - end.x1).abs() < 0.1, "{at}: the hairpin ends at {} and its note at {}", h.x1, end.x1);
                assert!(dynamics.iter().any(|(id, d)| id == "fl.2:1" && d.x0 < h.x1 && d.y0 > h.y1), "{at}: no ff below it");
                long += 1;
            }
            assert_eq!(long, 1, "{at}");
        }
    }
}
