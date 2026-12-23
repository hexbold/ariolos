//! Best-of-five parse time (lexing included) per file, for the parser's speed gate:
//! `cargo run --release -p ariolos-score --example parse_time -- FILE.ly ...`

use std::time::{Duration, Instant};

fn main() {
    for path in std::env::args().skip(1) {
        let source = std::fs::read_to_string(&path).expect("readable UTF-8 file");
        let mut best = Duration::MAX;
        let mut outcome = String::new();
        for _ in 0..5 {
            let start = Instant::now();
            let result = ariolos_score::parse(&source);
            best = best.min(start.elapsed());
            outcome = match result {
                Ok(score) => format!("{} measures", score.measures.len()),
                Err(e) => e.to_string(),
            };
        }
        println!(
            "{path}: {} bytes, {outcome}, best {:.1} ms",
            source.len(),
            best.as_secs_f64() * 1000.0
        );
    }
}
