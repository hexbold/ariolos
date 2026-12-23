//! Strength of the automatic performance: how strongly written dynamics, hairpins, accents,
//! rit./accel. and fermatas act. Defaults are the musical reading; every value is bounded.
//! A piece sets them once, with optional overrides per part (by MusicXML part id, `P1` ...).
//!
//! JSON form (`ariolos score midi --options`), every field optional, unknown fields refused:
//! `{"dynamic_range": 1, "hairpins": 1, "accents": 1, "expression": true,
//!   "tempo_changes": 1, "fermatas": 1, "parts": {"P2": {"dynamic_range": 0.8}}}`.

use std::collections::BTreeMap;

use serde_json::Value;

/// Largest accepted options text.
pub const MAX_OPTIONS_BYTES: usize = 16 * 1024;
/// Most part overrides.
pub const MAX_PARTS: usize = 256;

const RANGE: (f64, f64) = (0.0, 2.0);
const HAIRPINS: (f64, f64) = (0.0, 3.0);
const ACCENTS: (f64, f64) = (0.0, 2.0);
const TEMPO_CHANGES: (f64, f64) = (0.0, 2.0);
const FERMATAS: (f64, f64) = (0.0, 3.0);

/// What may differ per part.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Strength {
    /// Spread of the dynamic levels around mezzo-forte: 1 as written, 0 everything at mf,
    /// 2 twice as wide (0 to 2).
    pub dynamic_range: f64,
    /// How far a hairpin or `cresc.` goes when no dynamic in its direction ends it, in
    /// dynamic steps (0 to 3).
    pub hairpins: f64,
    /// Strength of `sf`-type marks, `fp` and accents (0 to 2).
    pub accents: f64,
    /// Expression (CC11) follows the loudness during held notes of sustained sounds.
    pub expression: bool,
}

impl Default for Strength {
    fn default() -> Strength {
        Strength {
            dynamic_range: 1.0,
            hairpins: 1.0,
            accents: 1.0,
            expression: true,
        }
    }
}

/// A part's overrides; unset fields follow the piece.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PartStrength {
    pub dynamic_range: Option<f64>,
    pub hairpins: Option<f64>,
    pub accents: Option<f64>,
    pub expression: Option<bool>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Performance {
    pub strength: Strength,
    /// Size of a rit./accel. written as words (0 to 2, 1 the default). A
    /// metronome mark written with the words is always reached.
    pub tempo_changes: f64,
    /// Fermata hold (0 to 3): 1 holds 1.75 times as long (at most 2 s longer; a fermata ending
    /// the music twice as long, at most 4 s longer), 0 not longer.
    pub fermatas: f64,
    /// Overrides by part index in score order; indices beyond the score are ignored.
    pub parts: BTreeMap<usize, PartStrength>,
}

impl Default for Performance {
    fn default() -> Performance {
        Performance {
            strength: Strength::default(),
            tempo_changes: 1.0,
            fermatas: 1.0,
            parts: BTreeMap::new(),
        }
    }
}

fn bounded(v: f64, (lo, hi): (f64, f64)) -> f64 {
    if v.is_finite() {
        v.clamp(lo, hi)
    } else {
        1.0
    }
}

impl Performance {
    /// The strength of part `index`, inside the bounds.
    pub fn part(&self, index: usize) -> Strength {
        let s = self.strength;
        let o = self.parts.get(&index).copied().unwrap_or_default();
        Strength {
            dynamic_range: bounded(o.dynamic_range.unwrap_or(s.dynamic_range), RANGE),
            hairpins: bounded(o.hairpins.unwrap_or(s.hairpins), HAIRPINS),
            accents: bounded(o.accents.unwrap_or(s.accents), ACCENTS),
            expression: o.expression.unwrap_or(s.expression),
        }
    }

    pub fn tempo_amount(&self) -> f64 {
        bounded(self.tempo_changes, TEMPO_CHANGES)
    }

    pub fn fermata_amount(&self) -> f64 {
        bounded(self.fermatas, FERMATAS)
    }

    /// Reads the JSON form. Errors are fixed texts that never quote the input.
    pub fn from_json(text: &str) -> Result<Performance, &'static str> {
        if text.len() > MAX_OPTIONS_BYTES {
            return Err("the options are too large");
        }
        let value: Value = serde_json::from_str(text).map_err(|_| "the options are not JSON")?;
        let Value::Object(map) = value else {
            return Err("the options must be an object");
        };
        let mut p = Performance::default();
        for (key, v) in &map {
            match key.as_str() {
                "dynamic_range" => p.strength.dynamic_range = number(v, RANGE)?,
                "hairpins" => p.strength.hairpins = number(v, HAIRPINS)?,
                "accents" => p.strength.accents = number(v, ACCENTS)?,
                "expression" => p.strength.expression = flag(v)?,
                "tempo_changes" => p.tempo_changes = number(v, TEMPO_CHANGES)?,
                "fermatas" => p.fermatas = number(v, FERMATAS)?,
                "parts" => p.parts = parts(v)?,
                _ => return Err("unknown option"),
            }
        }
        Ok(p)
    }
}

fn number(v: &Value, (lo, hi): (f64, f64)) -> Result<f64, &'static str> {
    match v.as_f64() {
        Some(x) if x.is_finite() && x >= lo && x <= hi => Ok(x),
        Some(_) => Err("an option is out of range"),
        None => Err("an option must be a number"),
    }
}

fn flag(v: &Value) -> Result<bool, &'static str> {
    v.as_bool().ok_or("an option must be true or false")
}

/// `P1` .. `P9999` to a part index.
fn part_index(id: &str) -> Option<usize> {
    let digits = id.strip_prefix('P')?;
    if digits.is_empty() || digits.len() > 4 || digits.starts_with('0') {
        return None;
    }
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse::<usize>().ok().map(|n| n - 1)
}

fn parts(v: &Value) -> Result<BTreeMap<usize, PartStrength>, &'static str> {
    let Value::Object(map) = v else {
        return Err("parts must be an object");
    };
    if map.len() > MAX_PARTS {
        return Err("too many part overrides");
    }
    let mut out = BTreeMap::new();
    for (id, v) in map {
        let index = part_index(id).ok_or("a part id must be P1, P2, ...")?;
        out.insert(index, part(v)?);
    }
    Ok(out)
}

fn part(v: &Value) -> Result<PartStrength, &'static str> {
    let Value::Object(map) = v else {
        return Err("a part override must be an object");
    };
    let mut o = PartStrength::default();
    for (key, v) in map {
        match key.as_str() {
            "dynamic_range" => o.dynamic_range = Some(number(v, RANGE)?),
            "hairpins" => o.hairpins = Some(number(v, HAIRPINS)?),
            "accents" => o.accents = Some(number(v, ACCENTS)?),
            "expression" => o.expression = Some(flag(v)?),
            _ => return Err("unknown part option"),
        }
    }
    Ok(o)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_overrides() {
        let p = Performance::from_json(
            r#"{"dynamic_range": 1.5, "tempo_changes": 0,
                "parts": {"P2": {"expression": false, "accents": 0.5}}}"#,
        )
        .unwrap();
        assert_eq!(p.part(0).dynamic_range, 1.5);
        assert!(p.part(0).expression);
        assert!(!p.part(1).expression);
        assert_eq!(p.part(1).accents, 0.5);
        assert_eq!(p.part(1).dynamic_range, 1.5);
        assert_eq!(p.tempo_amount(), 0.0);
        assert_eq!(
            Performance::from_json("{}").unwrap(),
            Performance::default()
        );
    }

    #[test]
    fn refusals() {
        for bad in [
            "[]",
            "nope",
            r#"{"dynamic_range": 5}"#,
            r#"{"dynamic_range": "1"}"#,
            r#"{"expression": 1}"#,
            r#"{"volume": 1}"#,
            r#"{"parts": {"P0": {}}}"#,
            r#"{"parts": {"violin": {}}}"#,
            r#"{"parts": {"P1": {"tempo_changes": 1}}}"#,
        ] {
            assert!(Performance::from_json(bad).is_err(), "{bad}");
        }
        let big = format!("{{\"a\": \"{}\"}}", "x".repeat(MAX_OPTIONS_BYTES));
        assert_eq!(
            Performance::from_json(&big),
            Err("the options are too large")
        );
    }

    #[test]
    fn struct_values_are_bounded_on_use() {
        let mut p = Performance::default();
        p.strength.dynamic_range = f64::NAN;
        p.fermatas = 99.0;
        assert_eq!(p.part(0).dynamic_range, 1.0);
        assert_eq!(p.fermata_amount(), 3.0);
    }
}
