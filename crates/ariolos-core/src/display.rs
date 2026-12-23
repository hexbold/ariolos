//! The per-project score display setting: the schema, defaults, validation and canonical form
//! of what the engraver is asked to show (paper and its orientation, staff size, fit, endless strip, hiding of
//! resting staves, combining of player pairs).
//!
//! The setting is stored as its canonical text, only ever with the keys that differ from their
//! default. An all-default setting has no text at all. Keys are only ever added: removing or
//! renaming one needs a migration of the stored texts.
//!
//! `ariolos score engrave --display` and `ariolos score pdf` parse the setting here and hand
//! every key to the engraver (`ariolos-cli` `engrave.rs`); a setting this module refuses is their
//! `request.display` refusal.

use serde_json::{Map, Number, Value};
use std::fmt;

/// Longest setting text, in bytes.
pub const MAX_DISPLAY_BYTES: usize = 4096;
/// Staff space bounds and default, in hundredths of a millimetre.
pub const MIN_STAFF_SPACE: u16 = 100;
pub const MAX_STAFF_SPACE: u16 = 300;
pub const DEFAULT_STAFF_SPACE: u16 = 175;
/// Most explicit pairs in `combine.pairs`.
pub const MAX_COMBINE_PAIRS: usize = 32;
/// Longest stream name, in characters (ASCII).
pub const MAX_STREAM_CHARS: usize = 64;
/// Longest combined-staff name or short name, in characters.
pub const MAX_NAME_CHARS: usize = 64;

const KEYS: &str = "paper, landscape, staff_space_mm, fit, endless, hide_empty, combine";
const COMBINE_KEYS: &str = "auto, pairs, skip";
const PAIR_KEYS: &str = "streams, name, short";

/// Paper sizes (the engraver's `layout::paper::Paper`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Paper {
    #[default]
    A4,
    A3,
    A2,
    B4,
    Letter,
    Legal,
    Tabloid,
}

impl Paper {
    pub const ALL: [Paper; 7] = [Paper::A4, Paper::A3, Paper::A2, Paper::B4, Paper::Letter, Paper::Legal, Paper::Tabloid];

    pub fn as_str(self) -> &'static str {
        match self {
            Paper::A4 => "a4",
            Paper::A3 => "a3",
            Paper::A2 => "a2",
            Paper::B4 => "b4",
            Paper::Letter => "letter",
            Paper::Legal => "legal",
            Paper::Tabloid => "tabloid",
        }
    }

    fn from_name(name: &str) -> Option<Paper> {
        Paper::ALL
            .into_iter()
            .find(|paper| paper.as_str() == name)
    }
}

/// Which resting staves a system leaves out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HideEmpty {
    /// Every system shows every staff.
    #[default]
    Off,
    /// The first system of the piece shows every staff, the others only the staves that play.
    AfterFirst,
    /// Every system shows only the staves that play.
    All,
}

impl HideEmpty {
    pub fn as_str(self) -> &'static str {
        match self {
            HideEmpty::Off => "off",
            HideEmpty::AfterFirst => "after_first",
            HideEmpty::All => "all",
        }
    }

    fn from_name(name: &str) -> Option<HideEmpty> {
        [HideEmpty::Off, HideEmpty::AfterFirst, HideEmpty::All]
            .into_iter()
            .find(|mode| mode.as_str() == name)
    }
}

/// Combining player pairs onto one staff, as a display option (never changes the source).
/// Streams are the bar-variable prefixes the assembly names the players by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Combine {
    /// Find pairs by instrument name (Flute 1 and 2, Horn I and II, ...).
    pub auto: bool,
    /// Pairs named explicitly: the first stream is player 1. They take precedence for their staves.
    pub pairs: Vec<CombinePair>,
    /// Pairs that automatic pairing leaves alone (the order inside a pair does not matter to the
    /// engraver, and is kept as given).
    pub skip: Vec<[String; 2]>,
}

impl Default for Combine {
    /// Automatic pairs only: what `{}` means.
    fn default() -> Combine {
        Combine { auto: true, pairs: Vec::new(), skip: Vec::new() }
    }
}

/// Two players on one staff, named by their streams.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CombinePair {
    pub streams: [String; 2],
    /// The combined staff's name and short name; the engraver joins the two players' own names
    /// when they are absent.
    pub name: Option<String>,
    pub short: Option<String>,
}

/// A refused setting: what is wrong, and where (a JSON path such as `combine.pairs[2].name`,
/// empty for the setting as a whole).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayError {
    pub message: String,
    pub at: String,
}

impl DisplayError {
    fn new(message: impl Into<String>, at: impl Into<String>) -> DisplayError {
        DisplayError {
            message: message.into(),
            at: at.into(),
        }
    }
}

impl fmt::Display for DisplayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.at.is_empty() {
            f.write_str(&self.message)
        } else {
            write!(f, "{} (at {})", self.message, self.at)
        }
    }
}

impl std::error::Error for DisplayError {}

/// The setting. Every field has a default, which is what an absent key means.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoreDisplay {
    pub paper: Paper,
    /// The paper lies on its long side.
    pub landscape: bool,
    /// Millimetres per staff space, in hundredths so the type stays `Eq` and the echo has no
    /// float noise. With `fit`: the largest size.
    pub staff_space_hundredths: u16,
    /// Shrink the staff size until the score fits its pages (ignored when `endless`).
    pub fit: bool,
    /// One endless strip instead of pages (paper and fit are ignored; the PDF ignores it).
    pub endless: bool,
    /// Leave out the staves that rest through a whole system.
    pub hide_empty: HideEmpty,
    /// `None`: off. `Some`: on, with the pairs the object describes (`{}` is automatic pairs).
    pub combine: Option<Combine>,
}

impl Default for ScoreDisplay {
    fn default() -> ScoreDisplay {
        ScoreDisplay {
            paper: Paper::A4,
            landscape: false,
            staff_space_hundredths: DEFAULT_STAFF_SPACE,
            fit: false,
            endless: false,
            hide_empty: HideEmpty::Off,
            combine: None,
        }
    }
}

impl ScoreDisplay {
    /// The setting a JSON value describes. Unknown keys, wrong types and out-of-range values
    /// are refused with the path of the offender.
    pub fn parse(value: &Value) -> Result<ScoreDisplay, DisplayError> {
        let size = serde_json::to_string(value).map_or(usize::MAX, |text| text.len());
        if size > MAX_DISPLAY_BYTES {
            return Err(DisplayError::new(
                format!("the setting is longer than {MAX_DISPLAY_BYTES} bytes"),
                "",
            ));
        }
        let fields = value
            .as_object()
            .ok_or_else(|| DisplayError::new("the setting must be an object", ""))?;
        let mut display = ScoreDisplay::default();
        for (key, value) in fields {
            match key.as_str() {
                "paper" => {
                    display.paper = value
                        .as_str()
                        .and_then(Paper::from_name)
                        .ok_or_else(|| {
                            DisplayError::new("the paper is a4, a3, a2, b4, letter, legal or tabloid", "paper")
                        })?;
                }
                "landscape" => display.landscape = boolean(value, "landscape")?,
                "staff_space_mm" => display.staff_space_hundredths = staff_space(value)?,
                "fit" => display.fit = boolean(value, "fit")?,
                "endless" => display.endless = boolean(value, "endless")?,
                "hide_empty" => {
                    display.hide_empty = value.as_str().and_then(HideEmpty::from_name).ok_or_else(|| {
                        DisplayError::new("hide_empty is off, after_first or all", "hide_empty")
                    })?;
                }
                "combine" => display.combine = combine(value)?,
                other => return Err(unknown_key(other, KEYS, "")),
            }
        }
        Ok(display)
    }

    /// The setting a stored or passed text describes. The text is strict JSON: duplicate keys
    /// and anything beyond [`MAX_DISPLAY_BYTES`] are refused.
    pub fn from_text(text: &str) -> Result<ScoreDisplay, DisplayError> {
        if text.len() > MAX_DISPLAY_BYTES {
            return Err(DisplayError::new(
                format!("the setting is longer than {MAX_DISPLAY_BYTES} bytes"),
                "",
            ));
        }
        let value = crate::json::parse(text.as_bytes(), 16, 1000)
            .map_err(|_| DisplayError::new("the setting is not strict JSON", ""))?;
        ScoreDisplay::parse(&value)
    }

    /// Every key has its default value.
    pub fn is_default(&self) -> bool {
        *self == ScoreDisplay::default()
    }

    /// Millimetres per staff space.
    pub fn staff_space_mm(&self) -> f32 {
        f32::from(self.staff_space_hundredths) / 100.0
    }

    /// The canonical form: only the keys that differ from their default, in key order. `None`
    /// when the setting is the default, which is stored as no text at all.
    pub fn canonical(&self) -> Option<Value> {
        if self.is_default() {
            return None;
        }
        let default = ScoreDisplay::default();
        let mut fields = Map::new();
        // Alphabetical, so the text is the same even if serde_json keeps insertion order.
        if let Some(combine) = &self.combine {
            fields.insert("combine".into(), combine_value(combine));
        }
        if self.endless != default.endless {
            fields.insert("endless".into(), Value::Bool(self.endless));
        }
        if self.fit != default.fit {
            fields.insert("fit".into(), Value::Bool(self.fit));
        }
        if self.hide_empty != default.hide_empty {
            fields.insert("hide_empty".into(), Value::String(self.hide_empty.as_str().into()));
        }
        if self.landscape != default.landscape {
            fields.insert("landscape".into(), Value::Bool(self.landscape));
        }
        if self.paper != default.paper {
            fields.insert("paper".into(), Value::String(self.paper.as_str().into()));
        }
        if self.staff_space_hundredths != default.staff_space_hundredths {
            let mm = f64::from(self.staff_space_hundredths) / 100.0;
            fields.insert(
                "staff_space_mm".into(),
                Value::Number(Number::from_f64(mm).expect("finite")),
            );
        }
        Some(Value::Object(fields))
    }

    /// [`canonical`](Self::canonical) as compact JSON text: what is stored and hashed.
    pub fn canonical_text(&self) -> Option<String> {
        self.canonical().map(|value| value.to_string())
    }
}

fn boolean(value: &Value, at: &str) -> Result<bool, DisplayError> {
    value
        .as_bool()
        .ok_or_else(|| DisplayError::new("the value is true or false", at))
}

/// Checked against 1.00 to 3.00 mm as given, then rounded to the 0.01 grid.
fn staff_space(value: &Value) -> Result<u16, DisplayError> {
    let at = "staff_space_mm";
    let mm = value
        .as_number()
        .and_then(Number::as_f64)
        .ok_or_else(|| DisplayError::new("the staff space is a number", at))?;
    let range = f64::from(MIN_STAFF_SPACE) / 100.0..=f64::from(MAX_STAFF_SPACE) / 100.0;
    if !mm.is_finite() || !range.contains(&mm) {
        return Err(DisplayError::new("the staff space is 1.00 to 3.00 mm", at));
    }
    Ok((mm * 100.0).round() as u16)
}

/// `null` is off; an object is on, with the pairs it describes.
fn combine(value: &Value) -> Result<Option<Combine>, DisplayError> {
    if value.is_null() {
        return Ok(None);
    }
    let fields = value
        .as_object()
        .ok_or_else(|| DisplayError::new("combine is null or an object", "combine"))?;
    let mut combine = Combine::default();
    for (key, value) in fields {
        match key.as_str() {
            "auto" => combine.auto = boolean(value, "combine.auto")?,
            "pairs" => combine.pairs = pairs(value)?,
            "skip" => combine.skip = skip(value)?,
            other => return Err(unknown_key(other, COMBINE_KEYS, "combine")),
        }
    }
    Ok(Some(combine))
}

fn pairs(value: &Value) -> Result<Vec<CombinePair>, DisplayError> {
    let list = value
        .as_array()
        .ok_or_else(|| DisplayError::new("pairs is a list", "combine.pairs"))?;
    if list.len() > MAX_COMBINE_PAIRS {
        return Err(DisplayError::new(
            format!("at most {MAX_COMBINE_PAIRS} pairs"),
            "combine.pairs",
        ));
    }
    list.iter().enumerate().map(|(i, item)| pair(item, &format!("combine.pairs[{i}]"))).collect()
}

fn pair(value: &Value, at: &str) -> Result<CombinePair, DisplayError> {
    let fields = value.as_object().ok_or_else(|| DisplayError::new("a pair is an object", at))?;
    let (mut streams, mut name, mut short) = (None, None, None);
    for (key, value) in fields {
        let here = format!("{at}.{}", printable(key));
        match key.as_str() {
            "streams" => streams = Some(stream_pair(value, &here)?),
            "name" => name = Some(label(value, &here)?),
            "short" => short = Some(label(value, &here)?),
            other => return Err(unknown_key(other, PAIR_KEYS, at)),
        }
    }
    let streams = streams.ok_or_else(|| DisplayError::new("a pair needs its streams", format!("{at}.streams")))?;
    Ok(CombinePair { streams, name, short })
}

fn skip(value: &Value) -> Result<Vec<[String; 2]>, DisplayError> {
    let list = value
        .as_array()
        .ok_or_else(|| DisplayError::new("skip is a list", "combine.skip"))?;
    list.iter().enumerate().map(|(i, item)| stream_pair(item, &format!("combine.skip[{i}]"))).collect()
}

/// Two different streams.
fn stream_pair(value: &Value, at: &str) -> Result<[String; 2], DisplayError> {
    let list = value
        .as_array()
        .filter(|list| list.len() == 2)
        .ok_or_else(|| DisplayError::new("two streams are expected", at))?;
    let first = stream(&list[0], &format!("{at}[0]"))?;
    let second = stream(&list[1], &format!("{at}[1]"))?;
    if first == second {
        return Err(DisplayError::new("the two streams must differ", at));
    }
    Ok([first, second])
}

/// 1-64 ASCII letters, digits, `_` or `-`.
fn stream(value: &Value, at: &str) -> Result<String, DisplayError> {
    value
        .as_str()
        .filter(|name| {
            (1..=MAX_STREAM_CHARS).contains(&name.len())
                && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        })
        .map(str::to_owned)
        .ok_or_else(|| {
            DisplayError::new(
                format!("a stream is 1-{MAX_STREAM_CHARS} letters, digits, _ or -"),
                at,
            )
        })
}

/// A name or short name: 1-64 characters, none a control character.
fn label(value: &Value, at: &str) -> Result<String, DisplayError> {
    value
        .as_str()
        .filter(|text| {
            (1..=MAX_NAME_CHARS).contains(&text.chars().count()) && !text.chars().any(char::is_control)
        })
        .map(str::to_owned)
        .ok_or_else(|| {
            DisplayError::new(format!("a name is 1-{MAX_NAME_CHARS} characters without control characters"), at)
        })
}

fn unknown_key(key: &str, keys: &str, parent: &str) -> DisplayError {
    let key = printable(key);
    let at = if parent.is_empty() { key } else { format!("{parent}.{key}") };
    DisplayError::new(format!("unknown key (the keys are {keys})"), at)
}

/// Only what differs from the defaults of `{"auto":true,"pairs":[],"skip":[]}`; `{}` stays
/// `{}`, because the object itself means "on".
fn combine_value(combine: &Combine) -> Value {
    let mut fields = Map::new();
    if !combine.auto {
        fields.insert("auto".into(), Value::Bool(false));
    }
    if !combine.pairs.is_empty() {
        let pairs = combine.pairs.iter().map(|pair| {
            let mut entry = Map::new();
            if let Some(name) = &pair.name {
                entry.insert("name".into(), Value::String(name.clone()));
            }
            if let Some(short) = &pair.short {
                entry.insert("short".into(), Value::String(short.clone()));
            }
            entry.insert("streams".into(), streams_value(&pair.streams));
            Value::Object(entry)
        });
        fields.insert("pairs".into(), Value::Array(pairs.collect()));
    }
    if !combine.skip.is_empty() {
        fields.insert("skip".into(), Value::Array(combine.skip.iter().map(streams_value).collect()));
    }
    Value::Object(fields)
}

fn streams_value(streams: &[String; 2]) -> Value {
    Value::Array(streams.iter().cloned().map(Value::String).collect())
}

/// A key for a message: short, with control characters replaced.
fn printable(key: &str) -> String {
    key.chars()
        .take(64)
        .map(|c| if c.is_control() { '?' } else { c })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn parsed(value: Value) -> ScoreDisplay {
        ScoreDisplay::parse(&value).unwrap()
    }

    #[test]
    fn empty_and_all_default_settings_are_the_default_and_have_no_canonical_form() {
        for value in [
            json!({}),
            json!({"paper":"a4"}),
            json!({"paper":"a4","landscape":false,"staff_space_mm":1.75,"fit":false,"endless":false}),
            json!({"staff_space_mm":1.750}),
            json!({"staff_space_mm":1.754}),
        ] {
            let display = parsed(value);
            assert!(display.is_default());
            assert_eq!(display, ScoreDisplay::default());
            assert_eq!(display.canonical(), None);
            assert_eq!(display.canonical_text(), None);
        }
    }

    #[test]
    fn canonical_form_keeps_only_non_default_keys_in_key_order() {
        let display =
            parsed(json!({"staff_space_mm":1.31,"paper":"a3","fit":true,"endless":false}));
        assert_eq!(
            display.canonical().unwrap(),
            json!({"fit":true,"paper":"a3","staff_space_mm":1.31})
        );
        assert_eq!(
            display.canonical_text().unwrap(),
            r#"{"fit":true,"paper":"a3","staff_space_mm":1.31}"#
        );
        assert_eq!(
            parsed(json!({"endless":true})).canonical_text().unwrap(),
            r#"{"endless":true}"#
        );
        // A whole number prints as a float, always the same way.
        assert_eq!(
            parsed(json!({"staff_space_mm":2}))
                .canonical_text()
                .unwrap(),
            r#"{"staff_space_mm":2.0}"#
        );
    }

    #[test]
    fn canonical_form_round_trips_and_is_stable() {
        for value in [
            json!({"paper":"a2"}),
            json!({"paper":"b4"}),
            json!({"paper":"letter"}),
            json!({"paper":"legal"}),
            json!({"paper":"tabloid","landscape":true}),
            json!({"landscape":true,"fit":true}),
            json!({"paper":"a3","fit":true}),
            json!({"staff_space_mm":1.0}),
            json!({"staff_space_mm":3.0,"endless":true}),
            json!({"staff_space_mm":1.23,"fit":true,"paper":"a2"}),
            json!({"staff_space_mm":2.99}),
        ] {
            let display = parsed(value);
            let canonical = display.canonical().unwrap();
            let again = parsed(canonical.clone());
            assert_eq!(again, display);
            assert_eq!(again.canonical().unwrap(), canonical);
            let text = display.canonical_text().unwrap();
            assert_eq!(ScoreDisplay::from_text(&text).unwrap(), display);
            assert_eq!(
                ScoreDisplay::from_text(&text)
                    .unwrap()
                    .canonical_text()
                    .unwrap(),
                text
            );
        }
    }

    #[test]
    fn every_hundredth_of_the_range_survives_the_round_trip() {
        for hundredths in MIN_STAFF_SPACE..=MAX_STAFF_SPACE {
            let display = ScoreDisplay {
                staff_space_hundredths: hundredths,
                ..ScoreDisplay::default()
            };
            match display.canonical_text() {
                None => assert_eq!(hundredths, DEFAULT_STAFF_SPACE),
                Some(text) => {
                    assert_eq!(ScoreDisplay::from_text(&text).unwrap(), display, "{text}")
                }
            }
        }
    }

    #[test]
    fn staff_space_is_range_checked_and_rounded_to_hundredths() {
        for (value, hundredths) in [
            (json!(1), 100),
            (json!(1.0), 100),
            (json!(1.004), 100),
            (json!(1.005), 100),
            (json!(1.006), 101),
            (json!(1.234), 123),
            (json!(1.235), 124),
            (json!(2.5), 250),
            (json!(2.999), 300),
            (json!(3), 300),
            (json!(3.0), 300),
        ] {
            assert_eq!(
                parsed(json!({ "staff_space_mm": value })).staff_space_hundredths,
                hundredths
            );
        }
        for value in [
            json!(0.99),
            json!(0.999),
            json!(3.01),
            json!(3.001),
            json!(0),
            json!(-1.5),
            json!(1e9),
        ] {
            let error = ScoreDisplay::parse(&json!({ "staff_space_mm": value })).unwrap_err();
            assert_eq!(error.at, "staff_space_mm", "{value}");
        }
        for value in [json!("2"), json!(true), json!(null), json!([2]), json!({})] {
            let error = ScoreDisplay::parse(&json!({ "staff_space_mm": value })).unwrap_err();
            assert_eq!(error.at, "staff_space_mm", "{value}");
        }
        assert!((parsed(json!({"staff_space_mm":1.31})).staff_space_mm() - 1.31).abs() < 1e-6);
    }

    #[test]
    fn unknown_keys_and_wrong_types_are_refused_with_their_path() {
        let error = ScoreDisplay::parse(&json!({"paper":"a3","zoom":2})).unwrap_err();
        assert_eq!(error.at, "zoom");
        // The keys of the hiding and combining features are known; null is a value only of
        // combine (off).
        assert!(ScoreDisplay::parse(&json!({"combine":null})).unwrap().is_default());
        assert_eq!(
            ScoreDisplay::parse(&json!({"hide_empty":null})).unwrap_err().at,
            "hide_empty"
        );
        assert_eq!(
            ScoreDisplay::parse(&json!({"line\nbreak":1}))
                .unwrap_err()
                .at,
            "line?break"
        );
        assert_eq!(
            ScoreDisplay::parse(&json!({ "k".repeat(100): 1 }))
                .unwrap_err()
                .at,
            "k".repeat(64)
        );
        for (value, at) in [
            (json!({"paper":"A4"}), "paper"),
            (json!({"paper":"Letter"}), "paper"),
            (json!({"landscape":1}), "landscape"),
            (json!({"landscape":null}), "landscape"),
            (json!({"paper":4}), "paper"),
            (json!({"paper":null}), "paper"),
            (json!({"fit":"yes"}), "fit"),
            (json!({"fit":1}), "fit"),
            (json!({"fit":null}), "fit"),
            (json!({"endless":0}), "endless"),
            (json!({"endless":[true]}), "endless"),
        ] {
            assert_eq!(ScoreDisplay::parse(&value).unwrap_err().at, at, "{value}");
        }
        for value in [json!(null), json!([]), json!("a3"), json!(3), json!(true)] {
            let error = ScoreDisplay::parse(&value).unwrap_err();
            assert_eq!(error.at, "");
            assert_eq!(error.to_string(), error.message);
        }
        assert_eq!(
            ScoreDisplay::parse(&json!({"fit":2}))
                .unwrap_err()
                .to_string(),
            "the value is true or false (at fit)"
        );
        // The message of an unknown key lists every key.
        assert!(ScoreDisplay::parse(&json!({"zoom":2}))
            .unwrap_err()
            .message
            .ends_with("endless, hide_empty, combine)"));
    }

    #[test]
    fn hide_empty_has_three_modes_and_off_is_the_default() {
        for (name, mode) in [
            ("off", HideEmpty::Off),
            ("after_first", HideEmpty::AfterFirst),
            ("all", HideEmpty::All),
        ] {
            let display = parsed(json!({ "hide_empty": name }));
            assert_eq!(display.hide_empty, mode);
            assert_eq!(mode.as_str(), name);
        }
        assert!(parsed(json!({"hide_empty":"off"})).is_default());
        assert_eq!(parsed(json!({"hide_empty":"off"})).canonical(), None);
        assert_eq!(
            parsed(json!({"hide_empty":"after_first"}))
                .canonical_text()
                .unwrap(),
            r#"{"hide_empty":"after_first"}"#
        );
        assert_eq!(
            parsed(json!({"hide_empty":"all","paper":"a3","fit":true,"endless":true}))
                .canonical_text()
                .unwrap(),
            r#"{"endless":true,"fit":true,"hide_empty":"all","paper":"a3"}"#
        );
        for value in [
            json!("ALL"),
            json!("none"),
            json!("first"),
            json!(""),
            json!(true),
            json!(1),
            json!(null),
            json!(["all"]),
        ] {
            let error = ScoreDisplay::parse(&json!({ "hide_empty": value })).unwrap_err();
            assert_eq!(error.at, "hide_empty", "{value}");
        }
    }

    #[test]
    fn combine_null_is_off_and_an_object_is_on_with_its_defaults_dropped() {
        // Off: null, or no key.
        let off = parsed(json!({"combine":null}));
        assert_eq!(off.combine, None);
        assert!(off.is_default());
        assert_eq!(off.canonical_text(), None);
        // On, automatic pairs: `{}` stays `{}`, whatever way it was written.
        for value in [
            json!({}),
            json!({"auto":true}),
            json!({"pairs":[]}),
            json!({"skip":[]}),
            json!({"auto":true,"pairs":[],"skip":[]}),
        ] {
            let display = parsed(json!({ "combine": value }));
            assert_eq!(display.combine, Some(Combine::default()), "{value}");
            assert!(!display.is_default());
            assert_eq!(display.canonical_text().unwrap(), r#"{"combine":{}}"#, "{value}");
        }
        assert_eq!(
            parsed(json!({"combine":{"auto":false}}))
                .canonical_text()
                .unwrap(),
            r#"{"combine":{"auto":false}}"#
        );
        let display = parsed(json!({
            "paper": "a3",
            "combine": {
                "skip": [["trumpetOne","trumpetThree"],["a","b"]],
                "pairs": [
                    {"streams":["bassTrombone","tubaPart"],"short":"B.Tbn.","name":"Low brass"},
                    {"streams":["x-1","y_2"]}
                ],
                "auto": false
            }
        }));
        let combine = display.combine.as_ref().unwrap();
        assert!(!combine.auto);
        assert_eq!(
            combine.pairs,
            vec![
                CombinePair {
                    streams: ["bassTrombone".into(), "tubaPart".into()],
                    name: Some("Low brass".into()),
                    short: Some("B.Tbn.".into()),
                },
                CombinePair { streams: ["x-1".into(), "y_2".into()], name: None, short: None },
            ]
        );
        assert_eq!(combine.skip, vec![["trumpetOne".to_string(), "trumpetThree".into()], ["a".into(), "b".into()]]);
        // Keys sorted at every level, absent names left out, the order of pairs, skips and
        // streams kept as given.
        assert_eq!(
            display.canonical_text().unwrap(),
            concat!(
                r#"{"combine":{"auto":false,"pairs":[{"name":"Low brass","short":"B.Tbn.","streams":["bassTrombone","tubaPart"]},"#,
                r#"{"streams":["x-1","y_2"]}],"skip":[["trumpetOne","trumpetThree"],["a","b"]]},"paper":"a3"}"#
            )
        );
        // `auto` true is the default, so it is dropped next to a pair.
        assert_eq!(
            parsed(json!({"combine":{"auto":true,"pairs":[{"streams":["a","b"]}]}}))
                .canonical_text()
                .unwrap(),
            r#"{"combine":{"pairs":[{"streams":["a","b"]}]}}"#
        );
    }

    #[test]
    fn combine_round_trips_and_is_stable() {
        for value in [
            json!({"combine":{}}),
            json!({"combine":{"auto":false}}),
            json!({"combine":{"pairs":[{"streams":["a","b"],"name":"Ab","short":"A."}]}}),
            json!({"combine":{"skip":[["a","b"]]},"hide_empty":"all"}),
            json!({"combine":{"auto":false,"pairs":[{"streams":["b","a"]},{"streams":["c","d"],"name":"Naïve ♭ 日本"}],"skip":[["d","c"]]},"fit":true,"hide_empty":"after_first","paper":"a2","staff_space_mm":1.3}),
        ] {
            let display = parsed(value);
            let canonical = display.canonical().unwrap();
            let again = parsed(canonical.clone());
            assert_eq!(again, display);
            assert_eq!(again.canonical().unwrap(), canonical);
            let text = display.canonical_text().unwrap();
            let from_text = ScoreDisplay::from_text(&text).unwrap();
            assert_eq!(from_text, display);
            assert_eq!(from_text.canonical_text().unwrap(), text);
        }
        // The canonical text is never longer than what it came from.
        let long = json!({"combine":{"auto":true,"pairs":[],"skip":[]},"hide_empty":"off"});
        let display = parsed(long.clone());
        assert!(display.canonical_text().unwrap().len() < long.to_string().len());
    }

    #[test]
    fn combine_bounds_pairs_streams_and_names() {
        let at = |value: Value| ScoreDisplay::parse(&json!({ "combine": value })).unwrap_err().at;
        let ok = |value: Value| ScoreDisplay::parse(&json!({ "combine": value })).is_ok();
        // At most 32 pairs.
        let pairs = |n: usize| -> Vec<Value> {
            (0..n).map(|i| json!({"streams":[format!("a{i}"), format!("b{i}")]})).collect()
        };
        assert!(ok(json!({"pairs": pairs(MAX_COMBINE_PAIRS)})));
        assert_eq!(at(json!({"pairs": pairs(MAX_COMBINE_PAIRS + 1)})), "combine.pairs");
        // Streams: 1-64 ASCII letters, digits, `_`, `-`; two that differ.
        let name64 = "a".repeat(64);
        assert!(ok(json!({"pairs":[{"streams":[name64.clone(), "b"]}]})));
        assert!(ok(json!({"pairs":[{"streams":["A-z_0", "9"]}]})));
        assert_eq!(at(json!({"pairs":[{"streams":[format!("{name64}a"), "b"]}]})), "combine.pairs[0].streams[0]");
        for bad in ["", " a", "a b", "a.b", "a/b", "é", "a\u{0}", "a\n", "ａ"] {
            assert_eq!(at(json!({"pairs":[{"streams":["ok", bad]}]})), "combine.pairs[0].streams[1]", "{bad:?}");
            assert_eq!(at(json!({"skip":[[bad, "ok"]]})), "combine.skip[0][0]", "{bad:?}");
        }
        for bad in [json!(1), json!(null), json!(["a"]), json!(true)] {
            assert_eq!(at(json!({"pairs":[{"streams":["a", bad]}]})), "combine.pairs[0].streams[1]");
        }
        for streams in [json!(["a"]), json!(["a","b","c"]), json!([]), json!("ab"), json!(null), json!({"a":"b"})] {
            assert_eq!(at(json!({"pairs":[{"streams": streams}]})), "combine.pairs[0].streams");
        }
        assert_eq!(at(json!({"pairs":[{"streams":["a","a"]}]})), "combine.pairs[0].streams");
        assert_eq!(at(json!({"pairs":[{"streams":["a","b"]},{"streams":["c","c"]}]})), "combine.pairs[1].streams");
        assert_eq!(at(json!({"pairs":[{"name":"x"}]})), "combine.pairs[0].streams");
        // Skips are stream pairs too.
        assert_eq!(at(json!({"skip":[["a","b"],["c","c"]]})), "combine.skip[1]");
        assert_eq!(at(json!({"skip":[["a"]]})), "combine.skip[0]");
        assert_eq!(at(json!({"skip":["ab"]})), "combine.skip[0]");
        assert_eq!(at(json!({"skip":"ab"})), "combine.skip");
        // Names: 1-64 characters (not bytes), no control characters.
        for key in ["name", "short"] {
            let with = |text: Value| json!({"pairs":[{"streams":["a","b"], key: text}]});
            assert!(ok(with(json!("x"))));
            assert!(ok(with(json!("é".repeat(64)))));
            assert!(ok(with(json!("a b\u{a0}c"))));
            let path = format!("combine.pairs[0].{key}");
            for bad in [json!(""), json!("é".repeat(65)), json!("tab\there"), json!("line\nbreak"), json!("nul\u{0}"), json!("\u{7f}"), json!("\u{85}"), json!(7), json!(null), json!(["x"])] {
                assert_eq!(at(with(bad.clone())), path, "{bad}");
            }
        }
        let third = json!({"pairs":[{"streams":["a","b"]},{"streams":["c","d"]},{"streams":["e","f"],"name":""}]});
        assert_eq!(at(third), "combine.pairs[2].name");
        // Shapes.
        for bad in [json!([]), json!("yes"), json!(true), json!(1)] {
            assert_eq!(at(bad), "combine");
        }
        assert_eq!(at(json!({"auto":"yes"})), "combine.auto");
        assert_eq!(at(json!({"auto":null})), "combine.auto");
        assert_eq!(at(json!({"pairs":{}})), "combine.pairs");
        assert_eq!(at(json!({"pairs":[1]})), "combine.pairs[0]");
        assert_eq!(at(json!({"pairs":[null]})), "combine.pairs[0]");
        assert_eq!(at(json!({"pairs":[["a","b"]]})), "combine.pairs[0]");
        // Unknown keys name their path, with a control character replaced.
        assert_eq!(at(json!({"colour":"red"})), "combine.colour");
        assert_eq!(at(json!({"pairs":[{"streams":["a","b"],"colour":1}]})), "combine.pairs[0].colour");
        assert_eq!(at(json!({"a\nb":1})), "combine.a?b");
        let error = ScoreDisplay::parse(&json!({"combine":{"zoom":1}})).unwrap_err();
        assert!(error.message.ends_with("(the keys are auto, pairs, skip)"), "{error}");
        let error = ScoreDisplay::parse(&json!({"combine":{"pairs":[{"streams":["a","b"],"zoom":1}]}})).unwrap_err();
        assert!(error.message.ends_with("(the keys are streams, name, short)"), "{error}");
        // A message never quotes a value.
        let error = ScoreDisplay::parse(&json!({"combine":{"pairs":[{"streams":["private-secret!","b"]}]}})).unwrap_err();
        assert!(!error.message.contains("private-secret") && !error.to_string().contains("secret!"), "{error}");
    }

    #[test]
    fn combine_is_bounded_by_the_text_limit_and_strict_text_still_rejects_duplicates() {
        // 4096 bytes in all, whatever the pairs.
        let big = json!({"combine":{"skip": (0..400).map(|i| json!([format!("stream{i}"), format!("other{i}")])).collect::<Vec<_>>()}});
        let error = ScoreDisplay::parse(&big).unwrap_err();
        assert!(error.message.contains("4096") && error.at.is_empty(), "{error}");
        assert!(ScoreDisplay::from_text(&big.to_string()).is_err());
        let text = r#"{"combine":{"pairs":[{"streams":["a","b"]}]},"hide_empty":"all"}"#;
        assert!(ScoreDisplay::from_text(text).is_ok());
        for text in [
            r#"{"combine":{},"combine":null}"#,
            r#"{"combine":{"auto":true,"auto":false}}"#,
            r#"{"combine":{"pairs":[{"streams":["a","b"],"streams":["c","d"]}]}}"#,
            r#"{"hide_empty":"all","hide_empty":"off"}"#,
        ] {
            assert!(ScoreDisplay::from_text(text).is_err(), "{text}");
        }
    }

    #[test]
    fn text_is_strict_json_and_bounded() {
        assert_eq!(
            ScoreDisplay::from_text(r#" {"paper":"a2"} "#)
                .unwrap()
                .paper,
            Paper::A2
        );
        assert!(ScoreDisplay::from_text("{}").unwrap().is_default());
        for text in [
            "",
            "null",
            "[]",
            "{",
            r#"{"paper":"a3","paper":"a2"}"#,
            r#"{"paper":"a3"} {}"#,
            r#"{"paper":"a3",}"#,
            r#"{"unknown":true}"#,
            r#"{"staff_space_mm":1e400}"#,
            r#"{"staff_space_mm":-0.5}"#,
        ] {
            assert!(ScoreDisplay::from_text(text).is_err(), "{text}");
        }
        let pad = " ".repeat(MAX_DISPLAY_BYTES - r#"{"paper":"a3"}"#.len());
        assert!(ScoreDisplay::from_text(&format!(r#"{{"paper":"a3"}}{pad}"#)).is_ok());
        let error = ScoreDisplay::from_text(&format!(r#"{{"paper":"a3"}}{pad} "#)).unwrap_err();
        assert!(error.message.contains("4096"));
        // The value form is bounded the same way, by its compact text.
        let long = json!({ "paper": "a".repeat(MAX_DISPLAY_BYTES) });
        assert!(ScoreDisplay::parse(&long)
            .unwrap_err()
            .message
            .contains("4096"));
    }
}
