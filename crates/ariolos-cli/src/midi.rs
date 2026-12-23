//! `ariolos score midi --ly [--json] [--options JSON]`: playback MIDI from LilyPond source.
//!
//! Stdin is the LilyPond source (at most `MAX_SOURCE_BYTES`), lexed, parsed and interpreted
//! as `score musicxml --ly` reads it.
//! Plain output is the Standard MIDI File; `--json` writes `{"midi": "<base64>", "bar_map":
//! {...}}`. `--options` takes the performance strengths as one JSON object (at most
//! `ariolos_midi::MAX_OPTIONS_BYTES`, see `ariolos_midi::Performance::from_json`). Any failure
//! writes no stdout, exits 2 and prints one line on stderr: `invalid_options: <fixed message>`
//! for refused options, `unsupported:<category>` when the parser refuses the source,
//! `invalid_source` for non-UTF-8 input, otherwise `<code>: <fixed message>`
//! (`unsupported_score`, `export_limit`). Messages never contain source or option text. Exit 4
//! is a stdin or stdout failure.

use std::{
    ffi::OsString,
    io::{self, Read, Write},
    process::ExitCode,
};

use ariolos_midi::{Performance, MAX_OPTIONS_BYTES};
use ariolos_score::parser::MAX_SOURCE_BYTES;

pub struct Options {
    json: bool,
    performance: Result<Performance, &'static str>,
}

pub fn parse(args: &[OsString]) -> Option<Options> {
    let [score, midi, ly, rest @ ..] = args else {
        return None;
    };
    if score != "score" || midi != "midi" || ly != "--ly" {
        return None;
    }
    let mut json = false;
    let mut performance = None;
    let mut i = 0;
    while i < rest.len() {
        if rest[i] == "--json" && !json {
            json = true;
            i += 1;
        } else if rest[i] == "--options" && performance.is_none() {
            let value = rest.get(i + 1)?;
            performance = Some(match value.to_str() {
                Some(text) if text.len() <= MAX_OPTIONS_BYTES => Performance::from_json(text),
                Some(_) => Err("the options are too large"),
                None => Err("the options are not UTF-8"),
            });
            i += 2;
        } else {
            return None;
        }
    }
    Some(Options {
        json,
        performance: performance.unwrap_or_else(|| Ok(Performance::default())),
    })
}

fn fail(line: &str, code: u8) -> ExitCode {
    let _ = writeln!(io::stderr().lock(), "{line}");
    ExitCode::from(code)
}

pub fn run(options: Options) -> ExitCode {
    let performance = match options.performance {
        Ok(p) => p,
        Err(message) => return fail(&format!("invalid_options: {message}"), 2),
    };
    let mut raw = Vec::new();
    if io::stdin()
        .lock()
        .take(MAX_SOURCE_BYTES as u64 + 1)
        .read_to_end(&mut raw)
        .is_err()
    {
        return fail("runtime_failed: stdin could not be read", 4);
    }
    if raw.len() > MAX_SOURCE_BYTES {
        return fail("unsupported:too_large", 2);
    }
    let Ok(source) = String::from_utf8(raw) else {
        return fail("invalid_source: the source is not UTF-8", 2);
    };
    let opts = ariolos_midi::Options::expressive(performance);
    let rendered = match ariolos_midi::render_source_with(&source, &opts) {
        Ok(r) => r,
        Err(e) => return fail(&e.to_string(), 2),
    };
    let bytes = if options.json {
        let mut text = ariolos_midi::envelope(&rendered).into_bytes();
        text.push(b'\n');
        text
    } else {
        rendered.midi
    };
    let mut out = io::stdout().lock();
    if out.write_all(&bytes).and_then(|()| out.flush()).is_ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(4)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_are_exact() {
        let os = |v: &[&str]| v.iter().map(OsString::from).collect::<Vec<_>>();
        assert!(parse(&os(&["score", "midi", "--ly"])).is_some_and(|o| !o.json));
        assert!(parse(&os(&["score", "midi", "--ly", "--json"])).is_some_and(|o| o.json));
        let with = parse(&os(&[
            "score",
            "midi",
            "--ly",
            "--options",
            "{\"fermatas\": 2}",
            "--json",
        ]))
        .unwrap();
        assert!(with.json);
        assert_eq!(with.performance.unwrap().fermatas, 2.0);
        let bad = parse(&os(&["score", "midi", "--ly", "--options", "{\"x\": 1}"])).unwrap();
        assert!(bad.performance.is_err());
        for bad in [
            &["score", "midi"][..],
            &["score", "midi", "--json"],
            &["score", "midi", "--json", "--ly"],
            &["score", "midi", "--ly", "--ly"],
            &["score", "midi", "--ly", "--json", "--json"],
            &["score", "midi", "--ly", "--options"],
            &[
                "score",
                "midi",
                "--ly",
                "--options",
                "{}",
                "--options",
                "{}",
            ],
            &["score", "musicxml", "--ly"],
        ] {
            assert!(parse(&os(bad)).is_none());
        }
    }
}
