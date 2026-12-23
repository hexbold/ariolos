//! A third voice's stem tip must clear the actual whole-head ink, including its foot.

use ariolos_engrave::dump::item_bounds;
use ariolos_engrave::font::MusicFont;
use ariolos_engrave::layout::Options;
use ariolos_engrave::scene::Role;

#[test]
fn third_voice_stem_tips_clear_whole_heads_and_normal_unisons_still_share() {
    let source = include_str!("fixtures/m8/voices-stem-tip.ly");
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        for options in [Options::default(), Options::endless()] {
            let (e, w) = ariolos_engrave::engrave_with_font(source, &options, font).unwrap();
            assert!(w.is_empty(), "{w:?}");
            for system in e.pages.iter().flat_map(|p| &p.systems) {
                let heads: Vec<_> = system
                    .items
                    .iter()
                    .filter(|i| i.role == Role::NoteHead)
                    .collect();
                for stem in system.items.iter().filter(|i| i.role == Role::Stem) {
                    let s = item_bounds(&stem.shape, font.font());
                    for head in heads.iter().filter(|h| h.element != stem.element) {
                        let h = item_bounds(&head.shape, font.font());
                        // An up/down unison owns one visible head, and both stems touch it.
                        let shared =
                            heads
                                .iter()
                                .filter(|own| own.element == stem.element)
                                .any(|own| {
                                    let b = item_bounds(&own.shape, font.font());
                                    (b.x0 - h.x0).abs() < 1e-3
                                        && (b.x1 - h.x1).abs() < 1e-3
                                        && (b.y0 - h.y0).abs() < 1e-3
                                        && (b.y1 - h.y1).abs() < 1e-3
                                });
                        let overlap_x = s.x1.min(h.x1) - s.x0.max(h.x0);
                        let overlap_y = s.y1.min(h.y1) - s.y0.max(h.y0);
                        assert!(
                            shared || overlap_x <= 0.011 || overlap_y <= 0.011,
                            "{font:?}: {} tip {s:?} reaches {} head {h:?}",
                            e.address(&stem.addr),
                            e.address(&head.addr)
                        );
                    }
                }
            }
            let head_box = |id: &str| {
                let item = e
                    .pages
                    .iter()
                    .flat_map(|p| &p.systems)
                    .flat_map(|s| &s.items)
                    .find(|it| {
                        it.role == Role::NoteHead
                            && it.element.is_some_and(|k| e.elements[k as usize].id == id)
                    })
                    .unwrap();
                item_bounds(&item.shape, font.font())
            };
            for i in 0..4 {
                assert_eq!(
                    head_box(&format!("up.4:{i}")),
                    head_box(&format!("down.4:{i}")),
                    "{font:?}: shared unison"
                );
            }
        }
    }
}
