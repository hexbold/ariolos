//! Names an imported score must not give its variables: the words the LilyPond input language
//! defines after a backslash (the lexer's keyword, command, articulation, context-name and
//! unit lists) and two words of the importer.
//!
//! A variable named like one of these words would redefine it for the rest of the file, and
//! the lexer would not read `\name` as a reference to the variable. The lists are read from
//! ariolos-lex, so a word added there is reserved here as well.

use std::collections::HashSet;
use std::sync::OnceLock;

/// `crates/ariolos-lex/words/*.txt`: one word per line, `#` comments, exact comparison.
const LISTS: [&str; 5] = [
    include_str!("../../ariolos-lex/words/keywords.txt"),
    include_str!("../../ariolos-lex/words/commands.txt"),
    include_str!("../../ariolos-lex/words/articulations.txt"),
    include_str!("../../ariolos-lex/words/context_names.txt"),
    include_str!("../../ariolos-lex/words/units.txt"),
];

/// The lower-case forms of the context names `Voice` and `Staff`: the variable a part of that
/// name would get.
const OWN: [&str; 2] = ["voice", "staff"];

/// The entries of a word list.
fn entries(list: &'static str) -> impl Iterator<Item = &'static str> {
    list.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
}

fn words() -> &'static HashSet<&'static str> {
    static WORDS: OnceLock<HashSet<&'static str>> = OnceLock::new();
    WORDS.get_or_init(|| LISTS.into_iter().flat_map(entries).chain(OWN).collect())
}

/// Whether a variable must not be called `name`.
pub fn is_reserved(name: &str) -> bool {
    words().contains(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reserved_words() {
        // keywords, commands, a dynamic, an articulation and its shorthand name, a context
        // name, a unit, the importer's own words
        for w in [
            "header",
            "once",
            "default",
            "alternative",
            "repeat",
            "drums",
            "tuplet",
            "voiceOne",
            "pp",
            "staccato",
            "dashDot",
            "Staff",
            "mm",
            "voice",
            "staff",
        ] {
            assert!(is_reserved(w), "{w}");
        }
        for w in ["violin", "pianoUpper", "Notes", "notes", "", "# comment"] {
            assert!(!is_reserved(w), "{w}");
        }
    }

    #[test]
    fn every_entry_of_every_list_is_reserved() {
        for list in LISTS {
            let mut count = 0;
            for word in entries(list) {
                assert!(is_reserved(word), "{word}");
                assert!(!word.contains(char::is_whitespace), "{word:?}");
                count += 1;
            }
            assert!(count > 0, "an empty list");
        }
    }
}
