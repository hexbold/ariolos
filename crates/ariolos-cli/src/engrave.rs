//! `ariolos score engrave --ly [--font emmentaler|bravura] [--endless] [--staff-space-mm MM]`
//! and `ariolos score engrave --ly [--font F] --display JSON`: the engraved score view on
//! stdout, engraved by `ariolos-engrave`. `ariolos score pdf --ly [--font F] [--display JSON]`:
//! the same engraving as PDF bytes. `score engrave --ly --check` draws the default view
//! and returns only its byte count as `{"bytes":N}`, including the revision and newline.
//!
//! Stdin is the LilyPond source (at most `MAX_SOURCE_BYTES`), strict Ariolos notation.
//! `score engrave` writes one line of JSON, `ariolos_engrave::app::reply`: `{"format",
//! "engraver", "font", "pages": [{"svg", "width_mm", "height_mm", "anchors", "measures"}],
//! "warnings"}`, plus `"display"` with `--display`. `--display` is a project's display setting as
//! `ariolos_core::display::ScoreDisplay` stores it (strict JSON); it gives the view and the staff
//! size, so it excludes `--endless` and `--staff-space-mm`. `score pdf` writes the PDF bytes as
//! `app::pdf` gives them (pages only, on the setting's paper; no newline is added). Any failure
//! writes no stdout, exits 2 and prints one line on stderr: `unsupported:<category>` when the
//! parser refuses the source (as `score parse`), `invalid_source` for non-UTF-8 input,
//! `unsupported_engrave: {"code", "message", "at"}` when the engraver refuses it (`front.*`, a
//! `request.*` option out of range or a bad `--display` setting, `request.display` with `at`
//! naming the key; the JSON carries the engraver's message, which says what to write instead
//! and may quote the bar it names), and `engrave_failed: <where>` when the engraver stops on an
//! internal error (a panic; only its source location, never a message).
//! Exit 4 is a stdin or stdout failure.

mod wire;

use std::{
    ffi::OsString,
    io::{self, Read, Write},
    panic::{self, AssertUnwindSafe},
    process::ExitCode,
    sync::Mutex,
};

use ariolos_core::display::{Combine, HideEmpty, ScoreDisplay};
use ariolos_engrave::app::{self, reply, Display, Refusal, Request};
use ariolos_engrave::combine::{PairSpec, Spec};
use ariolos_engrave::font::MusicFont;
use ariolos_engrave::layout::paper::Paper;
use ariolos_engrave::layout::visibility::HideEmpty as Hide;
use ariolos_engrave::Error;
use ariolos_score::parser::MAX_SOURCE_BYTES;

pub struct Options {
    /// `score pdf` instead of `score engrave`.
    pdf: bool,
    check: bool,
    request: Request,
    /// `--display`: the setting's text. It is read when the command runs, because a bad one is
    /// the engraver-style refusal (`request.display`), not an argument error.
    display: Option<String>,
}

pub fn parse(args: &[OsString]) -> Option<Options> {
    let [score, command, ly, rest @ ..] = args else {
        return None;
    };
    let pdf = match command.to_str()? {
        "engrave" => false,
        "pdf" => true,
        _ => return None,
    };
    if score != "score" || ly != "--ly" {
        return None;
    }
    if !pdf && matches!(rest, [flag] if flag == "--check") {
        return Some(Options { pdf, check: true, request: Request::default(), display: None });
    }
    let mut request = Request::default();
    let mut display = None;
    let (mut font, mut endless, mut staff) = (false, false, false);
    let mut i = 0;
    while i < rest.len() {
        let value = rest.get(i + 1).and_then(|v| v.to_str());
        match rest[i].to_str()? {
            "--font" if !font => {
                request.font = MusicFont::from_name(value?)?;
                font = true;
                i += 2;
            }
            "--display" if display.is_none() => {
                display = Some(value?.to_owned());
                i += 2;
            }
            // The PDF is always pages at the setting's size.
            "--endless" if !pdf && !endless => {
                request.endless = true;
                endless = true;
                i += 1;
            }
            "--staff-space-mm" if !pdf && !staff => {
                let mm: f32 = value?.parse().ok()?;
                // Range errors are the engraver's refusal (`request.staff_space`).
                request.staff_space_mm = Some(mm).filter(|v| v.is_finite());
                request.staff_space_mm?;
                staff = true;
                i += 2;
            }
            _ => return None,
        }
    }
    // The setting gives the view and the size itself (the engraver refuses both).
    if display.is_some() && (endless || staff) {
        return None;
    }
    Some(Options { pdf, check: false, request, display })
}

/// The engraver's display for a setting text (`ariolos-core` holds the schema and the
/// canonical form), or the refusal `request.display` with `at` naming the key.
fn display(text: &str) -> Result<Display, Error> {
    let refuse = |message: String, at: &str| {
        let error = Error::new("request.display", message);
        if at.is_empty() { error } else { error.at(at) }
    };
    let setting = ScoreDisplay::from_text(text).map_err(|e| refuse(e.message, &e.at))?;
    let paper = Paper::from_name(setting.paper.as_str())
        .ok_or_else(|| refuse("the engraver has no such paper".into(), "paper"))?;
    let hide_empty = match setting.hide_empty {
        HideEmpty::Off => Hide::Off,
        HideEmpty::AfterFirst => Hide::AfterFirst,
        HideEmpty::All => Hide::All,
    };
    Ok(Display {
        paper,
        landscape: setting.landscape,
        staff_space_mm: setting.staff_space_mm(),
        fit: setting.fit,
        endless: setting.endless,
        hide_empty,
        combine: setting.combine.as_ref().map(spec),
    })
}

/// The engraver's pairs for the core's `combine`, field by field: the two defaults differ
/// (`Spec::default()` combines nothing, `Combine::default()` is `{}`, automatic pairs).
fn spec(c: &Combine) -> Spec {
    Spec {
        auto: c.auto,
        pairs: c
            .pairs
            .iter()
            .map(|p| PairSpec { streams: p.streams.clone(), name: p.name.clone(), short: p.short.clone() })
            .collect(),
        skip: c.skip.clone(),
    }
}

fn fail(line: &str, code: u8) -> ExitCode {
    let _ = writeln!(io::stderr().lock(), "{line}");
    ExitCode::from(code)
}

/// Where the last panic happened (`file:line` from `crates/` on, else the file name), for
/// `engrave_failed`.
static LAST_PANIC: Mutex<Option<String>> = Mutex::new(None);

/// A panic hook that prints nothing and keeps only the panic's location (never its message,
/// which could quote the source), so a failure stays one stderr line.
fn quiet_panics() {
    panic::set_hook(Box::new(|info| {
        let at = info.location().map(|l| {
            // From the crate directory on, else the file name: no machine paths.
            let file = l.file();
            let short = match file.rfind("crates/") {
                Some(i) => &file[i + "crates/".len()..],
                None => file.rsplit(['/', '\\']).next().unwrap_or(file),
            };
            format!("{short}:{}", l.line())
        });
        if let Ok(mut last) = LAST_PANIC.lock() {
            *last = at;
        }
    }));
}

/// What the command writes.
enum Output {
    /// The reply: one line.
    Reply(String),
    /// Default reply length before the wire revision and newline.
    Checked(usize),
    /// The PDF bytes.
    Pdf(Vec<u8>),
}

/// The stderr line of a refusal.
fn refusal(refusal: Refusal) -> String {
    match refusal {
        Refusal::Parse(category) => format!("unsupported:{category}"),
        Refusal::Engrave(e) => {
            let body = serde_json::json!({"code": e.code, "message": e.message, "at": e.at});
            format!("unsupported_engrave: {body}")
        }
    }
}

/// The output, or the stderr line of a refusal; `None` when stdin could not be read.
fn engrave(mut options: Options) -> Option<Result<Output, String>> {
    let mut raw = Vec::new();
    io::stdin()
        .lock()
        .take(MAX_SOURCE_BYTES as u64 + 1)
        .read_to_end(&mut raw)
        .ok()?;
    if raw.len() > MAX_SOURCE_BYTES {
        return Some(Err("unsupported:too_large".into()));
    }
    let Ok(source) = String::from_utf8(raw) else {
        return Some(Err("invalid_source: the source is not UTF-8".into()));
    };
    if let Some(text) = &options.display {
        match display(text) {
            Ok(d) => options.request.display = Some(d),
            Err(e) => return Some(Err(refusal(Refusal::Engrave(e)))),
        }
    }
    quiet_panics();
    let (pdf, request) = (options.pdf, &options.request);
    let result = panic::catch_unwind(AssertUnwindSafe(|| {
        if options.check {
            app::checked_reply_len(&source).map(Output::Checked)
        } else if pdf {
            app::pdf(&source, request).map(Output::Pdf)
        } else {
            reply(&source, request).map(Output::Reply)
        }
    }));
    Some(match result {
        Ok(Ok(output)) => Ok(output),
        Ok(Err(e)) => Err(refusal(e)),
        Err(_) => {
            let at = LAST_PANIC.lock().ok().and_then(|mut l| l.take());
            Err(format!("engrave_failed: {}", at.as_deref().unwrap_or("unknown")))
        }
    })
}

pub fn run(options: Options) -> ExitCode {
    match engrave(options) {
        None => fail("runtime_failed: stdin could not be read", 4),
        Some(Err(line)) => fail(&line, 2),
        Some(Ok(output)) => {
            let mut out = io::stdout().lock();
            let written = match &output {
                Output::Reply(text) => wire::write_reply(&mut out, text, &app::engraver_version()),
                Output::Checked(len) => {
                    let bytes = len + wire::SVG_REVISION.len() + 1;
                    writeln!(out, "{}", serde_json::json!({"bytes": bytes}))
                }
                Output::Pdf(bytes) => out.write_all(bytes),
            };
            if written.and_then(|()| out.flush()).is_ok() {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(4)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn os(v: &[&str]) -> Vec<OsString> {
        v.iter().map(OsString::from).collect()
    }

    #[test]
    fn arguments_are_exact() {
        let ok = |v: &[&str]| parse(&os(v)).map(|o| o.request);
        assert_eq!(ok(&["score", "engrave", "--ly"]), Some(Request::default()));
        let r = ok(&["score", "engrave", "--ly", "--endless", "--font", "bravura", "--staff-space-mm", "2"]).unwrap();
        assert!(r.endless && r.font == MusicFont::Bravura && r.staff_space_mm == Some(2.0));
        // Out of range is the engraver's refusal, not an argument error.
        assert_eq!(ok(&["score", "engrave", "--ly", "--staff-space-mm", "9"]).unwrap().staff_space_mm, Some(9.0));
        for bad in [
            &["score", "engrave"][..],
            &["score", "engrave", "ly"],
            &["score", "engrave", "--ly", "--endless", "--endless"],
            &["score", "engrave", "--ly", "--font"],
            &["score", "engrave", "--ly", "--font", "petaluma"],
            &["score", "engrave", "--ly", "--font", "bravura", "--font", "bravura"],
            &["score", "engrave", "--ly", "--staff-space-mm", "x"],
            &["score", "engrave", "--ly", "--staff-space-mm", "NaN"],
            &["score", "engrave", "--ly", "--json"],
            &["score", "engrave", "--ly", "--check", "--check"],
            &["score", "engrave", "--ly", "--check", "--display", "{}"],
            &["score", "engrave", "--ly", "--font", "bravura", "--check"],
            &["score", "pdf", "--ly", "--check"],
            &["score", "musicxml", "--ly"],
        ] {
            assert!(parse(&os(bad)).is_none(), "{bad:?}");
        }
    }

    #[test]
    fn display_excludes_the_view_options_and_pdf_takes_only_font_and_display() {
        // The setting's text is kept as given; it is read when the command runs.
        let o = parse(&os(&["score", "engrave", "--ly", "--font", "bravura", "--display", "{}"])).unwrap();
        assert!(!o.pdf && o.display.as_deref() == Some("{}"));
        assert_eq!((o.request.endless, o.request.staff_space_mm, o.request.display), (false, None, None));
        let o = parse(&os(&["score", "pdf", "--ly"])).unwrap();
        assert!(o.pdf && o.display.is_none() && o.request == Request::default());
        let o = parse(&os(&["score", "pdf", "--ly", "--display", "{\"paper\":\"a3\"}", "--font", "bravura"])).unwrap();
        assert!(o.pdf && o.display.as_deref() == Some("{\"paper\":\"a3\"}") && o.request.font == MusicFont::Bravura);
        for bad in [
            &["score", "engrave", "--ly", "--display", "{}", "--endless"][..],
            &["score", "engrave", "--ly", "--endless", "--display", "{}"],
            &["score", "engrave", "--ly", "--display", "{}", "--staff-space-mm", "2"],
            &["score", "engrave", "--ly", "--staff-space-mm", "2", "--display", "{}"],
            &["score", "engrave", "--ly", "--display"],
            &["score", "engrave", "--ly", "--display", "{}", "--display", "{}"],
            &["score", "pdf"],
            &["score", "pdf", "ly"],
            &["score", "pdf", "--ly", "--endless"],
            &["score", "pdf", "--ly", "--staff-space-mm", "2"],
            &["score", "pdf", "--ly", "--display"],
            &["score", "pdf", "--ly", "--font", "petaluma"],
            &["score", "pdf", "--ly", "--json"],
        ] {
            assert!(parse(&os(bad)).is_none(), "{bad:?}");
        }
    }

    #[test]
    fn hiding_maps() {
        // Off is the default and maps like an absent key.
        assert_eq!(display(r#"{"hide_empty":"off","combine":null}"#).unwrap(), Display::default());
        assert_eq!(display(r#"{"hide_empty":"after_first"}"#).unwrap(), Display { hide_empty: Hide::AfterFirst, ..Display::default() });
        let d = display(r#"{"hide_empty":"all","paper":"a3"}"#).unwrap();
        assert_eq!((d.hide_empty, d.paper), (Hide::All, Paper::A3));
        // Every mode the core knows, the engraver knows by the same name.
        for mode in [HideEmpty::Off, HideEmpty::AfterFirst, HideEmpty::All] {
            let d = display(&format!(r#"{{"hide_empty":"{}"}}"#, mode.as_str())).unwrap();
            assert_eq!(d.hide_empty.name(), mode.as_str());
        }
        let e = display(r#"{"hide_empty":"sometimes"}"#).unwrap_err();
        assert_eq!((e.code, e.at.as_deref()), ("request.display", Some("hide_empty")));
    }

    #[test]
    fn combining_maps_field_by_field() {
        // `{}` is automatic pairs, `null` and an absent key are off.
        let auto = Spec { auto: true, ..Spec::default() };
        assert_eq!(display(r#"{"combine":{}}"#).unwrap(), Display { combine: Some(auto.clone()), ..Display::default() });
        assert_eq!(display(r#"{"combine":null}"#).unwrap(), Display::default());
        assert_eq!(display(r#"{"combine":{"auto":true,"pairs":[],"skip":[]}}"#).unwrap().combine, Some(auto));
        let d = display(
            r#"{"combine":{"auto":false,"pairs":[{"streams":["btb","tu"],"name":"B. Trombone, Tuba","short":"B. Tbn., Tba."},{"streams":["a","b"]}],"skip":[["hnc","hnd"]]},"hide_empty":"all","paper":"a3","fit":true}"#,
        )
        .unwrap();
        let pair = |a: &str, b: &str, name: Option<&str>, short: Option<&str>| PairSpec {
            streams: [a.into(), b.into()],
            name: name.map(Into::into),
            short: short.map(Into::into),
        };
        let want = Spec {
            auto: false,
            pairs: vec![pair("btb", "tu", Some("B. Trombone, Tuba"), Some("B. Tbn., Tba.")), pair("a", "b", None, None)],
            skip: vec![["hnc".into(), "hnd".into()]],
        };
        assert_eq!(d, Display { paper: Paper::A3, fit: true, hide_empty: Hide::All, combine: Some(want), ..Display::default() });
        // Bad values stay the core's refusals.
        for (text, at) in [
            (r#"{"combine":{"auto":"yes"}}"#, "combine.auto"),
            (r#"{"combine":{"pairs":[{"streams":["a"]}]}}"#, "combine.pairs[0].streams"),
            (r#"{"combine":{"skip":[["a","a"]]}}"#, "combine.skip[0]"),
        ] {
            let e = display(text).unwrap_err();
            assert_eq!((e.code, e.at.as_deref()), ("request.display", Some(at)), "{text}");
        }
    }

    #[test]
    fn a_setting_maps_to_the_engraver_display_or_is_refused() {
        assert_eq!(display("{}").unwrap(), Display::default());
        let d = display(r#"{"paper":"a2","staff_space_mm":1.314,"fit":true,"endless":true}"#).unwrap();
        assert_eq!(d, Display { paper: Paper::A2, staff_space_mm: 1.31, fit: true, endless: true, ..Display::default() });
        // Every paper the core knows, the engraver knows too.
        assert_eq!(ariolos_core::display::Paper::ALL.map(|p| p.as_str()), Paper::ALL.map(|p| p.name()));
        for paper in Paper::ALL {
            let name = paper.name();
            let d = display(&format!(r#"{{"paper":"{name}"}}"#)).unwrap();
            assert_eq!((d.paper, d.landscape), (paper, false));
            let d = display(&format!(r#"{{"paper":"{name}","landscape":true}}"#)).unwrap();
            assert_eq!((d.paper, d.landscape), (paper, true));
        }
        for (text, at) in [
            (r#"{"colour":"red"}"#, Some("colour")),
            (r#"{"hide_empty":"sometimes"}"#, Some("hide_empty")),
            (r#"{"combine":[]}"#, Some("combine")),
            (r#"{"combine":{"pairs":[{"streams":["a","a"]}]}}"#, Some("combine.pairs[0].streams")),
            (r#"{"paper":"letterhead"}"#, Some("paper")),
            (r#"{"staff_space_mm":0.99}"#, Some("staff_space_mm")),
            (r#"{"fit":"yes"}"#, Some("fit")),
            ("[]", None),
            ("not json", None),
            ("", None),
            (r#"{"fit":true,"fit":false}"#, None),
        ] {
            let e = display(text).unwrap_err();
            assert_eq!((e.code, e.at.as_deref()), ("request.display", at), "{text}");
            assert!(!e.message.is_empty(), "{text}");
        }
    }
}
