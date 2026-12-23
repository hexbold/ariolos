//! Note-name languages: which words are notes, and how a file changes the language.

mod support;

use ariolos_lex::{tokenize, tokenize_in, Kind as K, Language, Mode, Start};
use support::file;

#[test]
fn the_default_names_are_dutch() {
    file(
        "{ cis bes cs h }",
        &[
            (K::BraceOpen, "{"),
            (K::Note, "cis"),
            (K::Note, "bes"),
            (K::Word, "cs"),
            (K::Word, "h"),
            (K::BraceClose, "}"),
        ],
    );
    assert_eq!(Language::DEFAULT.name(), "nederlands");
    assert_eq!(Language::default(), Language::DEFAULT);
    assert_eq!(Start::default().language, Language::DEFAULT);
}

#[test]
fn language_changes_the_names_from_that_point() {
    file(
        "{ cs } \\language \"english\" { cs c-sharp bf cis }",
        &[
            (K::BraceOpen, "{"),
            (K::Word, "cs"),
            (K::BraceClose, "}"),
            (K::Command, "\\language"),
            (K::String, "\"english\""),
            (K::BraceOpen, "{"),
            (K::Note, "cs"),
            (K::Note, "c-sharp"),
            (K::Note, "bf"),
            (K::Word, "cis"),
            (K::BraceClose, "}"),
        ],
    );
}

#[test]
fn including_a_language_file_selects_its_names() {
    let tokens = tokenize("\\include \"deutsch.ly\" { h b }");
    assert_eq!((tokens[3].kind, tokens[4].kind), (K::Note, K::Note));
    let other = tokenize("\\include \"other.ly\" { h }");
    assert_eq!(other[3].kind, K::Word);
    let bare = tokenize("\\include \"deutsch\" { h }");
    assert_eq!(bare[3].kind, K::Word);
}

#[test]
fn an_unknown_language_changes_nothing() {
    let tokens = tokenize("\\language \"english\" \\language \"klingon\" { cs }");
    assert_eq!(tokens[5].kind, K::Note);
}

#[test]
fn only_the_string_directly_after_the_word_names_a_language() {
    let tokens = tokenize("\\language % c\n \"english\" { cs }");
    assert_eq!(tokens[4].kind, K::Note);
    let tokens = tokenize("\\language x \"english\" { cs }");
    assert_eq!(tokens[4].kind, K::Word);
    let tokens = tokenize("x = \"english\" { cs }");
    assert_eq!(tokens[4].kind, K::Word);
}

#[test]
fn every_language_has_a_name_and_notes() {
    for (name, note, foreign) in [
        ("nederlands", "cis", "cs"),
        ("english", "cs", "cis"),
        ("deutsch", "h", "cs"),
        ("français", "ré", "cs"),
        ("italiano", "do", "cs"),
        ("español", "sol", "cs"),
        ("espanol", "sol", "cs"),
        ("català", "re", "cs"),
        ("catalan", "re", "cs"),
        ("norsk", "ciss", "cs"),
        ("português", "do", "cs"),
        ("portugues", "do", "cs"),
        ("suomi", "h", "cs"),
        ("svenska", "ciss", "cs"),
        ("vlaams", "do", "cs"),
        ("semi-german", "h", "cs"),
    ] {
        let language = Language::named(name).unwrap_or_else(|| panic!("{name}"));
        assert_eq!(language.name(), name);
        assert!(language.is_note(note), "{name} {note}");
        assert!(!language.is_note(foreign), "{name} {foreign}");
        let source = format!("\\language \"{name}\" {{ {note} {foreign} }}");
        let tokens = tokenize(&source);
        assert_eq!(
            (tokens[3].kind, tokens[4].kind),
            (K::Note, K::Word),
            "{name}"
        );
    }
    assert_eq!(Language::named("latin"), None);
}

#[test]
fn a_fragment_is_read_with_the_language_it_is_given() {
    let english = Language::named("english").expect("english");
    let tokens = tokenize_in(
        "cs4 bf",
        Start {
            mode: Mode::Note,
            language: english,
        },
    );
    assert_eq!(
        support::pairs(&tokens),
        [(K::Note, "cs"), (K::Duration, "4"), (K::Note, "bf")]
    );
    let tokens = tokenize_in(
        "cs4 bf",
        Start {
            mode: Mode::Note,
            language: Language::DEFAULT,
        },
    );
    assert_eq!(
        support::pairs(&tokens),
        [(K::Word, "cs"), (K::Number, "4"), (K::Word, "bf")]
    );
}

#[test]
fn the_language_does_not_reach_drum_lyric_figure_or_paper_words() {
    let english = Language::named("english").expect("english");
    for (mode, kind) in [
        (Mode::Drum, K::Word),
        (Mode::Lyric, K::Syllable),
        (Mode::Figure, K::Word),
        (Mode::Paper, K::Word),
    ] {
        let tokens = tokenize_in(
            "cs",
            Start {
                mode,
                language: english,
            },
        );
        assert_eq!(tokens[0].kind, kind, "{mode:?}");
    }
}
