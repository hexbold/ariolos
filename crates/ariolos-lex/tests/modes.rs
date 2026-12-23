//! Modes: how a group gets its mode, the stack of groups, and for every kind that some
//! mode lacks, what its text is there.

mod support;

use ariolos_lex::{tokenize, Kind as K, Mode};
use support::{fragment, kinds};

fn modes(source: &str) -> Vec<(K, Mode)> {
    tokenize(source).iter().map(|t| (t.kind, t.mode)).collect()
}

/// The mode of the first `{` or `<<` of `source` read as a file.
fn group_mode(source: &str) -> Mode {
    tokenize(source)
        .iter()
        .find(|t| matches!(t.kind, K::BraceOpen | K::SimOpen))
        .unwrap_or_else(|| panic!("no group in {source:?}"))
        .mode
}

// --- Entering and leaving ---

#[test]
fn entered_by_names_the_mode_words_and_the_block_words() {
    for (word, mode) in [
        ("\\notemode", Mode::Note),
        ("\\lyricmode", Mode::Lyric),
        ("\\lyrics", Mode::Lyric),
        ("\\addlyrics", Mode::Lyric),
        ("\\lyricsto", Mode::Lyric),
        ("\\chordmode", Mode::Chord),
        ("\\chords", Mode::Chord),
        ("\\drummode", Mode::Drum),
        ("\\drums", Mode::Drum),
        ("\\figuremode", Mode::Figure),
        ("\\figures", Mode::Figure),
        ("\\header", Mode::Block),
        ("\\score", Mode::Block),
        ("\\book", Mode::Block),
        ("\\bookpart", Mode::Block),
        ("\\with", Mode::Block),
        ("\\context", Mode::Block),
        ("\\paper", Mode::Paper),
        ("\\layout", Mode::Paper),
        ("\\midi", Mode::Paper),
    ] {
        assert_eq!(Mode::entered_by(word), Some(mode), "{word}");
        assert_eq!(group_mode(&format!("{word} {{ }}")), mode, "{word}");
    }
    for word in [
        "\\new",
        "\\relative",
        "drums",
        "\\Drums",
        "\\sequential",
        "",
    ] {
        assert_eq!(Mode::entered_by(word), None, "{word:?}");
    }
    assert!(Mode::Block.is_block() && Mode::Paper.is_block());
    for mode in [
        Mode::Note,
        Mode::Chord,
        Mode::Drum,
        Mode::Figure,
        Mode::Lyric,
    ] {
        assert!(!mode.is_block());
    }
}

#[test]
fn a_mode_word_gives_its_mode_to_the_next_brace_or_double_bracket() {
    assert_eq!(group_mode("\\lyricmode { a }"), Mode::Lyric);
    assert_eq!(group_mode("\\lyricmode << { a } >>"), Mode::Lyric);
    assert_eq!(group_mode("\\drummode << { bd } >>"), Mode::Drum);
    assert_eq!(group_mode("\\chordmode << { c } >>"), Mode::Chord);
}

#[test]
fn the_mode_word_itself_is_read_in_the_mode_around_it() {
    assert_eq!(modes("\\drums { }")[0], (K::Command, Mode::Block));
    assert_eq!(modes("{ \\drums { } }")[1], (K::Command, Mode::Note));
}

#[test]
fn comments_do_not_drop_an_announced_mode() {
    assert_eq!(group_mode("\\lyricmode % c\n { la }"), Mode::Lyric);
    assert_eq!(group_mode("\\drums %{ c %} %{ d %} { bd }"), Mode::Drum);
}

#[test]
fn one_sequential_or_simultaneous_may_stand_before_the_group() {
    assert_eq!(group_mode("\\lyricmode \\sequential { a }"), Mode::Lyric);
    assert_eq!(
        group_mode("\\drummode \\simultaneous { { bd } }"),
        Mode::Drum
    );
    assert_eq!(
        group_mode("\\chordmode \\sequential % c\n { c }"),
        Mode::Chord
    );
}

#[test]
fn a_second_sequential_drops_the_announced_mode() {
    assert_eq!(
        group_mode("\\drummode \\sequential \\sequential { bd }"),
        Mode::Note
    );
    assert_eq!(
        group_mode("\\drummode \\sequential \\simultaneous { bd }"),
        Mode::Note
    );
}

#[test]
fn lyricsto_takes_the_voice_it_names_before_the_group() {
    assert_eq!(group_mode("\\lyricsto \"v\" { a }"), Mode::Lyric);
    assert_eq!(group_mode("\\lyricsto v { a }"), Mode::Lyric);
    assert_eq!(group_mode("\\lyricsto #\"v\" { a }"), Mode::Lyric);
    assert_eq!(
        group_mode("\\lyricsto \"v\" \\sequential { a }"),
        Mode::Lyric
    );
    assert_eq!(group_mode("\\lyricsto \"v\" % c\n { a }"), Mode::Lyric);
}

/// LilyPond takes a variable that holds the voice name, `\lyricsto \v`, and reads the group
/// after it as lyrics, also after `\sequential`.
#[test]
fn lyricsto_takes_a_variable_as_the_voice() {
    for source in [
        "\\lyricsto \\v { la4 -- li __ lo _ }",
        "\\lyricsto \\v \\sequential { la4 -- li __ lo _ }",
    ] {
        let tokens = tokenize(source);
        let group = tokens
            .iter()
            .position(|t| t.kind == K::BraceOpen)
            .expect("a group");
        assert_eq!(
            (tokens[1].kind, tokens[1].mode),
            (K::Reference, Mode::Block)
        );
        let inside: Vec<(K, Mode, &str)> = tokens[group..]
            .iter()
            .map(|t| (t.kind, t.mode, t.text.as_str()))
            .collect();
        assert_eq!(
            inside,
            [
                (K::BraceOpen, Mode::Lyric, "{"),
                (K::Syllable, Mode::Lyric, "la"),
                (K::Duration, Mode::Lyric, "4"),
                (K::LyricHyphen, Mode::Lyric, "--"),
                (K::Syllable, Mode::Lyric, "li"),
                (K::LyricExtender, Mode::Lyric, "__"),
                (K::Syllable, Mode::Lyric, "lo"),
                (K::LyricMelisma, Mode::Lyric, "_"),
                (K::BraceClose, Mode::Lyric, "}"),
            ],
            "{source:?}"
        );
    }
    // A second variable is no voice.
    assert_eq!(group_mode("\\lyricsto \\v \\w { a }"), Mode::Note);
}

#[test]
fn the_voice_name_is_read_in_the_mode_around_it() {
    assert_eq!(
        modes("\\lyricsto v { a }")[..3],
        [
            (K::Command, Mode::Block),
            (K::Word, Mode::Block),
            (K::BraceOpen, Mode::Lyric)
        ]
    );
    // A note name is no voice name.
    assert_eq!(
        modes("\\lyricsto a { a }")[1..3],
        [(K::Note, Mode::Block), (K::BraceOpen, Mode::Note)]
    );
}

#[test]
fn only_one_voice_name_is_taken_and_only_after_lyricsto() {
    assert_eq!(group_mode("\\lyricsto \"v\" \"w\" { a }"), Mode::Note);
    assert_eq!(group_mode("\\lyricmode \"v\" { a }"), Mode::Note);
    assert_eq!(
        group_mode("\\lyricsto \"v\" \\sequential \"w\" { a }"),
        Mode::Note
    );
}

#[test]
fn any_other_token_drops_the_announced_mode() {
    for between in [
        "\\mine",
        "\\relative",
        "4",
        "=",
        "|",
        "c",
        "\\markup x",
        "}",
        ">>",
    ] {
        let source = format!("\\lyricmode {between} {{ la }}");
        let mode = group_mode(&source);
        assert_ne!(mode, Mode::Lyric, "{source:?}");
    }
}

/// The mode of the last `{` or `<<` of `source` read as a file.
fn last_group_mode(source: &str) -> Mode {
    tokenize(source)
        .iter()
        .rev()
        .find(|t| matches!(t.kind, K::BraceOpen | K::SimOpen))
        .unwrap_or_else(|| panic!("no group in {source:?}"))
        .mode
}

#[test]
fn a_word_that_creates_a_context_keeps_its_mode_over_context_modifications() {
    for (word, mode) in [
        ("\\drums", Mode::Drum),
        ("\\chords", Mode::Chord),
        ("\\figures", Mode::Figure),
        ("\\lyrics", Mode::Lyric),
        ("\\addlyrics", Mode::Lyric),
    ] {
        for between in [
            "\\with { x = 1 }",
            "\\with { x = 1 } \\with { y = 2 }",
            "\\with \\mods",
            "\\with #mods",
            "% c\n\\with { x = 1 } % c\n",
            "\\with { x = 1 } \\with \\mods \\sequential",
            "\\with { \\with { x = 1 } }",
        ] {
            let source = format!("{word} {between} {{ x }}");
            assert_eq!(last_group_mode(&source), mode, "{source:?}");
        }
    }
}

#[test]
fn the_block_of_a_with_is_a_block_also_after_a_mode_word() {
    let tokens = tokenize("\\chords \\with { z = 1.5 w = c' } { c2:m }");
    let found: Vec<(K, Mode, &str)> = tokens
        .iter()
        .map(|t| (t.kind, t.mode, t.text.as_str()))
        .collect();
    assert_eq!(
        found,
        [
            (K::Command, Mode::Block, "\\chords"),
            (K::Command, Mode::Block, "\\with"),
            (K::BraceOpen, Mode::Block, "{"),
            (K::Word, Mode::Block, "z"),
            (K::Equals, Mode::Block, "="),
            (K::Number, Mode::Block, "1.5"),
            (K::Word, Mode::Block, "w"),
            (K::Equals, Mode::Block, "="),
            (K::Note, Mode::Block, "c"),
            (K::Octave, Mode::Block, "'"),
            (K::BraceClose, Mode::Block, "}"),
            (K::BraceOpen, Mode::Chord, "{"),
            (K::Note, Mode::Chord, "c"),
            (K::Duration, Mode::Chord, "2"),
            (K::Colon, Mode::Chord, ":"),
            (K::Word, Mode::Chord, "m"),
            (K::BraceClose, Mode::Chord, "}"),
        ]
    );
}

#[test]
fn mode_words_and_lyricsto_take_no_context_modifications() {
    for word in [
        "\\notemode",
        "\\chordmode",
        "\\drummode",
        "\\figuremode",
        "\\lyricmode",
        "\\lyricsto \"v\"",
    ] {
        let source = format!("{word} \\with {{ x = 1 }} {{ x }}");
        assert_eq!(last_group_mode(&source), Mode::Note, "{source:?}");
    }
    // After `\sequential` only the group may follow.
    assert_eq!(
        last_group_mode("\\drums \\sequential \\with { x = 1 } { bd }"),
        Mode::Note
    );
    // Anything but a block or a variable after `\with` drops the mode.
    assert_eq!(last_group_mode("\\drums \\with \"x\" { bd }"), Mode::Note);
    assert_eq!(
        last_group_mode("\\drums \\with \\mods \\mods { bd }"),
        Mode::Note
    );
}

#[test]
fn a_later_mode_word_replaces_an_earlier_one() {
    assert_eq!(group_mode("\\lyricmode \\drummode { bd }"), Mode::Drum);
    assert_eq!(
        group_mode("\\lyricsto \"v\" \\lyricmode { a }"),
        Mode::Lyric
    );
}

#[test]
fn a_group_without_a_mode_word_keeps_the_mode_but_starts_notes_at_block_level() {
    assert_eq!(group_mode("{ c }"), Mode::Note);
    assert_eq!(group_mode("<< c >>"), Mode::Note);
    assert_eq!(
        modes("\\drums { { bd } \\sequential { sn } << hh >> }")[2..],
        [
            (K::BraceOpen, Mode::Drum),
            (K::Note, Mode::Drum),
            (K::BraceClose, Mode::Drum),
            (K::Command, Mode::Drum),
            (K::BraceOpen, Mode::Drum),
            (K::Note, Mode::Drum),
            (K::BraceClose, Mode::Drum),
            (K::SimOpen, Mode::Drum),
            (K::Note, Mode::Drum),
            (K::SimClose, Mode::Drum),
            (K::BraceClose, Mode::Drum),
        ]
    );
    assert_eq!(
        modes("\\lyricmode { { a } }")[2..5],
        [
            (K::BraceOpen, Mode::Lyric),
            (K::Syllable, Mode::Lyric),
            (K::BraceClose, Mode::Lyric)
        ]
    );
}

#[test]
fn modes_nest_and_return_at_the_closing_brace() {
    assert_eq!(
        modes("\\lyricmode { a \\notemode { c } b } c"),
        [
            (K::Command, Mode::Block),
            (K::BraceOpen, Mode::Lyric),
            (K::Syllable, Mode::Lyric),
            (K::Command, Mode::Lyric),
            (K::BraceOpen, Mode::Note),
            (K::Note, Mode::Note),
            (K::BraceClose, Mode::Note),
            (K::Syllable, Mode::Lyric),
            (K::BraceClose, Mode::Lyric),
            (K::Note, Mode::Block),
        ]
    );
    assert_eq!(
        modes("{ c \\chordmode { c:m } \\drummode { bd } c }")
            .iter()
            .map(|&(_, mode)| mode)
            .collect::<Vec<_>>(),
        [
            Mode::Note,
            Mode::Note,
            Mode::Note,
            Mode::Chord,
            Mode::Chord,
            Mode::Chord,
            Mode::Chord,
            Mode::Chord,
            Mode::Note,
            Mode::Drum,
            Mode::Drum,
            Mode::Drum,
            Mode::Note,
            Mode::Note,
        ]
    );
}

#[test]
fn a_fragment_starts_in_its_mode_under_every_group() {
    let tokens = support::in_mode("bd { sn } } hh", Mode::Drum);
    let found: Vec<(K, Mode)> = tokens.iter().map(|t| (t.kind, t.mode)).collect();
    assert_eq!(
        found,
        [
            (K::Note, Mode::Drum),
            (K::BraceOpen, Mode::Drum),
            (K::Note, Mode::Drum),
            (K::BraceClose, Mode::Drum),
            (K::BraceClose, Mode::Drum),
            (K::Note, Mode::Drum),
        ]
    );
}

// --- Unbalanced input ---

#[test]
fn a_closer_without_an_opener_keeps_its_kind_and_changes_nothing() {
    assert_eq!(
        modes("} >> { c }"),
        [
            (K::BraceClose, Mode::Block),
            (K::SimClose, Mode::Block),
            (K::BraceOpen, Mode::Note),
            (K::Note, Mode::Note),
            (K::BraceClose, Mode::Note),
        ]
    );
    // A `>>` inside braces that no `<<` opened leaves the brace open.
    assert_eq!(
        modes("\\drums { bd >> sn }")[3..],
        [
            (K::SimClose, Mode::Drum),
            (K::Note, Mode::Drum),
            (K::BraceClose, Mode::Drum)
        ]
    );
}

#[test]
fn a_closer_also_closes_the_groups_left_open_inside_its_group() {
    assert_eq!(
        modes("\\drums { << sn } c"),
        [
            (K::Command, Mode::Block),
            (K::BraceOpen, Mode::Drum),
            (K::SimOpen, Mode::Drum),
            (K::Note, Mode::Drum),
            (K::BraceClose, Mode::Drum),
            (K::Note, Mode::Block),
        ]
    );
    assert_eq!(
        modes("<< \\lyricmode { a >> c")[4..],
        [(K::SimClose, Mode::Note), (K::Note, Mode::Block)]
    );
}

#[test]
fn an_unclosed_group_ends_with_the_input() {
    assert_eq!(
        modes("\\lyricmode { a << b"),
        [
            (K::Command, Mode::Block),
            (K::BraceOpen, Mode::Lyric),
            (K::Syllable, Mode::Lyric),
            (K::SimOpen, Mode::Lyric),
            (K::Syllable, Mode::Lyric),
        ]
    );
}

// --- What the text of a kind is in a mode that lacks the kind ---

#[test]
fn double_brackets_are_groups_everywhere_but_in_figure_mode() {
    for mode in [
        Mode::Block,
        Mode::Paper,
        Mode::Note,
        Mode::Chord,
        Mode::Drum,
        Mode::Lyric,
    ] {
        kinds(mode, "<< >>", &[K::SimOpen, K::SimClose]);
    }
    kinds(
        Mode::Figure,
        "<< >>",
        &[K::AngleOpen, K::AngleOpen, K::AngleClose, K::AngleClose],
    );
}

#[test]
fn angle_brackets_are_syllable_text_in_lyric_mode() {
    for mode in [
        Mode::Block,
        Mode::Paper,
        Mode::Note,
        Mode::Chord,
        Mode::Drum,
        Mode::Figure,
    ] {
        kinds(mode, "< >", &[K::AngleOpen, K::AngleClose]);
    }
    fragment(
        Mode::Lyric,
        "< > <a>",
        &[(K::Syllable, "<"), (K::Syllable, ">"), (K::Syllable, "<a>")],
    );
}

#[test]
fn a_bare_word_by_mode() {
    for mode in [
        Mode::Block,
        Mode::Paper,
        Mode::Note,
        Mode::Chord,
        Mode::Drum,
        Mode::Figure,
    ] {
        kinds(mode, "foo", &[K::Word]);
    }
    kinds(Mode::Lyric, "foo", &[K::Syllable]);
}

#[test]
fn a_pitch_name_by_mode() {
    for (mode, kind) in [
        (Mode::Block, K::Note),
        (Mode::Note, K::Note),
        (Mode::Chord, K::Note),
        (Mode::Paper, K::Word),
        (Mode::Figure, K::Word),
        (Mode::Drum, K::Word),
        (Mode::Lyric, K::Syllable),
    ] {
        kinds(mode, "c", &[kind]);
        kinds(mode, "cis", &[kind]);
    }
}

#[test]
fn a_percussion_name_is_a_note_in_drum_mode_only() {
    for (mode, kind) in [
        (Mode::Drum, K::Note),
        (Mode::Block, K::Word),
        (Mode::Note, K::Word),
        (Mode::Chord, K::Word),
        (Mode::Paper, K::Word),
        (Mode::Figure, K::Word),
        (Mode::Lyric, K::Syllable),
    ] {
        kinds(mode, "snare", &[kind]);
    }
}

#[test]
fn rests_and_the_repetition_by_mode() {
    for mode in [
        Mode::Block,
        Mode::Note,
        Mode::Chord,
        Mode::Drum,
        Mode::Figure,
    ] {
        kinds(
            mode,
            "r4 s R q8",
            &[
                K::Rest,
                K::Duration,
                K::Rest,
                K::Rest,
                K::ChordRepeat,
                K::Duration,
            ],
        );
    }
    // Inside a figure group as outside it.
    kinds(
        Mode::Figure,
        "<r4 q8>",
        &[
            K::AngleOpen,
            K::Rest,
            K::Duration,
            K::ChordRepeat,
            K::Duration,
            K::AngleClose,
        ],
    );
    kinds(
        Mode::Paper,
        "r4 s R q8",
        &[K::Word, K::Number, K::Word, K::Word, K::Word, K::Number],
    );
    kinds(
        Mode::Lyric,
        "r4 s R q8",
        &[
            K::Syllable,
            K::Duration,
            K::Syllable,
            K::Syllable,
            K::Syllable,
            K::Duration,
        ],
    );
}

#[test]
fn the_end_of_a_hairpin_is_a_figure_mark_in_figure_mode() {
    for mode in [
        Mode::Block,
        Mode::Paper,
        Mode::Note,
        Mode::Chord,
        Mode::Drum,
        Mode::Lyric,
    ] {
        kinds(mode, "\\!", &[K::Command]);
    }
    kinds(
        Mode::Figure,
        "\\! <6\\!>",
        &[K::Sign, K::AngleOpen, K::Number, K::Sign, K::AngleClose],
    );
}

#[test]
fn the_augmented_mark_exists_in_figure_mode_only() {
    kinds(
        Mode::Figure,
        "\\+ <6\\+>",
        &[K::Sign, K::AngleOpen, K::Number, K::Sign, K::AngleClose],
    );
    for mode in [
        Mode::Block,
        Mode::Paper,
        Mode::Note,
        Mode::Chord,
        Mode::Drum,
    ] {
        fragment(mode, "\\+", &[(K::Other, "\\"), (K::Sign, "+")]);
    }
    fragment(Mode::Lyric, "\\+", &[(K::Other, "\\"), (K::Syllable, "+")]);
}

#[test]
fn a_string_number_by_mode() {
    for mode in [Mode::Block, Mode::Note, Mode::Drum, Mode::Figure] {
        fragment(mode, "\\1", &[(K::StringNumber, "\\1")]);
    }
    for mode in [Mode::Chord, Mode::Lyric, Mode::Paper] {
        fragment(mode, "\\1", &[(K::Other, "\\"), (K::Number, "1")]);
    }
}

#[test]
fn the_voice_separator_is_the_figure_slash_in_figure_mode() {
    for mode in [
        Mode::Block,
        Mode::Paper,
        Mode::Note,
        Mode::Chord,
        Mode::Drum,
        Mode::Lyric,
    ] {
        kinds(mode, "\\\\", &[K::VoiceSeparator]);
    }
    kinds(
        Mode::Figure,
        "\\\\ <6\\\\>",
        &[K::Sign, K::AngleOpen, K::Number, K::Sign, K::AngleClose],
    );
}

#[test]
fn marks_after_a_note_by_mode() {
    // Octave marks: block, note and chord mode.
    for mode in [Mode::Block, Mode::Note, Mode::Chord] {
        fragment(
            mode,
            "c' c,",
            &[
                (K::Note, "c"),
                (K::Octave, "'"),
                (K::Note, "c"),
                (K::Octave, ","),
            ],
        );
    }
    fragment(
        Mode::Drum,
        "sn' sn,",
        &[
            (K::Note, "sn"),
            (K::Other, "'"),
            (K::Note, "sn"),
            (K::Comma, ","),
        ],
    );
    // Accidental marks and the octave check: block and note mode.
    for mode in [Mode::Block, Mode::Note] {
        fragment(
            mode,
            "c! c? c'='",
            &[
                (K::Note, "c"),
                (K::Accidental, "!"),
                (K::Note, "c"),
                (K::Accidental, "?"),
                (K::Note, "c"),
                (K::Octave, "'"),
                (K::OctaveCheck, "="),
                (K::Octave, "'"),
            ],
        );
    }
    fragment(
        Mode::Note,
        "c='",
        &[(K::Note, "c"), (K::OctaveCheck, "="), (K::Octave, "'")],
    );
    // At block level a word directly before `=` is the name of an assignment.
    fragment(
        Mode::Block,
        "c='",
        &[(K::Word, "c"), (K::Equals, "="), (K::Other, "'")],
    );
    fragment(
        Mode::Chord,
        "c! c? c='",
        &[
            (K::Note, "c"),
            (K::Other, "!"),
            (K::Note, "c"),
            (K::Other, "?"),
            (K::Note, "c"),
            (K::Equals, "="),
            (K::Other, "'"),
        ],
    );
    fragment(
        Mode::Drum,
        "sn! sn? sn='",
        &[
            (K::Note, "sn"),
            (K::Other, "!"),
            (K::Note, "sn"),
            (K::Other, "?"),
            (K::Note, "sn"),
            (K::Equals, "="),
            (K::Other, "'"),
        ],
    );
    // Without a note there are no marks: paper, figure and lyric mode.
    fragment(
        Mode::Paper,
        "c' c! c=",
        &[
            (K::Word, "c"),
            (K::Other, "'"),
            (K::Word, "c"),
            (K::Other, "!"),
            (K::Word, "c"),
            (K::Equals, "="),
        ],
    );
    fragment(
        Mode::Figure,
        "c' c! c=",
        &[
            (K::Word, "c"),
            (K::Other, "'"),
            (K::Word, "c"),
            (K::Sign, "!"),
            (K::Word, "c"),
            (K::Equals, "="),
        ],
    );
    fragment(
        Mode::Lyric,
        "c' c! c =",
        &[
            (K::Syllable, "c'"),
            (K::Syllable, "c!"),
            (K::Syllable, "c"),
            (K::Equals, "="),
        ],
    );
}

#[test]
fn digits_after_an_owner_are_a_number_in_paper_mode() {
    kinds(
        Mode::Paper,
        "c4 r 4",
        &[K::Word, K::Number, K::Word, K::Number],
    );
    kinds(
        Mode::Block,
        "c4 r 4",
        &[K::Note, K::Duration, K::Rest, K::Duration],
    );
}

#[test]
fn colon_comma_tie_slur_and_bracket_are_syllable_text_in_lyric_mode() {
    for mode in [
        Mode::Block,
        Mode::Paper,
        Mode::Note,
        Mode::Chord,
        Mode::Drum,
        Mode::Figure,
    ] {
        kinds(
            mode,
            "1 : , ~ ( ) [ ]",
            &[
                K::Number,
                K::Colon,
                K::Comma,
                K::Tie,
                K::Slur,
                K::Slur,
                K::Bracket,
                K::Bracket,
            ],
        );
    }
    kinds(Mode::Lyric, ": , ~ ( ) [ ]", &[K::Syllable; 7]);
    fragment(
        Mode::Lyric,
        "a ( b )",
        &[
            (K::Syllable, "a"),
            (K::Syllable, "("),
            (K::Syllable, "b"),
            (K::Syllable, ")"),
        ],
    );
    fragment(
        Mode::Lyric,
        "a\\( b\\)",
        &[
            (K::Syllable, "a"),
            (K::Slur, "\\("),
            (K::Syllable, "b"),
            (K::Slur, "\\)"),
        ],
    );
}

#[test]
fn a_comma_after_a_number_in_each_mode() {
    for mode in [
        Mode::Block,
        Mode::Paper,
        Mode::Note,
        Mode::Chord,
        Mode::Drum,
        Mode::Figure,
    ] {
        fragment(
            mode,
            "1,2",
            &[(K::Number, "1"), (K::Comma, ","), (K::Number, "2")],
        );
    }
    fragment(
        Mode::Lyric,
        "1,2",
        &[(K::Number, "1"), (K::Syllable, ","), (K::Duration, "2")],
    );
}

#[test]
fn the_direction_characters_by_mode() {
    // After a rest, each of `-`, `^`, `_` before a string.
    let cases: [(Mode, [K; 3]); 6] = [
        (Mode::Block, [K::Direction, K::Direction, K::Direction]),
        (Mode::Note, [K::Direction, K::Direction, K::Direction]),
        (Mode::Drum, [K::Direction, K::Direction, K::Direction]),
        (Mode::Chord, [K::Sign, K::Sign, K::Direction]),
        (Mode::Figure, [K::Sign, K::Direction, K::Sign]),
        (Mode::Paper, [K::Sign, K::Direction, K::Direction]),
    ];
    for (mode, expected) in cases {
        for (mark, kind) in ["-", "^", "_"].into_iter().zip(expected) {
            let source = format!("r{mark}\"x\"");
            let tokens = support::in_mode(&source, mode);
            assert_eq!(
                (tokens[1].kind, tokens[1].text.as_str()),
                (kind, mark),
                "{mode:?} {source:?}"
            );
        }
    }
    fragment(
        Mode::Lyric,
        "a - ^ _",
        &[
            (K::Syllable, "a"),
            (K::Syllable, "-"),
            (K::Syllable, "^"),
            (K::LyricMelisma, "_"),
        ],
    );
}

#[test]
fn the_script_characters_after_each_direction_character_by_mode() {
    let scripts = [".", ">", "-", "^", "+", "!", "_"];
    // Note mode: every direction takes every script.
    for mark in ["-", "^", "_"] {
        for script in scripts {
            kinds(
                Mode::Note,
                &format!("r{mark}{script}"),
                &[K::Rest, K::Direction, K::Script],
            );
        }
    }
    // Chord mode: `_` is the direction; after it `-` and `^` keep their chord reading.
    for (script, kind) in scripts.into_iter().zip([
        K::Script,
        K::Script,
        K::Sign,
        K::Sign,
        K::Script,
        K::Script,
        K::Script,
    ]) {
        kinds(
            Mode::Chord,
            &format!("r_{script}"),
            &[K::Rest, K::Direction, kind],
        );
    }
    // After a chord sign each character has the reading it has anywhere else.
    for mark in ["-", "^"] {
        for (script, kind) in scripts.into_iter().zip([
            K::Dot,
            K::AngleClose,
            K::Sign,
            K::Sign,
            K::Sign,
            K::Other,
            K::Direction,
        ]) {
            kinds(
                Mode::Chord,
                &format!("r{mark}{script}"),
                &[K::Rest, K::Sign, kind],
            );
        }
    }
    // Figure mode: `^` is the direction; after it only `.` and `^` are scripts.
    for (script, kind) in scripts.into_iter().zip([
        K::Script,
        K::AngleClose,
        K::Sign,
        K::Script,
        K::Sign,
        K::Sign,
        K::Sign,
    ]) {
        kinds(
            Mode::Figure,
            &format!("r^{script}"),
            &[K::Rest, K::Direction, kind],
        );
    }
    for mark in ["-", "_"] {
        for (script, kind) in scripts.into_iter().zip([
            K::Dot,
            K::AngleClose,
            K::Sign,
            K::Direction,
            K::Sign,
            K::Sign,
            K::Sign,
        ]) {
            kinds(
                Mode::Figure,
                &format!("r{mark}{script}"),
                &[K::Rest, K::Sign, kind],
            );
        }
    }
}

#[test]
fn figure_marks_inside_and_outside_a_group() {
    for source in ["\\\\", "\\!", "\\+", "_", "!", "+", "-", "/"] {
        kinds(Mode::Figure, source, &[K::Sign]);
        kinds(
            Mode::Figure,
            &format!("<{source}>"),
            &[K::AngleOpen, K::Sign, K::AngleClose],
        );
    }
    kinds(Mode::Figure, ":16", &[K::Colon, K::Number]);
    kinds(
        Mode::Figure,
        "<6:16>",
        &[K::AngleOpen, K::Number, K::Colon, K::Number, K::AngleClose],
    );
}

#[test]
fn operators_are_syllable_text_in_lyric_mode_but_for_the_spaced_star() {
    fragment(
        Mode::Lyric,
        "+ / - ^",
        &[
            (K::Syllable, "+"),
            (K::Syllable, "/"),
            (K::Syllable, "-"),
            (K::Syllable, "^"),
        ],
    );
    for mode in Mode::ALL {
        let tokens = support::in_mode("r4 * 2", mode);
        assert_eq!(
            (tokens[2].kind, tokens[2].text.as_str()),
            (K::Sign, "*"),
            "{mode:?}"
        );
        let tokens = support::in_mode("r4*2", mode);
        assert_eq!(
            (tokens[2].kind, tokens[2].text.as_str()),
            (K::Scale, "*2"),
            "{mode:?}"
        );
    }
}

#[test]
fn syllables_and_lyric_marks_exist_in_lyric_mode_only() {
    for mode in [
        Mode::Block,
        Mode::Paper,
        Mode::Note,
        Mode::Chord,
        Mode::Drum,
        Mode::Figure,
    ] {
        for token in support::in_mode("la -- la __ _ x", mode) {
            assert!(
                !matches!(
                    token.kind,
                    K::Syllable | K::LyricHyphen | K::LyricExtender | K::LyricMelisma
                ),
                "{mode:?} {token:?}"
            );
        }
    }
}

#[test]
fn every_kind_is_produced() {
    let source = "% c\n %{ b %} \"s\" #1 \\markup x { } << >> < > foo c r q \\f \\mine \\1 \\\\ \
                  c' c! c'=' c4 . *2 : 1 3/4 1, = ~ ( [ | c-. \
                  \\lyricmode { la -- la __ _ } x = 1 + 2 ;";
    let mut seen: Vec<K> = tokenize(source).iter().map(|t| t.kind).collect();
    seen.sort();
    seen.dedup();
    assert_eq!(seen, K::ALL);
    assert_eq!(K::ALL.len(), 42);
    assert_eq!(Mode::ALL.len(), 7);
}
