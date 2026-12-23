//! The engine command line used by Studio: `score` commands read stdin and write stdout,
//! and so do `audio mix` and `audio mp3`.
use std::ffi::OsString;
use std::process::ExitCode;

mod audio;
mod engrave;
mod import;
mod midi;
mod mscz;
mod musicxml;
mod score;

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let words = args.iter().map(|s| s.to_str()).collect::<Option<Vec<_>>>();
    match words.as_deref() {
        Some(["--version"]) => {
            println!("ariolos-studio {} (GM1)", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        Some(["audio", "mix"]) => return audio::mix(),
        Some(["audio", "mp3"]) => return audio::mp3(),
        Some(words @ ["score", command, ..]) => {
            #[cfg(unix)]
            ariolos_render::sandbox::worker::enter();
            let result = match *command {
                "check" | "parse" => score::parse(&args).map(score::run),
                "engrave" | "pdf" => engrave::parse(&args).map(engrave::run),
                "import" => import::parse(&args).map(import::run),
                "midi" => midi::parse(&args).map(midi::run),
                "musicxml" => musicxml::parse(&args).map(musicxml::run),
                "mscz" => mscz::parse(words).map(mscz::run),
                _ => None,
            };
            if let Some(code) = result {
                return code;
            }
        }
        _ => {}
    }
    eprintln!("Usage: ariolos score <parse|check|engrave|pdf|midi|musicxml|mscz|import> … or audio <mix|mp3> …");
    ExitCode::from(2)
}
