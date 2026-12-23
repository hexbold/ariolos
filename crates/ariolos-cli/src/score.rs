//! `ariolos score parse [--full]`: LilyPond on stdin to the score model on stdout, and the
//! read modes on the same input: `score parse --slices` and `--parts` ([`reads`]) and
//! `score check --ly` ([`check`]).
//!
//! Plain output is the model as canonical JSON (sorted keys, compact). `--full` wraps it with
//! the rest of the parse: `{"findings", "model", "positions", "score_end"}`. A refused source
//! exits 2 with `unsupported:<category>` on stderr; the read modes answer a refused source in
//! their JSON instead. Every mode refuses a source over `MAX_SOURCE_BYTES`
//! (`unsupported:too_large`) or not UTF-8 (`invalid_source`) with exit 2; errors never echo the
//! source.

use std::{
    ffi::OsString,
    io::{self, Read, Write},
    process::ExitCode,
};

use ariolos_score::parser::MAX_SOURCE_BYTES;

// The read modes of this command.
#[path = "check.rs"]
mod check;
#[path = "reads.rs"]
mod reads;
#[path = "slices.rs"]
pub mod slices;

/// The mode of one run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Options {
    Model { full: bool },
    Slices,
    Parts,
    Check,
}

pub fn parse(args: &[OsString]) -> Option<Options> {
    let words: Vec<&str> = args.iter().map(|arg| arg.to_str()).collect::<Option<_>>()?;
    match words.as_slice() {
        ["score", "parse"] => Some(Options::Model { full: false }),
        ["score", "parse", "--full"] => Some(Options::Model { full: true }),
        ["score", "parse", "--slices"] => Some(Options::Slices),
        ["score", "parse", "--parts"] => Some(Options::Parts),
        ["score", "check", "--ly"] => Some(Options::Check),
        _ => None,
    }
}

fn refuse(token: &str, code: u8) -> ExitCode {
    let _ = writeln!(io::stderr().lock(), "{token}");
    ExitCode::from(code)
}

fn render(parsed: ariolos_score::parser::Parsed, full: bool) -> Option<String> {
    let model = parsed.score.to_canonical_json().ok()?;
    if !full {
        return Some(model + "\n");
    }
    let findings = serde_json::to_string(&parsed.findings).ok()?;
    let positions = serde_json::to_string(&parsed.positions).ok()?;
    let score_end = serde_json::to_string(&parsed.score_end).ok()?;
    Some(format!(
        "{{\"findings\":{findings},\"model\":{model},\"positions\":{positions},\"score_end\":{score_end}}}\n"
    ))
}

fn write(text: &str) -> ExitCode {
    let mut out = io::stdout().lock();
    match out.write_all(text.as_bytes()).and_then(|()| out.flush()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => refuse("runtime_failed", 4),
    }
}

fn read_source() -> Result<String, ExitCode> {
    let mut raw = Vec::new();
    if io::stdin()
        .lock()
        .take(MAX_SOURCE_BYTES as u64 + 1)
        .read_to_end(&mut raw)
        .is_err()
    {
        return Err(refuse("runtime_failed", 4));
    }
    if raw.len() > MAX_SOURCE_BYTES {
        return Err(refuse("unsupported:too_large", 2));
    }
    String::from_utf8(raw).map_err(|_| refuse("invalid_source", 2))
}

pub fn run(options: Options) -> ExitCode {
    let source = match read_source() {
        Ok(source) => source,
        Err(code) => return code,
    };
    let reply = match options {
        Options::Model { full } => {
            return match ariolos_score::parse_detailed(&source) {
                Ok(parsed) => match render(parsed, full) {
                    Some(text) => write(&text),
                    None => refuse("runtime_failed", 4),
                },
                Err(e) => refuse(&e.to_string(), 2),
            };
        }
        Options::Slices => reads(|| reads::slices_reply(&source)),
        Options::Parts => reads(|| reads::parts_reply(&source)),
        Options::Check => {
            std::panic::set_hook(Box::new(|_| {}));
            check::verdict(&source)
        }
    };
    match reply {
        Some(value) => write(&(value.to_string() + "\n")),
        None => refuse(check::FAILED.1, check::FAILED.0),
    }
}

/// A read reply, `None` when the reader panicked (no panic text reaches stderr).
fn reads(reply: impl FnOnce() -> serde_json::Value) -> Option<serde_json::Value> {
    std::panic::set_hook(Box::new(|_| {}));
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(reply)).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn score_parse_arguments_are_exact() {
        let os = |v: &[&str]| v.iter().map(OsString::from).collect::<Vec<_>>();
        assert_eq!(
            parse(&os(&["score", "parse"])),
            Some(Options::Model { full: false })
        );
        assert_eq!(
            parse(&os(&["score", "parse", "--full"])),
            Some(Options::Model { full: true })
        );
        assert_eq!(
            parse(&os(&["score", "parse", "--slices"])),
            Some(Options::Slices)
        );
        assert_eq!(
            parse(&os(&["score", "parse", "--parts"])),
            Some(Options::Parts)
        );
        assert_eq!(
            parse(&os(&["score", "check", "--ly"])),
            Some(Options::Check)
        );
        for bad in [
            &["score"][..],
            &["score", "print"],
            &["score", "parse", "--json"],
            &["score", "parse", "--full", "--full"],
            &["score", "parse", "--slices", "--parts"],
            &["score", "check"],
            &["score", "check", "--ly", "--full"],
        ] {
            assert!(parse(&os(bad)).is_none());
        }
    }
}
