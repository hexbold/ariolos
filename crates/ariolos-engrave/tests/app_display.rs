//! The display setting (`app::Display`): a default setting gives the default reply plus
//! only its `display` echo, the echo says what was applied, a bad setting is refused as
//! `request.display`, and `app::pdf` prints pages on the setting's paper.

use std::path::PathBuf;

use ariolos_engrave::app::{self, Display, Refusal, Request};
use ariolos_engrave::layout::paper::Paper;
use serde_json::{json, Value};

fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// A piano piece of several systems that fits A4 at the default staff size.
fn piano() -> String {
    std::fs::read_to_string(crate_dir().join("tests/fixtures/app/display-piano.ly")).unwrap()
}

fn fixtures() -> Vec<(String, String)> {
    let mut out = Vec::new();
    for d in ["m1", "m2", "m3", "m4"] {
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

fn with(display: Display) -> Request {
    Request { display: Some(display), ..Request::default() }
}

fn parse(reply: &str) -> Value {
    serde_json::from_str(reply).unwrap()
}

/// Codes of a reply's warnings.
fn codes(r: &Value) -> Vec<String> {
    r["warnings"].as_array().unwrap().iter().map(|w| w["code"].as_str().unwrap().to_string()).collect()
}

/// PDF pages and their media boxes (`[x0 y0 x1 y1]` in points).
fn pdf_pages(pdf: &[u8]) -> Vec<[f64; 4]> {
    let text = String::from_utf8_lossy(pdf);
    let mut out = Vec::new();
    for (i, _) in text.match_indices("/MediaBox [") {
        let rest = &text[i + "/MediaBox [".len()..];
        let end = rest.find(']').unwrap();
        let v: Vec<f64> = rest[..end].split_whitespace().map(|x| x.parse().unwrap()).collect();
        out.push([v[0], v[1], v[2], v[3]]);
    }
    let pages = text.match_indices("/Type /Page").filter(|(i, _)| !text[i + "/Type /Page".len()..].starts_with('s')).count();
    assert_eq!(pages, out.len(), "one media box per page");
    out
}

#[test]
fn a_default_setting_gives_the_default_reply_and_its_echo() {
    let mut sources = fixtures();
    sources.push(("app/display-piano".into(), piano()));
    let (mut compared, mut wide) = (0, 0);
    for (name, src) in &sources {
        let plain = app::reply(src, &Request::default());
        let shown = app::reply(src, &with(Display::default()));
        let (plain, shown) = match (plain, shown) {
            (Ok(a), Ok(b)) => (a, b),
            (Err(a), Err(b)) => {
                assert_eq!(a, b, "{name}");
                continue;
            }
            (a, b) => panic!("{name}: {a:?} {b:?}"),
        };
        let mut r = parse(&shown);
        let echo = r.as_object_mut().unwrap().remove("display").expect("display");
        assert_eq!(echo, json!({"paper": "a4", "endless": false, "staff_space_mm": 1.75, "fit": null}), "{name}");
        // The setting warns of bars wider than the line; nothing else differs.
        if codes(&r).iter().any(|c| c == "layout.overfull_width") {
            wide += 1;
            r["warnings"].as_array_mut().unwrap().retain(|w| w["code"] != "layout.overfull_width");
            assert_eq!(r, parse(&plain), "{name}");
            continue;
        }
        assert_eq!(r, parse(&plain), "{name}");
        // Byte for byte: the echo is one more key (sorted first), the others keep their bytes.
        assert!(shown.starts_with("{\"display\":{"), "{name}");
        let end = shown.find(",\"engraver\":").unwrap();
        assert_eq!(format!("{{{}", &shown[end + 1..]), plain, "{name}");
        compared += 1;
    }
    println!("{compared} compared byte for byte, {wide} with bars wider than the line");
    assert!(compared > 120, "{compared} compared, {wide} with wide bars");
}

#[test]
fn the_echo_says_what_was_applied() {
    let src = piano();
    let plain = parse(&app::reply(&src, &Request::default()).unwrap());
    // The piece fits A4 at the set size: one engraving, the default pages.
    let r = parse(&app::reply(&src, &with(Display { fit: true, ..Display::default() })).unwrap());
    assert_eq!(r["display"], json!({"paper": "a4", "endless": false, "staff_space_mm": 1.75, "fit": {"fits": true, "engravings": 1}}));
    assert_eq!(r["pages"], plain["pages"]);
    // A3 at 2 mm: A3 pages.
    let r = parse(&app::reply(&src, &with(Display { paper: Paper::A3, staff_space_mm: 2.0, ..Display::default() })).unwrap());
    assert_eq!(r["display"]["staff_space_mm"], json!(2.0));
    assert_eq!(r["display"]["paper"], json!("a3"));
    for p in r["pages"].as_array().unwrap() {
        assert_eq!((p["width_mm"].as_f64(), p["height_mm"].as_f64()), (Some(297.0), Some(420.0)));
    }
    // The endless strip ignores paper and fit.
    let r = parse(&app::reply(&src, &with(Display { paper: Paper::A3, fit: true, endless: true, ..Display::default() })).unwrap());
    assert_eq!(r["display"], json!({"paper": "a3", "endless": true, "staff_space_mm": 1.75, "fit": null}));
    let strip = parse(&app::reply(&src, &Request { endless: true, ..Request::default() }).unwrap());
    assert_eq!(r["pages"], strip["pages"]);
}

#[test]
fn a_bad_setting_is_refused() {
    let src = &fixtures()[0].1;
    let refused = |req: &Request| match app::reply(src, req) {
        Err(Refusal::Engrave(e)) => (e.code, e.at),
        other => panic!("{other:?}"),
    };
    for mm in [0.99, 3.01, f32::NAN, f32::INFINITY] {
        let r = refused(&with(Display { staff_space_mm: mm, ..Display::default() }));
        assert_eq!(r, ("request.display", Some("staff_space_mm".into())), "{mm}");
    }
    // The setting gives the view and the size alone.
    assert_eq!(refused(&Request { endless: true, ..with(Display::default()) }), ("request.display", None));
    assert_eq!(refused(&Request { staff_space_mm: Some(2.0), ..with(Display::default()) }), ("request.display", None));
    // The bounds themselves are taken; the request's own range check is unchanged.
    for mm in [1.0, 3.0] {
        assert!(app::reply(src, &with(Display { staff_space_mm: mm, ..Display::default() })).is_ok());
    }
    assert_eq!(refused(&Request { staff_space_mm: Some(0.5), ..Request::default() }).0, "request.staff_space");
}

#[test]
fn the_pdf_prints_the_setting_on_its_paper() {
    let src = piano();
    let req = with(Display { paper: Paper::A3, ..Display::default() });
    let pdf = app::pdf(&src, &req).unwrap();
    assert!(pdf.starts_with(b"%PDF-"));
    assert!(pdf.trim_ascii_end().ends_with(b"%%EOF"));
    let boxes = pdf_pages(&pdf);
    let reply = parse(&app::reply(&src, &req).unwrap());
    assert_eq!(boxes.len(), reply["pages"].as_array().unwrap().len());
    for b in &boxes {
        assert!(b[0] == 0.0 && b[1] == 0.0 && (b[2] - 841.89).abs() < 0.01 && (b[3] - 1190.55).abs() < 0.01, "{b:?}");
    }
    // Deterministic.
    assert_eq!(app::pdf(&src, &req).unwrap(), pdf);
    // Always pages: an endless setting and the endless request print as the paged view.
    let paged = app::pdf(&src, &Request::default()).unwrap();
    assert_eq!(app::pdf(&src, &with(Display { endless: true, ..Display::default() })).unwrap(), paged);
    assert_eq!(app::pdf(&src, &Request { endless: true, ..Request::default() }).unwrap(), paged);
    let a4 = pdf_pages(&paged);
    assert_eq!(a4.len(), parse(&app::reply(&src, &Request::default()).unwrap())["pages"].as_array().unwrap().len());
    assert!(a4.iter().all(|b| (b[2] - 595.276).abs() < 0.01 && (b[3] - 841.89).abs() < 0.01), "{a4:?}");
}

/// A slur never closed and a crescendo never ended: one `layout.unterminated` warning each,
/// at the bar variable of their start, in every view and setting (read from the source before
/// combining); the slur is not drawn.
#[test]
fn a_span_nothing_ends_is_warned_in_every_view() {
    use ariolos_engrave::combine::Spec;
    use ariolos_engrave::layout::visibility::HideEmpty;
    let source = |fla2: &str| {
        format!(
            "\\version \"2.26.0\"\n\\language \"english\"\n\\header {{ tagline = ##f }}\n\
             fla.1 = {{ c''4 d''4 e''4 f''4 }}\nfla.2 = {{ {fla2} }}\nfla.3 = {{ R1 }}\nfla.4 = {{ R1 }}\n\
             flb.1 = {{ a'4 b'4 c''4 d''4 }}\nflb.2 = {{ e'1 }}\nflb.3 = {{ f'1 }}\nflb.4 = {{ g'1 }}\n\
             fla = {{ \\clef treble \\key c \\major \\time 4/4 \\fla.1 | \\fla.2 | \\fla.3 | \\fla.4 | \\bar \"|.\" }}\n\
             flb = {{ \\clef treble \\key c \\major \\time 4/4 \\flb.1 | \\flb.2 | \\flb.3 | \\flb.4 | \\bar \"|.\" }}\n\
             \\score {{ << \\new Staff \\with {{ instrumentName = \"Flute 1\" }} \\fla \\new Staff \\with {{ instrumentName = \"Flute 2\" }} \\flb >> \\layout {{}} }}\n"
        )
    };
    let requests = [
        Request::default(),
        Request { endless: true, ..Request::default() },
        with(Display { paper: Paper::A3, fit: true, hide_empty: HideEmpty::All, ..Display::default() }),
        with(Display { combine: Some(Spec { auto: true, ..Spec::default() }), ..Display::default() }),
    ];
    for (music, word) in [("g''1(", "slur"), ("g''1\\<", "crescendo"), ("g''1\\p\\cresc", "crescendo")] {
        let src = source(music);
        for req in &requests {
            let r = parse(&app::reply(&src, req).unwrap());
            let w: Vec<&Value> = r["warnings"].as_array().unwrap().iter().filter(|w| w["code"] == "layout.unterminated").collect();
            assert_eq!(w.len(), 1, "{music} {req:?}: {:?}", r["warnings"]);
            assert_eq!(w[0]["at"], "fla.2", "{music}");
            assert!(w[0]["message"].as_str().unwrap().contains(word), "{music}: {}", w[0]);
            let slurs = r["pages"].as_array().unwrap().iter().flat_map(|p| p["anchors"].as_array().unwrap()).filter(|a| a["role"] == "slur").count();
            assert_eq!(slurs, 0, "{music}");
        }
    }
    // Closed, they warn nothing, and the slur is drawn.
    let r = parse(&app::reply(&source("g''2( a''2)"), &Request::default()).unwrap());
    assert!(!codes(&r).iter().any(|c| c == "layout.unterminated"));
    assert!(r["pages"][0]["anchors"].as_array().unwrap().iter().any(|a| a["role"] == "slur"));
}

/// The advice warnings (`layout.larger_paper`, `layout.fit_holds`) come only through `reply`:
/// the engraving itself, `engrave` and `pdf` carry none. The engraver's identity names the
/// layout revision.
#[test]
fn the_advice_is_the_replys_alone_and_the_identity_names_the_revision() {
    assert_eq!(app::engraver_version(), format!("0.1.0+layout.{}", ariolos_engrave::LAYOUT_REVISION));
    let mut src = String::from("\\version \"2.26.0\"\n\\language \"english\"\n\\header { tagline = ##f }\n");
    let names: Vec<String> = (0..60).map(|k| format!("st{}{}", (b'a' + (k / 26) as u8) as char, (b'a' + (k % 26) as u8) as char)).collect();
    for n in &names {
        src.push_str(&format!("{n}.1 = {{ c1 }}\n{n} = {{ \\clef bass \\key c \\major \\time 4/4 \\{n}.1 | \\bar \"|.\" }}\n"));
    }
    let body: String = names.iter().map(|n| format!("\\new Staff \\{n}\n")).collect();
    src.push_str(&format!("\\score {{ \\new StaffGroup << {body} >> \\layout {{}} }}\n"));
    let advised = |w: &Value| w["code"] == "layout.larger_paper" || w["code"] == "layout.fit_holds";
    for req in [Request::default(), with(Display::default()), with(Display { paper: Paper::A3, fit: true, ..Display::default() })] {
        let r = parse(&app::reply(&src, &req).unwrap());
        assert_eq!(r["warnings"].as_array().unwrap().iter().filter(|w| advised(w)).count(), 1);
        let e = app::engrave(&src, &req).unwrap();
        assert!(!e.warnings.iter().any(|w| w.code.starts_with("layout.larger") || w.code == "layout.fit_holds"), "{:?}", e.warnings);
        assert!(app::pdf(&src, &req).unwrap().starts_with(b"%PDF-"));
    }
}

#[test]
fn the_dry_run_counts_exactly_the_serialized_pages() {
    for name in ["ott-break", "trsp-break", "trsp-unclosed", "gliss-grace-branch"] {
        let src = std::fs::read_to_string(crate_dir().join(format!("tests/fixtures/m8/{name}.ly"))).unwrap();
        let text = app::reply(&src, &Request::default()).unwrap();
        assert_eq!(app::checked_reply_len(&src).unwrap(), text.len(), "{name}");
        assert_eq!(parse(&text).to_string(), text, "wire order for {name}");
    }
}
