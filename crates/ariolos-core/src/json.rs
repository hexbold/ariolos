//! A strict JSON reader (RFC 8259) with bounds: an object may name a key only once, and the
//! value may nest only `max_depth` deep and hold only `max_nodes` values.

use serde_json::{Map, Number, Value};
use std::str::FromStr;

/// The text is not JSON, repeats a key or exceeds a bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Invalid;

/// The value `input` spells. A leading UTF-8 byte order mark is skipped; anything after the
/// value but whitespace is refused.
pub(crate) fn parse(input: &[u8], max_depth: usize, max_nodes: usize) -> Result<Value, Invalid> {
    let input = input.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(input);
    std::str::from_utf8(input).map_err(|_| Invalid)?;
    let mut parser = Parser {
        input,
        offset: 0,
        nodes: 0,
        max_depth,
        max_nodes,
    };
    let value = parser.value(0)?;
    parser.space();
    if parser.offset != input.len() {
        return Err(Invalid);
    }
    Ok(value)
}

struct Parser<'a> {
    input: &'a [u8],
    offset: usize,
    nodes: usize,
    max_depth: usize,
    max_nodes: usize,
}

impl Parser<'_> {
    fn space(&mut self) {
        while self
            .input
            .get(self.offset)
            .is_some_and(|byte| matches!(byte, b' ' | b'\n' | b'\r' | b'\t'))
        {
            self.offset += 1;
        }
    }

    fn take(&mut self, byte: u8) -> bool {
        if self.input.get(self.offset) == Some(&byte) {
            self.offset += 1;
            true
        } else {
            false
        }
    }

    fn string(&mut self) -> Result<String, Invalid> {
        let start = self.offset;
        if !self.take(b'"') {
            return Err(Invalid);
        }
        while let Some(byte) = self.input.get(self.offset) {
            self.offset += 1;
            match byte {
                b'"' => {
                    return serde_json::from_slice(&self.input[start..self.offset])
                        .map_err(|_| Invalid)
                }
                b'\\' => self.offset += 1,
                _ => {}
            }
        }
        Err(Invalid)
    }

    fn value(&mut self, depth: usize) -> Result<Value, Invalid> {
        self.nodes += 1;
        if depth > self.max_depth || self.nodes > self.max_nodes {
            return Err(Invalid);
        }
        self.space();
        match self.input.get(self.offset).copied() {
            Some(b'"') => Ok(Value::String(self.string()?)),
            Some(b'{') => {
                self.offset += 1;
                self.space();
                let mut result = Map::new();
                if self.take(b'}') {
                    return Ok(Value::Object(result));
                }
                loop {
                    self.space();
                    let key = self.string()?;
                    self.space();
                    if !self.take(b':') || result.contains_key(&key) {
                        return Err(Invalid);
                    }
                    result.insert(key, self.value(depth + 1)?);
                    self.space();
                    if self.take(b'}') {
                        break;
                    }
                    if !self.take(b',') {
                        return Err(Invalid);
                    }
                }
                Ok(Value::Object(result))
            }
            Some(b'[') => {
                self.offset += 1;
                self.space();
                let mut result = Vec::new();
                if self.take(b']') {
                    return Ok(Value::Array(result));
                }
                loop {
                    result.push(self.value(depth + 1)?);
                    self.space();
                    if self.take(b']') {
                        break;
                    }
                    if !self.take(b',') {
                        return Err(Invalid);
                    }
                }
                Ok(Value::Array(result))
            }
            Some(b't') => self.literal(b"true", Value::Bool(true)),
            Some(b'f') => self.literal(b"false", Value::Bool(false)),
            Some(b'n') => self.literal(b"null", Value::Null),
            Some(b'-' | b'0'..=b'9') => self.number(),
            _ => Err(Invalid),
        }
    }

    fn literal(&mut self, token: &[u8], value: Value) -> Result<Value, Invalid> {
        if !self.input[self.offset..].starts_with(token) {
            return Err(Invalid);
        }
        self.offset += token.len();
        Ok(value)
    }

    fn digits(&mut self) -> usize {
        let start = self.offset;
        while self.input.get(self.offset).is_some_and(u8::is_ascii_digit) {
            self.offset += 1;
        }
        self.offset - start
    }

    /// A number as written. A fraction or exponent makes it a float, which must be finite; an
    /// integer keeps every digit, and `-0` is `0`.
    fn number(&mut self) -> Result<Value, Invalid> {
        let start = self.offset;
        self.take(b'-');
        if !self.take(b'0') && self.digits() == 0 {
            return Err(Invalid);
        }
        let mut floating = false;
        if self.take(b'.') {
            floating = true;
            if self.digits() == 0 {
                return Err(Invalid);
            }
        }
        if self.take(b'e') || self.take(b'E') {
            floating = true;
            if !self.take(b'+') {
                self.take(b'-');
            }
            if self.digits() == 0 {
                return Err(Invalid);
            }
        }
        let token = std::str::from_utf8(&self.input[start..self.offset]).map_err(|_| Invalid)?;
        let number = if floating {
            let value: f64 = token.parse().map_err(|_| Invalid)?;
            Number::from_f64(value).ok_or(Invalid)?
        } else {
            Number::from_str(if token == "-0" { "0" } else { token }).map_err(|_| Invalid)?
        };
        Ok(Value::Number(number))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn read(input: &[u8]) -> Result<Value, Invalid> {
        parse(input, 16, 1000)
    }

    #[test]
    fn duplicate_keys_and_loose_syntax_are_refused() {
        for input in [
            br#"{"a":1,"a":2}"#.as_slice(),
            br#"{"x":{"a":1,"a":2}}"#,
            b"[01]",
            b"[1,]",
            b"[NaN]",
            b"[1e999]",
            br#""\ud800""#,
            b"\xff",
            b"",
            b"{} {}",
            b"{'a':1}",
        ] {
            assert_eq!(read(input), Err(Invalid), "{input:?}");
        }
    }

    #[test]
    fn values_come_back_as_written() {
        assert_eq!(read(b"\xef\xbb\xbf{}"), Ok(json!({})));
        assert_eq!(
            read(br#" {"a": [true, false, null, "x\n"], "b": {"c": -1.5e1}} "#),
            Ok(json!({"a": [true, false, null, "x\n"], "b": {"c": -15.0}}))
        );
        assert_eq!(read(b"[-0, 0.25, 12]"), Ok(json!([0, 0.25, 12])));
        // An integer beyond 64 bits keeps its digits.
        let big = read(b"1844674407370955161600000000000000001").unwrap();
        assert_eq!(big.to_string(), "1844674407370955161600000000000000001");
        // The key serde_json spells such a number with stays an ordinary object key.
        let object = read(br#"{"$serde_json::private::Number":"123"}"#).unwrap();
        assert_eq!(object["$serde_json::private::Number"], json!("123"));
    }

    #[test]
    fn depth_and_node_count_are_bounded() {
        let nested = |depth: usize| format!("{}null{}", "[".repeat(depth), "]".repeat(depth));
        assert!(parse(nested(4).as_bytes(), 4, 100).is_ok());
        assert_eq!(parse(nested(5).as_bytes(), 4, 100), Err(Invalid));
        assert!(parse(b"[1,2,3]", 4, 4).is_ok());
        assert_eq!(parse(b"[1,2,3,4]", 4, 4), Err(Invalid));
    }
}
