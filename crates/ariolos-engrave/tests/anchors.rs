//! Source positions and the score view's anchors (`src/source.rs`, `src/app.rs`) on every fixture:
//! the walk with positions builds the same piece; every event has one position
//! per head, mark and tie; every drawn note head and rest has an anchor at its own token; mark
//! positions point at a post-event on the event's line; anchor boxes are the items' boxes as
//! fractions of the page; measure boxes cover every measure once.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use ariolos_engrave::app::{self, Engraved};
use ariolos_engrave::dump::item_bounds;
use ariolos_engrave::ir::{EventKind, Piece};
use ariolos_engrave::layout::{self, Options};
use ariolos_engrave::scene::*;
use ariolos_engrave::source::{Lines, SourceMap};
use ariolos_engrave::{front, notation, DEFAULT_FONT};

fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Every m1 to m4 and m7 fixture with its source.
fn sources() -> Vec<(String, String)> {
    let mut out = Vec::new();
    for d in ["m1", "m2", "m3", "m4", "m7"] {
        let mut files: Vec<PathBuf> = std::fs::read_dir(crate_dir().join("tests/fixtures").join(d))
            .unwrap()
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "ly"))
            .collect();
        files.sort();
        for f in files {
            let name = format!("{d}/{}", f.file_stem().unwrap().to_string_lossy());
            out.push((name, std::fs::read_to_string(&f).unwrap()));
        }
    }
    out
}

/// The piece with and without positions, or `None` when the front end refuses it.
fn build(src: &str) -> Option<(Piece, Piece, SourceMap)> {
    let parsed = ariolos_score::parse_detailed(src).ok()?;
    let (plain, _) = front::from_parsed(&parsed).ok()?;
    let (piece, _, map) = front::from_parsed_with_sources(src, &parsed).ok()?;
    Some((plain, piece, map))
}

#[test]
fn positions_and_anchors_of_every_fixture_and_piece() {
    let font = DEFAULT_FONT.font();
    let (mut built, mut heads, mut marks, mut marks_found) = (0, 0, 0, 0);
    for (name, src) in sources() {
        let Some((plain, piece, map)) = build(&src) else { continue };
        built += 1;
        assert_eq!(piece, plain, "{name}: the walk with positions builds the same piece");
        let chars: Vec<char> = src.chars().collect();
        let line_of = |o: usize| chars[..o].iter().filter(|&&c| c == '\n').count();

        // One position per head, mark and tie; heads at a pitch, drum or rest token.
        for m in &piece.measures {
            for vm in &m.voices {
                for e in &vm.events {
                    let s = map.events.get(&e.src.id()).unwrap_or_else(|| panic!("{name}: {} has no positions", e.src.id()));
                    assert_eq!(s.marks.len(), e.marks.len(), "{name}: {} marks", e.src.id());
                    if let EventKind::Chord(hs) = &e.kind {
                        assert_eq!((s.heads.len(), s.ties.len()), (hs.len(), hs.len()), "{name}: {}", e.src.id());
                        for at in &s.heads {
                            let at = at.unwrap_or_else(|| panic!("{name}: {} head without position", e.src.id()));
                            assert!(chars[at].is_ascii_lowercase(), "{name}: {} head at {:?}", e.src.id(), chars[at]);
                        }
                        for (h, t) in hs.iter().zip(&s.ties) {
                            if let Some(t) = t {
                                assert!(h.tie && chars[*t] == '~', "{name}: {} tie", e.src.id());
                            }
                        }
                    }
                    if matches!(e.kind, EventKind::Rest | EventKind::MeasureRest) {
                        let at = s.head.unwrap_or_else(|| panic!("{name}: {} rest without position", e.src.id()));
                        assert!(matches!(chars[at], 'r' | 'R'), "{name}: {}", e.src.id());
                    }
                    for at in s.marks.iter().flatten() {
                        marks_found += 1;
                        assert!("-^_\\()~[]:".contains(chars[*at]), "{name}: {} mark at {:?}", e.src.id(), chars[*at]);
                        assert_eq!(line_of(*at), line_of(s.head.unwrap()), "{name}: {} mark on its event's line", e.src.id());
                    }
                    marks += e.marks.len();
                }
            }
        }

        // Anchors: every drawn head and rest, each box the item's box on the page.
        let notated = notation::notate(&piece);
        let eng = layout::layout(&piece, &notated, font, &Options::default());
        let measures = piece.measures.len();
        let e = Engraved { engraving: eng, warnings: Vec::new(), sources: map, pickup: false, font: DEFAULT_FONT };
        let lines = Lines::new(&src);
        let mut seen_measures = HashSet::new();
        for (p, page) in e.engraving.pages.iter().enumerate() {
            let anchors = e.anchors(p, &lines);
            let by_addr: HashMap<&str, &app::Anchor> = anchors.iter().map(|a| (a.addr.as_str(), a)).collect();
            for a in &anchors {
                let r = a.rect;
                assert!(r.x0 >= 0.0 && r.y0 >= 0.0 && r.x1 <= 1.0 && r.y1 <= 1.0 && r.x0 < r.x1 && r.y0 < r.y1, "{name}: {a:?}");
                assert!(a.line >= 1 && a.end_col > a.col, "{name}: {a:?}");
            }
            for sys in &page.systems {
                for it in &sys.items {
                    let head = matches!(it.addr.target, Target::Event { part: EventPart::Head(_), .. }) && it.role == Role::NoteHead;
                    let rest = matches!(it.addr.target, Target::Event { part: EventPart::Whole, .. }) && it.role == Role::Rest;
                    if it.addr.derived || !(head || rest) {
                        continue;
                    }
                    heads += 1;
                    let addr = e.engraving.address(&it.addr);
                    let a = by_addr.get(addr.as_str()).unwrap_or_else(|| panic!("{name}: no anchor for {addr}"));
                    let b = item_bounds(&it.shape, font).translate(sys.origin.0, sys.origin.1);
                    let near = |x: f32, y: f32| (x - y).abs() < 1e-4;
                    if head {
                        assert!(near(a.rect.x0, b.x0 / page.width) && near(a.rect.y1, b.y1 / page.height), "{name}: {addr} box");
                    }
                }
            }
            for m in e.measures(p) {
                assert!(seen_measures.insert(m.k), "{name}: measure {} twice", m.k);
                assert!(m.rect.x0 < m.rect.x1 && m.rect.y0 < m.rect.y1, "{name}: measure {}", m.k);
            }
        }
        assert_eq!(seen_measures.len(), measures, "{name}: every measure boxed once");
    }
    println!("{built} sources, {heads} drawn heads and rests anchored, {marks_found} of {marks} marks positioned");
    assert!(built > 120, "{built}");
    assert!(marks_found * 10 > marks * 9, "{marks_found} of {marks} marks positioned");
}

#[test]
fn the_reply_is_one_json_document() {
    let src = std::fs::read_to_string(crate_dir().join("tests/fixtures/m1/piano-two-staves.ly")).unwrap();
    let text = app::reply(&src, &app::Request::default()).unwrap();
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(v["format"], app::FORMAT);
    assert_eq!(v["engraver"], app::engraver_version());
    let page = &v["pages"][0];
    assert!(page["svg"].as_str().unwrap().starts_with("<svg "));
    assert!(!page["anchors"].as_array().unwrap().is_empty());
    let measures = page["measures"].as_array().unwrap();
    assert_eq!(measures[0]["n"], 0, "a pickup is bar 0");
    assert!(matches!(app::reply("\\language \"deutsch\" { c4 }", &app::Request::default()), Err(app::Refusal::Parse("language"))));
}
