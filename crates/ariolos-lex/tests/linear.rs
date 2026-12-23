//! Linearity: the time to lex grows with the length of the input, whatever it holds.
//!
//! Each input is lexed at sizes that double up to 1 MiB. The bound is loose enough for an
//! unoptimised build on a loaded machine and far below what a quadratic scan would need:
//! at 1 MiB a scan that looks back over the whole input per token takes minutes.

use std::time::{Duration, Instant};

use ariolos_lex::{tokenize, tokenize_in, Language, Mode, Start};

const SIZES: [usize; 5] = [1 << 16, 1 << 17, 1 << 18, 1 << 19, 1 << 20];

/// The time allowed for one mebibyte of input.
const PER_MIB: Duration = Duration::from_secs(8);

fn repeated(unit: &str, size: usize) -> String {
    unit.repeat(size.div_ceil(unit.len()))
}

/// Lexes `make(size)` at each size and returns the time of the largest one.
fn measure(name: &str, mode: Option<Mode>, make: &dyn Fn(usize) -> String) -> Duration {
    measure_at(&SIZES, name, mode, make)
}

fn measure_at(
    sizes: &[usize],
    name: &str,
    mode: Option<Mode>,
    make: &dyn Fn(usize) -> String,
) -> Duration {
    let mut last = Duration::ZERO;
    for &size in sizes {
        let source = make(size);
        let begun = Instant::now();
        let tokens = match mode {
            None => tokenize(&source),
            Some(mode) => tokenize_in(
                &source,
                Start {
                    mode,
                    language: Language::DEFAULT,
                },
            ),
        };
        last = begun.elapsed();
        let allowed =
            PER_MIB.mul_f64(source.len() as f64 / f64::from(1 << 20)) + Duration::from_secs(1);
        assert!(
            last <= allowed,
            "{name}: {} bytes took {last:?}, more than {allowed:?}",
            source.len()
        );
        assert!(!tokens.is_empty() || source.trim().is_empty(), "{name}");
        // The text of the tokens is never longer than the source.
        let covered: usize = tokens.iter().map(|t| t.text.len()).sum();
        assert!(covered <= source.len(), "{name}");
    }
    last
}

#[test]
fn deep_nesting_is_lexed_in_linear_time() {
    let mut slowest = Duration::ZERO;
    for (name, make) in [
        (
            "open braces",
            (&|size| "{".repeat(size)) as &dyn Fn(usize) -> String,
        ),
        ("open double brackets", &|size| "<<".repeat(size / 2)),
        ("open angles", &|size| "<".repeat(size)),
        ("braces opened then closed", &|size| {
            format!("{}{}", "{".repeat(size / 2), "}".repeat(size / 2))
        }),
        ("brackets opened, braces closed", &|size| {
            format!("{}{}", "{<<".repeat(size / 4), "}".repeat(size / 4))
        }),
        ("closers without openers", &|size| "}>>".repeat(size / 3)),
        ("nested modes", &|size| {
            repeated("\\lyricmode{\\notemode{", size)
        }),
        ("scheme lists", &|size| format!("#{}", "(".repeat(size))),
        ("scheme lists closed", &|size| {
            format!("#{}{}", "(".repeat(size / 2), ")".repeat(size / 2))
        }),
        ("markup lists", &|size| {
            format!("\\markup {}", "{".repeat(size))
        }),
        ("markup commands", &|size| {
            format!("\\markup {}", "\\bold ".repeat(size / 6))
        }),
        ("markup in markup", &|size| repeated("\\markup {", size)),
    ] {
        let time = measure(name, None, make);
        println!("{name:<32} 1 MiB in {time:?}");
        slowest = slowest.max(time);
    }
    println!("slowest: {slowest:?}");
}

#[test]
fn a_hundred_thousand_open_braces_and_their_closers() {
    let source = format!("{}c{}", "{".repeat(100_000), "}".repeat(100_000));
    let begun = Instant::now();
    let tokens = tokenize(&source);
    let time = begun.elapsed();
    println!("100000 nested braces in {time:?}");
    assert_eq!(tokens.len(), 200_001);
    assert!(tokens.iter().all(|t| t.mode == Mode::Note));
    assert!(time <= PER_MIB);
}

#[test]
fn long_runs_of_one_character_are_lexed_in_linear_time() {
    let mut slowest = Duration::ZERO;
    let characters = [
        "'", ",", "!", "?", "=", ".", "*", ":", "~", "(", ")", "[", "]", "|", "-", "^", "_", "+",
        "/", "<", ">", "\\", "\"", "#", "$", "%", ";", "&", "@", "a", "c", "r", "1", " ", "\n",
        "\r", "\t", "\u{0}", "é", "𝄞", "\u{301}",
    ];
    let largest = &SIZES[SIZES.len() - 1..];
    for character in characters {
        let name = format!("{character:?} in a file");
        slowest = slowest.max(measure(&name, None, &|size| repeated(character, size)));
        let name = format!("{character:?} in lyric mode");
        let lyric = Some(Mode::Lyric);
        slowest = slowest.max(measure_at(largest, &name, lyric, &|size| {
            repeated(character, size)
        }));
    }
    // Characters that note, paper and figure mode read differently.
    for character in ["'", "!", "-", ".", "_", "<", ">", "1"] {
        for mode in [Mode::Note, Mode::Paper, Mode::Figure] {
            let name = format!("{character:?} in {mode:?}");
            let time = measure_at(largest, &name, Some(mode), &|size| {
                repeated(character, size)
            });
            slowest = slowest.max(time);
        }
    }
    // A run after a note, where marks are read by the token before them.
    for unit in ["c'", "c,", "c!", "c=", "c4", "c-", "c.", "c*2", "c "] {
        let time = measure(unit, Some(Mode::Note), &|size| repeated(unit, size));
        slowest = slowest.max(time);
    }
    println!("slowest run of one character: 1 MiB in {slowest:?}");
}

#[test]
fn unterminated_and_repeated_units_are_lexed_in_linear_time() {
    let mut slowest = Duration::ZERO;
    for unit in [
        "a=",
        "\"a\"=",
        "a =",
        "a.",
        "#(",
        "#{",
        "#|",
        "#\\(",
        "\\markup {",
        "\\markup x ",
        "%{",
        "% x\n",
        "\\x.",
        "\\x.1",
        "\\\"",
        "\"\\",
        "c4.8",
        "1/",
        "1/2",
        "*2/",
        "-- ",
        "__ _ ",
        "\\lyricsto v ",
        "\\figuremode <<",
        "\\drummode \\sequential ",
        "\\language \"english\" ",
        "c/g2 ",
        "# #| ",
        "# ;x\n",
        "#(#;",
        "##!",
    ] {
        let time = measure(unit, None, &|size| repeated(unit, size));
        slowest = slowest.max(time);
    }
    // One unit that never ends.
    for (name, open) in [
        ("string", "\""),
        ("block comment", "%{"),
        ("line comment", "%"),
        ("scheme string", "#\""),
        ("scheme list", "#("),
        ("embedded", "##{"),
        ("markup list", "\\markup {"),
        ("reference", "\\\""),
    ] {
        let time = measure(name, None, &|size| {
            format!("{open}{}", repeated("a b\\c ", size))
        });
        slowest = slowest.max(time);
    }
    println!("slowest unit: 1 MiB in {slowest:?}");
}

/// Times inputs of 1, 2, 4 and 8 MiB of several shapes and checks that the time grows with
/// the size alone. Run it in an optimised build, one test at a time:
/// `cargo test --release -p ariolos-lex --test linear -- --ignored --test-threads=1 --nocapture`.
#[test]
#[ignore = "lexes 15 MiB per shape; run in an optimised build"]
fn one_to_eight_mebibytes() {
    let shapes: [(&str, &dyn Fn(usize) -> String); 14] = [
        ("music", &|size| {
            repeated(
                "\\relative c'' { c4\\p( d8.-> e16) <c e g>2:32 r4 | \\tuplet 3/2 { f8[ g a] } bes2~ bes8 }\n",
                size,
            )
        }),
        ("lyrics", &|size| {
            format!(
                "\\lyricmode {{ {} }}",
                repeated("Hal -- le -- lu4 -- jah __ _ la8. li \\markup x ", size)
            )
        }),
        ("chords", &|size| {
            format!(
                "\\chordmode {{ {} }}",
                repeated("c1:m7.9- d2/fis g:sus4 a/+e ", size)
            )
        }),
        ("figures", &|size| {
            format!(
                "\\figuremode {{ {} }}",
                repeated("<6 4+>4 <_ \\+ 5!>8 q ", size)
            )
        }),
        ("paper", &|size| {
            format!(
                "\\paper {{ {} }}",
                repeated("indent = -1.5\\mm x.y = .5 ", size)
            )
        }),
        ("words outside ASCII", &|size| {
            repeated("título ré4 日本語 𝄞 ", size)
        }),
        ("comments", &|size| {
            repeated("% a line comment\n%{ a block %} c4 ", size)
        }),
        ("open braces", &|size| "{".repeat(size)),
        ("open double brackets", &|size| "<<".repeat(size / 2)),
        ("blanks before =", &|size| {
            repeated(&format!("a{}= ", " ".repeat(1000)), size)
        }),
        ("unterminated string", &|size| {
            format!("\"{}", repeated("a b\\c ", size))
        }),
        ("unterminated scheme list", &|size| {
            format!("#({}", repeated("a (b) \"c\" ", size))
        }),
        ("unterminated markup list", &|size| {
            format!("\\markup {{{}", repeated("a { \\bold b } ", size))
        }),
        ("scheme atoms", &|size| {
            repeated("#red ##t $x #'(1 . 2) ", size)
        }),
    ];
    let mut worst: f64 = 0.0;
    for (name, make) in shapes {
        let mut times = Vec::new();
        for mebibytes in [1, 2, 4, 8] {
            let source = make(mebibytes << 20);
            let begun = Instant::now();
            let count = tokenize(&source).len();
            times.push(begun.elapsed());
            assert!(count > 0, "{name}");
        }
        let ratio = times[3].as_secs_f64() / times[0].as_secs_f64();
        let shown: Vec<String> = times
            .iter()
            .map(|t| format!("{:.1}", t.as_secs_f64() * 1000.0))
            .collect();
        println!(
            "{name:<26} ms at 1, 2, 4, 8 MiB: {}  8/1: {ratio:.2}",
            shown.join(" ")
        );
        worst = worst.max(ratio);
        // Linear growth gives 8; the slack covers allocation and cache effects.
        assert!(
            ratio < 16.0,
            "{name}: 8 MiB took {ratio:.1} times as long as 1 MiB"
        );
    }
    println!("largest ratio 8/1: {worst:.2}");
}
