//! LilyPond's note-name languages (`\language`) as the export path reads them. The model
//! parser for the editor accepts only `english`; [`crate::parse_export`] also reads files in
//! LilyPond's default `nederlands` (no `\language`) and in `deutsch`.

use crate::model::Step;

/// A note-name language. Alterations are in quarter tones (a sharp is 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteNames {
    English,
    Nederlands,
    Deutsch,
}

impl NoteNames {
    /// The language a `\language "name"` selects, if the exporter reads it.
    pub fn from_name(name: &str) -> Option<NoteNames> {
        match name {
            "english" => Some(NoteNames::English),
            "nederlands" => Some(NoteNames::Nederlands),
            "deutsch" => Some(NoteNames::Deutsch),
            _ => None,
        }
    }

    /// Step and alteration (quarter tones) of a note name, or `None` if the language has no
    /// such name.
    pub fn pitch(self, name: &str) -> Option<(Step, i8)> {
        match self {
            NoteNames::English => english(name),
            NoteNames::Nederlands => nederlands(name),
            NoteNames::Deutsch => deutsch(name),
        }
    }
}

fn step_of(c: char) -> Option<Step> {
    Some(match c {
        'c' => Step::C,
        'd' => Step::D,
        'e' => Step::E,
        'f' => Step::F,
        'g' => Step::G,
        'a' => Step::A,
        'b' => Step::B,
        _ => return None,
    })
}

/// The spellings the model parser reads.
fn english(name: &str) -> Option<(Step, i8)> {
    let mut chars = name.chars();
    let step = step_of(chars.next()?)?;
    let alter = match chars.as_str() {
        "" => 0,
        "s" | "sharp" | "-sharp" => 2,
        "ss" | "x" | "sharpsharp" | "-sharpsharp" => 4,
        "f" | "flat" | "-flat" => -2,
        "ff" | "flatflat" | "-flatflat" => -4,
        "qs" => 1,
        "qf" => -1,
        "tqs" => 3,
        "tqf" => -3,
        _ => return None,
    };
    Some((step, alter))
}

/// The suffixes nederlands and deutsch share after a consonant step name.
fn dutch_suffix(suffix: &str) -> Option<i8> {
    Some(match suffix {
        "eses" => -4,
        "eseh" => -3,
        "es" => -2,
        "eh" => -1,
        "" => 0,
        "ih" => 1,
        "is" => 2,
        "isih" => 3,
        "isis" => 4,
        _ => return None,
    })
}

fn nederlands(name: &str) -> Option<(Step, i8)> {
    // E and A also drop the step's own vowel before a flat: `es`, `eses`, `as`, `ases`.
    match name {
        "es" => return Some((Step::E, -2)),
        "eses" => return Some((Step::E, -4)),
        "as" => return Some((Step::A, -2)),
        "ases" => return Some((Step::A, -4)),
        _ => {}
    }
    let mut chars = name.chars();
    let step = step_of(chars.next()?)?;
    Some((step, dutch_suffix(chars.as_str())?))
}

fn deutsch(name: &str) -> Option<(Step, i8)> {
    // E and A only in the contracted flat forms; H is B and `b` is B flat.
    let special = match name {
        "eses" => (Step::E, -4),
        "eseh" => (Step::E, -3),
        "es" => (Step::E, -2),
        "eh" | "eeh" => (Step::E, -1),
        "asas" | "ases" => (Step::A, -4),
        "asah" | "aseh" => (Step::A, -3),
        "as" => (Step::A, -2),
        "ah" | "aeh" => (Step::A, -1),
        "heses" => (Step::B, -4),
        "heseh" => (Step::B, -3),
        "b" => (Step::B, -2),
        "heh" => (Step::B, -1),
        _ => {
            let mut chars = name.chars();
            let step = match chars.next()? {
                'h' => Step::B,
                'b' => return None,
                c => step_of(c)?,
            };
            let alter = dutch_suffix(chars.as_str())?;
            // Flats of E, A and H exist only in the forms above.
            if alter < 0 && matches!(step, Step::E | Step::A | Step::B) {
                return None;
            }
            (step, alter)
        }
    };
    Some(special)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_follow_lilypond_tables() {
        let n = NoteNames::Nederlands;
        assert_eq!(n.pitch("cis"), Some((Step::C, 2)));
        assert_eq!(n.pitch("bes"), Some((Step::B, -2)));
        assert_eq!(n.pitch("es"), Some((Step::E, -2)));
        assert_eq!(n.pitch("ees"), Some((Step::E, -2)));
        assert_eq!(n.pitch("aeses"), Some((Step::A, -4)));
        assert_eq!(n.pitch("feh"), Some((Step::F, -1)));
        assert_eq!(n.pitch("fs"), None);
        assert_eq!(n.pitch("h"), None);
        let d = NoteNames::Deutsch;
        assert_eq!(d.pitch("h"), Some((Step::B, 0)));
        assert_eq!(d.pitch("b"), Some((Step::B, -2)));
        assert_eq!(d.pitch("his"), Some((Step::B, 2)));
        assert_eq!(d.pitch("heses"), Some((Step::B, -4)));
        assert_eq!(d.pitch("asas"), Some((Step::A, -4)));
        assert_eq!(d.pitch("es"), Some((Step::E, -2)));
        assert_eq!(d.pitch("fis"), Some((Step::F, 2)));
        assert_eq!(d.pitch("ees"), None);
        assert_eq!(d.pitch("hes"), None);
        assert_eq!(d.pitch("bes"), None);
        let e = NoteNames::English;
        assert_eq!(e.pitch("bf"), Some((Step::B, -2)));
        assert_eq!(e.pitch("c-sharp"), Some((Step::C, 2)));
        assert_eq!(e.pitch("cis"), None);
        assert_eq!(NoteNames::from_name("italiano"), None);
    }
}
