//! Numbers: fractions, reals, lengths and plain digit runs.

mod support;

use ariolos_lex::{Kind as K, Mode};
use support::fragment;

const MUSIC: [Mode; 5] = [
    Mode::Block,
    Mode::Note,
    Mode::Chord,
    Mode::Drum,
    Mode::Figure,
];

#[test]
fn an_unspaced_fraction_is_one_token_in_every_mode() {
    for mode in Mode::ALL {
        fragment(
            mode,
            "\\time 3/4",
            &[(K::Command, "\\time"), (K::Fraction, "3/4")],
        );
        fragment(
            mode,
            "\\time3/4",
            &[(K::Command, "\\time"), (K::Fraction, "3/4")],
        );
    }
}

#[test]
fn a_spaced_slash_is_a_sign() {
    for mode in MUSIC {
        fragment(
            mode,
            "3 / 4",
            &[(K::Number, "3"), (K::Sign, "/"), (K::Number, "4")],
        );
        fragment(
            mode,
            "3/ 4",
            &[(K::Number, "3"), (K::Sign, "/"), (K::Number, "4")],
        );
        fragment(
            mode,
            "3/4/5",
            &[(K::Fraction, "3/4"), (K::Sign, "/"), (K::Number, "5")],
        );
    }
}

#[test]
fn a_fraction_is_read_before_a_length() {
    fragment(Mode::Note, "c4/2", &[(K::Note, "c"), (K::Fraction, "4/2")]);
}

#[test]
fn a_real_has_digits_on_both_sides_of_the_dot() {
    for mode in [
        Mode::Block,
        Mode::Note,
        Mode::Drum,
        Mode::Figure,
        Mode::Lyric,
    ] {
        fragment(mode, "= 2.5", &[(K::Equals, "="), (K::Number, "2.5")]);
        fragment(
            mode,
            "= 5.",
            &[(K::Equals, "="), (K::Number, "5"), (K::Dot, ".")],
        );
        fragment(
            mode,
            "= 12.50.3",
            &[
                (K::Equals, "="),
                (K::Number, "12.50"),
                (K::Dot, "."),
                (K::Number, "3"),
            ],
        );
    }
    fragment(Mode::Note, ".5", &[(K::Dot, "."), (K::Number, "5")]);
}

#[test]
fn a_real_directly_after_a_note_is_one_number() {
    fragment(Mode::Note, "c4.8", &[(K::Note, "c"), (K::Number, "4.8")]);
    fragment(Mode::Block, "c4.8", &[(K::Note, "c"), (K::Number, "4.8")]);
    fragment(Mode::Drum, "bd4.8", &[(K::Note, "bd"), (K::Number, "4.8")]);
    fragment(
        Mode::Chord,
        "c4.8",
        &[
            (K::Note, "c"),
            (K::Duration, "4"),
            (K::Dot, "."),
            (K::Number, "8"),
        ],
    );
}

#[test]
fn a_dot_before_a_space_is_a_dot_of_the_length() {
    fragment(
        Mode::Note,
        "c4. 8",
        &[
            (K::Note, "c"),
            (K::Duration, "4"),
            (K::Dot, "."),
            (K::Number, "8"),
        ],
    );
    fragment(
        Mode::Note,
        "c4 .",
        &[(K::Note, "c"), (K::Duration, "4"), (K::Dot, ".")],
    );
}

#[test]
fn a_digit_run_is_a_length_after_each_owner() {
    for (mode, owner, kinds) in [
        (Mode::Note, "c", vec![K::Note]),
        (Mode::Note, "c'", vec![K::Note, K::Octave]),
        (Mode::Note, "c!", vec![K::Note, K::Accidental]),
        (Mode::Note, "c=", vec![K::Note, K::OctaveCheck]),
        (Mode::Note, "r", vec![K::Rest]),
        (Mode::Note, "q", vec![K::ChordRepeat]),
        (
            Mode::Note,
            "<c>",
            vec![K::AngleOpen, K::Note, K::AngleClose],
        ),
        (Mode::Block, "c", vec![K::Note]),
        (Mode::Chord, "c", vec![K::Note]),
        (Mode::Drum, "sn", vec![K::Note]),
        (
            Mode::Figure,
            "<6>",
            vec![K::AngleOpen, K::Number, K::AngleClose],
        ),
        (Mode::Lyric, "la", vec![K::Syllable]),
        (Mode::Lyric, "\"la\"", vec![K::String]),
        (Mode::Lyric, "\\markup { la }", vec![K::Markup]),
        (Mode::Lyric, "_", vec![K::LyricMelisma]),
    ] {
        for gap in ["", " "] {
            let source = format!("{owner}{gap}16");
            let mut expected = kinds.clone();
            expected.push(K::Duration);
            support::kinds(mode, &source, &expected);
        }
    }
}

#[test]
fn a_digit_run_after_any_other_token_is_a_number() {
    for before in [
        "\\skip", "\\foo", "x", "\"s\"", "#1", "~", "(", "[", "|", ":", "-", "}", ">>", "4", "\\2",
        "=", ".",
    ] {
        let source = format!("{before} 16");
        let tokens = support::in_mode(&source, Mode::Note);
        let last = tokens.last().expect("tokens");
        assert_eq!(
            (last.kind, last.text.as_str()),
            (K::Number, "16"),
            "{source:?}"
        );
    }
    fragment(
        Mode::Note,
        "\\markup x 4",
        &[(K::Markup, "\\markup x"), (K::Number, "4")],
    );
}
