//! `ariolos score musicxml [--ly]`: MusicXML and its source map on stdout.
//!
//! Without `--ly`, stdin is one JSON object
//! `{"model": <score model>, "source": "<LilyPond text>"?, "positions": [[pointer, offset], ...]?}`
//! (positions as `ariolos score parse --full` reports them; they need the source). With `--ly`,
//! stdin is the LilyPond source itself, lexed, parsed and exported. Output is
//! `{"musicxml": "<document>", "srcmap": {...}}`. Any failure writes no stdout, exits 2 and
//! prints one line on stderr: `unsupported:<category>` when the parser refuses the source
//! (as `score parse`), otherwise `<code>: <fixed message>`. Messages never contain source or
//! model text. Exit 4 is a stdin or stdout failure.

use std::{
    ffi::OsString,
    io::{self, Read, Write},
    process::ExitCode,
};

use ariolos_score::parser::MAX_SOURCE_BYTES;

pub enum Input {
    /// A JSON request carrying the model.
    Model,
    /// LilyPond source text.
    Ly,
}

pub fn parse(args: &[OsString]) -> Option<Input> {
    match args {
        [score, musicxml] if score == "score" && musicxml == "musicxml" => Some(Input::Model),
        [score, musicxml, ly] if score == "score" && musicxml == "musicxml" && ly == "--ly" => {
            Some(Input::Ly)
        }
        _ => None,
    }
}

fn fail(line: &str, code: u8) -> ExitCode {
    let _ = writeln!(io::stderr().lock(), "{line}");
    ExitCode::from(code)
}

/// The response text, or the stderr line of a refusal; `None` when stdin could not be read.
fn export(input: Input) -> Option<Result<String, String>> {
    let limit = match input {
        Input::Model => ariolos_musicxml::MAX_REQUEST_BYTES,
        Input::Ly => MAX_SOURCE_BYTES,
    };
    let mut raw = Vec::new();
    io::stdin()
        .lock()
        .take(limit as u64 + 1)
        .read_to_end(&mut raw)
        .ok()?;
    Some(match input {
        Input::Model => ariolos_musicxml::export_request(&raw).map_err(|e| e.to_string()),
        Input::Ly if raw.len() > MAX_SOURCE_BYTES => Err("unsupported:too_large".into()),
        Input::Ly => match String::from_utf8(raw) {
            Ok(source) => ariolos_musicxml::export_source(&source).map_err(|e| e.to_string()),
            Err(_) => Err("invalid_source: the source is not UTF-8".into()),
        },
    })
}

pub fn run(input: Input) -> ExitCode {
    match export(input) {
        None => fail("runtime_failed: stdin could not be read", 4),
        Some(Err(line)) => fail(&line, 2),
        Some(Ok(text)) => {
            let mut out = io::stdout().lock();
            if out
                .write_all(text.as_bytes())
                .and_then(|()| out.write_all(b"\n"))
                .and_then(|()| out.flush())
                .is_ok()
            {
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

    #[test]
    fn arguments_are_exact() {
        let os = |v: &[&str]| v.iter().map(OsString::from).collect::<Vec<_>>();
        assert!(matches!(
            parse(&os(&["score", "musicxml"])),
            Some(Input::Model)
        ));
        assert!(matches!(
            parse(&os(&["score", "musicxml", "--ly"])),
            Some(Input::Ly)
        ));
        for bad in [
            &["score"][..],
            &["score", "musicxml", "--json"],
            &["score", "musicxml", "--ly", "--ly"],
            &["score", "musicxml", "ly"],
            &["score", "parse"],
        ] {
            assert!(parse(&os(bad)).is_none());
        }
    }
}
