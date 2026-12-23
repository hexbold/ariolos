//! String and number rules of the reader: Unicode whitespace, integers, fractions and digit
//! runs with the grammar of CPython's `str.split`, `int()`, `Fraction()` and `\d+`; and text
//! cleaning and camelCase names.

use crate::failure::{bail, FailureCode};
use crate::num::Q;
use crate::unicode::{decimal_value, is_other, nfkd_ascii, Nfkd};

/// The most digits a number may have (CPython's default `sys.get_int_max_str_digits()`).
const MAX_STR_DIGITS: usize = 4300;

fn too_large() -> ! {
    bail(FailureCode::TooLarge, "a number in the file is too large")
}

/// Unicode whitespace as `str.isspace()` defines it: `\t\n\x0b\x0c\r\x1c-\x1f`, space, `\x85`,
/// `\xa0`, U+1680, U+2000-U+200A, U+2028, U+2029, U+202F, U+205F, U+3000.
pub fn is_unicode_space(c: char) -> bool {
    matches!(
        c,
        '\t'..='\r'
            | '\x1c'..='\x1f'
            | ' '
            | '\u{85}'
            | '\u{a0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200a}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202f}'
            | '\u{205f}'
            | '\u{3000}'
    )
}

/// `s` without leading and trailing whitespace.
pub fn strip_space(s: &str) -> &str {
    s.trim_matches(is_unicode_space)
}

/// The words of `s` between runs of whitespace.
pub fn split_space(s: &str) -> Vec<&str> {
    s.split(is_unicode_space)
        .filter(|w| !w.is_empty())
        .collect()
}

/// `s` in lower case.
pub fn lowercase(s: &str) -> String {
    s.to_lowercase()
}

/// Control/format/unassigned characters (category C*) to spaces,
/// whitespace runs collapsed, at most `limit` characters.
pub fn clean_text(s: &str, limit: usize) -> String {
    let mapped: String = s
        .chars()
        .map(|c| if is_other(c) { ' ' } else { c })
        .collect();
    split_space(&mapped).join(" ").chars().take(limit).collect()
}

/// `\d+(_\d+)*` from `start`: the end and the digit values (Unicode Nd), or `None` without a
/// leading digit. A `_` not followed by a digit is not consumed.
fn digit_group(cs: &[char], start: usize) -> Option<(usize, Vec<u32>)> {
    let mut i = start;
    let mut digits = Vec::new();
    while i < cs.len() {
        if let Some(v) = decimal_value(cs[i]) {
            digits.push(v);
            i += 1;
        } else if cs[i] == '_'
            && !digits.is_empty()
            && cs.get(i + 1).and_then(|&c| decimal_value(c)).is_some()
        {
            i += 1;
        } else {
            break;
        }
    }
    (!digits.is_empty()).then_some((i, digits))
}

/// The value of decimal digits, bailing `too_large` past `u128`.
fn digits_value(digits: &[u32]) -> u128 {
    let mut v: u128 = 0;
    for &d in digits {
        v = match v.checked_mul(10).and_then(|x| x.checked_add(u128::from(d))) {
            Some(x) => x,
            None => too_large(),
        };
    }
    v
}

/// A decimal integer with an optional sign, `_` between digits and any Unicode decimal digits,
/// surrounded by whitespace; `None` when the text is not one (or is `None`). Beyond i64: bail
/// `too_large`.
pub fn parse_int(text: Option<&str>) -> Option<i64> {
    let cs: Vec<char> = strip_space(text?).chars().collect();
    let mut i = 0;
    let negative = match cs.first() {
        Some('-') => {
            i = 1;
            true
        }
        Some('+') => {
            i = 1;
            false
        }
        _ => false,
    };
    let (end, digits) = digit_group(&cs, i)?;
    if end != cs.len() || digits.len() > MAX_STR_DIGITS {
        return None;
    }
    let v = digits_value(&digits);
    let v = if negative {
        0i128.checked_sub_unsigned(v)
    } else {
        i128::try_from(v).ok()
    };
    match v.and_then(|x| i64::try_from(x).ok()) {
        Some(x) => Some(x),
        None => too_large(),
    }
}

/// [`parse_int`], else `default`.
pub fn int_or(text: Option<&str>, default: i64) -> i64 {
    parse_int(text).unwrap_or(default)
}

/// An integer, a `n/d` fraction or a decimal with an optional exponent (the grammar of CPython
/// 3.14's `_RATIONAL_FORMAT`); `None` when the text is not one. Beyond i128: bail `too_large`.
///
/// Exact up to the i128 bound, except that a numerator, denominator or decimal mantissa whose
/// digits alone exceed `u128` bails even when the reduced value would fit.
pub fn parse_fraction(text: Option<&str>) -> Option<Q> {
    let cs: Vec<char> = strip_space(text?).chars().collect();
    let skip_space = |mut i: usize| {
        while i < cs.len() && is_unicode_space(cs[i]) {
            i += 1;
        }
        i
    };
    let digit = |i: usize| cs.get(i).and_then(|&c| decimal_value(c)).is_some();
    let mut i = skip_space(0);
    let negative = match cs.get(i) {
        Some('-') => {
            i += 1;
            true
        }
        Some('+') => {
            i += 1;
            false
        }
        _ => false,
    };
    // a digit, or a point and a digit, must follow
    if !(digit(i) || (cs.get(i) == Some(&'.') && digit(i + 1))) {
        return None;
    }
    let (mut i, num) = digit_group(&cs, i).unwrap_or((i, Vec::new()));
    let after_space = skip_space(i);
    let value = if cs.get(after_space) == Some(&'/') {
        let (end, denom) = digit_group(&cs, skip_space(after_space + 1))?;
        if skip_space(end) != cs.len() || num.len() > MAX_STR_DIGITS || denom.len() > MAX_STR_DIGITS
        {
            return None;
        }
        let n = digits_value(&num);
        let d = digits_value(&denom);
        if d == 0 {
            return None;
        }
        let (Ok(n), Ok(d)) = (i128::try_from(n), i128::try_from(d)) else {
            too_large()
        };
        Q::new(n, d)
    } else {
        let mut decimal = Vec::new();
        if cs.get(i) == Some(&'.') {
            i += 1;
            if let Some((end, ds)) = digit_group(&cs, i) {
                i = end;
                decimal = ds;
            }
        }
        let mut exp_digits = Vec::new();
        let mut exp_negative = false;
        if matches!(cs.get(i), Some('e' | 'E')) {
            let mut j = i + 1;
            if let Some(&c @ ('-' | '+')) = cs.get(j) {
                exp_negative = c == '-';
                j += 1;
            }
            // The exponent is optional only as a whole: `1e` does not match.
            let (end, ds) = digit_group(&cs, j)?;
            i = end;
            exp_digits = ds;
        }
        if skip_space(i) != cs.len() {
            return None;
        }
        // No part may have more than `MAX_STR_DIGITS` digits, checked before any value.
        if [&num, &decimal, &exp_digits]
            .iter()
            .any(|ds| ds.len() > MAX_STR_DIGITS)
        {
            return None;
        }
        let exp = match i128::try_from(digits_value(&exp_digits)) {
            Ok(v) if exp_negative => -v,
            Ok(v) => v,
            Err(_) => too_large(),
        };
        decimal_value_of(&num, &decimal, exp)
    };
    Some(if negative { -value } else { value })
}

/// The digits `num.decimal` scaled by `10**exp`, reduced.
fn decimal_value_of(num: &[u32], decimal: &[u32], exp: i128) -> Q {
    let mut mantissa: Vec<u32> = num.iter().chain(decimal).copied().collect();
    let first = mantissa.iter().position(|&d| d != 0);
    let Some(first) = first else {
        return Q::ZERO;
    };
    mantissa.drain(..first);
    let mut e = exp - decimal.len() as i128;
    while mantissa.last() == Some(&0) {
        mantissa.pop();
        e += 1;
    }
    let m = digits_value(&mantissa);
    let pow = |base: i128, k: i128| -> i128 {
        match u32::try_from(k).ok().and_then(|k| base.checked_pow(k)) {
            Some(v) => v,
            None => too_large(),
        }
    };
    let mul = |a: i128, b: i128| a.checked_mul(b).unwrap_or_else(|| too_large());
    if e >= 0 {
        let Ok(m) = i128::try_from(m) else {
            too_large()
        };
        return Q::int(mul(m, pow(10, e)));
    }
    let k = -e;
    if k >= 128 {
        too_large();
    }
    // The mantissa has no factor 10, so the gcd with 10**k is a power of 2 or of 5 only.
    let (m, den) = if m.is_multiple_of(2) {
        let a = i128::from(m.trailing_zeros()).min(k);
        (m >> a, mul(pow(2, k - a), pow(5, k)))
    } else if m.is_multiple_of(5) {
        let mut m = m;
        let mut b = 0;
        while b < k && m.is_multiple_of(5) {
            m /= 5;
            b += 1;
        }
        (m, mul(pow(2, k), pow(5, k - b)))
    } else {
        (m, pow(10, k))
    };
    let Ok(m) = i128::try_from(m) else {
        too_large()
    };
    Q::new(m, den)
}

/// The runs of Unicode decimal digits in `s`, converted to ASCII.
pub fn digit_runs(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for c in s.chars() {
        match decimal_value(c) {
            Some(v) => cur.push(char::from(b'0' + v as u8)),
            None if !cur.is_empty() => out.push(std::mem::take(&mut cur)),
            None => {}
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// NFKD without combining marks, ASCII letter words, lowerCamel of the first
/// four, at most 24 characters.
pub fn camel(name: &str) -> String {
    let mut txt = String::new();
    for c in name.chars() {
        match nfkd_ascii(c) {
            Nfkd::Drop => {}
            Nfkd::Text(t) => txt.push_str(t),
            Nfkd::Separator => txt.push(' '),
        }
    }
    let words: Vec<&str> = txt
        .split(|c: char| !c.is_ascii_alphabetic())
        .filter(|w| !w.is_empty())
        .collect();
    let Some(first) = words.first() else {
        return String::new();
    };
    let mut out = first.to_ascii_lowercase();
    for w in words.iter().skip(1).take(3) {
        out.push_str(&w[..1].to_ascii_uppercase());
        out.push_str(&w[1..].to_ascii_lowercase());
    }
    out.truncate(24);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fails(f: impl FnOnce() + std::panic::UnwindSafe) -> bool {
        std::panic::catch_unwind(f).is_err()
    }

    fn fr(s: &str) -> Option<String> {
        parse_fraction(Some(s)).map(|q| q.to_string())
    }

    #[test]
    fn whitespace_is_unicode_whitespace() {
        assert_eq!(strip_space("\u{a0} x \u{3000}\x1c"), "x");
        assert_eq!(strip_space("\u{200b}x"), "\u{200b}x"); // ZWSP is not whitespace
        assert_eq!(split_space(" a\u{2028}b\t\tc "), vec!["a", "b", "c"]);
        assert!(split_space(" \u{85} ").is_empty());
    }

    #[test]
    fn clean_text_maps_controls_and_collapses_spaces() {
        assert_eq!(clean_text("a\u{0}b\u{200b}c\n d", 200), "a b c d");
        assert_eq!(clean_text("  Flöte  1 ", 3), "Flö");
        assert_eq!(clean_text("\u{e000}x", 200), "x"); // private use is category Co
        assert_eq!(clean_text("", 5), "");
    }

    #[test]
    fn parse_int_accepts_and_refuses() {
        assert_eq!(parse_int(Some(" 42 ")), Some(42));
        assert_eq!(parse_int(Some("-0")), Some(0));
        assert_eq!(parse_int(Some("+1_000")), Some(1000));
        assert_eq!(parse_int(Some("007")), Some(7));
        assert_eq!(parse_int(Some("\u{661}\u{662}")), Some(12));
        assert_eq!(parse_int(Some("1__0")), None);
        assert_eq!(parse_int(Some("_1")), None);
        assert_eq!(parse_int(Some("1_")), None);
        assert_eq!(parse_int(Some("1.0")), None);
        assert_eq!(parse_int(Some("- 1")), None);
        assert_eq!(parse_int(Some("")), None);
        assert_eq!(parse_int(Some("None")), None);
        assert_eq!(parse_int(None), None);
        assert_eq!(parse_int(Some("-9223372036854775808")), Some(i64::MIN));
        assert_eq!(parse_int(Some(&"1".repeat(4301))), None);
        assert!(fails(|| {
            parse_int(Some("9223372036854775808"));
        }));
        assert!(fails(|| {
            parse_int(Some(&"9".repeat(4300)));
        }));
        assert_eq!(int_or(Some("x"), 4), 4);
    }

    #[test]
    fn parse_fraction_accepts_and_refuses() {
        assert_eq!(fr("3"), Some("3".into()));
        assert_eq!(fr(" -6/8 "), Some("-3/4".into()));
        assert_eq!(fr("1 / 2"), Some("1/2".into()));
        assert_eq!(fr("1\u{a0}/\u{a0}2"), Some("1/2".into()));
        assert_eq!(fr("1.5"), Some("3/2".into()));
        assert_eq!(fr(".25"), Some("1/4".into()));
        assert_eq!(fr("1."), Some("1".into()));
        assert_eq!(fr("1.e5"), Some("100000".into()));
        assert_eq!(fr("1_0.5_0E-0_1"), Some("21/20".into()));
        assert_eq!(fr("2.5e-3"), Some("1/400".into()));
        assert_eq!(fr("-0.0"), Some("0".into()));
        assert_eq!(fr("\u{661}/\u{662}"), Some("1/2".into()));
        assert_eq!(fr("1/0"), None);
        assert_eq!(fr("1/-2"), None);
        assert_eq!(fr("1e"), None);
        assert_eq!(fr("."), None);
        assert_eq!(fr("-"), None);
        assert_eq!(fr("1/2.5"), None);
        assert_eq!(fr("-.5/2"), None);
        assert_eq!(fr("1_"), None);
        assert_eq!(fr("abc"), None);
        assert_eq!(fr("0e-500"), Some("0".into()));
        assert_eq!(parse_fraction(None), None);
        // 2**-50 written out: 5**50 / 10**50 reduces to 1 / 2**50.
        assert_eq!(
            fr("0.00000000000000088817841970012523233890533447265625"),
            Some(format!("1/{}", 1u64 << 50))
        );
        assert_eq!(fr(&format!("0.{}", "1".repeat(4301))), None);
        assert!(fails(|| {
            parse_fraction(Some("1e39"));
        }));
        assert!(fails(|| {
            parse_fraction(Some("1e-39"));
        }));
    }

    #[test]
    fn unicode_tables() {
        use crate::unicode::{decimal_value, is_alnum, is_other, nfkd_ascii, Nfkd};
        for c in [
            '\u{ad}',
            '\u{378}',
            '\u{e0001}',
            '\u{10ffff}',
            '\u{d7a4}',
            '\0',
        ] {
            assert!(is_other(c), "{c:?}");
        }
        assert!(!is_other('a') && !is_other(' ') && !is_other('\u{e9}'));
        for c in [
            '\u{b2}',
            '\u{2167}',
            '\u{661}',
            '\u{1d7ce}',
            '\u{3007}',
            'a',
            '9',
        ] {
            assert!(is_alnum(c), "{c:?}");
        }
        assert!(!is_alnum('_') && !is_alnum(' ') && !is_alnum('-'));
        assert_eq!(decimal_value('\u{661}'), Some(1));
        assert_eq!(decimal_value('\u{1d7ce}'), Some(0));
        assert_eq!(decimal_value('7'), Some(7));
        assert_eq!(decimal_value('\u{b2}'), None);
        assert_eq!(decimal_value('\u{3007}'), None);
        assert_eq!(nfkd_ascii('\u{e9}'), Nfkd::Text("e"));
        assert_eq!(nfkd_ascii('\u{301}'), Nfkd::Drop);
        assert_eq!(nfkd_ascii('\u{df}'), Nfkd::Separator);
        assert_eq!(nfkd_ascii('\u{fb01}'), Nfkd::Text("fi"));
        assert_eq!(nfkd_ascii('\u{33c2}'), Nfkd::Text("a m "));
        assert_eq!(nfkd_ascii('\u{ac00}'), Nfkd::Separator);
        assert_eq!(nfkd_ascii('\u{2460}'), Nfkd::Separator);
        assert_eq!(nfkd_ascii('\u{1d400}'), Nfkd::Text("A"));
        assert_eq!(nfkd_ascii('Q'), Nfkd::Text("Q"));
        assert_eq!(nfkd_ascii('1'), Nfkd::Separator);
    }

    #[test]
    fn digit_runs_and_camel() {
        assert_eq!(digit_runs("3+2 \u{663}x"), vec!["3", "2", "3"]);
        assert!(digit_runs("abc").is_empty());
        assert_eq!(camel("Violin I"), "violinI");
        assert_eq!(camel("Flûte à bec"), "fluteABec");
        assert_eq!(camel("Clarinet in B\u{266d} 2"), "clarinetInB");
        assert_eq!(camel("Ǆemal"), "dzemal");
        assert_eq!(camel("Straße"), "straE");
        assert_eq!(camel("e\u{301}tude"), "etude");
        assert_eq!(camel("123"), "");
        assert_eq!(
            camel("Alpha Beta Gamma Delta Epsilon"),
            "alphaBetaGammaDelta"
        );
        assert_eq!(
            camel("Supercalifragilistic Expialidocious"),
            "supercalifragilisticExpi"
        );
    }
}
