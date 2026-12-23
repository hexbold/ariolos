//! The consumer needs of the token model, each met by a short query on the tokens.

mod support;

use ariolos_lex::{tokenize, tokenize_in, words, Class, Kind, Language, Mode, Start, Token};
use support::pairs;

/// The tokens that are no comment.
fn code(tokens: &[Token]) -> Vec<&Token> {
    tokens.iter().filter(|t| !t.kind.is_comment()).collect()
}

/// The written length of the event before `tokens[k]`, when `tokens[k]` is a `Duration`:
/// its digits, the dots glued to it and the factors glued after them.
fn written_length(tokens: &[Token], k: usize) -> Option<(&str, usize, Vec<&str>)> {
    let digits = tokens.get(k).filter(|t| t.kind == Kind::Duration)?;
    let mut i = k + 1;
    let mut dots = 0;
    while tokens
        .get(i)
        .is_some_and(|t| t.kind == Kind::Dot && !t.space)
    {
        dots += 1;
        i += 1;
    }
    let mut scales = Vec::new();
    while let Some(t) = tokens.get(i).filter(|t| t.kind == Kind::Scale && !t.space) {
        scales.push(t.text.as_str());
        i += 1;
    }
    Some((digits.text.as_str(), dots, scales))
}

/// The octave marks of the octave check at `tokens[k]`: `'` counts up, `,` down, glued or
/// spaced, over every run.
fn check_marks(tokens: &[Token], k: usize) -> i64 {
    tokens[k + 1..]
        .iter()
        .take_while(|t| t.kind == Kind::Octave)
        .map(|t| t.text.matches('\'').count() as i64 - t.text.matches(',').count() as i64)
        .sum()
}

/// The end index of the pitch whose note name is `tokens[k]`: its glued octave marks,
/// accidental marks and octave check.
fn pitch_end(tokens: &[Token], k: usize) -> usize {
    let mut i = k + 1;
    while tokens.get(i).is_some_and(|t| {
        !t.space && matches!(t.kind, Kind::Octave | Kind::Accidental | Kind::OctaveCheck)
    }) {
        i += 1;
    }
    i
}

fn starts_block(t: &Token) -> bool {
    t.kind == Kind::BraceOpen && t.mode.is_block()
}

fn texts(tokens: &[&Token]) -> Vec<String> {
    tokens.iter().map(|t| t.text.clone()).collect()
}

#[test]
fn fields_and_byte_ranges() {
    let source = "é = { c'4 }";
    let tokens = tokenize(source);
    let t = &tokens[3];
    assert_eq!(
        (t.kind, t.mode, t.text.as_str()),
        (Kind::Note, Mode::Note, "c")
    );
    assert_eq!((t.start, t.end, t.byte, t.byte_end()), (6, 7, 7, 8));
    assert_eq!(&source[t.byte..t.byte_end()], "c");
    assert!(t.space && !t.nl && !t.blank);
}

#[test]
fn block_braces_and_music_braces() {
    let tokens = tokenize("\\header { title = \"x\" } \\score { { c } \\layout { } }");
    let block: Vec<bool> = tokens
        .iter()
        .filter(|t| t.kind == Kind::BraceOpen)
        .map(starts_block)
        .collect();
    assert_eq!(block, [true, true, false, true]);
}

#[test]
fn drum_groups_and_drum_lines() {
    let tokens = tokenize("\\drums { << { bd4 } \\\\ { hh8 } >> }");
    let sim = tokens.iter().find(|t| t.kind == Kind::SimOpen).expect("<<");
    assert_eq!(sim.mode, Mode::Drum);
    let notes: Vec<&str> = tokens
        .iter()
        .filter(|t| t.kind == Kind::Note && t.mode == Mode::Drum)
        .map(|t| t.text.as_str())
        .collect();
    assert_eq!(notes, ["bd", "hh"]);
}

#[test]
fn the_written_length_after_an_event() {
    let tokens = tokenize_in(
        "c4.. r8*2/3*2 <c e>2 q16 \\tempo 4 = 60 \\skip 4 8",
        Start {
            mode: Mode::Note,
            language: Language::DEFAULT,
        },
    );
    let lengths: Vec<(&str, usize, Vec<&str>)> = (0..tokens.len())
        .filter_map(|k| written_length(&tokens, k))
        .collect();
    assert_eq!(
        lengths,
        [
            ("4", 2, vec![]),
            ("8", 0, vec!["*2/3", "*2"]),
            ("2", 0, vec![]),
            ("16", 0, vec![]),
        ]
    );
    // The digits after `\tempo`, `\skip` and a bare length are numbers.
    let numbers = tokens.iter().filter(|t| t.kind == Kind::Number).count();
    assert_eq!(numbers, 4);
}

#[test]
fn the_marks_of_an_octave_check() {
    let tokens = tokenize("{ d=''4 f = ,, g=' ' a= }");
    let checks: Vec<i64> = (0..tokens.len())
        .filter(|&k| tokens[k].kind == Kind::OctaveCheck)
        .map(|k| check_marks(&tokens, k))
        .collect();
    assert_eq!(checks, [2, -2, 2, 0]);
}

#[test]
fn a_pitch_and_its_glued_marks() {
    let tokens = tokenize("{ cis''!=''4 d ' }");
    assert_eq!(pitch_end(&tokens, 1), 6);
    assert_eq!(tokens[6].kind, Kind::Duration);
    assert_eq!(pitch_end(&tokens, 7), 8);
    // A spaced mark is still an octave mark; LilyPond adds it to the pitch.
    assert_eq!(tokens[8].kind, Kind::Octave);
}

#[test]
fn a_reminder_accidental_is_told_by_its_text() {
    let tokens = tokenize("{ c!4 d? }");
    let forced: Vec<bool> = tokens
        .iter()
        .filter(|t| t.kind == Kind::Accidental)
        .map(|t| t.text == "!")
        .collect();
    assert_eq!(forced, [true, false]);
}

#[test]
fn chord_repetition() {
    for (mode, source) in [
        (Mode::Note, "q8"),
        (Mode::Chord, "q8"),
        (Mode::Drum, "q8"),
        (Mode::Figure, "q8"),
    ] {
        let tokens = tokenize_in(
            source,
            Start {
                mode,
                language: Language::DEFAULT,
            },
        );
        assert_eq!(
            pairs(&tokens),
            [(Kind::ChordRepeat, "q"), (Kind::Duration, "8")],
            "{mode:?}"
        );
    }
}

#[test]
fn dynamics_articulations_and_other_commands() {
    let tokens = tokenize("{ c\\mf\\< d\\! e\\fermata f\\startTrillSpan g\\cresc a\\endcr }");
    let classes: Vec<(&str, bool, bool)> = tokens
        .iter()
        .filter(|t| t.kind == Kind::Command)
        .map(|t| (t.name(), t.is(Class::Dynamic), t.is(Class::Articulation)))
        .collect();
    assert_eq!(
        classes,
        [
            ("mf", true, false),
            ("<", true, false),
            ("!", true, false),
            ("fermata", false, true),
            ("startTrillSpan", false, false),
            ("cresc", true, false),
            ("endcr", true, false),
        ]
    );
    // `\coda` after a variable `coda` is defined: still the command.
    let tokens = tokenize("coda = 1 { c\\coda }");
    let coda = tokens.iter().find(|t| t.text == "\\coda").expect("coda");
    assert!(coda.kind == Kind::Command && coda.is(Class::Articulation));
}

#[test]
fn key_modes_against_unknown_words() {
    let tokens = tokenize("{ \\key c \\major \\key d \\freygish }");
    let modes: Vec<(Kind, bool)> = tokens
        .iter()
        .filter(|t| matches!(t.text.as_str(), "\\major" | "\\freygish"))
        .map(|t| (t.kind, t.is(Class::KeyMode)))
        .collect();
    assert_eq!(modes, [(Kind::Command, true), (Kind::Reference, false)]);
}

#[test]
fn context_names_in_a_flat_scan() {
    let tokens = tokenize("{ \\change Staff = \"up\" \\new Voice c \\new Foo d }");
    let names: Vec<(&str, bool)> = tokens
        .iter()
        .filter(|t| t.kind == Kind::Word)
        .map(|t| (t.text.as_str(), t.is(Class::ContextName)))
        .collect();
    assert_eq!(names, [("Staff", true), ("Voice", true), ("Foo", false)]);
}

#[test]
fn names_are_words_at_their_position() {
    let tokens = tokenize(
        "{ \\clef treble \\repeat volta 2 { c } \\override Staff.TimeSignature.color = #red }",
    );
    let code = code(&tokens);
    let clef = code.iter().position(|t| t.text == "\\clef").expect("clef");
    assert_eq!(
        (code[clef + 1].kind, code[clef + 1].text.as_str()),
        (Kind::Word, "treble")
    );
    let repeat = code
        .iter()
        .position(|t| t.text == "\\repeat")
        .expect("repeat");
    assert_eq!(code[repeat + 1].kind, Kind::Word);
    assert_eq!(code[repeat + 2].kind, Kind::Number);
    let over = code
        .iter()
        .position(|t| t.text == "\\override")
        .expect("override");
    let path: Vec<Kind> = code[over + 1..over + 6].iter().map(|t| t.kind).collect();
    assert_eq!(
        path,
        [Kind::Word, Kind::Dot, Kind::Word, Kind::Dot, Kind::Word]
    );
}

#[test]
fn commands_by_their_text() {
    let tokens = tokenize("\\version \"2.26.0\" { \\once \\hide r4 \\rest }");
    let commands: Vec<&str> = tokens
        .iter()
        .filter(|t| t.kind == Kind::Command)
        .map(Token::name)
        .collect();
    assert_eq!(commands, ["version", "once", "hide", "rest"]);
}

#[test]
fn references_with_a_label() {
    let tokens = tokenize("{ \\rh.1 \\mine \\\"my var\" }");
    let refs: Vec<(&str, Option<(&str, &str)>)> = tokens
        .iter()
        .filter(|t| t.kind == Kind::Reference)
        .map(|t| (t.name(), t.name().split_once('.')))
        .collect();
    assert_eq!(
        refs,
        [
            ("rh.1", Some(("rh", "1"))),
            ("mine", None),
            ("\"my var\"", None)
        ]
    );
}

#[test]
fn assignment_names() {
    for (source, name) in [
        ("rh.1 = { c }", "rh.1"),
        ("b.1 = 2", "b.1"),
        ("es = 4", "es"),
        ("\"a b\" = 1", "\"a b\""),
    ] {
        let tokens = tokenize(source);
        let equals = tokens
            .iter()
            .position(|t| t.kind == Kind::Equals)
            .expect("=");
        let name_tokens: String = tokens[..equals].iter().map(|t| t.text.as_str()).collect();
        assert_eq!(name_tokens, name, "{source:?}");
        assert!(tokens[..equals]
            .iter()
            .all(|t| matches!(t.kind, Kind::Word | Kind::Dot | Kind::Number | Kind::String)));
    }
}

#[test]
fn comments_are_skipped_by_the_consumer() {
    let tokens = tokenize("m = \\relative c'' % up\n{ c }\n\\repeat volta % x\n 2 { d }");
    let code = code(&tokens);
    assert_eq!(texts(&code[3..6]), ["c", "''", "{"]);
    assert_eq!(code[5].mode, Mode::Note);
    let count = code.iter().position(|t| t.text == "volta").expect("volta") + 1;
    assert_eq!(code[count].kind, Kind::Number);
    // A line comment leaves its line break to the next token.
    let next = tokens
        .iter()
        .position(|t| t.kind == Kind::LineComment)
        .expect("comment")
        + 1;
    assert!(tokens[next].nl);
}

#[test]
fn tempo_ranges_meters_and_lists() {
    let tokens = tokenize("\\midi { \\tempo 4 = 60-70 } { \\time 2,2,3 7/8 \\volta 1,2 c }");
    let kinds: Vec<Kind> = tokens.iter().map(|t| t.kind).collect();
    assert_eq!(
        kinds[3..8],
        [
            Kind::Number,
            Kind::Equals,
            Kind::Number,
            Kind::Sign,
            Kind::Number
        ]
    );
    let time = tokens
        .iter()
        .position(|t| t.text == "\\time")
        .expect("time");
    assert_eq!(
        pairs(&tokens[time + 1..time + 7]),
        [
            (Kind::Number, "2"),
            (Kind::Comma, ","),
            (Kind::Number, "2"),
            (Kind::Comma, ","),
            (Kind::Number, "3"),
            (Kind::Fraction, "7/8"),
        ]
    );
}

#[test]
fn scripts_and_a_bar_check_after_a_direction() {
    let tokens = tokenize("{ c4-> d-. e-! f-| g^\"x\" a_1 8-. }");
    let after: Vec<(Kind, &str)> = tokens
        .windows(2)
        .filter(|w| w[0].kind == Kind::Direction)
        .map(|w| (w[1].kind, w[1].text.as_str()))
        .collect();
    assert_eq!(
        after,
        [
            (Kind::Script, ">"),
            (Kind::Script, "."),
            (Kind::Script, "!"),
            (Kind::BarCheck, "|"),
            (Kind::String, "\"x\""),
            (Kind::Number, "1"),
            (Kind::Script, "."),
        ]
    );
}

#[test]
fn an_unknown_drum_word_keeps_its_glued_digits() {
    let tokens = tokenize("\\drummode { toms4 bd4 }");
    assert_eq!(
        pairs(&tokens[2..6]),
        [
            (Kind::Word, "toms"),
            (Kind::Number, "4"),
            (Kind::Note, "bd"),
            (Kind::Duration, "4")
        ]
    );
    assert!(!tokens[3].space);
}

#[test]
fn a_labelled_slur_and_a_lone_backslash() {
    let tokens = tokenize("{ c\\=1( d\\=1) \\ }");
    assert_eq!(
        pairs(&tokens[2..5]),
        [
            (Kind::Command, "\\="),
            (Kind::Number, "1"),
            (Kind::Slur, "(")
        ]
    );
    assert_eq!(
        pairs(&tokens[tokens.len() - 2..]),
        [(Kind::Other, "\\"), (Kind::BraceClose, "}")]
    );
}

#[test]
fn markup_and_scheme_are_one_token() {
    let tokens = tokenize("{ c^\\markup { \\bold \"a\" } \\once \\override X.y = #'a) }");
    let units: Vec<(Kind, &str)> = pairs(&tokens)
        .into_iter()
        .filter(|(k, _)| matches!(k, Kind::Markup | Kind::Scheme))
        .collect();
    assert_eq!(
        units,
        [
            (Kind::Markup, "\\markup { \\bold \"a\" }"),
            (Kind::Scheme, "#'a")
        ]
    );
}

#[test]
fn chord_text_alone_with_the_language_of_its_file() {
    let file = "\\language \"english\" \\chordmode { cs2:m7 bf/d }";
    let inside: Vec<(Kind, String)> = tokenize(file)
        .into_iter()
        .skip(4)
        .take(8)
        .map(|t| (t.kind, t.text))
        .collect();
    let english = Language::named("english").expect("english");
    let alone: Vec<(Kind, String)> = tokenize_in(
        "cs2:m7 bf/d",
        Start {
            mode: Mode::Chord,
            language: english,
        },
    )
    .into_iter()
    .map(|t| (t.kind, t.text))
    .collect();
    assert_eq!(inside, alone);
    assert_eq!(alone[0].0, Kind::Note);
}

#[test]
fn a_verse_and_its_wrapper() {
    for wrapper in ["\\lyricmode", "\\lyrics", "\\addlyrics", "\\lyricsto \"v\""] {
        let tokens = tokenize(&format!(
            "{wrapper} {{ la -- la \\repeat unfold 2 {{ x }} }}"
        ));
        let word = &tokens[0];
        assert_eq!(Mode::entered_by(&word.text), Some(Mode::Lyric), "{wrapper}");
        let open = tokens
            .iter()
            .position(|t| t.kind == Kind::BraceOpen)
            .expect("{");
        assert_eq!(tokens[open].mode, Mode::Lyric);
        let repeat = tokens
            .iter()
            .position(|t| t.text == "\\repeat")
            .expect("repeat");
        assert_eq!(
            pairs(&tokens[repeat..repeat + 3]),
            [
                (Kind::Command, "\\repeat"),
                (Kind::Syllable, "unfold"),
                (Kind::Duration, "2")
            ]
        );
    }
}

#[test]
fn verse_commands_lexed_bare() {
    let tokens = tokenize("\\set stanza = \"1.\" \\override LyricText.font-size = #-2");
    assert!(tokens.iter().all(|t| t.mode == Mode::Block));
    assert_eq!(tokens[1].kind, Kind::Word);
}

#[test]
fn units_glued_to_a_number() {
    let tokens = tokenize("\\paper { indent = 2\\cm line-width = 10\\staff-space }");
    let units: Vec<(&str, bool)> = tokens
        .windows(2)
        .filter(|w| w[0].kind == Kind::Number && !w[1].space && w[1].kind == Kind::Command)
        .map(|w| (w[1].name(), w[1].is(Class::Unit)))
        .collect();
    assert_eq!(units, [("cm", true), ("staff-space", true)]);
}

#[test]
fn note_names_follow_the_language_of_the_file() {
    let tokens =
        tokenize("{ cis } \\language \"english\" { cs cis } \\include \"deutsch.ly\" { h }");
    let notes: Vec<&str> = tokens
        .iter()
        .filter(|t| t.kind == Kind::Note)
        .map(|t| t.text.as_str())
        .collect();
    assert_eq!(notes, ["cis", "cs", "h"]);
    assert!(Language::named("english").expect("english").is_note("cs"));
}

#[test]
fn vocabulary_without_tokens() {
    assert!(words::is("mf", Class::Dynamic));
    assert!(words::defined("relative"));
    assert!(!words::defined("freygish"));
    assert_eq!(words::markup_arguments("bold"), Some(1));
}

#[test]
fn a_context_word_keeps_its_mode_over_with() {
    let tokens = tokenize("\\drums \\with { instrumentName = \"d\" } { bd4 }");
    let opens: Vec<(Mode, bool)> = tokens
        .iter()
        .filter(|t| t.kind == Kind::BraceOpen)
        .map(|t| (t.mode, starts_block(t)))
        .collect();
    assert_eq!(opens, [(Mode::Block, true), (Mode::Drum, false)]);
}
