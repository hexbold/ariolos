//! The reader's constant tables.

use ariolos_score::model::{Base, Step};

use crate::catalogue::{drum_names, GM_DRUMS};

/// The alteration of a `<alter>` as strict notation writes it: the nearest semitone up to a
/// double sharp or flat, a quarter tone between two toward the natural (`0.5` a natural,
/// `-1.5` a flat). Strict notation has no quarter tones (`cqs`).
pub fn nearest_semitone(alter: f64) -> f64 {
    let semitones = (alter.abs() - 0.5).ceil().clamp(0.0, 2.0);
    if alter < 0.0 {
        -semitones
    } else {
        semitones
    }
}

/// Number words `Zero` to `Sixteen`.
pub const NUM_WORDS: [&str; 17] = [
    "Zero", "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine", "Ten",
    "Eleven", "Twelve", "Thirteen", "Fourteen", "Fifteen", "Sixteen",
];

/// The base value of a `<type>`.
pub fn type_base(note_type: &str) -> Option<Base> {
    Some(match note_type {
        "maxima" => Base::Maxima,
        "long" => Base::Longa,
        "breve" => Base::Breve,
        "whole" => Base::Fraction(1),
        "half" => Base::Fraction(2),
        "quarter" => Base::Fraction(4),
        "eighth" => Base::Fraction(8),
        "16th" => Base::Fraction(16),
        "32nd" => Base::Fraction(32),
        "64th" => Base::Fraction(64),
        "128th" => Base::Fraction(128),
        _ => return None,
    })
}

/// The step of a lowercase step letter.
pub fn step_of(step: &str) -> Option<Step> {
    Some(match step {
        "c" => Step::C,
        "d" => Step::D,
        "e" => Step::E,
        "f" => Step::F,
        "g" => Step::G,
        "a" => Step::A,
        "b" => Step::B,
        _ => return None,
    })
}

/// The MusicXML dynamics written as themselves (`\p`).
const DYNAMICS: &[&str] = &[
    "p", "pp", "ppp", "pppp", "ppppp", "f", "ff", "fff", "ffff", "fffff", "mp", "mf", "fp", "sf",
    "sfp", "sff", "sfz", "fz", "sp", "spp", "rfz", "n",
];

/// Whether a MusicXML dynamic is written as itself.
pub fn is_dynamic(name: &str) -> bool {
    DYNAMICS.contains(&name)
}

/// What a MusicXML dynamic LilyPond has no command for is written as (the strict notation
/// writes no `\markup { \dynamic … }`): the dynamic nearest in meaning, or the letters as
/// an italic text where none is near (`pf`, piano then forte).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nearest {
    Dynamic(&'static str),
    Italic,
}

/// The MusicXML dynamics with no LilyPond command, each with what it is written as.
const DYNAMICS_NEAREST: &[(&str, Nearest)] = &[
    ("pppppp", Nearest::Dynamic("ppppp")),
    ("ffffff", Nearest::Dynamic("fffff")),
    ("sfpp", Nearest::Dynamic("sfp")),
    // rf and rfz are two spellings of rinforzando; sfzp and sfp of an accent then piano
    ("rf", Nearest::Dynamic("rfz")),
    ("sffz", Nearest::Dynamic("sfz")),
    ("sfzp", Nearest::Dynamic("sfp")),
    ("pf", Nearest::Italic),
];

/// A MusicXML dynamic with no LilyPond command, and what it is written as.
pub fn dynamic_nearest(name: &str) -> Option<Nearest> {
    DYNAMICS_NEAREST
        .iter()
        .find(|(n, _)| *n == name)
        .map(|&(_, w)| w)
}

/// MusicXML `<articulations>` tag -> LilyPond script.
const ARTICULATIONS: &[(&str, &str)] = &[
    ("accent", "accent"),
    ("strong-accent", "marcato"),
    ("staccato", "staccato"),
    ("tenuto", "tenuto"),
    ("detached-legato", "portato"),
    ("staccatissimo", "staccatissimo"),
    ("spiccato", "staccatissimo"),
];

fn lookup(table: &[(&str, &'static str)], tag: &str) -> Option<&'static str> {
    table.iter().find(|(t, _)| *t == tag).map(|&(_, n)| n)
}

/// The LilyPond script of an `<articulations>` tag.
pub fn articulation(tag: &str) -> Option<&'static str> {
    lookup(ARTICULATIONS, tag)
}

/// Articulations that shorten a note's sound.
pub fn is_shortening(tag: &str) -> bool {
    matches!(
        tag,
        "staccato" | "staccatissimo" | "portato" | "spiccato" | "detached-legato"
    )
}

/// MusicXML `<ornaments>` tag -> LilyPond script.
const ORNAMENTS: &[(&str, &str)] = &[
    ("trill-mark", "trill"),
    ("mordent", "mordent"),
    ("inverted-mordent", "prall"),
    ("turn", "turn"),
    ("inverted-turn", "reverseturn"),
    ("delayed-turn", "turn"),
    ("delayed-inverted-turn", "reverseturn"),
    ("shake", "prall"),
];

/// The LilyPond script of an `<ornaments>` tag.
pub fn ornament(tag: &str) -> Option<&'static str> {
    lookup(ORNAMENTS, tag)
}

/// MusicXML `<technical>` tag -> LilyPond script. A `<harmonic/>` is the
/// flageolet circle (strict notation has no `\harmonic`).
const TECHNICAL: &[(&str, &str)] = &[
    ("up-bow", "upbow"),
    ("down-bow", "downbow"),
    ("harmonic", "flageolet"),
    ("open-string", "open"),
    ("stopped", "stopped"),
    ("snap-pizzicato", "snappizzicato"),
    ("thumb-position", "thumb"),
];

/// The LilyPond script of a `<technical>` tag.
pub fn technical(tag: &str) -> Option<&'static str> {
    lookup(TECHNICAL, tag)
}

/// `<fermata>` shape -> LilyPond script; "", "normal", "double-dot",
/// "half-curve", "curlew" and unknown shapes are the plain fermata.
const FERMATAS: &[(&str, &str)] = &[
    ("angled", "shortfermata"),
    ("square", "longfermata"),
    ("double-angled", "veryshortfermata"),
    ("double-square", "verylongfermata"),
];

/// The LilyPond fermata of a `<fermata>` shape (the plain one for an unknown shape).
pub fn fermata(shape: &str) -> &'static str {
    lookup(FERMATAS, shape).unwrap_or("fermata")
}

/// Every script name the reader writes (`-\accent`, `\fermata`, ...), from its tables and
/// the other-articulation `espressivo`.
pub fn script_names() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = [ARTICULATIONS, ORNAMENTS, TECHNICAL, FERMATAS]
        .iter()
        .flat_map(|t| t.iter().map(|&(_, n)| n))
        .chain(["fermata", "espressivo"])
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// Every dynamic the importer writes as a command: [`is_dynamic`] and the nearest dynamics.
pub fn dynamic_names() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = DYNAMICS
        .iter()
        .copied()
        .chain(DYNAMICS_NEAREST.iter().filter_map(|&(_, w)| match w {
            Nearest::Dynamic(d) => Some(d),
            Nearest::Italic => None,
        }))
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// Fifths from the tonic of `mode` to the tonic of its relative major.
pub fn mode_fifths(mode: &str) -> Option<i64> {
    Some(match mode {
        "major" | "ionian" => 0,
        "minor" | "aeolian" => 3,
        "dorian" => 2,
        "phrygian" => 4,
        "lydian" => -1,
        "mixolydian" => 1,
        "locrian" => 5,
        _ => return None,
    })
}

/// The children of `<note>` the reader knows.
pub fn note_known(tag: &str) -> bool {
    matches!(
        tag,
        "pitch"
            | "unpitched"
            | "rest"
            | "chord"
            | "grace"
            | "cue"
            | "duration"
            | "tie"
            | "instrument"
            | "voice"
            | "type"
            | "dot"
            | "accidental"
            | "time-modification"
            | "stem"
            | "notehead"
            | "staff"
            | "beam"
            | "notations"
            | "lyric"
            | "play"
            | "listen"
            | "footnote"
            | "level"
    )
}

/// The shortest LilyPond drum name of a GM percussion key (the first of
/// equal length).
pub fn drum_token(key: i64) -> Option<&'static str> {
    let names = drum_names(key);
    let mut best: Option<&'static str> = None;
    for name in names {
        // the first of equal length wins (length, then table position)
        if best.is_none_or(|b| name.chars().count() < b.chars().count()) {
            best = Some(name);
        }
    }
    best
}

/// The GM percussion key of a drum name.
pub fn drum_key(token: &str) -> Option<i64> {
    // A later key wins a shared token.
    GM_DRUMS
        .iter()
        .rev()
        .find(|(_, pairs)| pairs.iter().any(|(n, a)| *n == token || *a == token))
        .map(|(k, _)| *k)
}

/// The command a crescendo or diminuendo word stands for: the words the strict gate refuses
/// as text (`text.cresc`): cresc, decresc, dim, crescendo, diminuendo, with or without a
/// point, in any case.
pub fn spelled_hairpin(text: &str) -> Option<&'static str> {
    let t = text.trim().trim_matches('"').trim().to_lowercase();
    let word = t.strip_suffix('.').unwrap_or(&t);
    match word {
        "cresc" | "crescendo" => Some("cresc"),
        "dim" | "diminuendo" => Some("dim"),
        "decresc" => Some("decresc"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crescendo_words_are_commands() {
        assert_eq!(spelled_hairpin("cresc."), Some("cresc"));
        assert_eq!(spelled_hairpin(" Cresc "), Some("cresc"));
        assert_eq!(spelled_hairpin("CRESCENDO"), Some("cresc"));
        assert_eq!(spelled_hairpin("dim."), Some("dim"));
        assert_eq!(spelled_hairpin("diminuendo"), Some("dim"));
        assert_eq!(spelled_hairpin("decresc."), Some("decresc"));
        assert_eq!(spelled_hairpin("poco cresc."), None);
        assert_eq!(spelled_hairpin("dim. e rit."), None);
        assert_eq!(spelled_hairpin("cresc.."), None);
    }

    #[test]
    fn drum_tokens_and_keys() {
        assert_eq!(drum_token(35), Some("bda"));
        assert_eq!(drum_token(38), Some("sn"));
        assert_eq!(drum_token(42), Some("hh"));
        assert_eq!(drum_token(44), Some("hhp"));
        assert_eq!(drum_token(62), Some("cghm"));
        assert_eq!(drum_token(81), Some("tri"));
        assert_eq!(drum_token(34), None);
        assert_eq!(drum_key("sn"), Some(38));
        assert_eq!(drum_key("snare"), Some(38));
        assert_eq!(drum_key("hhs"), Some(44));
        assert_eq!(drum_key("tt"), None);
        // Every token maps back to its key.
        for (k, _) in GM_DRUMS {
            assert_eq!(drum_key(drum_token(*k).unwrap()), Some(*k));
        }
    }

    #[test]
    fn lookups() {
        assert_eq!(type_base("16th"), Some(Base::Fraction(16)));
        assert_eq!(type_base("long"), Some(Base::Longa));
        assert_eq!(type_base("256th"), None);
        assert_eq!(step_of("b"), Some(Step::B));
        assert_eq!(step_of("h"), None);
        assert!(is_dynamic("sfz") && !is_dynamic("sffz"));
        assert_eq!(dynamic_nearest("sffz"), Some(Nearest::Dynamic("sfz")));
        assert_eq!(dynamic_nearest("pf"), Some(Nearest::Italic));
        assert_eq!(dynamic_nearest("p"), None);
        assert_eq!(fermata("square"), "longfermata");
        assert_eq!(fermata("curlew"), "fermata");
        assert_eq!(fermata("other"), "fermata");
        assert_eq!(mode_fifths("lydian"), Some(-1));
        assert_eq!(mode_fifths("none"), None);
        assert!(note_known("listen") && !note_known("notehead-text"));
        for (alter, semitone) in [
            (0.0, 0.0),
            (0.3, 0.0),
            (0.5, 0.0),
            (0.75, 1.0),
            (1.0, 1.0),
            (1.5, 1.0),
            (-0.5, 0.0),
            (-1.5, -1.0),
            (-2.0, -2.0),
            (3.0, 2.0),
            (-9.0, -2.0),
        ] {
            assert_eq!(nearest_semitone(alter), semitone, "{alter}");
        }
        assert_eq!(articulation("spiccato"), Some("staccatissimo"));
        assert!(is_shortening("portato") && !is_shortening("tenuto"));
        assert_eq!(ornament("shake"), Some("prall"));
        assert_eq!(technical("harmonic"), Some("flageolet"));
    }
}
