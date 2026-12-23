//! Totality: for any input, the tokens and the whitespace between them rebuild the source,
//! and every offset and flag agrees with that whitespace.

mod support;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use ariolos_lex::{tokenize, tokenize_in, Kind as K, Language, Mode, Start};
use support::rules::assert_rules;
use support::{assert_total, in_mode};

/// Lexes `source` as a file and as a fragment in every mode and checks each result.
#[track_caller]
fn check(source: &str) {
    let tokens = tokenize(source);
    assert_total(source, &tokens);
    assert_rules(&tokens);
    for mode in Mode::ALL {
        let tokens = in_mode(source, mode);
        assert_total(source, &tokens);
        assert_rules(&tokens);
    }
}

#[test]
fn empty_and_blank_inputs_have_no_tokens() {
    for source in ["", " ", "\n", " \t\r\n\u{c} ", "\u{feff}", "\u{feff} \n"] {
        assert!(tokenize(source).is_empty(), "{source:?}");
        check(source);
    }
}

#[test]
fn ordinary_inputs_are_total() {
    for source in [
        "\\version \"2.26.0\"\n\\header { title = \"T\" }\n{ c'4 d'8. e'16 | <c e g>2\\fermata }\n",
        "m = \\relative c'' { \\key g \\major \\time 3/4 g4( a) b~ | b2. \\bar \"|.\" }",
        "\\score { << \\new Staff { c } \\addlyrics { la -- la __ } >> \\layout { indent = 0\\mm } }",
        "\\drums { bd4 sn8 hh } \\chords { c1:m7 g/b } \\figures { <6 4>2 <5+>4 }",
        "{ c4-. d-> e-- f-! g-^ a-+ b-_ c^\\markup { \\bold x } d_\"y\" }",
        "x = #(define (f a) (+ a 1)) y = ##t z = $x w = #'(1 . 2)",
        "% comment\n%{ block\n comment %}\n{ c % trailing\n d }",
        "\r\n{ c\r\n d\r e }\r\n",
    ] {
        check(source);
    }
}

#[test]
fn broken_inputs_are_total() {
    for source in [
        // Unterminated units.
        "\"open string",
        "{ c \"open\n d }",
        "\"ends with a backslash\\",
        "%{ open comment",
        "{ c %{ open\n d }",
        "#(open (list",
        "#\"open scheme string",
        "##{ open embedded",
        "#(a #| open comment",
        "#(a #\\",
        "#",
        "$",
        "#'",
        "\\markup { open { list }",
        "\\markup \\bold",
        "\\markup \\combine a",
        "\\markup \"open",
        "\\markup #(open",
        "\\markup",
        // Unbalanced groups.
        "}",
        ">>",
        "{",
        "<<",
        "{ { { ",
        "} } }",
        "{ << }",
        "<< { >>",
        "} { >> << } >",
        "\\lyricmode { a << b } c >>",
        "\\figuremode << <",
        "\\drums",
        "\\lyricsto",
        "\\lyricsto \"v\"",
        // Backslashes.
        "\\",
        "c \\",
        "\\ c",
        "\\\\\\",
        "\\\"open reference",
        "\\x.",
        "\\x..y",
        "\\1x",
        // Marks without their owner.
        "' , ! ? = . * : ~ ( ) [ ] | - ^ _ + / < >",
        "''',,,!!!???===...***:::",
        "c''',,,!?!?='=,4...*2*3/4*/",
        "4 4. 4.5 .5 5. 1/2 1/ /2 1//2 *2 */ -1 - 1",
        "-.->--^-!-+-_-|",
        "q r s R c d e f g a b h",
    ] {
        check(source);
    }
}

#[test]
fn control_characters_are_total() {
    for source in [
        "c \u{0} d",
        "\u{0}",
        "c\u{b}d",
        "c \u{1b}[0m d",
        "\u{7f}\u{1}\u{2}\u{8}",
        "{ c\u{0}4 }",
        "\\lyricmode { la\u{0}la \u{b} \u{7f} }",
        "\"a\u{0}b\" %{ \u{0} %} % \u{0}\n #(a \u{0})",
        "c\r\rd\u{c}\u{c}e\t\tf",
    ] {
        check(source);
    }
}

#[test]
fn letters_marks_and_symbols_outside_ascii_are_total() {
    for source in [
        "ré mi fa",
        "\\français { ré }",
        "título = \"Canción\" { c }",
        "\\lyricmode { Hal -- lo Wört -- chen 日本語 · — “quoted” }",
        "{ c e\u{301} n\u{303}o }",
        "\u{301}",
        "{ c 🎵 d } 🎼 = 3",
        "\\lyricmode { 👩‍👩‍👧‍👦 la 🇩🇪 }",
        "c\u{a0}d \u{2003} \u{2028} \u{2029} \u{85} \u{feff} \u{200b}",
        "\u{feff}{ c }",
        "\u{feff}\u{feff}{ c }",
        "\\é \\名前.1 \\x.é #é $é \"é\" %é\n%{é%} \\markup é \\markup { é }",
        "é4 é' é, é! é= é. é* é: é- é^ é_ <é> «é»",
        "𝄞 𝄢 \u{10ffff} \u{e000}",
    ] {
        check(source);
    }
}

#[test]
fn the_first_code_point_of_a_file_alone_may_be_a_byte_order_mark() {
    let tokens = tokenize("\u{feff}{ c }");
    assert_eq!(
        (tokens[0].kind, tokens[0].start, tokens[0].byte),
        (K::BraceOpen, 1, 3)
    );
    assert!(!tokens[0].space);
    // Anywhere else the character is a letter.
    let tokens = tokenize("{ \u{feff} }");
    assert_eq!(
        (tokens[1].kind, tokens[1].text.as_str()),
        (K::Word, "\u{feff}")
    );
}

/// The `.ly` files under `dir`, in the order of their paths.
fn ly_files(dir: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok()).map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            if path.file_name().is_some_and(|name| name != "target") {
                ly_files(&path, found);
            }
        } else if path.extension().is_some_and(|e| e == "ly") {
            found.push(path);
        }
    }
}

#[test]
fn the_ly_files_of_the_workspace_crates_are_total() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the crates directory");
    let mut files = Vec::new();
    ly_files(crates, &mut files);
    let mut read = 0;
    let mut count = 0;
    for path in &files {
        // A fixture that is not UTF-8 cannot be given to the lexer.
        let Ok(source) = std::fs::read_to_string(path) else {
            continue;
        };
        let tokens = tokenize(&source);
        assert_total(&source, &tokens);
        assert_rules(&tokens);
        for mode in [Mode::Note, Mode::Lyric, Mode::Paper] {
            let tokens = in_mode(&source, mode);
            assert_total(&source, &tokens);
            assert_rules(&tokens);
        }
        read += 1;
        count += tokens.len();
    }
    println!("{read} of {} .ly files, {count} tokens", files.len());
    assert!(
        read >= 100,
        "only {read} .ly files under {}",
        crates.display()
    );
}

/// A generator of pseudo-random numbers with a fixed seed (xorshift64*).
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn below(&mut self, bound: usize) -> usize {
        (self.next() % bound as u64) as usize
    }
}

/// Pieces that random inputs are joined from: every ASCII character has its turn through
/// the fallback below; these weight the constructs of the language.
const PIECES: [&str; 96] = [
    " ",
    " ",
    " ",
    "\n",
    "\t",
    "\r\n",
    "\r",
    "\u{c}",
    "{",
    "}",
    "<<",
    ">>",
    "<",
    ">",
    "(",
    ")",
    "[",
    "]",
    "|",
    "~",
    "'",
    ",",
    "!",
    "?",
    "=",
    ".",
    "*",
    ":",
    "-",
    "^",
    "_",
    "+",
    "/",
    "\\",
    "\\\\",
    "\"",
    "#",
    "$",
    "%",
    "%{",
    "%}",
    "#{",
    "#}",
    "#(",
    ")",
    "#'",
    "##t",
    "#\\",
    "#|",
    "|#",
    ";",
    "&",
    "@",
    "`",
    "c",
    "d",
    "es",
    "r",
    "s",
    "R",
    "q",
    "bd",
    "sn",
    "la",
    "m",
    "maj",
    "x",
    "Staff",
    "4",
    "8",
    "16",
    "2",
    "0",
    "3/4",
    "1.5",
    "\\markup",
    "\\markuplist",
    "\\bold",
    "\\lyricmode",
    "\\lyricsto",
    "\\addlyrics",
    "\\chordmode",
    "\\drummode",
    "\\figuremode",
    "\\notemode",
    "\\sequential",
    "\\simultaneous",
    "\\header",
    "\\paper",
    "\\context",
    "\\score",
    "\\with",
    "\\language \"english\"",
    "\\include \"deutsch.ly\"",
    "\\breve",
    "\\mine",
];

const CHARACTERS: [char; 16] = [
    'é',
    'ß',
    '日',
    '𝄞',
    '🎵',
    '\u{301}',
    '\u{a0}',
    '\u{2028}',
    '\u{feff}',
    '\u{200d}',
    '\u{0}',
    '\u{b}',
    '\u{1b}',
    '\u{7f}',
    '\u{85}',
    '\u{10ffff}',
];

fn random_source(random: &mut Random) -> String {
    let mut source = String::new();
    for _ in 0..random.below(60) {
        match random.below(10) {
            0 => source.push(CHARACTERS[random.below(CHARACTERS.len())]),
            1 => source.push(char::from(random.below(128) as u8)),
            _ => source.push_str(PIECES[random.below(PIECES.len())]),
        }
    }
    source
}

#[test]
fn random_inputs_are_total() {
    let mut random = Random(0x9e37_79b9_7f4a_7c15);
    let languages = ["nederlands", "english", "deutsch", "français"];
    let mut tokens_seen = 0;
    let begun = Instant::now();
    for round in 0..4000 {
        let source = random_source(&mut random);
        let start = Start {
            mode: Mode::ALL[round % Mode::ALL.len()],
            language: Language::named(languages[round % languages.len()]).expect("a language"),
        };
        let tokens = tokenize_in(&source, start);
        assert_total(&source, &tokens);
        assert_rules(&tokens);
        assert_eq!(tokens, tokenize_in(&source, start), "{source:?}");
        tokens_seen += tokens.len();
    }
    // The generator is fixed, so the inputs are the same on every run.
    assert!(tokens_seen > 40_000, "{tokens_seen}");
    // Some hundred kilobytes, each lexed twice: far below this bound in any build.
    assert!(
        begun.elapsed() < Duration::from_secs(20),
        "{:?}",
        begun.elapsed()
    );
}

/// Long inputs joined from the same pieces, in every mode: total, and lexed within a bound
/// that a scan going back over the input per token could not meet.
#[test]
fn long_random_inputs_are_total_and_lexed_quickly() {
    let mut random = Random(0x0dd_ba11_cafe_f00d);
    let mut bytes = 0;
    let begun = Instant::now();
    for round in 0..14 {
        let mut source = String::new();
        while source.len() < 1 << 16 {
            source.push_str(&random_source(&mut random));
        }
        let start = Start {
            mode: Mode::ALL[round % Mode::ALL.len()],
            language: Language::DEFAULT,
        };
        let tokens = tokenize_in(&source, start);
        assert_total(&source, &tokens);
        assert_rules(&tokens);
        bytes += source.len();
    }
    let time = begun.elapsed();
    println!("{bytes} random bytes in {time:?}");
    assert!(
        time < Duration::from_secs(20),
        "{bytes} bytes took {time:?}"
    );
}

#[test]
fn random_bytes_of_valid_text_are_total() {
    let mut random = Random(0x1234_5678_9abc_def1);
    for _ in 0..2000 {
        let length = random.below(40);
        let source: String = (0..length)
            .filter_map(|_| {
                // Mostly ASCII, with scalar values from every plane now and then.
                let value = match random.below(8) {
                    0 => random.below(0x11_0000) as u32,
                    1 => random.below(0x800) as u32,
                    _ => random.below(128) as u32,
                };
                char::from_u32(value)
            })
            .collect();
        check(&source);
    }
}
