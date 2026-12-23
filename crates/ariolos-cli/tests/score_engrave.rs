//! `ariolos score engrave --ly`: the engraved pages as JSON on stdout, or one stable refusal
//! line. `--display` (a project's display setting) and `ariolos score pdf --ly`.

mod support;

use serde_json::{json, Value};
use support::{run, USAGE};

/// Strict notation with a pickup, a chord, marks, a tie and a tab before a note (LilyPond
/// counts a tab as one column but advances the end column to the next multiple of 8).
const SOURCE: &str = "\\version \"2.26.0\"\n\\language \"english\"\n\
    \\header { title = \"Probe\" tagline = ##f }\n\
    mel.0 = { g'4 }\n\
    mel.1 = { c''4\\p d''4-. <c'' e''>4~ <c'' e''>4 }\n\
    mel.2 = {\tr2 g'2 }\n\
    melody = { \\clef treble \\key c \\major \\time 4/4 \\partial 4 \\mel.0 | \\mel.1 | \\mel.2 \\bar \"|.\" }\n\
    \\score { \\new Staff \\melody }\n";

fn engrave(args: &[&str], source: &str) -> Value {
    let (code, stdout, stderr) = run(args, source.as_bytes());
    assert_eq!(code, 0, "{stderr}");
    assert!(stderr.is_empty(), "{stderr}");
    assert!(stdout.ends_with(b"\n") && stdout.iter().filter(|&&b| b == b'\n').count() == 1, "one line");
    serde_json::from_slice(&stdout).unwrap()
}

/// The reply's one line, as written.
fn engrave_text(args: &[&str], source: &str) -> String {
    let (code, stdout, stderr) = run(args, source.as_bytes());
    assert_eq!(code, 0, "{stderr}");
    assert!(stderr.is_empty(), "{stderr}");
    String::from_utf8(stdout).unwrap()
}

fn anchor<'a>(page: &'a Value, addr: &str) -> &'a Value {
    page["anchors"].as_array().unwrap().iter().find(|a| a["a"] == addr).unwrap_or_else(|| panic!("{addr}: {page:?}"))
}

#[test]
fn engraves_pages_with_anchors_and_measures() {
    let reply = engrave(&["score", "engrave", "--ly"], SOURCE);
    assert_eq!(reply["format"], 1);
    assert_eq!(reply["font"], "emmentaler");
    assert_eq!(reply["engraver"], format!("{}.cursor1", ariolos_engrave::app::engraver_version()));
    assert_eq!(reply["warnings"], serde_json::json!([]));
    let pages = reply["pages"].as_array().unwrap();
    assert_eq!(pages.len(), 1);
    let page = &pages[0];
    assert_eq!((page["width_mm"].as_f64(), page["height_mm"].as_f64()), (Some(210.0), Some(297.0)));
    let svg = page["svg"].as_str().unwrap();
    assert!(svg.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 "));
    assert!(svg.contains("data-a=\"n:mel.1:0/h0\"") && svg.contains("data-role=\"note_head\""));
    assert!(!svg.contains("<text"), "text as outlines");

    // A note head's anchor is its source token as LilyPond's textedit link gives it.
    let line = SOURCE.lines().position(|l| l.starts_with("mel.1 =")).unwrap() as u64 + 1;
    let col = |needle: &str| SOURCE.lines().nth(line as usize - 1).unwrap().find(needle).unwrap() as u64;
    let c = anchor(page, "n:mel.1:0/h0");
    assert_eq!((c["line"].as_u64(), c["col"].as_u64(), c["end_col"].as_u64()), (Some(line), Some(col("c''4")), Some(col("c''4") + 1)));
    assert_eq!(c["role"], "note_head");
    for k in ["left", "top", "width", "height"] {
        let v = c[k].as_f64().unwrap();
        assert!((0.0..=1.0).contains(&v), "{k} {v}");
    }
    // Chord tones, a dynamic, an articulation and a tie: their own tokens.
    assert_eq!(anchor(page, "n:mel.1:2/h1")["col"].as_u64(), Some(col("e''>4~")));
    assert_eq!(anchor(page, "n:mel.1:0/m0")["col"].as_u64(), Some(col("\\p")));
    assert_eq!(anchor(page, "n:mel.1:1/m0")["col"].as_u64(), Some(col("-.")));
    assert_eq!(anchor(page, "n:mel.1:2/t0")["col"].as_u64(), Some(col("~")));
    // After a tab: the column counts it once, the end column jumps to 8.
    let r = anchor(page, "n:mel.2:0");
    assert_eq!((r["col"].as_u64(), r["end_col"].as_u64()), (Some(10), Some(17)));
    assert_eq!(r["role"], "rest");
    // Stems and the clef are not anchors (LilyPond does not link them).
    let anchors = page["anchors"].as_array().unwrap();
    assert!(anchors.iter().all(|a| a["role"] != "stem" && a["role"] != "clef"));

    // Measures: pickup numbered 0, then 1 and 2, in reading order, inside the page.
    let measures = page["measures"].as_array().unwrap();
    let kn: Vec<(u64, u64)> = measures.iter().map(|m| (m["k"].as_u64().unwrap(), m["n"].as_u64().unwrap())).collect();
    assert_eq!(kn, [(0, 0), (1, 1), (2, 2)]);
    let left = |m: &Value| m["left"].as_f64().unwrap();
    assert!(left(&measures[0]) < left(&measures[1]) && left(&measures[1]) < left(&measures[2]));
    // The note head lies inside its measure's box.
    let m1 = &measures[1];
    let (cx, cy) = (c["left"].as_f64().unwrap(), c["top"].as_f64().unwrap());
    assert!(cx > left(m1) && cx < left(m1) + m1["width"].as_f64().unwrap());
    assert!(cy > m1["top"].as_f64().unwrap() && cy < m1["top"].as_f64().unwrap() + m1["height"].as_f64().unwrap());
}

#[test]
fn options_choose_font_and_view() {
    let reply = engrave(&["score", "engrave", "--ly", "--font", "bravura", "--endless"], SOURCE);
    assert_eq!(reply["font"], "bravura");
    let pages = reply["pages"].as_array().unwrap();
    assert_eq!(pages.len(), 1, "one strip");
    assert!(pages[0]["svg"].as_str().unwrap().contains("href=\"#gE0A4\""), "Bravura glyph ids");
    assert!(pages[0]["width_mm"].as_f64().unwrap() < 210.0, "a strip as wide as its music");
    let wide = engrave(&["score", "engrave", "--ly", "--staff-space-mm", "2"], SOURCE);
    assert_eq!(wide["pages"][0]["width_mm"].as_f64(), Some(210.0));
}

#[test]
fn refusals_are_one_line_without_stdout() {
    // Not strict: a note without a duration. The engraver's code and message as JSON.
    let loose = SOURCE.replace("d''4-.", "d''-.");
    let (code, stdout, stderr) = run(&["score", "engrave", "--ly"], loose.as_bytes());
    assert_eq!((code, stdout.len()), (2, 0));
    let body = stderr.strip_prefix("unsupported_engrave: ").and_then(|s| s.strip_suffix('\n')).expect(&stderr);
    assert!(!body.contains('\n'));
    let refusal: Value = serde_json::from_str(body).unwrap();
    assert_eq!(refusal["code"], "front.duration");
    assert_eq!(refusal["at"], "mel.1");
    assert!(refusal["message"].as_str().unwrap().contains("duration"));

    // The parser's refusal, as `score parse` and `score musicxml` say it.
    let (code, stdout, stderr) = run(&["score", "engrave", "--ly"], b"\\language \"deutsch\" { c'4 }\n");
    assert_eq!((code, stdout.len(), stderr.as_str()), (2, 0, "unsupported:language\n"));
    let (code, _, stderr) = run(&["score", "engrave", "--ly"], b"\xff\xfe");
    assert_eq!((code, stderr.as_str()), (2, "invalid_source: the source is not UTF-8\n"));
    let big = vec![b' '; ariolos_score::parser::MAX_SOURCE_BYTES + 1];
    let (code, _, stderr) = run(&["score", "engrave", "--ly"], &big);
    assert_eq!((code, stderr.as_str()), (2, "unsupported:too_large\n"));

    // A request out of range is the engraver's refusal too.
    let (code, _, stderr) = run(&["score", "engrave", "--ly", "--staff-space-mm", "9"], SOURCE.as_bytes());
    assert_eq!(code, 2);
    assert!(stderr.starts_with("unsupported_engrave: {\"at\":null,\"code\":\"request.staff_space\""), "{stderr}");

    // Bad arguments print the usage (exit 2 too, no refusal line).
    let (code, stdout, stderr) = run(&["score", "engrave", "--ly", "--font", "petaluma"], SOURCE.as_bytes());
    assert_eq!((code, stdout.len()), (2, 0));
    assert!(stderr.starts_with(USAGE), "{stderr}");
}

/// The refusal line as JSON: exit 2, no stdout, one `unsupported_engrave: {...}` line.
fn refusal(args: &[&str], input: &[u8]) -> Value {
    let (code, stdout, stderr) = run(args, input);
    assert_eq!((code, stdout.len()), (2, 0), "{stderr}");
    let body = stderr.strip_prefix("unsupported_engrave: ").and_then(|s| s.strip_suffix('\n')).expect(&stderr);
    assert!(!body.contains('\n'));
    serde_json::from_str(body).unwrap()
}

fn warning_codes(reply: &Value) -> Vec<&str> {
    reply["warnings"].as_array().unwrap().iter().map(|w| w["code"].as_str().unwrap()).collect()
}

/// `staves` one-bar bass-clef staves of a whole note in one `StaffGroup`.
fn tall(staves: usize) -> String {
    let mut src = String::from("\\version \"2.26.0\"\n\\language \"english\"\n\\header { tagline = ##f }\n");
    let names: Vec<String> = (0..staves).map(|k| format!("part{}{}", (b'a' + (k / 26) as u8) as char, (b'a' + (k % 26) as u8) as char)).collect();
    for n in &names {
        src.push_str(&format!("{n}.1 = {{ c1 }}\n"));
    }
    for n in &names {
        src.push_str(&format!("{n} = {{ \\clef bass \\key c \\major \\time 4/4 \\{n}.1 | \\bar \"|.\" }}\n"));
    }
    let body: String = names.iter().map(|n| format!("\\new Staff \\{n}\n")).collect();
    src.push_str(&format!("\\score {{ \\new StaffGroup << {body} >> \\layout {{}} \\midi {{}} }}\n"));
    src
}

/// One staff of `bars` bars of `notes` (a multiple of 4) sixteenth-note chords with accidentals:
/// with many notes a bar wider than a line.
fn wide(bars: usize, notes: usize) -> String {
    let mut src = String::from("\\version \"2.26.0\"\n\\language \"english\"\n\\header { tagline = ##f }\n");
    let bar: String = (0..notes).map(|k| if k % 2 == 0 { "<cs' es' gs'>16 " } else { "<df' f' af'>16 " }).collect();
    for b in 1..=bars {
        src.push_str(&format!("upper.{b} = {{ {bar}}}\n"));
    }
    let refs: String = (1..=bars).map(|b| format!("\\upper.{b} | ")).collect();
    src.push_str(&format!("upper = {{ \\clef treble \\key c \\major \\time {}/4 {refs}\\bar \"|.\" }}\n", notes / 4));
    src.push_str("\\score { \\new Staff \\upper \\layout {} \\midi {} }\n");
    src
}

/// One staff of `bars` bars of quarter notes: several pages.
fn long(bars: usize) -> String {
    let mut src = String::from("\\version \"2.26.0\"\n\\language \"english\"\n\\header { tagline = ##f }\n");
    for b in 1..=bars {
        src.push_str(&format!("upper.{b} = {{ c'4 d'4 e'4 f'4 }}\n"));
    }
    let refs: String = (1..=bars).map(|b| format!("\\upper.{b} | ")).collect();
    src.push_str(&format!("upper = {{ \\clef treble \\key c \\major \\time 4/4 {refs}\\bar \"|.\" }}\n"));
    src.push_str("\\score { \\new Staff \\upper \\layout {} \\midi {} }\n");
    src
}

#[test]
fn check_draws_the_same_pages_and_reports_only_the_exact_wire_size() {
    let check = ["score", "engrave", "--ly", "--check"];
    let view = ["score", "engrave", "--ly"];
    for source in [SOURCE.to_owned(), long(150), tall(32)] {
        let pages = engrave_text(&view, &source);
        let receipt = engrave_text(&check, &source);
        assert!(receipt.len() <= 64);
        assert_eq!(serde_json::from_str::<Value>(&receipt).unwrap(), json!({"bytes": pages.len()}));
    }
    let loose = SOURCE.replace("d''4-.", "d''-.");
    for source in [loose.as_bytes(), b"\\language \"deutsch\" { c'4 }", b"\xff"] {
        let refusal = run(&view, source);
        assert_eq!(refusal.0, 2);
        assert_eq!(run(&check, source), refusal);
    }
}

#[test]
fn a_default_display_gives_the_plain_reply_plus_its_echo() {
    let plain = engrave_text(&["score", "engrave", "--ly"], SOURCE);
    let shown = engrave_text(&["score", "engrave", "--ly", "--display", "{}"], SOURCE);
    let echo = json!({"paper": "a4", "endless": false, "staff_space_mm": 1.75, "fit": null});
    // Byte for byte: the reply without the one extra key (keys come out sorted).
    assert_eq!(shown.replacen(&format!("\"display\":{echo},"), "", 1), plain);
    let reply: Value = serde_json::from_str(&shown).unwrap();
    assert_eq!(reply["display"], echo);
    // `--font` still applies next to the setting.
    let bravura = engrave(&["score", "engrave", "--ly", "--font", "bravura", "--display", "{}"], SOURCE);
    assert_eq!(bravura["font"], "bravura");
    assert!(bravura["pages"][0]["svg"].as_str().unwrap().contains("href=\"#gE0A4\""));
}

#[test]
fn a_setting_gives_the_view_the_paper_and_the_staff_size() {
    let without = |mut reply: Value| {
        reply.as_object_mut().unwrap().remove("display").unwrap();
        reply
    };
    // The same engraving as the two request options it replaces.
    let strip = engrave(&["score", "engrave", "--ly", "--display", "{\"endless\":true}"], SOURCE);
    assert_eq!(strip["display"], json!({"paper": "a4", "endless": true, "staff_space_mm": 1.75, "fit": null}));
    assert_eq!(without(strip), engrave(&["score", "engrave", "--ly", "--endless"], SOURCE));
    // 1.314 is on the 0.01 grid at 1.31.
    let sized = engrave(&["score", "engrave", "--ly", "--display", "{\"staff_space_mm\":1.314}"], SOURCE);
    assert_eq!(sized["display"]["staff_space_mm"], 1.31);
    assert_eq!(without(sized), engrave(&["score", "engrave", "--ly", "--staff-space-mm", "1.31"], SOURCE));

    let a3 = engrave(&["score", "engrave", "--ly", "--display", "{\"paper\":\"a3\"}"], SOURCE);
    assert_eq!(a3["display"]["paper"], "a3");
    assert_eq!((a3["pages"][0]["width_mm"].as_f64(), a3["pages"][0]["height_mm"].as_f64()), (Some(297.0), Some(420.0)));
    // The A2 sheet, and a fit that has nothing to do: the set size at one engraving.
    let a2 = engrave(&["score", "engrave", "--ly", "--display", "{\"paper\":\"a2\",\"fit\":true}"], SOURCE);
    assert_eq!((a2["pages"][0]["width_mm"].as_f64(), a2["pages"][0]["height_mm"].as_f64()), (Some(420.0), Some(594.0)));
    assert_eq!(a2["display"]["fit"], json!({"fits": true, "engravings": 1}));
    assert_eq!(a2["display"]["staff_space_mm"], 1.75);
}

#[test]
fn fit_shrinks_the_staff_size_and_warns_at_the_floor() {
    let tall30 = tall(30);
    // Fixed at 1.75 mm the 30 staves do not fit an A4 page (the squeeze warns).
    let fixed = engrave(&["score", "engrave", "--ly", "--display", "{}"], &tall30);
    assert!(warning_codes(&fixed).contains(&"layout.overfull"), "{:?}", fixed["warnings"]);
    let fitted = engrave(&["score", "engrave", "--ly", "--display", "{\"fit\":true}"], &tall30);
    assert_eq!(warning_codes(&fitted), Vec::<&str>::new(), "{:?}", fitted["warnings"]);
    let size = fitted["display"]["staff_space_mm"].as_f64().unwrap();
    assert!((1.23..1.75).contains(&size), "{size}");
    assert_eq!(fitted["display"]["fit"]["fits"], true);
    assert!(fitted["display"]["fit"]["engravings"].as_u64().unwrap() > 1);

    // Too many staves for the floor: engraved at 1.23 mm with `layout.fit` (and the squeeze's).
    let floor = engrave(&["score", "engrave", "--ly", "--display", "{\"fit\":true}"], &tall(60));
    assert_eq!(floor["display"]["staff_space_mm"], 1.23);
    assert_eq!(floor["display"]["fit"]["fits"], false);
    let codes = warning_codes(&floor);
    assert!(codes.contains(&"layout.fit") && codes.contains(&"layout.overfull"), "{codes:?}");
}

#[test]
fn a_display_setting_warns_of_bars_wider_than_their_line() {
    // A bar wider than its line is silent in the plain reply and warned with a setting.
    let source = wide(2, 48);
    let plain = engrave(&["score", "engrave", "--ly", "--staff-space-mm", "3"], &source);
    assert!(!warning_codes(&plain).contains(&"layout.overfull_width"), "{:?}", plain["warnings"]);
    let shown = engrave(&["score", "engrave", "--ly", "--display", "{\"staff_space_mm\":3}"], &source);
    assert!(warning_codes(&shown).contains(&"layout.overfull_width"), "{:?}", shown["warnings"]);
}

#[test]
fn display_is_exclusive_with_the_view_options() {
    for args in [
        &["score", "engrave", "--ly", "--display", "{}", "--endless"][..],
        &["score", "engrave", "--ly", "--endless", "--display", "{}"],
        &["score", "engrave", "--ly", "--display", "{}", "--staff-space-mm", "2"],
        &["score", "engrave", "--ly", "--staff-space-mm", "2", "--display", "{}"],
        &["score", "engrave", "--ly", "--display", "{}", "--display", "{}"],
        &["score", "engrave", "--ly", "--display"],
        &["score", "pdf", "--ly", "--endless"],
        &["score", "pdf", "--ly", "--staff-space-mm", "2"],
        &["score", "pdf", "--ly", "--display"],
        &["score", "pdf", "--ly", "--font", "petaluma"],
        &["score", "pdf"],
    ] {
        let (code, stdout, stderr) = run(args, SOURCE.as_bytes());
        assert_eq!((code, stdout.len()), (2, 0), "{args:?}");
        assert!(stderr.starts_with(USAGE), "{args:?}: {stderr}");
    }
}

#[test]
fn a_letter_page_on_its_long_side_comes_as_pages_and_pdf() {
    let setting = r#"{"paper":"letter","landscape":true}"#;
    let (code, stdout, stderr) = run(&["score", "engrave", "--ly", "--display", setting], SOURCE.as_bytes());
    assert_eq!(code, 0, "{stderr}");
    let reply: Value = serde_json::from_slice(&stdout).unwrap();
    assert_eq!((&reply["display"]["paper"], &reply["display"]["landscape"]), (&json!("letter"), &json!(true)));
    let (code, pdf, stderr) = run(&["score", "pdf", "--ly", "--display", setting], SOURCE.as_bytes());
    assert_eq!(code, 0, "{stderr}");
    let text = String::from_utf8_lossy(&pdf);
    let page = text.split("/MediaBox [").nth(1).and_then(|t| t.split(']').next()).unwrap();
    let size: Vec<f32> = page.split_whitespace().map(|n| n.parse().unwrap()).collect();
    assert!((size[2] - 792.0).abs() < 0.5 && (size[3] - 612.0).abs() < 0.5, "{page}");
}

#[test]
fn a_bad_setting_is_the_engravers_refusal() {
    for (setting, at) in [
        (r#"{"colour":"red"}"#, json!("colour")),
        (r#"{"paper":"letterhead"}"#, json!("paper")),
        (r#"{"staff_space_mm":0.99}"#, json!("staff_space_mm")),
        (r#"{"staff_space_mm":3.01}"#, json!("staff_space_mm")),
        (r#"{"fit":1}"#, json!("fit")),
        (r#"{"endless":"yes"}"#, json!("endless")),
        (r#"{"hide_empty":"sometimes"}"#, json!("hide_empty")),
        (r#"{"hide_empty":null}"#, json!("hide_empty")),
        (r#"{"combine":"yes"}"#, json!("combine")),
        (r#"{"combine":{"pairs":[{"streams":["a b","c"]}]}}"#, json!("combine.pairs[0].streams[0]")),
        ("[]", Value::Null),
        ("not json", Value::Null),
        ("", Value::Null),
        (r#"{"fit":true,"fit":false}"#, Value::Null),
    ] {
        for command in ["engrave", "pdf"] {
            let r = refusal(&["score", command, "--ly", "--display", setting], SOURCE.as_bytes());
            assert_eq!((&r["code"], &r["at"]), (&json!("request.display"), &at), "{command} {setting}");
            assert!(r["message"].as_str().is_some_and(|m| !m.is_empty()), "{command} {setting}");
        }
    }
    let r = refusal(&["score", "engrave", "--ly", "--display", r#"{"colour":"red"}"#], SOURCE.as_bytes());
    assert!(r["message"].as_str().unwrap().contains("paper, landscape, staff_space_mm, fit, endless, hide_empty, combine"), "{r}");
    // Like the engraver's own request checks, the setting is refused before the source is read.
    let loose = SOURCE.replace("d''4-.", "d''-.");
    let r = refusal(&["score", "engrave", "--ly", "--display", r#"{"paper":"letterhead"}"#], loose.as_bytes());
    assert_eq!(r["code"], "request.display");
    // A good setting does not change the source's own refusal.
    let r = refusal(&["score", "engrave", "--ly", "--display", "{}"], loose.as_bytes());
    assert_eq!((&r["code"], &r["at"]), (&json!("front.duration"), &json!("mel.1")));
}

/// Two staves of `bars` bars: the upper plays throughout, the lower only in bar 1 (it rests
/// after): several pages.
fn resting(bars: usize) -> String {
    let mut src = String::from("\\version \"2.26.0\"\n\\language \"english\"\n\\header { tagline = ##f }\n");
    for b in 1..=bars {
        src.push_str(&format!("upper.{b} = {{ c''4 d''4 e''4 f''4 }}\n"));
        src.push_str(&format!("lower.{b} = {{ {} }}\n", if b == 1 { "c1" } else { "R1" }));
    }
    for name in ["upper", "lower"] {
        let refs: String = (1..=bars).map(|b| format!("\\{name}.{b} | ")).collect();
        let clef = if name == "upper" { "treble" } else { "bass" };
        src.push_str(&format!("{name} = {{ \\clef {clef} \\key c \\major \\time 4/4 {refs}\\bar \"|.\" }}\n"));
    }
    src.push_str("\\score { << \\new Staff \\upper \\new Staff \\lower >> \\layout {} \\midi {} }\n");
    src
}

#[test]
fn hiding_resting_staves_is_mapped_and_echoed() {
    let bars = 240;
    let source = resting(bars);
    let off = engrave(&["score", "engrave", "--ly", "--display", "{}"], &source);
    let lower_lines = |page: &Value| page["svg"].as_str().unwrap().contains("data-a=\"s:1\"");
    for (setting, mode) in [(r#"{"hide_empty":"after_first"}"#, "after_first"), (r#"{"hide_empty":"all","paper":"a3"}"#, "all")] {
        let hidden = engrave(&["score", "engrave", "--ly", "--display", setting], &source);
        assert_eq!(hidden["display"]["hide_empty"], mode, "{setting}");
        assert!(hidden["warnings"].as_array().unwrap().is_empty(), "{setting}: {}", hidden["warnings"]);
        let pages = hidden["pages"].as_array().unwrap();
        assert!(pages.len() > 1, "{setting}: {} pages", pages.len());
        // The lower staff rests after bar 1: drawn on the first page only (the first system
        // keeps it with after_first, and with all because it plays there).
        assert!(lower_lines(&pages[0]), "{setting}");
        assert!(pages[1..].iter().all(|p| !lower_lines(p)), "{setting}");
        // Every measure is boxed once, a later one over a single staff.
        let boxes: Vec<&Value> = pages.iter().flat_map(|p| p["measures"].as_array().unwrap()).collect();
        assert_eq!(boxes.len(), bars, "{setting}");
        if mode == "after_first" {
            assert!(pages.len() < off["pages"].as_array().unwrap().len(), "{setting}");
            let height = |r: &Value, page: usize| r["pages"][page]["measures"][0]["height"].as_f64().unwrap();
            assert!(height(&hidden, 1) < 0.7 * height(&off, 1), "{setting}");
        }
        // The PDF prints the same pages.
        assert_eq!(media_boxes(&pdf(&["score", "pdf", "--ly", "--display", setting], &source)).len(), pages.len(), "{setting}");
    }
    // Off is no setting: the plain reply plus the echo, which names no hiding.
    let plain = engrave_text(&["score", "engrave", "--ly", "--display", "{}"], SOURCE);
    assert_eq!(engrave_text(&["score", "engrave", "--ly", "--display", r#"{"hide_empty":"off"}"#], SOURCE), plain);
    assert!(!plain.contains("hide_empty"));
    // A score without resting staves engraves the same pages with hiding on.
    let all = engrave(&["score", "engrave", "--ly", "--display", r#"{"hide_empty":"all"}"#], SOURCE);
    assert_eq!(all["pages"], engrave(&["score", "engrave", "--ly", "--display", "{}"], SOURCE)["pages"]);
}

/// Two flutes and a lone trumpet, `bars` bars each: the flutes play in unison in bar 1, the
/// first alone in bar 2, apart after that; the trumpet plays throughout.
fn winds(bars: usize) -> String {
    let mut src = String::from("\\version \"2.26.0\"\n\\language \"english\"\n\\header { tagline = ##f }\n");
    for b in 1..=bars {
        let (a, f) = match b {
            1 => ("c''2 d''2", "c''2 d''2"),
            2 => ("e''1", "R1"),
            _ => ("g''4 f''4 e''4 d''4", "e''2 c''2"),
        };
        src.push_str(&format!("fla.{b} = {{ {a} }}\nflb.{b} = {{ {f} }}\ntpt.{b} = {{ c''1 }}\n"));
    }
    for name in ["fla", "flb", "tpt"] {
        let refs: String = (1..=bars).map(|b| format!("\\{name}.{b} | ")).collect();
        src.push_str(&format!("{name}Part = {{ \\clef treble \\key c \\major \\time 4/4 {refs}\\bar \"|.\" }}\n"));
    }
    let staff = |name: &str, short: &str, part: &str| {
        format!("\\new Staff \\with {{ instrumentName = \"{name}\" shortInstrumentName = \"{short}\" midiInstrument = \"flute\" }} \\{part}\n")
    };
    let body = [staff("Flute 1", "Fl. 1", "flaPart"), staff("Flute 2", "Fl. 2", "flbPart"), staff("Trumpet", "Tpt.", "tptPart")].concat();
    src.push_str(&format!("\\score {{ << {body} >> \\layout {{}} \\midi {{}} }}\n"));
    src
}

/// Whether a page draws staff `s` (its staff lines carry `s:<s>`).
fn draws_staff(page: &Value, s: usize) -> bool {
    page["svg"].as_str().unwrap().contains(&format!("data-a=\"s:{s}\""))
}

#[test]
fn combining_is_mapped_and_echoed() {
    let source = winds(4);
    let plain = engrave(&["score", "engrave", "--ly", "--display", "{}"], &source);
    assert!(plain["display"].get("combined").is_none());
    // `{}` is automatic pairs: the flutes share staff 0, the trumpet stays alone.
    let combined = engrave(&["score", "engrave", "--ly", "--display", r#"{"combine":{}}"#], &source);
    assert_eq!(
        combined["display"]["combined"],
        json!([{"streams": ["fla", "flb"], "name": "Flutes 1.2", "short": "Fl. 1.2"}])
    );
    assert!(warning_codes(&combined).is_empty(), "{}", combined["warnings"]);
    let page = &combined["pages"][0];
    assert!(draws_staff(page, 0) && !draws_staff(page, 1) && draws_staff(page, 2));
    assert!(draws_staff(&plain["pages"][0], 1));
    let svg = page["svg"].as_str().unwrap();
    // "a2" on the unison, "1." on the solo; derived, so no click target.
    for (label, at) in [("a2", "n:fla.1:0/label"), ("1.", "n:fla.2:0/label")] {
        assert!(svg.contains(&format!("data-a=\"{at}\"")), "{label} at {at}");
    }
    let anchors = page["anchors"].as_array().unwrap();
    assert!(anchors.iter().all(|a| !a["a"].as_str().unwrap().ends_with("/label")));
    // The surviving unison note keeps its own source position.
    let plain_anchor = anchor(&plain["pages"][0], "n:fla.1:0/h0");
    assert_eq!(anchor(page, "n:fla.1:0/h0")["line"], plain_anchor["line"]);
    // Every measure keeps its box.
    assert_eq!(page["measures"].as_array().unwrap().len(), plain["pages"][0]["measures"].as_array().unwrap().len());

    // An explicit pair with its own names, automatic pairs off; a skipped automatic pair; a
    // pair that cannot combine is a warning, not a refusal; `null` is off.
    let explicit = engrave(
        &["score", "engrave", "--ly", "--display", r#"{"combine":{"auto":false,"pairs":[{"streams":["fla","flb"],"name":"Fl.","short":"F."}]}}"#],
        &source,
    );
    assert_eq!(explicit["display"]["combined"], json!([{"streams": ["fla", "flb"], "name": "Fl.", "short": "F."}]));
    let skipped = engrave(&["score", "engrave", "--ly", "--display", r#"{"combine":{"skip":[["flb","fla"]]}}"#], &source);
    assert_eq!(skipped["display"]["combined"], json!([]));
    assert_eq!(skipped["pages"], plain["pages"]);
    let refused = engrave(&["score", "engrave", "--ly", "--display", r#"{"combine":{"auto":false,"pairs":[{"streams":["fla","tpt"]}]}}"#], &source);
    assert_eq!(refused["display"]["combined"], json!([]));
    assert_eq!(warning_codes(&refused), ["combine.adjacent"]);
    let missing = engrave(&["score", "engrave", "--ly", "--display", r#"{"combine":{"pairs":[{"streams":["fla","oboe"]}]}}"#], &source);
    assert_eq!(warning_codes(&missing), ["combine.stream"]);
    // The automatic pair still applies beside the refused explicit one.
    assert_eq!(missing["display"]["combined"][0]["name"], "Flutes 1.2");
    let off = engrave_text(&["score", "engrave", "--ly", "--display", r#"{"combine":null}"#], &source);
    assert_eq!(off, engrave_text(&["score", "engrave", "--ly", "--display", "{}"], &source));

    // With fit, hiding and the PDF: combined once, the same pages.
    let all = r#"{"paper":"a3","fit":true,"hide_empty":"all","combine":{}}"#;
    let r = engrave(&["score", "engrave", "--ly", "--display", all], &source);
    assert_eq!(r["display"]["combined"], combined["display"]["combined"]);
    assert_eq!((&r["display"]["hide_empty"], &r["display"]["fit"]["fits"]), (&json!("all"), &json!(true)));
    assert_eq!(media_boxes(&pdf(&["score", "pdf", "--ly", "--display", all], &source)).len(), r["pages"].as_array().unwrap().len());
    let strip = engrave(&["score", "engrave", "--ly", "--display", r#"{"endless":true,"combine":{}}"#], &source);
    assert!(!draws_staff(&strip["pages"][0], 1));
    // A bad value is still refused before the source is read.
    let loose = SOURCE.replace("d''4-.", "d''-.");
    let r = refusal(&["score", "engrave", "--ly", "--display", r#"{"combine":{"auto":1}}"#], loose.as_bytes());
    assert_eq!((&r["code"], &r["at"]), (&json!("request.display"), &json!("combine.auto")));
}

/// PDF pages as their media boxes (`[x0 y0 x1 y1]` in points).
fn media_boxes(pdf: &[u8]) -> Vec<[f64; 4]> {
    let text = String::from_utf8_lossy(pdf);
    text.match_indices("/MediaBox [")
        .map(|(i, _)| {
            let rest = &text[i + "/MediaBox [".len()..];
            let v: Vec<f64> = rest[..rest.find(']').unwrap()].split_whitespace().map(|x| x.parse().unwrap()).collect();
            [v[0], v[1], v[2], v[3]]
        })
        .collect()
}

fn pdf(args: &[&str], source: &str) -> Vec<u8> {
    let (code, stdout, stderr) = run(args, source.as_bytes());
    assert_eq!(code, 0, "{stderr}");
    assert!(stderr.is_empty(), "{stderr}");
    assert!(stdout.starts_with(b"%PDF-") && stdout.trim_ascii_end().ends_with(b"%%EOF"));
    stdout
}

fn close(a: [f64; 4], b: [f64; 4]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.01)
}

#[test]
fn score_pdf_prints_the_pages_on_the_settings_paper() {
    let a4 = pdf(&["score", "pdf", "--ly"], SOURCE);
    let boxes = media_boxes(&a4);
    assert_eq!(boxes.len(), 1);
    assert!(close(boxes[0], [0.0, 0.0, 595.28, 841.89]), "{boxes:?}");
    // A default setting prints the same bytes.
    assert!(pdf(&["score", "pdf", "--ly", "--display", "{}"], SOURCE) == a4, "a default setting changes the PDF");

    let a3 = pdf(&["score", "pdf", "--ly", "--display", r#"{"paper":"a3"}"#], SOURCE);
    let boxes = media_boxes(&a3);
    assert_eq!(boxes.len(), 1);
    assert!(close(boxes[0], [0.0, 0.0, 841.89, 1190.55]), "{boxes:?}");
    // The endless strip is a view only: the PDF is pages on the paper.
    let strip = pdf(&["score", "pdf", "--ly", "--display", r#"{"paper":"a3","endless":true}"#], SOURCE);
    assert!(strip == a3, "the strip changes the PDF");
    // The font is the reply's font.
    let bravura = pdf(&["score", "pdf", "--ly", "--font", "bravura"], SOURCE);
    assert!(bravura != a4 && bravura.starts_with(b"%PDF-"));
}

#[test]
fn score_pdf_is_deterministic() {
    for setting in [None, Some(r#"{"paper":"a3","fit":true}"#)] {
        let args: Vec<&str> = match setting {
            Some(s) => vec!["score", "pdf", "--ly", "--display", s],
            None => vec!["score", "pdf", "--ly"],
        };
        let first = pdf(&args, SOURCE);
        assert!(first == pdf(&args, SOURCE), "{setting:?}");
    }
}

#[test]
fn score_pdf_has_the_replys_pages() {
    let source = long(150);
    for setting in ["{}", r#"{"paper":"a3"}"#, r#"{"paper":"a2","staff_space_mm":1.4}"#] {
        let reply = engrave(&["score", "engrave", "--ly", "--display", setting], &source);
        let pages = reply["pages"].as_array().unwrap().len();
        let printed = media_boxes(&pdf(&["score", "pdf", "--ly", "--display", setting], &source));
        assert_eq!(printed.len(), pages, "{setting}");
        if setting == "{}" {
            assert!(pages > 1, "{pages}");
        }
        for (page, mediabox) in reply["pages"].as_array().unwrap().iter().zip(&printed) {
            // Millimetres to points.
            let (w, h) = (page["width_mm"].as_f64().unwrap() * 72.0 / 25.4, page["height_mm"].as_f64().unwrap() * 72.0 / 25.4);
            // The reply rounds to 0.01 mm, which is 0.03 pt.
            assert!(mediabox[0] == 0.0 && mediabox[1] == 0.0, "{mediabox:?}");
            assert!((mediabox[2] - w).abs() < 0.05 && (mediabox[3] - h).abs() < 0.05, "{mediabox:?} {w} {h}");
        }
    }
}

#[test]
fn score_pdf_fails_like_score_engrave() {
    // A refusal by the front end: the engraver's code and message.
    let loose = SOURCE.replace("d''4-.", "d''-.");
    let r = refusal(&["score", "pdf", "--ly"], loose.as_bytes());
    assert_eq!((&r["code"], &r["at"]), (&json!("front.duration"), &json!("mel.1")));
    // The parser's refusal, non-UTF-8 input and a source over the limit.
    for (input, line) in [
        (b"\\language \"deutsch\" { c'4 }\n".to_vec(), "unsupported:language\n"),
        (b"\xff\xfe".to_vec(), "invalid_source: the source is not UTF-8\n"),
        (vec![b' '; ariolos_score::parser::MAX_SOURCE_BYTES + 1], "unsupported:too_large\n"),
    ] {
        for args in [&["score", "pdf", "--ly"][..], &["score", "pdf", "--ly", "--display", "{}"]] {
            let (code, stdout, stderr) = run(args, &input);
            assert_eq!((code, stdout.len(), stderr.as_str()), (2, 0, line), "{args:?}");
        }
    }
}
