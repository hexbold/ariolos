//! `ariolos score import`: a MusicXML, MIDI or LilyPond file to barwise LilyPond with the
//! import report (`ariolos-import` and `ariolos-lyimport`, always at sounding pitch).
//!
//! The forms:
//!
//! - `score import --musicxml [--instruments JSON] [--title TEXT] [--source-label MusicXML|MIDI]
//!   [--track-names] [--source-notes] [--check-midi /absolute/file.mid]`: stdin is the file
//!   (.musicxml, .xml or .mxl; the content decides, at most `MAX_INPUT_BYTES`). Output is one
//!   line of compact JSON with sorted keys: `bar_starts`, `parts`, `report`, `staff_parts`,
//!   `stats`, `text`, `title`, plus `source_notes` with `--source-notes` and `check` (the note
//!   check against that MIDI file, LilyPond's MIDI of `text`) with `--check-midi`.
//! - `score import --midi [--instruments JSON] [--title TEXT] [--source-notes]
//!   [--check-midi /absolute/file.mid] [--explain]`: stdin is a MIDI file (SMF, RIFF RMID or
//!   MacBinary-wrapped SMF, at most `MAX_MIDI_BYTES`), read by `ariolos_import::midi`.
//!   The same output plus the `midi` object (`{format, ppq, situation, parts, tempo_bpm, meter,
//!   key, ariolos_marker}`); `--explain` writes the importer's decisions on stderr (for
//!   debugging). `--musicxml`, `--source-label` and `--track-names` with `--midi` are
//!   `invalid_options`; MusicXML bytes are `bad_file`.
//! - `score import --ly [--title TEXT]`: stdin is a LilyPond file (UTF-8, at most
//!   `ariolos_lyimport::MAX_INPUT_BYTES`), converted to strict Ariolos notation by
//!   `ariolos-lyimport`. Exit 0: one line of compact JSON with sorted keys, `bar_starts`,
//!   `check` (`{"engravable", "notation": "same", "sound": "same"}`), `parts`, `report`
//!   (`ly.*` codes), `staff_parts`, `stats`, `text`, `title`, `warnings`. Exit 3: the file is
//!   refused, stdout `{"refusals": [{"at", "code", "line"}]}` (at most 20; never input text).
//!   Exit 2 as below (`bad_file`, `too_large`, `empty`, `internal`, `invalid_options`).
//! - `score import --catalogue`: the instrument catalogue as JSON.
//! - `score import --sniff`: `{"kind": "midi" | "mxl" | "musicxml" | "ly" | null}` for stdin
//!   (at most `MAX_INPUT_BYTES` too); `midi` for every file the MIDI import opens or refuses
//!   with its reason (`midi::sniff_midi`: SMF, RMID, MacBinary, MIDI 2.0 clip), `ly`
//!   (`ariolos_lyimport::sniff`) only when the MusicXML import's own sniff found nothing, or
//!   found a `<score-partwise>` tag in a file that does not start with markup and reads as
//!   LilyPond (the tag in a `%` comment).
//!
//! Any failure writes no stdout, exits 2 and prints one line on stderr, `<code>: <fixed
//! message>`: an ImportFailure code (`bad_file`, `too_large`, `empty`, `internal`),
//! `invalid_options` or `midi_unreadable`. Messages never contain input text. Exit 4 is a
//! stdin or stdout failure.

use std::{
    ffi::OsString,
    io::{self, Read, Write},
    path::PathBuf,
    process::ExitCode,
};

use ariolos_import::{MAX_INPUT_BYTES, MAX_MIDI_BYTES, MAX_OPTION_BYTES};

pub enum Options {
    Musicxml(Request),
    Midi(Request),
    Ly(LyRequest),
    Catalogue,
    Sniff,
}

pub struct LyRequest {
    /// The import options, or the refused option value's message.
    options: Result<ariolos_lyimport::Options, &'static str>,
}

pub struct Request {
    /// The import options, or the first refused option value.
    options: Result<ariolos_import::Options, &'static str>,
    source_notes: bool,
    check_midi: Option<PathBuf>,
    /// `--explain` (MIDI only).
    explain: bool,
}

pub fn parse(args: &[OsString]) -> Option<Options> {
    let [score, import, rest @ ..] = args else {
        return None;
    };
    if score != "score" || import != "import" {
        return None;
    }
    match rest {
        [flag] if flag == "--catalogue" => Some(Options::Catalogue),
        [flag] if flag == "--sniff" => Some(Options::Sniff),
        [flag, more @ ..] if flag == "--musicxml" => {
            parse_request(more, false).map(Options::Musicxml)
        }
        [flag, more @ ..] if flag == "--midi" => parse_request(more, true).map(Options::Midi),
        [flag, more @ ..] if flag == "--ly" => parse_ly(more).map(Options::Ly),
        _ => None,
    }
}

/// `--ly` takes only `--title TEXT`, at most once.
fn parse_ly(args: &[OsString]) -> Option<LyRequest> {
    let mut opts = ariolos_lyimport::Options::default();
    match args {
        [] => {}
        [flag, value] if flag == "--title" => match value.to_str() {
            Some(t) if t.len() <= MAX_OPTION_BYTES => opts.title = Some(t.to_string()),
            _ => {
                return Some(LyRequest {
                    options: Err("an option value is too large or not UTF-8"),
                })
            }
        },
        _ => return None,
    }
    Some(LyRequest { options: Ok(opts) })
}

/// The options after `--musicxml`, or after `--midi` when `midi`. With `--midi`, the
/// MusicXML-only options and `--musicxml` itself are refused (`invalid_options`), as is `--midi`
/// after `--musicxml`; `--explain` is a MIDI option only.
fn parse_request(args: &[OsString], midi: bool) -> Option<Request> {
    const NOT_WITH_MIDI: &str = "--midi excludes --musicxml, --source-label and --track-names";
    let mut opts = ariolos_import::Options::default();
    let mut refused: Option<&'static str> = None;
    let mut seen: Vec<&str> = Vec::new();
    let mut source_notes = false;
    let mut check_midi = None;
    let mut explain = false;
    let mut i = 0;
    while i < args.len() {
        let flag = args[i].to_str()?;
        if seen.contains(&flag) {
            return None;
        }
        let takes_value = matches!(
            flag,
            "--instruments" | "--title" | "--source-label" | "--check-midi"
        );
        let value = if takes_value {
            Some(args.get(i + 1)?)
        } else {
            None
        };
        let text = value.map(|v| v.to_str().filter(|t| t.len() <= MAX_OPTION_BYTES));
        let mut refuse = |message: &'static str| {
            refused.get_or_insert(message);
        };
        match (flag, text) {
            ("--source-label", Some(_)) | ("--track-names" | "--musicxml", None) if midi => {
                refuse(NOT_WITH_MIDI)
            }
            ("--midi", None) if !midi => refuse(NOT_WITH_MIDI),
            ("--explain", None) if midi => explain = true,
            ("--instruments", Some(Some(t))) => {
                match serde_json::from_str::<std::collections::BTreeMap<String, String>>(t) {
                    Ok(map) => opts.instruments = map,
                    Err(_) => refuse("the instruments are not a JSON object of names"),
                }
            }
            ("--title", Some(Some(t))) => opts.default_title = Some(t.to_string()),
            ("--source-label", Some(Some(t))) if t == "MusicXML" || t == "MIDI" => {
                opts.source_label = t.to_string()
            }
            ("--source-label", Some(_)) => refuse("the source label is MusicXML or MIDI"),
            ("--check-midi", Some(_)) => {
                let path = PathBuf::from(value?);
                if path.is_absolute() {
                    check_midi = Some(path);
                } else {
                    refuse("the MIDI path is not absolute");
                }
            }
            ("--instruments" | "--title", Some(None)) => {
                refuse("an option value is too large or not UTF-8")
            }
            ("--track-names", None) => opts.track_names = true,
            ("--source-notes", None) => source_notes = true,
            _ => return None,
        }
        seen.push(flag);
        i += if takes_value { 2 } else { 1 };
    }
    Some(Request {
        options: match refused {
            Some(message) => Err(message),
            None => Ok(opts),
        },
        source_notes,
        check_midi,
        explain,
    })
}

fn fail(line: &str, code: u8) -> ExitCode {
    let _ = writeln!(io::stderr().lock(), "{line}");
    ExitCode::from(code)
}

/// At most `limit + 1` bytes of stdin; `None` when it could not be read.
fn read_stdin(limit: usize) -> Option<Vec<u8>> {
    let mut raw = Vec::new();
    io::stdin()
        .lock()
        .take(limit as u64 + 1)
        .read_to_end(&mut raw)
        .ok()?;
    Some(raw)
}

fn write_line(text: &str) -> ExitCode {
    write_line_exit(text, 0)
}

/// `text` and a newline on stdout, then exit `code` (4 when stdout fails).
fn write_line_exit(text: &str, code: u8) -> ExitCode {
    let mut out = io::stdout().lock();
    if out
        .write_all(text.as_bytes())
        .and_then(|()| out.write_all(b"\n"))
        .and_then(|()| out.flush())
        .is_ok()
    {
        ExitCode::from(code)
    } else {
        ExitCode::from(4)
    }
}

/// `score import --ly`: exit 0 with the reply, 3 with the refusals, 2 with one stderr line.
fn run_ly(request: LyRequest) -> ExitCode {
    let opts = match request.options {
        Ok(opts) => opts,
        Err(message) => return fail(&format!("invalid_options: {message}"), 2),
    };
    let Some(raw) = read_stdin(ariolos_lyimport::MAX_INPUT_BYTES) else {
        return fail("runtime_failed: stdin could not be read", 4);
    };
    ariolos_import::install_quiet_panic_hook();
    match ariolos_lyimport::import_ly_bytes(&raw, &opts) {
        Ok(res) => write_line(&ariolos_lyimport::json::reply(&res)),
        Err(ariolos_lyimport::LyError::Refused(issues)) => {
            write_line_exit(&ariolos_lyimport::json::refusals(&issues), 3)
        }
        Err(ariolos_lyimport::LyError::Failed(failure)) => fail(&failure.to_string(), 2),
    }
}

/// The first byte after a UTF-8 byte order mark and whitespace is `<` (an XML declaration,
/// comment or element).
fn starts_with_markup(raw: &[u8]) -> bool {
    let body = raw.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(raw);
    body.iter().find(|b| !b.is_ascii_whitespace()) == Some(&b'<')
}

/// The MIDI file to check against, or the stderr line.
fn read_midi(path: &PathBuf) -> Result<Vec<u8>, String> {
    let file = std::fs::File::open(path)
        .map_err(|_| "midi_unreadable: the MIDI file could not be opened".to_string())?;
    let mut raw = Vec::new();
    file.take(MAX_MIDI_BYTES as u64 + 1)
        .read_to_end(&mut raw)
        .map_err(|_| "midi_unreadable: the MIDI file could not be read".to_string())?;
    if raw.len() > MAX_MIDI_BYTES {
        return Err("midi_unreadable: the MIDI file is too large".to_string());
    }
    Ok(raw)
}

pub fn run(options: Options) -> ExitCode {
    let (request, midi) = match options {
        Options::Catalogue => return write_line(&ariolos_import::output::catalogue_json()),
        Options::Sniff => {
            let Some(raw) = read_stdin(MAX_INPUT_BYTES) else {
                return fail("runtime_failed: stdin could not be read", 4);
            };
            // the same input cap as the import
            if raw.len() > MAX_INPUT_BYTES {
                return fail("too_large: the file is too large", 2);
            }
            let kind = if ariolos_import::midi::sniff_midi(&raw) {
                Some("midi")
            } else {
                match ariolos_import::container::sniff(&raw) {
                    // `<score-partwise>` in a LilyPond comment: MusicXML starts with markup.
                    Some("musicxml")
                        if !starts_with_markup(&raw) && ariolos_lyimport::sniff::sniff(&raw) =>
                    {
                        Some("ly")
                    }
                    kind => kind,
                }
            }
            .or_else(|| ariolos_lyimport::sniff::sniff(&raw).then_some("ly"));
            return write_line(&ariolos_import::output::sniff_json(kind));
        }
        Options::Ly(request) => return run_ly(request),
        Options::Musicxml(request) => (request, false),
        Options::Midi(request) => (request, true),
    };
    let opts = match request.options {
        Ok(opts) => opts,
        Err(message) => return fail(&format!("invalid_options: {message}"), 2),
    };
    let limit = if midi {
        MAX_MIDI_BYTES
    } else {
        MAX_INPUT_BYTES
    };
    let Some(raw) = read_stdin(limit) else {
        return fail("runtime_failed: stdin could not be read", 4);
    };
    ariolos_import::install_quiet_panic_hook();
    if raw.len() > limit {
        return fail("too_large: the file is too large", 2);
    }
    let imported = if midi {
        let midi_opts = ariolos_import::MidiOptions {
            instruments: opts.instruments,
            default_title: opts.default_title,
            explain: request.explain,
        };
        ariolos_import::read_midi(&raw, &midi_opts).map(|m| (m.result, Some((m.midi, m.analysis))))
    } else {
        ariolos_import::read_musicxml(&raw, &opts).map(|res| (res, None))
    };
    let (res, midi_info) = match imported {
        Ok(imported) => imported,
        Err(failure) => return fail(&failure.to_string(), 2),
    };
    let check = match &request.check_midi {
        None => None,
        Some(path) => {
            let midi = match read_midi(path) {
                Ok(midi) => midi,
                Err(line) => return fail(&line, 2),
            };
            // a panic in the check (a bug) is `internal` too
            match ariolos_import::catch(|| Ok(ariolos_import::check::check_import(&res, &midi))) {
                Ok(Ok(check)) => Some(check),
                Ok(Err(e)) => return fail(&e.to_string(), 2),
                Err(failure) => return fail(&failure.to_string(), 2),
            }
        }
    };
    let line = match &midi_info {
        None => ariolos_import::output::result_json(&res, request.source_notes, check.as_ref()),
        Some((info, analysis)) => {
            if request.explain {
                let _ = io::stderr()
                    .lock()
                    .write_all(ariolos_import::midi::explain_text(analysis).as_bytes());
            }
            ariolos_import::output::midi_result_json(
                &res,
                info,
                request.source_notes,
                check.as_ref(),
            )
        }
    };
    write_line(&line)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIDI: &str = if cfg!(windows) {
        r"C:\abs\lily.midi"
    } else {
        "/abs/lily.midi"
    };

    #[test]
    fn arguments_are_exact() {
        let os = |v: &[&str]| v.iter().map(OsString::from).collect::<Vec<_>>();
        assert!(matches!(
            parse(&os(&["score", "import", "--catalogue"])),
            Some(Options::Catalogue)
        ));
        assert!(matches!(
            parse(&os(&["score", "import", "--sniff"])),
            Some(Options::Sniff)
        ));
        let Some(Options::Musicxml(full)) = parse(&os(&[
            "score",
            "import",
            "--musicxml",
            "--instruments",
            "{\"P1\": \"flute\"}",
            "--title",
            "My piece",
            "--source-label",
            "MIDI",
            "--track-names",
            "--source-notes",
            "--check-midi",
            MIDI,
        ])) else {
            panic!("full request refused");
        };
        let opts = full.options.unwrap();
        assert_eq!(opts.instruments["P1"], "flute");
        assert_eq!(opts.default_title.as_deref(), Some("My piece"));
        assert_eq!(opts.source_label, "MIDI");
        assert!(opts.track_names && full.source_notes);
        assert_eq!(full.check_midi, Some(PathBuf::from(MIDI)));
        for refused in [
            &["score", "import", "--musicxml", "--instruments", "[1]"][..],
            &["score", "import", "--musicxml", "--source-label", "Finale"],
            &["score", "import", "--musicxml", "--check-midi", "rel.midi"],
        ] {
            let Some(Options::Musicxml(r)) = parse(&os(refused)) else {
                panic!("{refused:?} not parsed");
            };
            assert!(r.options.is_err() || r.check_midi.is_none());
        }
        for bad in [
            &["score", "import"][..],
            &["score", "import", "--json"],
            &["score", "import", "--catalogue", "--sniff"],
            &[
                "score",
                "import",
                "--musicxml",
                "--track-names",
                "--track-names",
            ],
            &["score", "import", "--musicxml", "--title"],
            &["score", "import", "--musicxml", "--unknown"],
            &["score", "parse"],
        ] {
            assert!(parse(&os(bad)).is_none(), "{bad:?}");
        }
    }

    #[test]
    fn midi_arguments_are_exact() {
        let os = |v: &[&str]| v.iter().map(OsString::from).collect::<Vec<_>>();
        let Some(Options::Midi(full)) = parse(&os(&[
            "score",
            "import",
            "--midi",
            "--explain",
            "--instruments",
            "{\"P2\": \"cello\"}",
            "--title",
            "Song",
            "--source-notes",
            "--check-midi",
            MIDI,
        ])) else {
            panic!("full MIDI request refused");
        };
        let opts = full.options.unwrap();
        assert_eq!(opts.instruments["P2"], "cello");
        assert_eq!(opts.default_title.as_deref(), Some("Song"));
        assert!(full.explain && full.source_notes);
        assert_eq!(full.check_midi, Some(PathBuf::from(MIDI)));
        // MusicXML-only options are refused with --midi (invalid_options), in either order
        for refused in [
            &["score", "import", "--midi", "--musicxml"][..],
            &["score", "import", "--midi", "--source-label", "MIDI"],
            &["score", "import", "--midi", "--track-names"],
        ] {
            let Some(Options::Midi(r)) = parse(&os(refused)) else {
                panic!("{refused:?} not parsed");
            };
            assert!(r.options.is_err(), "{refused:?}");
        }
        let Some(Options::Musicxml(r)) = parse(&os(&["score", "import", "--musicxml", "--midi"]))
        else {
            panic!("--musicxml --midi not parsed");
        };
        assert!(r.options.is_err());
        for bad in [
            &["score", "import", "--musicxml", "--explain"][..],
            &["score", "import", "--midi", "--explain", "--explain"],
            &["score", "import", "--midi", "--source-label"],
            &["score", "import", "--midi", "file.mid"],
        ] {
            assert!(parse(&os(bad)).is_none(), "{bad:?}");
        }
    }

    #[test]
    fn ly_arguments_are_exact() {
        let os = |v: &[&str]| v.iter().map(OsString::from).collect::<Vec<_>>();
        let ly = |v: &[&str]| match parse(&os(v)) {
            Some(Options::Ly(r)) => Some(r.options),
            _ => None,
        };
        assert_eq!(
            ly(&["score", "import", "--ly"]),
            Some(Ok(Default::default()))
        );
        let titled = ly(&["score", "import", "--ly", "--title", "Song"])
            .unwrap()
            .unwrap();
        assert_eq!(titled.title.as_deref(), Some("Song"));
        let long = "x".repeat(MAX_OPTION_BYTES + 1);
        assert!(ly(&["score", "import", "--ly", "--title", &long])
            .unwrap()
            .is_err());
        for bad in [
            &["score", "import", "--ly", "--title"][..],
            &["score", "import", "--ly", "--title", "a", "--title", "b"],
            &["score", "import", "--ly", "--source-notes"],
            &["score", "import", "--ly", "--musicxml"],
            &["score", "import", "ly"],
        ] {
            assert!(ly(bad).is_none(), "{bad:?}");
        }
    }
}
