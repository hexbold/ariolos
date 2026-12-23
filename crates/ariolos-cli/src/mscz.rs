//! `ariolos score mscz --ly [--muse-sounds [--list]]`: LilyPond source on stdin to a MuseScore
//! file on stdout, through the MusicXML export. `--muse-sounds` gives every part its Muse Sound.
//! With `--list` no file is written but one line of JSON with the sound of each part, `null`
//! for MuseScore's own MS Basic.
use std::io::{self, Read, Write};
use std::process::ExitCode;

use ariolos_score::parser::MAX_SOURCE_BYTES;

#[derive(Clone, Copy)]
pub enum Output {
    Plain,
    MuseSounds,
    List,
}

pub fn parse(args: &[&str]) -> Option<Output> {
    match args {
        ["score", "mscz", "--ly"] => Some(Output::Plain),
        ["score", "mscz", "--ly", "--muse-sounds"] => Some(Output::MuseSounds),
        ["score", "mscz", "--ly", "--muse-sounds", "--list"] => Some(Output::List),
        _ => None,
    }
}

fn list(musicxml: &[u8]) -> Result<Vec<u8>, ariolos_mscz::Refusal> {
    let rows: Vec<_> = ariolos_mscz::muse_sounds(musicxml)?
        .into_iter()
        .map(|a| {
            serde_json::json!({
                "part": a.part,
                "instrument": a.instrument_id,
                "sound": a.sound.map(|s| s.name),
                "pack": a.sound.map(|s| s.pack),
            })
        })
        .collect();
    Ok(format!("{}\n", serde_json::Value::from(rows)).into_bytes())
}

fn export(bytes: &[u8], output: Output) -> Result<Vec<u8>, String> {
    if bytes.len() > MAX_SOURCE_BYTES {
        return Err("unsupported:too_large".into());
    }
    let source = std::str::from_utf8(bytes).map_err(|_| "invalid_source")?;
    let response = ariolos_musicxml::export_source(source).map_err(|e| e.to_string())?;
    #[derive(serde::Deserialize)]
    struct Export {
        musicxml: String,
    }
    let data: Export = serde_json::from_str(&response).map_err(|_| "runtime_failed: export")?;
    let xml = data.musicxml.as_bytes();
    match output {
        Output::Plain => ariolos_mscz::convert(xml),
        Output::MuseSounds => ariolos_mscz::convert_with_muse_sounds(xml),
        Output::List => list(xml),
    }
    .map_err(|e| format!("unsupported_mscz:{e}"))
}

pub fn run(output: Output) -> ExitCode {
    let mut bytes = vec![];
    if io::stdin()
        .lock()
        .take(MAX_SOURCE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .is_err()
    {
        return ExitCode::from(4);
    }
    match export(&bytes, output) {
        Ok(data) => {
            let mut out = io::stdout().lock();
            match out.write_all(&data).and_then(|_| out.flush()) {
                Ok(()) => ExitCode::SUCCESS,
                Err(_) => ExitCode::from(4),
            }
        }
        Err(reason) => {
            eprintln!("{reason}");
            ExitCode::from(2)
        }
    }
}
