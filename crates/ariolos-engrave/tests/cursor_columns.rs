//! The compact app SVG describes rhythmic onsets in the page coordinate system.
use ariolos_engrave::app::{self, Request};
use ariolos_engrave::font::MusicFont;
use ariolos_engrave::scene::{Role, Shape};
use ariolos_engrave::svg::{page_svg, SvgOptions};
use std::collections::BTreeMap;

fn columns(svg: &str) -> BTreeMap<usize, Vec<(f64, f64)>> {
    let mut result = BTreeMap::new();
    for line in svg
        .lines()
        .filter_map(|line| line.strip_prefix("<g data-cursor-k=\""))
    {
        let (bar, points) = line.split_once("\" data-cursor-columns=\"").unwrap();
        let points = points
            .strip_suffix("\"/>")
            .unwrap()
            .split_whitespace()
            .map(|pair| {
                let (q, x) = pair.split_once(':').unwrap();
                (q.parse().unwrap(), x.parse().unwrap())
            })
            .collect();
        assert!(result.insert(bar.parse().unwrap(), points).is_none());
    }
    result
}

#[test]
fn pickup_graces_chords_rests_and_nonuniform_onsets_follow_the_ink() {
    let source = include_str!("fixtures/m1/partial_pickup.ly").replace(
        "c''4 b'4 a'4 g'4",
        "\\grace { b'16 } <c'' d''>8. r16 g'2 a'4",
    );
    for font in [MusicFont::Bravura, MusicFont::Emmentaler] {
        for endless in [false, true] {
            let mut score = app::engrave(
                &source,
                &Request {
                    font,
                    endless,
                    ..Default::default()
                },
            )
            .unwrap();
            // Reframe this page to test both the system-origin offset and the denominator.
            let page = &mut score.engraving.pages[0];
            page.width += 27.0;
            for sys in &mut page.systems {
                sys.origin.0 += 9.0;
            }
            let points = columns(&score.page_svg(0));
            assert_eq!(points[&0].len(), 1);
            assert_eq!(points[&0][0].0, 0.0);
            assert_eq!(
                points[&1].iter().map(|p| p.0).collect::<Vec<_>>(),
                [0.0, 0.75, 1.0, 3.0]
            );
            assert!(points[&1].windows(2).all(|p| p[0].1 < p[1].1));

            let page = &score.engraving.pages[0];
            let sys = page
                .systems
                .iter()
                .find(|s| s.first_measure <= 1 && 1 <= s.last_measure)
                .unwrap();
            let (left, right) = sys.measure_x[1 - sys.first_measure];
            let centers = |role, size, quarter| {
                sys.items
                    .iter()
                    .filter_map(|i| {
                        let Shape::Glyph { x, code, scale, .. } = i.shape else {
                            return None;
                        };
                        let onset = score.engraving.elements.get(i.element? as usize)?.onset?;
                        if i.role != role || scale != size || onset.to_f64() * 4.0 != quarter {
                            return None;
                        }
                        let bbox = font.font().bbox(code).unwrap();
                        let center = x + scale * (bbox.x0 + bbox.x1) / 2.0;
                        (left <= center && center <= right)
                            .then_some(f64::from((sys.origin.0 + center) / page.width))
                    })
                    .collect::<Vec<_>>()
            };
            let grace = centers(
                Role::NoteHead,
                ariolos_engrave::layout::columns::GRACE_SCALE,
                0.0,
            );
            assert_eq!(grace.len(), 1);
            assert!(grace[0] < points[&1][0].1);
            let heads = centers(Role::NoteHead, 1.0, 0.0);
            assert_eq!(heads.len(), 2);
            assert!(
                (heads[0] - heads[1]).abs() > 0.000001,
                "the chord second is displaced"
            );
            let expected_head = (heads[0] + heads[1]) * 0.5;
            assert!((expected_head - points[&1][0].1).abs() < 0.000001);
            let rests = centers(Role::Rest, 1.0, 0.75);
            assert_eq!(rests.len(), 1);
            assert!((rests[0] - points[&1][1].1).abs() < 0.000001);
            let plain = page_svg(&score.engraving, 0, font.font(), &SvgOptions::default());
            assert!(!plain.contains("data-cursor-"));
        }
    }
}

#[test]
fn repeats_use_written_measure_indices_and_onsets_restart_each_bar() {
    let src = include_str!("fixtures/m4/3.5-repeat-volta.ly");
    let score = app::engrave(src, &Request::default()).unwrap();
    let mut keys = Vec::new();
    for page in 0..score.engraving.pages.len() {
        for (k, points) in columns(&score.page_svg(page)) {
            assert_eq!(points.first().unwrap().0, 0.0);
            keys.push(k);
        }
    }
    assert_eq!(keys, (0..9).collect::<Vec<_>>());
}
