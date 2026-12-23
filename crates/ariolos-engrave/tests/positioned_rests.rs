use ariolos_engrave::font::MusicFont;
use ariolos_engrave::layout::columns::{bbox, measure_columns, REST_CLEARANCE, REST_HALF_LEGER};
use ariolos_engrave::{front, notation};

#[test]
fn written_rest_height_follows_the_clef_and_survives_voice_collisions() {
    let source = include_str!("fixtures/m8/rest-fixed-positions.ly");
    let (piece, warnings) = front::build(source).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    let n = notation::notate(&piece);
    for (bar, positions) in [(0, vec![2]), (1, vec![-1, 6]), (2, vec![0, 12, 0])] {
        let actual: Vec<_> = n.measures[bar].voices[0]
            .events
            .iter()
            .filter_map(|e| match e.item {
                notation::Item::Rest(r) if r.fixed => Some(r.pos),
                _ => None,
            })
            .collect();
        assert_eq!(actual, positions);
    }
    for font in [MusicFont::Emmentaler.font(), MusicFont::Bravura.font()] {
        let ledger = measure_columns(&piece, 1, &n.measures[1], font);
        assert!(ledger
            .columns
            .iter()
            .all(|c| c.notes[0].rest.unwrap().glyph == REST_HALF_LEGER));
        let poly = measure_columns(&piece, 3, &n.measures[3], font);
        let notes = &poly.columns[0].notes;
        let rn = notes.iter().find(|n| n.rest.is_some()).unwrap();
        let rest = rn.rest.unwrap();
        assert_eq!(rest.pos, 0);
        let left = bbox(font, rest.glyph, rn.scale).x0 + rest.x;
        let right = notes
            .iter()
            .flat_map(|n| n.glyph_head_boxes(font))
            .map(|b| b.x1)
            .reduce(f32::max)
            .unwrap();
        assert!(left >= right + REST_CLEARANCE - 0.001);
        let pair = measure_columns(&piece, 4, &n.measures[4], font);
        let rests: Vec<_> = pair.columns[0]
            .notes
            .iter()
            .map(|n| {
                let r = n.rest.unwrap();
                assert_eq!(r.pos, 0);
                bbox(font, r.glyph, n.scale).translate(r.x, 0.0)
            })
            .collect();
        assert!(rests[0].x1 <= rests[1].x0 || rests[1].x1 <= rests[0].x0);
    }
}
