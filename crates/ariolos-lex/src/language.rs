//! Note-name languages: which words are pitches after `\language "name"`.

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::words;

/// The languages LilyPond has note names for.
const NAMES: [&str; 16] = [
    "catalan",
    "català",
    "deutsch",
    "english",
    "espanol",
    "español",
    "français",
    "italiano",
    "nederlands",
    "norsk",
    "portugues",
    "português",
    "semi-german",
    "suomi",
    "svenska",
    "vlaams",
];

/// A note-name language.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Language(u8);

/// Each note name with one bit per language that has it.
fn table() -> &'static HashMap<&'static str, u16> {
    static TABLE: OnceLock<HashMap<&'static str, u16>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut table = HashMap::new();
        for (language, name) in words::note_names() {
            if let Some(index) = NAMES.iter().position(|&n| n == language) {
                *table.entry(name).or_insert(0) |= 1 << index;
            }
        }
        table
    })
}

impl Language {
    /// The language of a file that names none: `nederlands`.
    pub const DEFAULT: Language = Language(8);

    /// The language called `name` in `\language "name"`.
    pub fn named(name: &str) -> Option<Language> {
        let index = NAMES.iter().position(|&n| n == name)?;
        Some(Language(index as u8))
    }

    pub fn name(self) -> &'static str {
        NAMES[usize::from(self.0)]
    }

    /// Whether `word` is a note name of this language.
    pub fn is_note(self, word: &str) -> bool {
        table()
            .get(word)
            .is_some_and(|languages| languages & (1 << self.0) != 0)
    }
}

impl Default for Language {
    fn default() -> Self {
        Language::DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn the_names_are_the_languages_of_the_list() {
        let listed: BTreeSet<&str> = words::note_names().map(|(language, _)| language).collect();
        let known: BTreeSet<&str> = NAMES.into_iter().collect();
        assert_eq!(listed, known);
        assert_eq!(Language::DEFAULT.name(), "nederlands");
        for name in NAMES {
            assert_eq!(Language::named(name).map(Language::name), Some(name));
        }
        assert_eq!(Language::named("klingon"), None);
    }

    #[test]
    fn a_name_is_a_note_only_in_its_languages() {
        let dutch = Language::DEFAULT;
        let english = Language::named("english").expect("english");
        let german = Language::named("deutsch").expect("deutsch");
        assert!(dutch.is_note("cis") && !english.is_note("cis") && german.is_note("cis"));
        assert!(english.is_note("cs") && english.is_note("c-sharp") && !dutch.is_note("cs"));
        assert!(german.is_note("h") && !dutch.is_note("h"));
        assert!(Language::named("français").expect("français").is_note("ré"));
        for word in ["r", "s", "R", "q", "x", ""] {
            assert!(!dutch.is_note(word) && !english.is_note(word), "{word:?}");
        }
    }
}
