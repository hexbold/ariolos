//! Vocabulary: questions about a word, answered from the lists in `words/`.
//!
//! Most lists hold the vocabulary of one LilyPond version and are written by
//! `words/generate`. `own_earlier_markup_commands.txt` is kept by hand: it holds markup
//! commands of LilyPond 2.24 that the later version removed and imported files still use.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

/// A list of LilyPond that a word can be asked against.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Class {
    /// A name bound to an absolute dynamic or to a crescendo or decrescendo event, start
    /// or end; also the marks `<`, `>` and `!` of `\<`, `\>` and `\!`.
    Dynamic,
    /// A name bound to an articulation or a fingering.
    Articulation,
    /// A name bound to a scale: the second argument of `\key`.
    KeyMode,
    /// A length unit.
    Unit,
    /// A context name or one of its aliases.
    ContextName,
}

impl Class {
    /// Every class, in declaration order.
    pub const ALL: [Class; 5] = [
        Class::Dynamic,
        Class::Articulation,
        Class::KeyMode,
        Class::Unit,
        Class::ContextName,
    ];
}

/// The entries of a list file: its lines without blank lines and `#` comments.
fn entries(data: &'static str) -> impl Iterator<Item = &'static str> {
    data.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
}

type List = HashSet<&'static str>;

struct Words {
    dynamics: List,
    articulations: List,
    key_modes: List,
    units: List,
    context_names: List,
    defined: List,
    drum_names: List,
    /// Markup command word and its argument count.
    markup_commands: HashMap<&'static str, u32>,
}

macro_rules! file {
    ($file:literal) => {
        include_str!(concat!("../words/", $file))
    };
}

/// The `language name` lines of the note-name list.
pub(crate) fn note_names() -> impl Iterator<Item = (&'static str, &'static str)> {
    entries(file!("note_names.txt")).filter_map(|line| line.split_once(' '))
}

fn words() -> &'static Words {
    static WORDS: OnceLock<Words> = OnceLock::new();
    WORDS.get_or_init(|| {
        let list = |data| entries(data).collect::<List>();
        let defined = [
            file!("keywords.txt"),
            file!("commands.txt"),
            file!("articulations.txt"),
            file!("key_modes.txt"),
            file!("units.txt"),
            file!("context_name_commands.txt"),
        ];
        // `word count` lines; a later file replaces an earlier entry.
        let markup_commands = [
            file!("markup_commands.txt"),
            file!("own_earlier_markup_commands.txt"),
        ]
        .into_iter()
        .flat_map(entries)
        .filter_map(|line| {
            let (word, count) = line.split_once(' ')?;
            Some((word, count.trim().parse().ok()?))
        })
        .collect();
        Words {
            dynamics: list(file!("dynamics.txt")),
            articulations: list(file!("articulations.txt")),
            key_modes: list(file!("key_modes.txt")),
            units: list(file!("units.txt")),
            context_names: list(file!("context_names.txt")),
            defined: defined.into_iter().flat_map(entries).collect(),
            drum_names: list(file!("drum_names.txt")),
            markup_commands,
        }
    })
}

/// Whether `word`, written without a backslash, is in the list of `class`.
pub fn is(word: &str, class: Class) -> bool {
    let w = words();
    match class {
        Class::Dynamic => matches!(word, "<" | ">" | "!") || w.dynamics.contains(word),
        Class::Articulation => w.articulations.contains(word),
        Class::KeyMode => w.key_modes.contains(word),
        Class::Unit => w.units.contains(word),
        Class::ContextName => w.context_names.contains(word),
    }
}

/// Whether LilyPond defines `word` after a backslash: a reserved word, a command, an
/// articulation, a key mode, a unit or a context definition.
pub fn defined(word: &str) -> bool {
    words().defined.contains(word)
}

/// The number of arguments the markup command `word` takes; `None` when LilyPond has no
/// markup command of that name.
pub fn markup_arguments(word: &str) -> Option<u32> {
    words().markup_commands.get(word).copied()
}

/// Whether `word` is a percussion note name of drum mode.
pub(crate) fn is_drum(word: &str) -> bool {
    words().drum_names.contains(word)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_load_without_whitespace_in_an_entry() {
        let w = words();
        for (list, len) in [
            (&w.dynamics, 32),
            (&w.articulations, 67),
            (&w.key_modes, 9),
            (&w.units, 6),
            (&w.context_names, 44),
            (&w.drum_names, 129),
        ] {
            assert_eq!(list.len(), len);
            assert!(list.iter().all(|e| !e.contains(char::is_whitespace)));
        }
        assert_eq!(note_names().count(), 1201);
        let lines = entries(file!("markup_commands.txt")).count()
            + entries(file!("own_earlier_markup_commands.txt")).count();
        assert_eq!(w.markup_commands.len(), lines);
    }

    #[test]
    fn every_dynamic_is_a_command() {
        let w = words();
        let commands: List = entries(file!("commands.txt")).collect();
        for word in &w.dynamics {
            assert!(commands.contains(word), "{word}");
        }
    }

    #[test]
    fn earlier_markup_commands_come_from_the_hand_list_alone() {
        assert!(entries(file!("markup_commands.txt")).all(|e| !e.starts_with("roman ")));
        assert_eq!(markup_arguments("roman"), Some(1));
        assert_eq!(markup_arguments("bold"), Some(1));
        assert_eq!(markup_arguments("null"), Some(0));
        assert_eq!(markup_arguments("nothing-of-the-kind"), None);
    }
}
