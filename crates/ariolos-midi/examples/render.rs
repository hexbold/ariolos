//! Renders `.ly` files for a comparison with LilyPond's MIDI:
//! `render [--reference] OUT_DIR FILE.ly ...` writes `OUT_DIR/<stem>.mid` and
//! `OUT_DIR/<stem>.barmap.json`, or `OUT_DIR/<stem>.error` with the refusal code.

use std::path::Path;

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let reference = args.first().is_some_and(|a| a == "--reference");
    if reference {
        args.remove(0);
    }
    let Some(out) = args.first().cloned() else {
        eprintln!("usage: render [--reference] OUT_DIR FILE.ly ...");
        std::process::exit(2);
    };
    let opts = if reference {
        ariolos_midi::Options::reference()
    } else {
        ariolos_midi::Options::default()
    };
    for file in &args[1..] {
        let stem = Path::new(file)
            .file_stem()
            .unwrap()
            .to_string_lossy()
            .to_string();
        let path = |ext: &str| Path::new(&out).join(format!("{stem}.{ext}"));
        let text = match std::fs::read_to_string(file) {
            Ok(t) => t,
            Err(_) => {
                std::fs::write(path("error"), "unreadable\n").unwrap();
                continue;
            }
        };
        match ariolos_midi::render_source_with(&text, &opts) {
            Ok(r) => {
                std::fs::write(path("mid"), &r.midi).unwrap();
                std::fs::write(path("barmap.json"), r.bar_map.to_string()).unwrap();
            }
            Err(e) => std::fs::write(path("error"), format!("{e}\n")).unwrap(),
        }
    }
}
