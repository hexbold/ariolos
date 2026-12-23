//! Prints the tokens of a file, one per line: offsets, kind, mode, flags, text.
//!
//! `cargo run -p ariolos-lex --example tokens -- FILE [MODE [LANGUAGE]]`: MODE is one of
//! `block paper note chord drum figure lyric` and says how the file is read as a fragment.

use ariolos_lex::{tokenize_in, Language, Mode, Start};

fn main() {
    let mut args = std::env::args().skip(1);
    let Some(path) = args.next() else {
        eprintln!("usage: tokens FILE [MODE [LANGUAGE]]");
        std::process::exit(2);
    };
    let mode = match args.next().as_deref() {
        None | Some("block") => Mode::Block,
        Some("paper") => Mode::Paper,
        Some("note") => Mode::Note,
        Some("chord") => Mode::Chord,
        Some("drum") => Mode::Drum,
        Some("figure") => Mode::Figure,
        Some("lyric") => Mode::Lyric,
        Some(other) => {
            eprintln!("unknown mode {other}");
            std::process::exit(2);
        }
    };
    let language = match args.next() {
        None => Language::DEFAULT,
        Some(name) => Language::named(&name).unwrap_or_else(|| {
            eprintln!("unknown language {name}");
            std::process::exit(2);
        }),
    };
    let source = match std::fs::read_to_string(&path) {
        Ok(source) => source,
        Err(error) => {
            eprintln!("{path}: {error}");
            std::process::exit(1);
        }
    };
    for token in tokenize_in(&source, Start { mode, language }) {
        let flags: String = [(token.space, 's'), (token.nl, 'n'), (token.blank, 'b')]
            .iter()
            .map(|&(set, letter)| if set { letter } else { '-' })
            .collect();
        println!(
            "{:>6}..{:<6} {:<14} {:<6} {} {:?}",
            token.start,
            token.end,
            format!("{:?}", token.kind),
            format!("{:?}", token.mode),
            flags,
            token.text
        );
    }
}
