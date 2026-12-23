//! JSON numbers read the same with and without serde_json's `arbitrary_precision` feature.
//!
//! The root workspace builds serde_json with that feature, and Cargo then turns it on for this
//! crate too. Where serde buffers input through `deserialize_any` (internally tagged and
//! untagged enums such as `Item`, `Top`, `Post`, `FingeringValue` and `Syllable`, and the
//! `serde_json::Value` behind `ScoreEntry`), serde_json then reports a number that is not a
//! 64-bit integer (`0.5`, `1e2`, `-1e19`) as a private one-entry map holding its digits, so
//! plain number types and visitors without `visit_map` refuse it. Through `Value` it can also
//! hand over 128-bit integers.
//!
//! [`Numbers`] wraps a visitor and turns all of these back into `visit_u64`, `visit_i64` or
//! `visit_f64`, as serde_json's parser reports the number without the feature. One case cannot
//! be matched that way: without the feature `-0` is the float -0.0 (indistinguishable from
//! `-0.0`), with it the integer 0. Negative zero is therefore always the integer 0. [`number`]
//! does the same for any number type or array of numbers. Every number of the model is read
//! through one of the two.
//!
//! One difference stays outside this module: an integer beyond 64 bits that goes through a
//! `Value` into a second buffer (as in `ScoreEntry`) is refused by serde with the feature (its
//! buffer holds no 128-bit integers) and is a float without it. No number field of the model
//! accepts either, so the model reads alike.

use serde::de::value::MapAccessDeserializer;
use serde::de::{self, DeserializeSeed, Deserializer, MapAccess, SeqAccess, Unexpected, Visitor};
use serde::Deserialize;
use std::fmt;

/// `deserialize_with` for numbers: any integer or float type, or an array or `Vec` of them.
/// Range checks and error messages are those of the target type.
pub(crate) fn number<'de, D: Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<T, D::Error> {
    T::deserialize(NumberDe(d))
}

/// A number as serde_json's parser reports it without `arbitrary_precision`, except that
/// negative zero is the integer 0.
#[derive(Debug, Clone, Copy)]
enum Num {
    U64(u64),
    I64(i64),
    F64(f64),
}

impl Num {
    fn int(v: i128) -> Num {
        if let Ok(u) = u64::try_from(v) {
            Num::U64(u)
        } else if let Ok(i) = i64::try_from(v) {
            Num::I64(i)
        } else {
            // Beyond 64 bits serde_json parses an integer as a float.
            Num::F64(v as f64)
        }
    }

    fn float(v: f64) -> Num {
        if v == 0.0 && v.is_sign_negative() {
            Num::U64(0)
        } else {
            Num::F64(v)
        }
    }

    /// The digits of a buffered number; `None` when it does not fit an `f64` (`1e400`).
    fn parse(n: &serde_json::Number) -> Option<Num> {
        match n.as_i128() {
            Some(i) => Some(Num::int(i)),
            None => n.as_f64().map(Num::float),
        }
    }

    fn visit<'de, V: Visitor<'de>, E: de::Error>(self, visitor: V) -> Result<V::Value, E> {
        match self {
            Num::U64(v) => visitor.visit_u64(v),
            Num::I64(v) => visitor.visit_i64(v),
            Num::F64(v) => visitor.visit_f64(v),
        }
    }
}

/// Wraps a visitor that does not accept maps: numbers in any form reach it as described in the
/// module docs, everything else is passed on unchanged (elements of a sequence are read with
/// [`number`]).
pub(crate) struct Numbers<V>(pub V);

impl<'de, V: Visitor<'de>> Visitor<'de> for Numbers<V> {
    type Value = V::Value;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        self.0.expecting(f)
    }

    fn visit_u64<E: de::Error>(self, v: u64) -> Result<V::Value, E> {
        self.0.visit_u64(v)
    }

    fn visit_i64<E: de::Error>(self, v: i64) -> Result<V::Value, E> {
        Num::int(v.into()).visit(self.0)
    }

    fn visit_u128<E: de::Error>(self, v: u128) -> Result<V::Value, E> {
        match i128::try_from(v) {
            Ok(i) => Num::int(i).visit(self.0),
            Err(_) => self.0.visit_f64(v as f64),
        }
    }

    fn visit_i128<E: de::Error>(self, v: i128) -> Result<V::Value, E> {
        Num::int(v).visit(self.0)
    }

    fn visit_f64<E: de::Error>(self, v: f64) -> Result<V::Value, E> {
        Num::float(v).visit(self.0)
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<V::Value, A::Error> {
        // serde_json::Number accepts its own private map (with the feature) and no other map.
        match serde_json::Number::deserialize(MapAccessDeserializer::new(map)) {
            Ok(n) => match Num::parse(&n) {
                Some(num) => num.visit(self.0),
                None => Err(de::Error::custom("number out of range")),
            },
            Err(_) => Err(de::Error::invalid_type(Unexpected::Map, &self.0)),
        }
    }

    fn visit_bool<E: de::Error>(self, v: bool) -> Result<V::Value, E> {
        self.0.visit_bool(v)
    }

    fn visit_str<E: de::Error>(self, v: &str) -> Result<V::Value, E> {
        self.0.visit_str(v)
    }

    fn visit_borrowed_str<E: de::Error>(self, v: &'de str) -> Result<V::Value, E> {
        self.0.visit_borrowed_str(v)
    }

    fn visit_string<E: de::Error>(self, v: String) -> Result<V::Value, E> {
        self.0.visit_string(v)
    }

    fn visit_unit<E: de::Error>(self) -> Result<V::Value, E> {
        self.0.visit_unit()
    }

    fn visit_none<E: de::Error>(self) -> Result<V::Value, E> {
        self.0.visit_none()
    }

    fn visit_some<D: Deserializer<'de>>(self, d: D) -> Result<V::Value, D::Error> {
        self.0.visit_some(NumberDe(d))
    }

    fn visit_newtype_struct<D: Deserializer<'de>>(self, d: D) -> Result<V::Value, D::Error> {
        self.0.visit_newtype_struct(NumberDe(d))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<V::Value, A::Error> {
        self.0.visit_seq(NumberSeq(seq))
    }
}

/// Sends every request through `deserialize_any` with [`Numbers`]. Only for numbers and
/// sequences of numbers: enums and structs would not be read correctly.
struct NumberDe<D>(D);

impl<'de, D: Deserializer<'de>> Deserializer<'de> for NumberDe<D> {
    type Error = D::Error;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, D::Error> {
        self.0.deserialize_any(Numbers(visitor))
    }

    fn is_human_readable(&self) -> bool {
        self.0.is_human_readable()
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf
        option unit unit_struct newtype_struct seq tuple tuple_struct map struct enum
        identifier ignored_any
    }
}

struct NumberSeq<A>(A);

impl<'de, A: SeqAccess<'de>> SeqAccess<'de> for NumberSeq<A> {
    type Error = A::Error;

    fn next_element_seed<T: DeserializeSeed<'de>>(
        &mut self,
        seed: T,
    ) -> Result<Option<T::Value>, A::Error> {
        self.0.next_element_seed(NumberSeed(seed))
    }

    fn size_hint(&self) -> Option<usize> {
        self.0.size_hint()
    }
}

struct NumberSeed<S>(S);

impl<'de, S: DeserializeSeed<'de>> DeserializeSeed<'de> for NumberSeed<S> {
    type Value = S::Value;

    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<S::Value, D::Error> {
        self.0.deserialize(NumberDe(d))
    }
}

#[cfg(test)]
mod tests {
    //! The same table must hold with and without `arbitrary_precision`
    //! (`--features test-arbitrary-precision`), on every path serde_json can take:
    //! direct, through a `Value`, buffered by an internally tagged or an untagged enum, and
    //! through a `Value` and then a tagged enum.

    use super::*;
    use serde_json::Value;

    /// Records how a number reached the visitor.
    struct Probe;

    impl Visitor<'_> for Probe {
        type Value = String;

        fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
            f.write_str("a number")
        }

        fn visit_u64<E: de::Error>(self, v: u64) -> Result<String, E> {
            Ok(format!("u64 {v}"))
        }

        fn visit_i64<E: de::Error>(self, v: i64) -> Result<String, E> {
            Ok(format!("i64 {v}"))
        }

        fn visit_f64<E: de::Error>(self, v: f64) -> Result<String, E> {
            Ok(format!("f64 {v:?}"))
        }
    }

    #[derive(Debug, PartialEq)]
    struct Seen(String);

    impl<'de> Deserialize<'de> for Seen {
        fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Seen, D::Error> {
            d.deserialize_any(Numbers(Probe)).map(Seen)
        }
    }

    #[derive(Deserialize)]
    #[serde(tag = "t")]
    enum Tagged {
        A {
            n: Seen,
            #[serde(deserialize_with = "number")]
            i: i64,
            #[serde(deserialize_with = "number")]
            pair: [u8; 2],
        },
    }

    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Untagged {
        A {
            n: Seen,
            #[serde(deserialize_with = "number")]
            i: i64,
            #[serde(deserialize_with = "number")]
            pair: [u8; 2],
        },
    }

    /// Whether this build's serde_json has `arbitrary_precision` (from the test feature or
    /// from the root workspace).
    fn arbitrary_precision() -> bool {
        let digits = "0.10000000000000000000001";
        serde_json::from_str::<Value>(digits).unwrap().to_string() == digits
    }

    /// Every way the number can be read, each giving the probe result or an error. The other
    /// fields of the enums must come through unchanged.
    fn read_all(text: &str) -> Vec<Result<String, String>> {
        let err = |e: serde_json::Error| e.to_string();
        let check = |n: Seen, i: i64, pair: [u8; 2]| match (i, pair) {
            (-3, [1, 2]) => Ok(n.0),
            other => Err(format!("other fields read as {other:?}")),
        };
        let tagged_fields = |t: Tagged| match t {
            Tagged::A { n, i, pair } => check(n, i, pair),
        };
        let tagged = format!(r#"{{"t":"A","n":{text},"i":-3,"pair":[1,2]}}"#);
        let untagged = format!(r#"{{"n":{text},"i":-3,"pair":[1,2]}}"#);
        vec![
            serde_json::from_str::<Seen>(text).map(|s| s.0).map_err(err),
            serde_json::from_str::<Value>(text)
                .and_then(Seen::deserialize)
                .map(|s| s.0)
                .map_err(err),
            serde_json::from_str::<Tagged>(&tagged)
                .map_err(err)
                .and_then(tagged_fields),
            serde_json::from_str::<Untagged>(&untagged)
                .map_err(err)
                .and_then(|Untagged::A { n, i, pair }| check(n, i, pair)),
            serde_json::from_str::<Value>(&tagged)
                .and_then(Tagged::deserialize)
                .map_err(err)
                .and_then(tagged_fields),
        ]
    }

    #[test]
    fn numbers_reach_the_visitor_alike_on_every_path() {
        let table = [
            ("0", "u64 0"),
            ("-0", "u64 0"),
            ("-0.0", "u64 0"),
            ("0.0", "f64 0.0"),
            ("7", "u64 7"),
            ("-7", "i64 -7"),
            ("1.0", "f64 1.0"),
            ("0.5", "f64 0.5"),
            ("-1.5", "f64 -1.5"),
            ("1e2", "f64 100.0"),
            ("1E2", "f64 100.0"),
            ("5e-1", "f64 0.5"),
            ("0.10000000000000000000001", "f64 0.1"),
            ("18446744073709551615", "u64 18446744073709551615"),
            ("18446744073709551616", "f64 1.8446744073709552e19"),
            ("-9223372036854775808", "i64 -9223372036854775808"),
            ("-9223372036854775809", "f64 -9.223372036854776e18"),
            (
                "123456789012345678901234567890",
                "f64 1.2345678901234568e29",
            ),
            ("10000000000000000000000000000000000000000", "f64 1e40"),
        ];
        // Path 4 is how `ScoreEntry` reads: see the module docs for integers beyond 64 bits.
        let wide = [
            "18446744073709551616",
            "-9223372036854775809",
            "123456789012345678901234567890",
        ];
        for (text, want) in table {
            for (path, got) in read_all(text).into_iter().enumerate() {
                if path == 4 && wide.contains(&text) && arbitrary_precision() {
                    let err = got.unwrap_err();
                    assert!(err.contains("128"), "{text} on path {path}: {err}");
                } else {
                    assert_eq!(got.as_deref(), Ok(want), "{text} on path {path}");
                }
            }
        }
        for text in ["1e400", "-1e400"] {
            for (path, got) in read_all(text).into_iter().enumerate() {
                assert!(got.is_err(), "{text} on path {path}: {got:?}");
            }
        }
    }

    #[test]
    fn number_fields_keep_their_own_checks_and_messages() {
        let read = |text: &str| {
            serde_json::from_str::<Tagged>(&format!(r#"{{"t":"A","n":1,"i":{text},"pair":[1,2]}}"#))
                .map(|Tagged::A { i, .. }| i)
                .map_err(|e| e.to_string())
        };
        assert_eq!(read("-12"), Ok(-12));
        assert_eq!(read("-0"), Ok(0));
        assert_eq!(read("-0.0"), Ok(0));
        let err = read("1.5").unwrap_err();
        assert!(
            err.starts_with("invalid type: floating point `1.5`, expected i64"),
            "{err}"
        );
        let err = read("\"1\"").unwrap_err();
        assert!(
            err.starts_with("invalid type: string \"1\", expected i64"),
            "{err}"
        );
        let err = read("{}").unwrap_err();
        assert!(err.starts_with("invalid type: map, expected i64"), "{err}");
        let err = read("9223372036854775808").unwrap_err();
        assert!(
            err.starts_with("invalid value: integer `9223372036854775808`, expected i64"),
            "{err}"
        );

        let pair = |text: &str| {
            serde_json::from_str::<Tagged>(&format!(r#"{{"t":"A","n":1,"i":0,"pair":{text}}}"#))
                .map(|Tagged::A { pair, .. }| pair)
                .map_err(|e| e.to_string())
        };
        assert_eq!(pair("[3, 255]"), Ok([3, 255]));
        assert!(pair("[3, 2.0]")
            .unwrap_err()
            .starts_with("invalid type: floating point `2.0`, expected u8"));
        assert!(pair("[3, 256]")
            .unwrap_err()
            .starts_with("invalid value: integer `256`, expected u8"));
        assert!(pair("[3]")
            .unwrap_err()
            .starts_with("invalid length 1, expected an array of length 2"));
        assert!(pair("3")
            .unwrap_err()
            .starts_with("invalid type: integer `3`, expected an array of length 2"));
    }
}
