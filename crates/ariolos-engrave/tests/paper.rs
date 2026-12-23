//! Every paper, portrait and landscape: the pages of the reply and of the PDF have its size, the
//! music keeps its margins and fills its line, and a score that does not fit is offered a paper
//! of the same family.

use ariolos_engrave::app::{self, Display, Request};
use ariolos_engrave::dump::item_bounds;
use ariolos_engrave::layout::paper::Paper;
use ariolos_engrave::scene::Role;

fn piece(staves: usize, bars: usize) -> String {
    let mut s = String::from("\\version \"2.26.0\"\n\\language \"english\"\n\\header { title = \"T\" tagline = ##f }\n");
    let names: Vec<String> = (0..staves).map(|k| format!("s{}{}", (b'a' + (k / 26) as u8) as char, (b'a' + (k % 26) as u8) as char)).collect();
    for n in &names {
        let calls: String = (1..=bars).map(|k| format!("\\{n}.{k} | ")).collect();
        for k in 1..=bars {
            s.push_str(&format!("{n}.{k} = {{ c''4 d''4 e''4 f''4 }}\n"));
        }
        s.push_str(&format!("{n}Part = {{ \\clef treble \\key c \\major \\time 4/4 {calls}\\bar \"|.\" }}\n"));
    }
    let body: String = names.iter().map(|n| format!("\\new Staff \\{n}Part\n")).collect();
    format!("{s}\\score {{\n<<\n{body}>>\n\\layout {{}}\n}}\n")
}

fn on(paper: Paper, landscape: bool) -> Request {
    Request { display: Some(Display { paper, landscape, ..Display::default() }), ..Request::default() }
}

/// The media boxes of a PDF, in millimetres.
fn media_boxes(pdf: &[u8]) -> Vec<(f32, f32)> {
    let text = String::from_utf8_lossy(pdf);
    text.match_indices("/MediaBox [")
        .map(|(i, m)| {
            let rest = &text[i + m.len()..];
            let v: Vec<f32> = rest[..rest.find(']').unwrap()].split_whitespace().map(|x| x.parse().unwrap()).collect();
            ((v[2] - v[0]) * 25.4 / 72.0, (v[3] - v[1]) * 25.4 / 72.0)
        })
        .collect()
}

#[test]
fn every_paper_gives_pages_of_its_size_both_ways() {
    let src = piece(2, 60);
    for paper in Paper::ALL {
        for landscape in [false, true] {
            let what = format!("{} landscape {landscape}", paper.label());
            let req = on(paper, landscape);
            let (w, h) = match (paper.size_mm(), landscape) {
                ((w, h), false) => (w, h),
                ((w, h), true) => (h, w),
            };
            let near = |a: f32, b: f32| (a - b).abs() < 0.1;
            let e = app::engrave(&src, &req).unwrap();
            assert!(e.warnings.is_empty(), "{what}: {:?}", e.warnings);
            for (k, page) in e.engraving.pages.iter().enumerate() {
                let (pw, ph) = e.page_mm(k);
                assert!(near(pw, w) && near(ph, h), "{what}: page {pw} x {ph} mm");
                // The staff lines end at the right margin, but for the last line's.
                let setup = paper.oriented(landscape);
                let mm = e.engraving.staff_space_mm;
                for sys in page.systems.iter().filter(|s| s.last_measure < 59) {
                    let lines = sys.items.iter().filter(|i| i.role == Role::StaffLine).map(|i| item_bounds(&i.shape, req.font.font()));
                    let end = lines.map(|b| (sys.origin.0 + b.x1) * mm).fold(f32::NEG_INFINITY, f32::max);
                    assert!((end - (w - setup.margin_right_mm)).abs() < 0.3, "{what}: a line ends at {end} mm");
                }
            }
            let boxes = media_boxes(&app::pdf(&src, &req).unwrap());
            assert_eq!(boxes.len(), e.engraving.pages.len(), "{what}");
            assert!(boxes.iter().all(|b| near(b.0, w) && near(b.1, h)), "{what}: {boxes:?}");
            let reply: serde_json::Value = serde_json::from_str(&app::reply(&src, &req).unwrap()).unwrap();
            assert_eq!(reply["display"]["paper"], paper.name());
            assert_eq!(reply["display"].get("landscape").and_then(|v| v.as_bool()), landscape.then_some(true), "{what}");
        }
    }
}

#[test]
fn a_score_too_tall_is_offered_the_next_paper_of_its_family_as_it_lies() {
    let offered = |src: &str, paper: Paper, landscape: bool| -> Option<String> {
        let reply: serde_json::Value = serde_json::from_str(&app::reply(src, &on(paper, landscape)).unwrap()).unwrap();
        let all = reply["warnings"].as_array().unwrap().clone();
        all.iter().find(|w| w["code"] == "layout.larger_paper").and_then(|w| w["at"].as_str().map(str::to_string))
    };
    // 28 staves need more than A4 or Letter upright, 22 more than either on its long side.
    for (staves, landscape) in [(28, false), (22, true)] {
        let src = piece(staves, 2);
        assert_eq!(offered(&src, Paper::A4, landscape).as_deref(), Some("a3"), "{staves}");
        assert_eq!(offered(&src, Paper::Letter, landscape).as_deref(), Some("tabloid"), "{staves}");
    }
}
