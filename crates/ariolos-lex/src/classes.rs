//! Character classes, stored as bit flags per character: whitespace (`WS`), word character
//! (`W`: a letter, a number or `_`), decimal digit (`D`), letter (`LET`: a word character
//! that is neither a decimal digit nor `_`) and lowercase (`LOWER`).
//!
//! `WS` comes from the standard library (`White_Space` has not changed since Unicode 6.1).
//! `W`, `D` and `LOWER` use the Unicode 16.0 tables in `ucd`, so the result does not
//! depend on the toolchain's Unicode version.

use crate::ucd::{DECIMAL_DIGITS, LOWERCASE, WORD};

pub(crate) const WS: u8 = 1;
pub(crate) const W: u8 = 2;
pub(crate) const D: u8 = 4;
pub(crate) const LET: u8 = 8;
pub(crate) const LOWER: u8 = 16;

pub(crate) fn is_ws(c: char) -> bool {
    c.is_whitespace() || matches!(c, '\u{1c}'..='\u{1f}')
}

fn in_table(table: &[(u32, u32)], c: char) -> bool {
    let v = u32::from(c);
    table
        .binary_search_by(|&(lo, hi)| {
            if hi < v {
                std::cmp::Ordering::Less
            } else if lo > v {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        })
        .is_ok()
}

/// Class flags of one character.
pub(crate) fn flags(c: char) -> u8 {
    let mut f = 0;
    if is_ws(c) {
        f |= WS;
    }
    let (word, digit, lower) = if c.is_ascii() {
        (
            c.is_ascii_alphanumeric(),
            c.is_ascii_digit(),
            c.is_ascii_lowercase(),
        )
    } else {
        (
            in_table(WORD, c),
            in_table(DECIMAL_DIGITS, c),
            in_table(LOWERCASE, c),
        )
    };
    if word || c == '_' {
        f |= W;
    }
    if digit {
        f |= D;
    }
    if word && !digit {
        f |= LET;
    }
    if lower {
        f |= LOWER;
    }
    f
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check_table(table: &[(u32, u32)], expected_chars: u32) {
        let mut prev: Option<u32> = None;
        let mut total = 0;
        for &(lo, hi) in table {
            assert!(hi >= lo, "range {lo:#x}");
            // Sorted, disjoint and not adjacent (adjacent ranges would have been merged).
            if let Some(p) = prev {
                assert!(
                    lo > p + 1,
                    "range {lo:#x} overlaps or touches its predecessor"
                );
            }
            for v in lo..=hi {
                assert!(char::from_u32(v).is_some(), "{v:#x} is not a scalar value");
            }
            total += hi - lo + 1;
            prev = Some(hi);
        }
        assert_eq!(total, expected_chars);
    }

    #[test]
    fn tables_are_well_formed_and_sized_as_unicode_16() {
        // Unicode 16.0: L* and N* together, Nd, and the Lowercase property.
        check_table(WORD, 142_939);
        check_table(DECIMAL_DIGITS, 760);
        check_table(LOWERCASE, 2_569);
        for &(lo, hi) in DECIMAL_DIGITS {
            assert_eq!((hi - lo + 1) % 10, 0, "digit range {lo:#x}");
            for v in lo..=hi {
                assert!(in_table(WORD, char::from_u32(v).expect("scalar")));
            }
        }
    }

    #[test]
    fn ascii_fast_path_agrees_with_tables() {
        for v in 0..128u32 {
            let c = char::from_u32(v).expect("ASCII");
            assert_eq!(in_table(WORD, c), c.is_ascii_alphanumeric(), "{c:?}");
            assert_eq!(in_table(DECIMAL_DIGITS, c), c.is_ascii_digit(), "{c:?}");
            assert_eq!(in_table(LOWERCASE, c), c.is_ascii_lowercase(), "{c:?}");
        }
    }

    #[test]
    fn classes_of_sample_characters() {
        assert_eq!(flags('_') & (W | D | LET), W);
        assert_eq!(flags('٣') & (W | D | LET), W | D);
        assert_eq!(flags('7') & (W | D | LET), W | D);
        for c in ['é', 'Ⅷ', '²', 'a', 'Z', 'ǅ'] {
            assert_eq!(flags(c) & (W | D | LET), W | LET, "{c}");
        }
        for c in ['a', 'ß', 'ω', 'ª', 'ⅷ', '\u{295}'] {
            assert!(flags(c) & LOWER != 0, "{c}");
        }
        for c in ['É', 'Ⅷ', '²', 'ǅ', '\u{294}'] {
            assert!(flags(c) & LOWER == 0, "{c}");
        }
        for c in ['\u{1c}', '\u{1f}', ' ', '\u{3000}', '\u{85}', '\n'] {
            assert!(flags(c) & WS != 0, "{:#x}", u32::from(c));
        }
        for c in ['\u{200b}', '\u{feff}', '\u{180e}'] {
            assert!(flags(c) & WS == 0, "{:#x}", u32::from(c));
        }
        assert!(flags('𝄞') & W == 0);
        assert!(flags('·') & W == 0);
    }

    #[test]
    fn other_alphabetic_and_later_characters_are_not_word_characters() {
        // Other_Alphabetic marks and symbols, and characters first assigned after 16.0.
        for c in [
            '\u{345}',
            '\u{903}',
            '\u{24B6}',
            '\u{1F130}',
            '\u{88F}',
            '\u{C5C}',
            '\u{10940}',
            '\u{33479}',
        ] {
            assert_eq!(flags(c) & (W | D | LET), 0, "{:#x}", u32::from(c));
        }
    }
}
