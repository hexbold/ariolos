//! Offsets and flags: `start` and `end` count code points, `byte` counts bytes, and the
//! three flags describe the whitespace before a token.

mod support;

use ariolos_lex::{tokenize, Kind as K, Token};
use support::assert_total;

fn spans(tokens: &[Token]) -> Vec<(&str, usize, usize, usize, usize)> {
    tokens
        .iter()
        .map(|t| (t.text.as_str(), t.start, t.end, t.byte, t.byte_end()))
        .collect()
}

fn flags(tokens: &[Token]) -> Vec<(&str, bool, bool, bool)> {
    tokens
        .iter()
        .map(|t| (t.text.as_str(), t.space, t.nl, t.blank))
        .collect()
}

#[test]
fn ascii_offsets_are_the_same_in_code_points_and_bytes() {
    let tokens = tokenize("{ c'4 }");
    assert_eq!(
        spans(&tokens),
        [
            ("{", 0, 1, 0, 1),
            ("c", 2, 3, 2, 3),
            ("'", 3, 4, 3, 4),
            ("4", 4, 5, 4, 5),
            ("}", 6, 7, 6, 7)
        ]
    );
}

#[test]
fn start_and_end_count_code_points_and_byte_counts_bytes() {
    // é is 2 bytes, 日 is 3, 𝄞 is 4; each is one code point.
    let source = "é = \"日𝄞\" % é\n𝄞x";
    let tokens = tokenize(source);
    assert_eq!(
        spans(&tokens),
        [
            ("é", 0, 1, 0, 2),
            ("=", 2, 3, 3, 4),
            ("\"日𝄞\"", 4, 8, 5, 14),
            ("% é", 9, 12, 15, 19),
            ("𝄞x", 13, 15, 20, 25),
        ]
    );
    assert_total(source, &tokens);
    let chars: Vec<char> = source.chars().collect();
    for token in &tokens {
        let by_chars: String = chars[token.start..token.end].iter().collect();
        assert_eq!(by_chars, token.text);
        assert_eq!(&source[token.byte..token.byte_end()], token.text);
    }
}

#[test]
fn a_combining_mark_and_a_joined_emoji_count_per_code_point() {
    // e + U+0301 is two code points; the family emoji is seven.
    let source = "e\u{301} 👩‍👩‍👧‍👦 c";
    let tokens = tokenize(source);
    assert_eq!(
        spans(&tokens),
        [
            ("e\u{301}", 0, 2, 0, 3),
            ("👩‍👩‍👧‍👦", 3, 10, 4, 29),
            ("c", 11, 12, 30, 31)
        ]
    );
}

#[test]
fn a_byte_order_mark_at_the_start_is_counted_but_lies_in_no_token() {
    let tokens = tokenize("\u{feff}c d");
    assert_eq!(spans(&tokens), [("c", 1, 2, 3, 4), ("d", 3, 4, 5, 6)]);
    assert_eq!(
        flags(&tokens),
        [("c", false, false, false), ("d", true, false, false)]
    );
}

#[test]
fn space_says_that_whitespace_stands_before_the_token() {
    let tokens = tokenize("c'4 d\t e\u{c}f");
    assert_eq!(
        flags(&tokens),
        [
            ("c", false, false, false),
            ("'", false, false, false),
            ("4", false, false, false),
            ("d", true, false, false),
            ("e", true, false, false),
            ("f", true, false, false),
        ]
    );
}

#[test]
fn nl_says_one_line_break_and_blank_two_or_more() {
    let tokens = tokenize("c\nd\n\ne \n \n f\n\n\n\ng");
    assert_eq!(
        flags(&tokens),
        [
            ("c", false, false, false),
            ("d", true, true, false),
            ("e", true, true, true),
            ("f", true, true, true),
            ("g", true, true, true),
        ]
    );
}

#[test]
fn a_carriage_return_with_or_without_a_line_feed_is_one_break() {
    let tokens = tokenize("c\r\nd\re\r\n\r\nf\r\rg\n\rh");
    assert_eq!(
        flags(&tokens),
        [
            ("c", false, false, false),
            ("d", true, true, false),
            ("e", true, true, false),
            ("f", true, true, true),
            ("g", true, true, true),
            ("h", true, true, true),
        ]
    );
}

#[test]
fn the_first_token_takes_its_flags_from_the_leading_whitespace() {
    assert_eq!(flags(&tokenize("c")), [("c", false, false, false)]);
    assert_eq!(flags(&tokenize("  c")), [("c", true, false, false)]);
    assert_eq!(flags(&tokenize("\nc")), [("c", true, true, false)]);
    assert_eq!(flags(&tokenize("\n\n c")), [("c", true, true, true)]);
}

#[test]
fn a_line_comment_leaves_its_line_break_to_the_next_token() {
    let tokens = tokenize("c % x\nd % y\n\n% z\r\ne");
    assert_eq!(
        flags(&tokens),
        [
            ("c", false, false, false),
            ("% x", true, false, false),
            ("d", true, true, false),
            ("% y", true, false, false),
            ("% z", true, true, true),
            ("e", true, true, false),
        ]
    );
    assert!(tokens.iter().filter(|t| t.kind == K::LineComment).count() == 3);
}

#[test]
fn a_line_break_inside_a_token_sets_no_flag() {
    let tokens = tokenize("\"a\n\nb\" %{ c\n\nd %} e");
    assert_eq!(
        flags(&tokens),
        [
            ("\"a\n\nb\"", false, false, false),
            ("%{ c\n\nd %}", true, false, false),
            ("e", true, false, false),
        ]
    );
}

#[test]
fn glued_tokens_have_no_space_and_touch() {
    let tokens = tokenize("{ <c e>4.*2/3-.\\mf~ }");
    for pair in tokens[1..tokens.len() - 1].windows(2) {
        let glued = !pair[1].space;
        assert_eq!(glued, pair[0].end == pair[1].start, "{pair:?}");
        assert_eq!(glued, pair[0].byte_end() == pair[1].byte, "{pair:?}");
    }
    let spaced: Vec<&str> = tokens
        .iter()
        .filter(|t| t.space)
        .map(|t| t.text.as_str())
        .collect();
    assert_eq!(spaced, ["<", "e", "}"]);
}
