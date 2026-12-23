//! Serde types of the score model (format `ariolos-score` version 1).
//!
//! Every struct and tagged enum refuses unknown fields. An optional field is omitted when
//! absent and refused when `null` (the schema has no nullable field except
//! `lilypond_version`). Deserializing and re-serializing reproduces the model JSON up to
//! object key order; [`Score::to_canonical_json`] writes objects with sorted keys.
//!
//! Every number is read through `json_number`, so the model reads the same with and
//! without serde_json's `arbitrary_precision` feature (which the root workspace enables).

use serde::{de, Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeMap;
use std::fmt;
use std::num::NonZeroU32;

use crate::json_number::{number, Numbers};
use crate::{ModelError, MAX_DOTS, MAX_MODEL_BYTES};

/// Optional fields: absent is `None`, an explicit `null` is an error.
mod opt {
    use super::*;

    pub fn serialize<S: Serializer, T: Serialize>(v: &Option<T>, s: S) -> Result<S::Ok, S::Error> {
        match v {
            Some(x) => x.serialize(s),
            None => s.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
        d: D,
    ) -> Result<Option<T>, D::Error> {
        T::deserialize(d).map(Some)
    }
}

/// Optional numbers: like `opt`, read with [`number`].
mod opt_number {
    use super::*;

    pub use super::opt::serialize;

    pub fn deserialize<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
        d: D,
    ) -> Result<Option<T>, D::Error> {
        number(d).map(Some)
    }
}

fn ascii_only(text: &str, allow_digits: bool) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|b| b.is_ascii_alphabetic() || (allow_digits && b.is_ascii_digit()))
}

fn nullable_string<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    Option::<String>::deserialize(d)
}

fn streams_de<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    let streams = Vec::<String>::deserialize(d)?;
    match streams.iter().find(|s| !ascii_only(s, false)) {
        Some(bad) => Err(de::Error::custom(format!("invalid stream prefix {bad:?}"))),
        None => Ok(streams),
    }
}

/// A JSON object read into a sorted map; a repeated key is an error, not "last wins".
fn unique_map<'de, D: Deserializer<'de>, V: Deserialize<'de>>(
    d: D,
) -> Result<BTreeMap<String, V>, D::Error> {
    struct Visitor<V>(std::marker::PhantomData<V>);

    impl<'de, V: Deserialize<'de>> de::Visitor<'de> for Visitor<V> {
        type Value = BTreeMap<String, V>;

        fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
            f.write_str("an object")
        }

        fn visit_map<A: de::MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut out = BTreeMap::new();
            while let Some((key, value)) = map.next_entry::<String, V>()? {
                if out.insert(key.clone(), value).is_some() {
                    return Err(de::Error::custom(format!("duplicate key {key:?}")));
                }
            }
            Ok(out)
        }
    }

    d.deserialize_map(Visitor(std::marker::PhantomData))
}

fn label_de<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let label = String::deserialize(d)?;
    if ascii_only(&label, true) {
        Ok(label)
    } else {
        Err(de::Error::custom(format!(
            "invalid measure label {label:?}"
        )))
    }
}

fn time_value_de<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let value = String::deserialize(d)?;
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    match value.split_once('/') {
        Some((n, m)) if digits(n) && digits(m) => Ok(value),
        _ => Err(de::Error::custom(format!(
            "invalid time signature {value:?}"
        ))),
    }
}

// ---- constants and small value types -----------------------------------------------------------

macro_rules! const_str {
    ($(#[$m:meta])* $name:ident = $text:literal) => {
        $(#[$m])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
        pub struct $name;

        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.serialize_str($text)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                let v = String::deserialize(d)?;
                if v == $text {
                    Ok($name)
                } else {
                    Err(de::Error::custom(format!("expected {:?}, found {:?}", $text, v)))
                }
            }
        }
    };
}

const_str!(
    /// `"ariolos-score"`
    FormatId = "ariolos-score"
);
const_str!(
    /// `"drum"`
    DrumMode = "drum"
);
const_str!(
    /// `"default"`
    MarkDefault = "default"
);

/// The literal `true` (a flag that is either absent or `true`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct True;

impl Serialize for True {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_bool(true)
    }
}

impl<'de> Deserialize<'de> for True {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        if bool::deserialize(d)? {
            Ok(True)
        } else {
            Err(de::Error::custom("expected true"))
        }
    }
}

/// The literal `false` (the `braced` flag of grace groups, present only as `false`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct False;

impl Serialize for False {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_bool(false)
    }
}

impl<'de> Deserialize<'de> for False {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        if bool::deserialize(d)? {
            Err(de::Error::custom("expected false"))
        } else {
            Ok(False)
        }
    }
}

/// The version number `1`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VersionOne;

impl Serialize for VersionOne {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_u8(1)
    }
}

impl<'de> Deserialize<'de> for VersionOne {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        if number::<_, u8>(d)? == 1 {
            Ok(VersionOne)
        } else {
            Err(de::Error::custom("unsupported score model version"))
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Dir {
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Step {
    C,
    D,
    E,
    F,
    G,
    A,
    B,
}

impl Step {
    pub fn letter(self) -> char {
        match self {
            Step::C => 'c',
            Step::D => 'd',
            Step::E => 'e',
            Step::F => 'f',
            Step::G => 'g',
            Step::A => 'a',
            Step::B => 'b',
        }
    }
}

/// Alteration in semitones: -2 to 2 in steps of one half. Whole values are written as JSON
/// integers, halves as floats (`0.5`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Alter {
    halves: i8,
}

impl Alter {
    /// `halves` is the alteration in quarter tones (-4 to 4).
    pub fn from_halves(halves: i8) -> Option<Alter> {
        (-4..=4).contains(&halves).then_some(Alter { halves })
    }

    pub fn halves(self) -> i8 {
        self.halves
    }
}

impl Serialize for Alter {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        if self.halves % 2 == 0 {
            s.serialize_i8(self.halves / 2)
        } else {
            s.serialize_f64(f64::from(self.halves) / 2.0)
        }
    }
}

impl<'de> Deserialize<'de> for Alter {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl de::Visitor<'_> for V {
            type Value = Alter;

            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("an alteration from -2 to 2 in steps of 0.5")
            }

            fn visit_i64<E: de::Error>(self, v: i64) -> Result<Alter, E> {
                if (-2..=2).contains(&v) {
                    Ok(Alter {
                        halves: (v * 2) as i8,
                    })
                } else {
                    Err(E::custom("alteration out of range"))
                }
            }

            fn visit_u64<E: de::Error>(self, v: u64) -> Result<Alter, E> {
                self.visit_i64(i64::try_from(v).map_err(|_| E::custom("alteration out of range"))?)
            }

            fn visit_f64<E: de::Error>(self, v: f64) -> Result<Alter, E> {
                let doubled = v * 2.0;
                if doubled.fract() == 0.0 && (-4.0..=4.0).contains(&doubled) {
                    Ok(Alter {
                        halves: doubled as i8,
                    })
                } else {
                    Err(E::custom(
                        "alteration must be a multiple of 0.5 from -2 to 2",
                    ))
                }
            }
        }
        d.deserialize_any(Numbers(V))
    }
}

/// `octave` is scientific: c' is 4.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pitch {
    pub step: Step,
    pub alter: Alter,
    #[serde(default, with = "opt_number", skip_serializing_if = "Option::is_none")]
    pub octave: Option<i8>,
}

/// Number of dots, 1 to [`MAX_DOTS`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(into = "u8")]
pub struct Dots(u8);

impl Dots {
    pub fn new(count: u8) -> Option<Dots> {
        (1..=MAX_DOTS).contains(&count).then_some(Dots(count))
    }

    pub fn get(self) -> u8 {
        self.0
    }
}

impl TryFrom<u8> for Dots {
    type Error = String;

    fn try_from(count: u8) -> Result<Dots, String> {
        Dots::new(count).ok_or_else(|| format!("dots must be 1 to {MAX_DOTS}"))
    }
}

impl From<Dots> for u8 {
    fn from(d: Dots) -> u8 {
        d.0
    }
}

impl<'de> Deserialize<'de> for Dots {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Dots::try_from(number::<_, u8>(d)?).map_err(de::Error::custom)
    }
}

/// The note-value base of a duration: a power of two up to 128, or a named long value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Base {
    /// 1, 2, 4, ... 128: `Fraction(4)` is a quarter note.
    Fraction(u8),
    Breve,
    Longa,
    Maxima,
}

impl Serialize for Base {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            Base::Fraction(n) => s.serialize_u8(*n),
            Base::Breve => s.serialize_str("breve"),
            Base::Longa => s.serialize_str("longa"),
            Base::Maxima => s.serialize_str("maxima"),
        }
    }
}

impl<'de> Deserialize<'de> for Base {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl de::Visitor<'_> for V {
            type Value = Base;

            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a note value 1, 2, 4 ... 128 or breve, longa, maxima")
            }

            fn visit_u64<E: de::Error>(self, v: u64) -> Result<Base, E> {
                match u8::try_from(v) {
                    Ok(n) if n.is_power_of_two() && n <= 128 => Ok(Base::Fraction(n)),
                    _ => Err(E::custom("note value must be a power of two up to 128")),
                }
            }

            fn visit_i64<E: de::Error>(self, v: i64) -> Result<Base, E> {
                self.visit_u64(u64::try_from(v).map_err(|_| E::custom("negative note value"))?)
            }

            fn visit_str<E: de::Error>(self, v: &str) -> Result<Base, E> {
                match v {
                    "breve" => Ok(Base::Breve),
                    "longa" => Ok(Base::Longa),
                    "maxima" => Ok(Base::Maxima),
                    _ => Err(E::custom(format!("unknown note value {v:?}"))),
                }
            }
        }
        d.deserialize_any(Numbers(V))
    }
}

/// Explicit duration; `scale` is LilyPond's `*n/d` multiplier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Duration {
    pub base: Base,
    #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
    pub dots: Option<Dots>,
    #[serde(default, with = "opt_number", skip_serializing_if = "Option::is_none")]
    pub scale: Option<[NonZeroU32; 2]>,
}

impl Duration {
    pub fn plain(base: u8) -> Duration {
        Duration {
            base: Base::Fraction(base),
            dots: None,
            scale: None,
        }
    }
}

// ---- post-events ---------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SlurSide {
    #[serde(rename = "(")]
    Open,
    #[serde(rename = ")")]
    Close,
}

impl SlurSide {
    pub fn text(self) -> &'static str {
        match self {
            SlurSide::Open => "(",
            SlurSide::Close => ")",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BeamSide {
    #[serde(rename = "[")]
    Open,
    #[serde(rename = "]")]
    Close,
}

impl BeamSide {
    pub fn text(self) -> &'static str {
        match self {
            BeamSide::Open => "[",
            BeamSide::Close => "]",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum FingeringValue {
    Number(#[serde(deserialize_with = "number")] i64),
    Text(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Post {
    /// `~`
    Tie {
        #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
        dir: Option<Dir>,
    },
    /// `(` `)`
    Slur {
        value: SlurSide,
        #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
        dir: Option<Dir>,
    },
    /// `\(` `\)`
    PhrasingSlur {
        value: SlurSide,
        #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
        dir: Option<Dir>,
    },
    /// `[` `]`
    Beam { value: BeamSide },
    /// `\p` `\sfz` ...
    Dynamic {
        value: String,
        #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
        dir: Option<Dir>,
    },
    /// `\<` `\>` `\!` ...
    Hairpin {
        value: String,
        #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
        dir: Option<Dir>,
    },
    /// Articulations and ornaments by LilyPond name.
    Articulation {
        name: String,
        #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
        dir: Option<Dir>,
    },
    /// Post-event command: `\arpeggio`, `\sustainOn` ...
    Command {
        name: String,
        #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
        dir: Option<Dir>,
    },
    Fingering {
        value: FingeringValue,
        #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
        dir: Option<Dir>,
    },
    /// `\1`
    StringNumber {
        #[serde(deserialize_with = "number")]
        value: i64,
    },
    Text {
        text: String,
        #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
        dir: Option<Dir>,
    },
    /// `^\markup ...` kept verbatim.
    Markup {
        lily: String,
        #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
        dir: Option<Dir>,
    },
    /// Other post-events kept verbatim.
    Verbatim { lily: String },
}

// ---- items ---------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Accidental {
    Force,
    Cautionary,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChordNote {
    #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
    pub pitch: Option<Pitch>,
    #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
    pub drum: Option<String>,
    #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
    pub accidental: Option<Accidental>,
    #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
    pub pre: Option<Vec<String>>,
    #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
    pub post: Option<Vec<Post>>,
}

/// A comment line or block (`%text` or `%{ text %}`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Comment {
    pub text: String,
    #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
    pub block: Option<True>,
    #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
    pub blank_after: Option<True>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Note {
    #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
    pub pitch: Option<Pitch>,
    /// Drum token (DrumStaff).
    #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
    pub drum: Option<String>,
    #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
    pub accidental: Option<Accidental>,
    pub dur: Duration,
    #[serde(default, with = "opt_number", skip_serializing_if = "Option::is_none")]
    pub tremolo: Option<u32>,
    #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
    pub post: Option<Vec<Post>>,
}

/// `r`, or a pitched rest (`a'4\rest`) with `position`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rest {
    pub dur: Duration,
    #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
    pub position: Option<Pitch>,
    #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
    pub post: Option<Vec<Post>>,
}

/// Full-bar or multi-measure rest `R`, or the spacer `s`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spacing {
    pub dur: Duration,
    #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
    pub post: Option<Vec<Post>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chord {
    pub notes: Vec<ChordNote>,
    pub dur: Duration,
    #[serde(default, with = "opt_number", skip_serializing_if = "Option::is_none")]
    pub tremolo: Option<u32>,
    #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
    pub post: Option<Vec<Post>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tuplet {
    #[serde(deserialize_with = "number")]
    pub ratio: [NonZeroU32; 2],
    #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
    pub span: Option<Duration>,
    pub items: Vec<Item>,
    #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
    pub post: Option<Vec<Post>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GraceKind {
    Grace,
    Acciaccatura,
    Appoggiatura,
    SlashedGrace,
}

impl GraceKind {
    pub fn name(self) -> &'static str {
        match self {
            GraceKind::Grace => "grace",
            GraceKind::Acciaccatura => "acciaccatura",
            GraceKind::Appoggiatura => "appoggiatura",
            GraceKind::SlashedGrace => "slashedGrace",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Grace {
    pub kind: GraceKind,
    /// Present only as `false`: the group is not wrapped in braces.
    #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
    pub braced: Option<False>,
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AfterGrace {
    #[serde(default, with = "opt_number", skip_serializing_if = "Option::is_none")]
    pub fraction: Option<[i64; 2]>,
    pub main: Box<Item>,
    #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
    pub braced: Option<False>,
    pub items: Vec<Item>,
}

/// `<< >>` or `{ }`: the items of a simultaneous or sequential group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Group {
    pub items: Vec<Item>,
}

/// An item without fields (`\\` between voices, `|`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bare {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Clef {
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Key {
    pub tonic: Pitch,
    pub mode: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Time {
    #[serde(deserialize_with = "time_value_de")]
    pub value: String,
}

/// One or two beats-per-minute numbers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(into = "Vec<i64>")]
pub struct Bpm(Vec<i64>);

impl Bpm {
    pub fn new(values: Vec<i64>) -> Option<Bpm> {
        (1..=2).contains(&values.len()).then_some(Bpm(values))
    }

    pub fn values(&self) -> &[i64] {
        &self.0
    }
}

impl TryFrom<Vec<i64>> for Bpm {
    type Error = String;

    fn try_from(values: Vec<i64>) -> Result<Bpm, String> {
        Bpm::new(values).ok_or_else(|| "bpm takes one or two numbers".to_string())
    }
}

impl From<Bpm> for Vec<i64> {
    fn from(b: Bpm) -> Vec<i64> {
        b.0
    }
}

impl<'de> Deserialize<'de> for Bpm {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Bpm::try_from(number::<_, Vec<i64>>(d)?).map_err(de::Error::custom)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tempo {
    #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
    pub text_lily: Option<String>,
    #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
    pub unit: Option<Duration>,
    #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
    pub bpm: Option<Bpm>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Partial {
    pub dur: Duration,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Barline {
    pub value: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ottava {
    #[serde(deserialize_with = "number")]
    pub value: i64,
}

/// `\change Staff = "x"`
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    pub context: String,
    pub to: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mark {
    pub value: MarkDefault,
}

/// Argument-free command (`\breathe`, `\voiceOne` ...).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Command {
    pub name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Transposition {
    pub pitch: Pitch,
}

/// Typed placeholder: LilyPond kept verbatim.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Verbatim {
    pub kind: String,
    pub lily: String,
}

/// `\stream.label` in an assembly.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BarRef {
    pub stream: String,
    pub label: String,
}

/// `\variable`
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ref {
    pub name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ContextKeyword {
    New,
    Context,
}

impl ContextKeyword {
    pub fn name(self) -> &'static str {
        match self {
            ContextKeyword::New => "new",
            ContextKeyword::Context => "context",
        }
    }
}

/// `\new Staff = "id" \with { } music`
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Context {
    pub keyword: ContextKeyword,
    pub context: String,
    #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
    pub with: Option<Vec<BlockItem>>,
    pub music: Box<Item>,
}

/// `\repeat volta n { } \alternative { }`
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Repeat {
    pub kind: String,
    #[serde(default, with = "opt_number", skip_serializing_if = "Option::is_none")]
    pub count: Option<i64>,
    pub music: Box<Item>,
    #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
    pub alternatives: Option<Vec<Item>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LyricsKeyword {
    Lyrics,
    Addlyrics,
}

impl LyricsKeyword {
    pub fn name(self) -> &'static str {
        match self {
            LyricsKeyword::Lyrics => "lyrics",
            LyricsKeyword::Addlyrics => "addlyrics",
        }
    }
}

/// A lyric syllable, a skip, verbatim text or a comment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Syllable {
    Comment(SyllableComment),
    Skip(SyllableSkip),
    Lily(SyllableLily),
    Text(SyllableText),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SyllableComment {
    #[serde(rename = "type")]
    pub kind: CommentTag,
    pub text: String,
    #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
    pub block: Option<True>,
    #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
    pub blank_after: Option<True>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SyllableSkip {
    pub skip: True,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SyllableLily {
    pub lily: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SyllableText {
    pub text: String,
    #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
    pub dur: Option<Duration>,
    #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
    pub hyphen: Option<True>,
    #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
    pub extender: Option<True>,
}

const_str!(
    /// `"comment"`
    CommentTag = "comment"
);
const_str!(
    /// `"block"`
    BlockTag = "block"
);

/// `\lyricmode { }`, `\lyrics { }` or `\addlyrics { }` with syllables.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lyrics {
    #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
    pub keyword: Option<LyricsKeyword>,
    pub items: Vec<Syllable>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lyricsto {
    pub voice: String,
    pub music: Box<Item>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Addlyrics {
    pub music: Box<Item>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModeKind {
    Drummode,
    Drums,
    Notemode,
}

impl ModeKind {
    pub fn name(self) -> &'static str {
        match self {
            ModeKind::Drummode => "drummode",
            ModeKind::Drums => "drums",
            ModeKind::Notemode => "notemode",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mode {
    pub mode: ModeKind,
    pub music: Box<Item>,
}

/// One music item. Level 1 is structured, level 2 (`Verbatim`) keeps LilyPond text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Item {
    Note(Note),
    Rest(Rest),
    Mrest(Spacing),
    Skip(Spacing),
    Chord(Chord),
    Tuplet(Tuplet),
    Grace(Grace),
    AfterGrace(AfterGrace),
    Sim(Group),
    Seq(Group),
    VoiceSep(Bare),
    Clef(Clef),
    Key(Key),
    Time(Time),
    Tempo(Tempo),
    Partial(Partial),
    Barline(Barline),
    Barcheck(Bare),
    Ottava(Ottava),
    Change(Change),
    Mark(Mark),
    Command(Command),
    Transposition(Transposition),
    Verbatim(Verbatim),
    Comment(Comment),
    BarRef(BarRef),
    Ref(Ref),
    Context(Context),
    Repeat(Repeat),
    Lyrics(Lyrics),
    Lyricsto(Lyricsto),
    Addlyrics(Addlyrics),
    Mode(Mode),
}

// ---- blocks, top level, measures -----------------------------------------------------------------

/// `name = value` inside a block; the value is kept verbatim.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BlockAssign {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BlockVerbatim {
    pub lily: String,
}

/// `\context { }` inside `\layout`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InnerBlock {
    pub head: String,
    pub items: Vec<BlockItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum BlockItem {
    Assign(BlockAssign),
    Verbatim(BlockVerbatim),
    Comment(Comment),
    Block(InnerBlock),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TopHead {
    #[serde(rename = "\\header")]
    Header,
    #[serde(rename = "\\paper")]
    Paper,
    #[serde(rename = "\\layout")]
    Layout,
    #[serde(rename = "\\midi")]
    Midi,
}

impl TopHead {
    pub fn text(self) -> &'static str {
        match self {
            TopHead::Header => "\\header",
            TopHead::Paper => "\\paper",
            TopHead::Layout => "\\layout",
            TopHead::Midi => "\\midi",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScoreHead {
    #[serde(rename = "\\layout")]
    Layout,
    #[serde(rename = "\\midi")]
    Midi,
    #[serde(rename = "\\header")]
    Header,
}

impl ScoreHead {
    pub fn text(self) -> &'static str {
        match self {
            ScoreHead::Layout => "\\layout",
            ScoreHead::Midi => "\\midi",
            ScoreHead::Header => "\\header",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TopAssign {
    pub name: String,
    pub value: Item,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TopBlock {
    pub head: TopHead,
    pub items: Vec<BlockItem>,
}

/// `{"type": "block", ...}` inside `\score`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScoreBlock {
    #[serde(rename = "type")]
    pub kind: BlockTag,
    pub head: ScoreHead,
    pub items: Vec<BlockItem>,
}

/// An entry of `\score { }`: music or a `\layout` / `\midi` / `\header` block.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum ScoreEntry {
    Block(ScoreBlock),
    Item(Item),
}

impl<'de> Deserialize<'de> for ScoreEntry {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let value = serde_json::Value::deserialize(d)?;
        let is_block = value.get("type").and_then(|t| t.as_str()) == Some("block");
        if is_block {
            ScoreBlock::deserialize(value)
                .map(ScoreEntry::Block)
                .map_err(de::Error::custom)
        } else {
            Item::deserialize(value)
                .map(ScoreEntry::Item)
                .map_err(de::Error::custom)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScoreItems {
    pub items: Vec<ScoreEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TopExpr {
    pub value: Item,
}

/// A top-level item of the head or tail of a score.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Top {
    Comment(Comment),
    Assign(TopAssign),
    Block(TopBlock),
    Score(ScoreItems),
    Expr(TopExpr),
}

/// A structured bar: exactly one measure of one stream.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StructuredBar {
    #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
    pub comments: Option<Vec<String>>,
    #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
    pub trailing_comment: Option<String>,
    #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
    pub mode: Option<DrumMode>,
    pub items: Vec<Item>,
}

/// A text-only (level 3) bar: its source is kept verbatim and edited as text, not note by note.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextOnlyBar {
    #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
    pub comments: Option<Vec<String>>,
    #[serde(default, with = "opt", skip_serializing_if = "Option::is_none")]
    pub trailing_comment: Option<String>,
    pub text_only: True,
    pub reason: String,
    pub lily: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Bar {
    Structured(StructuredBar),
    TextOnly(TextOnlyBar),
}

impl Bar {
    pub fn comments(&self) -> &[String] {
        let comments = match self {
            Bar::Structured(b) => &b.comments,
            Bar::TextOnly(b) => &b.comments,
        };
        comments.as_deref().unwrap_or(&[])
    }

    pub fn trailing_comment(&self) -> Option<&str> {
        match self {
            Bar::Structured(b) => b.trailing_comment.as_deref(),
            Bar::TextOnly(b) => b.trailing_comment.as_deref(),
        }
    }
}

/// All fields of both bar shapes; `Bar` picks the shape by `text_only`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BarFields {
    #[serde(default, with = "opt")]
    comments: Option<Vec<String>>,
    #[serde(default, with = "opt")]
    trailing_comment: Option<String>,
    #[serde(default, with = "opt")]
    mode: Option<DrumMode>,
    #[serde(default, with = "opt")]
    items: Option<Vec<Item>>,
    #[serde(default, with = "opt")]
    text_only: Option<True>,
    #[serde(default, with = "opt")]
    reason: Option<String>,
    #[serde(default, with = "opt")]
    lily: Option<String>,
}

impl<'de> Deserialize<'de> for Bar {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let f = BarFields::deserialize(d)?;
        let missing = |name: &str| de::Error::custom(format!("bar is missing {name}"));
        let stray = |name: &str| de::Error::custom(format!("{name} does not belong in this bar"));
        if f.text_only.is_some() {
            if f.items.is_some() {
                return Err(stray("items"));
            }
            if f.mode.is_some() {
                return Err(stray("mode"));
            }
            Ok(Bar::TextOnly(TextOnlyBar {
                comments: f.comments,
                trailing_comment: f.trailing_comment,
                text_only: True,
                reason: f.reason.ok_or_else(|| missing("reason"))?,
                lily: f.lily.ok_or_else(|| missing("lily"))?,
            }))
        } else {
            if f.reason.is_some() {
                return Err(stray("reason"));
            }
            if f.lily.is_some() {
                return Err(stray("lily"));
            }
            Ok(Bar::Structured(StructuredBar {
                comments: f.comments,
                trailing_comment: f.trailing_comment,
                mode: f.mode,
                items: f.items.ok_or_else(|| missing("items"))?,
            }))
        }
    }
}

/// One measure label with the bar of each stream.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Measure {
    #[serde(deserialize_with = "label_de")]
    pub label: String,
    #[serde(deserialize_with = "unique_map")]
    pub bars: BTreeMap<String, Bar>,
}

/// The score model, format `ariolos-score` version 1.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Score {
    pub format: FormatId,
    pub version: VersionOne,
    /// `null` when the source has no `\version`; the key itself is required.
    #[serde(deserialize_with = "nullable_string")]
    pub lilypond_version: Option<String>,
    pub head: Vec<Top>,
    /// Bar-variable prefixes (one per voice line), printing order.
    #[serde(deserialize_with = "streams_de")]
    pub streams: Vec<String>,
    pub measures: Vec<Measure>,
    pub tail: Vec<Top>,
}

impl Score {
    /// Reads a model from JSON text, refusing unknown fields, wrong types, values outside the
    /// schema and inputs above [`MAX_MODEL_BYTES`].
    pub fn from_json(text: &str) -> Result<Score, ModelError> {
        if text.len() > MAX_MODEL_BYTES {
            return Err(ModelError::new(
                "model_too_large",
                "score model JSON is too large",
            ));
        }
        serde_json::from_str(text).map_err(ModelError::from_serde)
    }

    /// Canonical JSON: compact, object keys sorted.
    pub fn to_canonical_json(&self) -> Result<String, ModelError> {
        let value = serde_json::to_value(self).map_err(ModelError::from_serde)?;
        serde_json::to_string(&value).map_err(ModelError::from_serde)
    }
}
