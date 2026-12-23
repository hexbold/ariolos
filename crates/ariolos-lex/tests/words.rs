//! The word lists: every entry is asked through the lexer, in the place where the lexer
//! consults its list.

mod support;

use std::collections::BTreeSet;

use ariolos_lex::{tokenize, tokenize_in, words, Class, Kind as K, Language, Mode, Start};
use support::in_mode;

macro_rules! list {
    ($file:literal) => {
        entries(include_str!(concat!("../words/", $file)))
    };
}

/// The entries of a list file: its lines without blank lines and `#` comments.
fn entries(data: &'static str) -> Vec<&'static str> {
    data.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect()
}

/// The first word of every entry.
fn first_words(lines: &[&'static str]) -> Vec<&'static str> {
    lines
        .iter()
        .filter_map(|line| line.split(' ').next())
        .collect()
}

/// The six lists whose words LilyPond defines after a backslash.
fn defined_lists() -> Vec<Vec<&'static str>> {
    vec![
        list!("keywords.txt"),
        list!("commands.txt"),
        list!("articulations.txt"),
        list!("key_modes.txt"),
        list!("units.txt"),
        list!("context_name_commands.txt"),
    ]
}

/// Every word of every list file.
fn every_word() -> BTreeSet<&'static str> {
    let mut all: BTreeSet<&'static str> = defined_lists().into_iter().flatten().collect();
    all.extend(list!("dynamics.txt"));
    all.extend(list!("context_names.txt"));
    all.extend(list!("drum_names.txt"));
    all.extend(first_words(&list!("markup_commands.txt")));
    all.extend(first_words(&list!("own_earlier_markup_commands.txt")));
    all.extend(
        list!("note_names.txt")
            .iter()
            .filter_map(|line| line.split(' ').nth(1)),
    );
    all
}

fn class_list(class: Class) -> Vec<&'static str> {
    match class {
        Class::Dynamic => list!("dynamics.txt"),
        Class::Articulation => list!("articulations.txt"),
        Class::KeyMode => list!("key_modes.txt"),
        Class::Unit => list!("units.txt"),
        Class::ContextName => list!("context_names.txt"),
    }
}

/// A letter run, or letter runs joined by single `-` or `_`; a letter is an ASCII letter
/// or any character outside ASCII.
fn has_word_shape(word: &str) -> bool {
    let letter = |c: char| c.is_ascii_alphabetic() || !c.is_ascii();
    !word.is_empty()
        && word
            .split(['-', '_'])
            .all(|run| !run.is_empty() && run.chars().all(letter))
}

#[test]
fn the_lists_have_the_sizes_of_lilypond_2_26() {
    for (name, lines, size) in [
        ("keywords", list!("keywords.txt"), 50),
        ("commands", list!("commands.txt"), 461),
        ("articulations", list!("articulations.txt"), 67),
        ("dynamics", list!("dynamics.txt"), 32),
        ("key_modes", list!("key_modes.txt"), 9),
        ("units", list!("units.txt"), 6),
        (
            "context_name_commands",
            list!("context_name_commands.txt"),
            43,
        ),
        ("context_names", list!("context_names.txt"), 44),
        ("markup_commands", list!("markup_commands.txt"), 200),
        (
            "own_earlier_markup_commands",
            list!("own_earlier_markup_commands.txt"),
            3,
        ),
        ("note_names", list!("note_names.txt"), 1201),
        ("drum_names", list!("drum_names.txt"), 129),
    ] {
        assert_eq!(lines.len(), size, "{name}");
        let distinct: BTreeSet<&str> = lines.iter().copied().collect();
        assert_eq!(distinct.len(), size, "{name} repeats an entry");
    }
}

#[test]
fn every_entry_of_a_command_class_is_a_command_with_that_class() {
    for class in [
        Class::Dynamic,
        Class::Articulation,
        Class::KeyMode,
        Class::Unit,
    ] {
        for word in class_list(class) {
            let source = format!("\\{word}");
            for mode in Mode::ALL {
                let tokens = in_mode(&source, mode);
                assert_eq!(tokens.len(), 1, "{source} {mode:?}");
                assert_eq!(tokens[0].kind, K::Command, "{source} {mode:?}");
                assert_eq!(tokens[0].name(), word);
                assert!(tokens[0].is(class), "{source} {class:?}");
            }
        }
    }
}

#[test]
fn every_context_name_is_a_word_with_the_class() {
    for word in class_list(Class::ContextName) {
        for mode in [
            Mode::Block,
            Mode::Paper,
            Mode::Note,
            Mode::Chord,
            Mode::Drum,
            Mode::Figure,
        ] {
            let tokens = in_mode(word, mode);
            assert_eq!(tokens.len(), 1, "{word} {mode:?}");
            assert_eq!(tokens[0].kind, K::Word, "{word} {mode:?}");
            assert!(tokens[0].is(Class::ContextName), "{word}");
        }
    }
}

#[test]
fn no_other_word_has_a_class() {
    let all = every_word();
    for class in Class::ALL {
        let members: BTreeSet<&str> = class_list(class).into_iter().collect();
        for &word in &all {
            assert_eq!(
                words::is(word, class),
                members.contains(word),
                "{word} {class:?}"
            );
        }
    }
}

#[test]
fn the_hairpin_marks_are_dynamics() {
    for mark in ["<", ">", "!"] {
        assert!(words::is(mark, Class::Dynamic), "{mark}");
        for class in [
            Class::Articulation,
            Class::KeyMode,
            Class::Unit,
            Class::ContextName,
        ] {
            assert!(!words::is(mark, class), "{mark} {class:?}");
        }
    }
    for other in [
        "=", "[", "]", "-", "^", "~", "*", "%", "(", ")", "\\", "", "+",
    ] {
        assert!(!words::is(other, Class::Dynamic), "{other:?}");
    }
}

#[test]
fn named_members_of_the_classes() {
    assert!(words::is("cresc", Class::Dynamic) && words::defined("cresc"));
    for word in [
        "endcr",
        "enddecr",
        "enddim",
        "endcresc",
        "enddecresc",
        "cr",
        "decr",
        "mf",
    ] {
        assert!(words::is(word, Class::Dynamic), "{word}");
    }
    assert!(words::is("staff-space", Class::Unit) && words::defined("staff-space"));
    assert!(words::is("fermata", Class::Articulation));
    assert!(words::is("major", Class::KeyMode));
    assert!(words::is("Timing", Class::ContextName) && !words::defined("Timing"));
    assert!(words::is("Staff", Class::ContextName) && words::defined("Staff"));
}

#[test]
fn defined_is_the_union_of_the_seven_lists() {
    let defined: BTreeSet<&str> = defined_lists().into_iter().flatten().collect();
    for &word in &every_word() {
        assert_eq!(words::defined(word), defined.contains(word), "{word}");
    }
    for word in ["", "mine", "Mf", "\\mf", "freygish"] {
        assert!(!words::defined(word), "{word:?}");
    }
}

#[test]
fn every_defined_word_is_a_command_after_a_backslash() {
    for word in defined_lists().into_iter().flatten() {
        let source = format!("\\{word}");
        let expected = match word {
            "breve" | "longa" | "maxima" => K::Duration,
            "markup" | "markuplist" => K::Markup,
            _ => K::Command,
        };
        for mode in Mode::ALL {
            let tokens = in_mode(&source, mode);
            assert_eq!(tokens.len(), 1, "{source} {mode:?}");
            assert_eq!(tokens[0].kind, expected, "{source} {mode:?}");
        }
    }
}

#[test]
fn a_listed_word_that_is_not_defined_is_a_reference_after_a_backslash() {
    let defined: BTreeSet<&str> = defined_lists().into_iter().flatten().collect();
    let mut checked = 0;
    for &word in &every_word() {
        if defined.contains(word) {
            continue;
        }
        let source = format!("\\{word}");
        let tokens = in_mode(&source, Mode::Note);
        assert_eq!(tokens.len(), 1, "{source}");
        assert_eq!(tokens[0].kind, K::Reference, "{source}");
        checked += 1;
    }
    assert!(checked > 500);
}

#[test]
fn every_note_name_is_a_note_in_its_language_and_has_the_word_shape() {
    for line in list!("note_names.txt") {
        let (language, name) = line.split_once(' ').unwrap_or_else(|| panic!("{line}"));
        assert!(has_word_shape(name), "{line}");
        let language = Language::named(language).unwrap_or_else(|| panic!("{line}"));
        assert!(language.is_note(name), "{line}");
        for mode in [Mode::Note, Mode::Chord] {
            let tokens = tokenize_in(&format!("{name}4"), Start { mode, language });
            assert_eq!(
                support::pairs(&tokens),
                [(K::Note, name), (K::Duration, "4")],
                "{line} {mode:?}"
            );
        }
        // Through a file that names the language.
        let source = format!("\\language \"{}\" {{ {name} }}", language.name());
        let tokens = tokenize(&source);
        assert_eq!(
            (tokens[3].kind, tokens[3].text.as_str()),
            (K::Note, name),
            "{line}"
        );
    }
}

#[test]
fn a_note_name_is_a_note_in_no_language_that_does_not_list_it() {
    let lines = list!("note_names.txt");
    let listed: BTreeSet<(&str, &str)> = lines
        .iter()
        .filter_map(|line| line.split_once(' '))
        .collect();
    let languages: BTreeSet<&str> = listed.iter().map(|&(language, _)| language).collect();
    let names: BTreeSet<&str> = listed.iter().map(|&(_, name)| name).collect();
    assert_eq!(languages.len(), 16);
    for &language in &languages {
        let known = Language::named(language).unwrap_or_else(|| panic!("{language}"));
        for &name in &names {
            assert_eq!(
                known.is_note(name),
                listed.contains(&(language, name)),
                "{language} {name}"
            );
        }
    }
}

#[test]
fn every_drum_name_is_a_note_in_drum_mode_and_has_the_word_shape() {
    let notes: BTreeSet<&str> = list!("note_names.txt")
        .iter()
        .filter_map(|line| line.split(' ').nth(1))
        .collect();
    for name in list!("drum_names.txt") {
        assert!(has_word_shape(name), "{name}");
        assert!(!matches!(name, "r" | "R" | "s" | "q"), "{name}");
        assert!(!notes.contains(name), "{name} is a note name");
        let tokens = in_mode(&format!("{name}8"), Mode::Drum);
        assert_eq!(
            support::pairs(&tokens),
            [(K::Note, name), (K::Duration, "8")],
            "{name}"
        );
        let tokens = tokenize(&format!("\\drummode {{ {name} }}"));
        assert_eq!(
            (tokens[2].kind, tokens[2].text.as_str()),
            (K::Note, name),
            "{name}"
        );
        // Outside drum mode the name is a plain word.
        assert_eq!(in_mode(name, Mode::Note)[0].kind, K::Word, "{name}");
    }
}

#[test]
fn neither_a_rest_word_nor_a_chord_modifier_is_a_note_name() {
    let notes: BTreeSet<&str> = list!("note_names.txt")
        .iter()
        .filter_map(|line| line.split(' ').nth(1))
        .collect();
    for word in ["r", "R", "s", "q", "aug", "dim", "m", "maj", "min", "sus"] {
        assert!(!notes.contains(word), "{word}");
    }
}

#[test]
fn every_markup_command_takes_its_arguments() {
    let mut commands = list!("markup_commands.txt");
    commands.extend(list!("own_earlier_markup_commands.txt"));
    for line in commands {
        let (word, count) = line.split_once(' ').unwrap_or_else(|| panic!("{line}"));
        let count: u32 = count.parse().unwrap_or_else(|_| panic!("{line}"));
        assert_eq!(words::markup_arguments(word), Some(count), "{line}");
        // One word per argument, and one more that the markup must leave alone.
        let markup = format!("\\markup \\{word}{}", " x".repeat(count as usize));
        let source = format!("{markup} z");
        let tokens = in_mode(&source, Mode::Note);
        assert_eq!(
            support::pairs(&tokens),
            [(K::Markup, markup.as_str()), (K::Word, "z")],
            "{line}"
        );
    }
    assert_eq!(words::markup_arguments("mine"), None);
    assert_eq!(words::markup_arguments("\\bold"), None);
}
