//! MIDI-only data tables: General MIDI families, the keyboard set, the articulation-sibling
//! programs, the drum-name vocabulary and the hand suffixes of keyboard track names (the clef
//! sets per instrument are in `staff`). The crate-level `tables` module holds the MusicXML
//! tables and the drum map (`crate::tables::drum_token`).
//!
//! The families and program numbers are the General MIDI sound set (MIDI Association). The
//! sibling programs are the extra channels MuseScore files carry for an articulation.

use crate::catalogue;

/// The sixteen General MIDI program families of eight programs each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Family {
    Piano,
    ChromaticPercussion,
    Organ,
    Guitar,
    Bass,
    Strings,
    Ensemble,
    Brass,
    Reed,
    Pipe,
    SynthLead,
    SynthPad,
    SynthEffects,
    Ethnic,
    Percussive,
    SoundEffects,
}

const FAMILIES: [Family; 16] = [
    Family::Piano,
    Family::ChromaticPercussion,
    Family::Organ,
    Family::Guitar,
    Family::Bass,
    Family::Strings,
    Family::Ensemble,
    Family::Brass,
    Family::Reed,
    Family::Pipe,
    Family::SynthLead,
    Family::SynthPad,
    Family::SynthEffects,
    Family::Ethnic,
    Family::Percussive,
    Family::SoundEffects,
];

/// The family of a zero-based program (a program above 127 counts as sound effects).
pub(crate) fn family(program: u8) -> Family {
    FAMILIES[usize::from(program / 8).min(15)]
}

/// Whether a track name naming program `named` confirms program `program` as one instrument
/// kind (instrument rule 3 in `parts.rs`): the same General MIDI family, or bowed strings and
/// the string ensembles (a "Violins" track played with a string-ensemble sound).
pub(crate) fn same_kind(named: u8, program: u8) -> bool {
    let strings = |p: u8| matches!(p, 40..=45 | 48..=51);
    family(named) == family(program) || (strings(named) && strings(program))
}

/// The keyboard, organ, harp, celesta and mallet programs: the parts a keyboard split may
/// apply to, and the programs whose consecutive channels or tracks form one two-staff part.
pub(crate) fn is_keyboard(program: u8) -> bool {
    matches!(program, 0..=8 | 11 | 12 | 16..=23 | 46)
}

/// The organs (a third, pedal staff is allowed for them).
pub(crate) fn is_organ(program: u8) -> bool {
    matches!(program, 16..=20)
}

/// Whether a track's channel playing `other` is an articulation of its main program `main`
/// and so stays in its staff: pizzicato and tremolo channels of bowed strings,
/// the acoustic bass of a contrabass, the other guitar and bass sounds of a guitar or a bass
/// (muted, harmonics, distortion, slap), the mute of a brass instrument, the other choir
/// sounds of a choir; a second channel with the same program (MuseScore plays a keyboard
/// part's chord symbols so, a DAW track two hands so). Symmetric, so the main channel may be
/// the articulation one.
pub(crate) fn is_sibling(main: u8, other: u8) -> bool {
    main == other || sibling_of(main, other) || sibling_of(other, main)
}

fn sibling_of(head: u8, art: u8) -> bool {
    match head {
        40..=42 | 48 | 49 => matches!(art, 44 | 45),
        43 => matches!(art, 32 | 44 | 45),
        24..=31 => matches!(art, 24..=31 | 120),
        32..=39 => matches!(art, 32..=39),
        56..=63 => art == 59,
        52..=54 => matches!(art, 52..=54),
        _ => false,
    }
}

/// Programs that mark an articulation channel rather than an instrument: tremolo and
/// pizzicato strings, muted trumpet. A track's head program is never one of them while the
/// track has another ("Violin" with a pizzicato channel stays a violin).
pub(crate) fn is_articulation(program: u8) -> bool {
    matches!(program, 44 | 45 | 59)
}

// ---------------------------------------------------------------------------------------
// Names

/// Words of a track name that name a drum part (the percussion detector), besides
/// what `catalogue::from_track_name` already reads as drums.
const DRUM_WORDS: &[&str] = &[
    "drum",
    "drums",
    "drumset",
    "drumsets",
    "drumkit",
    "drumkits",
    "kit",
    "percussion",
    "percussions",
    "perc",
    "kick",
    "snare",
    "snares",
    "hihat",
    "hihats",
    "toms",
    "cymbal",
    "cymbals",
    "batterie",
    "schlagzeug",
    "schlagwerk",
    "bateria",
    "batería",
    "batteria",
    "trommel",
    "trommeln",
];

/// Whether a track name names drums (a drum word, case-insensitive, also in camelCase).
pub(crate) fn names_drums(name: &str) -> bool {
    if catalogue::from_track_name(name) == Some(catalogue::DRUMS) {
        return true;
    }
    words(name).iter().any(|w| DRUM_WORDS.contains(&w.as_str()))
}

/// The lower-cased words of a name: split at anything not alphanumeric and at camelCase
/// boundaries (`pianoUpper` -> `piano`, `upper`).
pub(crate) fn words(name: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut prev_lower = false;
    for c in name.chars() {
        if !c.is_alphanumeric() {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            prev_lower = false;
            continue;
        }
        if c.is_uppercase() && prev_lower && !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
        prev_lower = c.is_lowercase() || c.is_numeric();
        cur.extend(c.to_lowercase());
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// The hand (or the organ pedal) a track-name suffix states.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Hand {
    Upper,
    Lower,
    Pedal,
}

/// Hand suffixes, lower case; the two-word forms first.
const HAND_SUFFIXES: &[(&str, Hand)] = &[
    ("right hand", Hand::Upper),
    ("left hand", Hand::Lower),
    ("upper", Hand::Upper),
    ("lower", Hand::Lower),
    ("right", Hand::Upper),
    ("left", Hand::Lower),
    ("pedal", Hand::Pedal),
    ("r.h.", Hand::Upper),
    ("l.h.", Hand::Lower),
    ("ped.", Hand::Pedal),
    ("r.h", Hand::Upper),
    ("l.h", Hand::Lower),
    ("rh", Hand::Upper),
    ("lh", Hand::Lower),
    ("ped", Hand::Pedal),
];

/// Splits a case-insensitive hand suffix off a name: `pianoUpper` and
/// `Piano - RH` are (`piano`, upper), `Right hand` is (``, upper). The suffix must follow a
/// separator or a camelCase boundary (`Flower` is no hand). The stem comes back lower-cased
/// and without trailing separators.
pub(crate) fn split_hand(name: &str) -> Option<(String, Hand)> {
    hand_split(name).map(|(stem, hand)| (stem.to_lowercase(), hand))
}

/// A name without its hand suffix, in its own case (`Piano RH` -> `Piano`); `None` without
/// a hand suffix.
pub(crate) fn without_hand(name: &str) -> Option<String> {
    hand_split(name).map(|(stem, _)| stem)
}

fn hand_split(name: &str) -> Option<(String, Hand)> {
    let trimmed: Vec<char> = name
        .trim()
        .trim_end_matches([')', ']', ' '])
        .chars()
        .collect();
    let lower: Vec<char> = trimmed
        .iter()
        .map(|c| {
            if c.is_ascii() {
                c.to_ascii_lowercase()
            } else {
                *c
            }
        })
        .collect();
    for (suffix, hand) in HAND_SUFFIXES {
        let suf: Vec<char> = suffix.chars().collect();
        if lower.len() < suf.len() || lower[lower.len() - suf.len()..] != suf[..] {
            continue;
        }
        let n_stem = lower.len() - suf.len();
        let boundary = match n_stem.checked_sub(1).map(|i| trimmed[i]) {
            None => true,
            Some(c) if !c.is_alphanumeric() => true,
            // camelCase: the suffix starts upper case after a lower-case letter or a digit
            Some(before) => {
                trimmed[n_stem].is_uppercase() && (before.is_lowercase() || before.is_numeric())
            }
        };
        if !boundary {
            continue;
        }
        let stem: String = trimmed[..n_stem].iter().collect();
        let stem = stem
            .trim_end_matches(|c: char| !c.is_alphanumeric())
            .to_string();
        return Some((stem, *hand));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn families_follow_the_gm_blocks() {
        assert_eq!(family(0), Family::Piano);
        assert_eq!(family(7), Family::Piano);
        assert_eq!(family(8), Family::ChromaticPercussion);
        assert_eq!(family(40), Family::Strings);
        assert_eq!(family(48), Family::Ensemble);
        assert_eq!(family(127), Family::SoundEffects);
        assert!(same_kind(42, 40) && same_kind(40, 48) && same_kind(48, 42));
        assert!(!same_kind(42, 52) && !same_kind(24, 32) && !same_kind(56, 64));
        assert!(same_kind(25, 27) && same_kind(52, 54));
    }

    #[test]
    fn keyboard_set_and_organs() {
        for p in [0, 1, 6, 7, 8, 11, 12, 16, 19, 21, 23, 46] {
            assert!(is_keyboard(p), "{p}");
        }
        for p in [9, 10, 13, 24, 40, 47, 52] {
            assert!(!is_keyboard(p), "{p}");
        }
        assert!(is_organ(19) && !is_organ(21));
    }

    #[test]
    fn articulation_siblings() {
        // violin with pizzicato and tremolo channels, either way round
        assert!(is_sibling(40, 45) && is_sibling(45, 40) && is_sibling(40, 44));
        assert!(is_sibling(43, 32) && is_sibling(32, 43));
        assert!(is_sibling(56, 59) && is_sibling(57, 59) && is_sibling(60, 59));
        assert!(is_sibling(27, 29) && is_sibling(33, 36) && is_sibling(52, 53));
        // different instruments are not articulations of each other
        assert!(!is_sibling(40, 41) && !is_sibling(0, 40) && !is_sibling(24, 33));
        assert!(!is_sibling(44, 45) && is_sibling(7, 7) && is_sibling(40, 40));
        assert!(is_articulation(45) && !is_articulation(40));
    }

    #[test]
    fn drum_names() {
        for n in [
            "Drums",
            "Drum Set",
            "drumKit",
            "Percussion",
            "Perc.",
            "Bass Drum",
            "Schlagzeug",
        ] {
            assert!(names_drums(n), "{n}");
        }
        for n in ["Piano", "Timpani", "Bass", "Kitchen", "", "Snarky"] {
            assert!(!names_drums(n), "{n}");
        }
    }

    #[test]
    fn words_split_camel_case_and_separators() {
        assert_eq!(words("pianoUpper"), vec!["piano", "upper"]);
        assert_eq!(words("Violin I"), vec!["violin", "i"]);
        assert_eq!(words("  Bass-Drum2 "), vec!["bass", "drum2"]);
        assert_eq!(words("ÉtudeRH"), vec!["étude", "rh"]);
        assert!(words("--").is_empty());
    }

    #[test]
    fn hand_suffixes() {
        let s = split_hand;
        assert_eq!(s("pianoUpper"), Some(("piano".into(), Hand::Upper)));
        assert_eq!(s("pianoLower"), Some(("piano".into(), Hand::Lower)));
        assert_eq!(s("Piano RH"), Some(("piano".into(), Hand::Upper)));
        assert_eq!(s("Piano - L.H."), Some(("piano".into(), Hand::Lower)));
        assert_eq!(s("Piano (Left)"), Some(("piano".into(), Hand::Lower)));
        assert_eq!(s("Right hand"), Some((String::new(), Hand::Upper)));
        assert_eq!(s("Left Hand"), Some((String::new(), Hand::Lower)));
        assert_eq!(s("organPedal"), Some(("organ".into(), Hand::Pedal)));
        assert_eq!(
            s("harpsichord_lower"),
            Some(("harpsichord".into(), Hand::Lower))
        );
        assert_eq!(s("KlavierLH"), Some(("klavier".into(), Hand::Lower)));
        assert_eq!(s("Flower"), None);
        assert_eq!(s("Wright"), None);
        assert_eq!(s("Piano"), None);
        assert_eq!(s(""), None);
        assert_eq!(s("Klavier rechts"), None);
        assert_eq!(without_hand("Piano RH").as_deref(), Some("Piano"));
        assert_eq!(without_hand("Right hand").as_deref(), Some(""));
        assert_eq!(without_hand("Piano"), None);
    }
}
