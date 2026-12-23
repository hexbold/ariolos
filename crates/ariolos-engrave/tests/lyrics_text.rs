//! Verse labels, elisions, word gaps and the source anchors of their text runs.

use std::path::PathBuf;

use ariolos_engrave::app::{self, Request};
use ariolos_engrave::dump::item_bounds;
use ariolos_engrave::font::MusicFont;
use ariolos_engrave::layout::lyrics::{EXTENDER_PAD, LYRIC_SIZE, STANZA_PAD, WORD_GAP};
use ariolos_engrave::layout::Options;
use ariolos_engrave::scene::{Engraving, Item, Role, Shape, SyllablePart, Target, TextStyle};
use ariolos_engrave::smufl::{LYRICS_ELISION, LYRICS_ELISION_NARROW};
use ariolos_engrave::source::Lines;
use ariolos_engrave::{checks, front};

fn fixture(name: &str) -> String {
    std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/m8")
            .join(format!("{name}.ly")),
    )
    .unwrap()
}

fn source(verse: &str) -> String {
    format!(
        r#"\version "2.26.0"
\language "english"
\header {{ tagline = ##f }}
mel.1 = {{ c'4 e'4 g'4 e'4 }}
mel.2 = {{ c'4 e'4 g'4 c''4 }}
melody = {{ \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | }}
verseOne = \lyricmode {{ {verse} }}
\score {{ << \new Staff \with {{ midiInstrument = "choir aahs" }} << \new Voice = "melody" \melody >> \new Lyrics \lyricsto "melody" \verseOne >> \layout {{}} \midi {{}} }}
"#
    )
}

fn items(eng: &Engraving) -> impl Iterator<Item = &Item> {
    eng.pages.iter().flat_map(|p| &p.systems).flat_map(|s| &s.items)
}

fn syllable(it: &Item, index: u32, part: SyllablePart) -> bool {
    it.addr.target
        == Target::Syllable {
            line: 0,
            syllable: index,
            part,
        }
}

fn engraving(src: &str, font: MusicFont) -> Engraving {
    let (eng, warnings) = ariolos_engrave::engrave_with_font(src, &Options::default(), font).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    eng
}

#[test]
fn lyric_text_fixtures_clear_the_page_in_both_fonts_and_views() {
    for name in [
        "lyrics-stanza",
        "lyrics-stanza-mid",
        "lyrics-stanza-break",
        "lyrics-elision",
        "lyrics-word-gap",
    ] {
        for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
            for opts in [
                Options::default(),
                Options::endless(),
                Options {
                    staff_space_mm: 2.6,
                    ..Options::default()
                },
            ] {
                let (eng, warnings) = ariolos_engrave::engrave_with_font(&fixture(name), &opts, font).unwrap();
                assert!(warnings.is_empty(), "{name}, {font:?}: {warnings:?}");
                let findings = checks::check(&eng, font.font());
                assert!(findings.is_empty(), "{name}, {font:?}: {findings:?}");
            }
        }
    }
}

#[test]
fn labels_have_their_own_address_and_leave_one_space_before_the_syllable() {
    for name in ["lyrics-stanza", "lyrics-stanza-mid", "lyrics-stanza-break"] {
        for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
            let eng = engraving(&fixture(name), font);
            if name == "lyrics-stanza-break" {
                assert!(
                    eng.pages.iter().map(|p| p.systems.len()).sum::<usize>() > 1,
                    "labels must be tested after a natural line break"
                );
            }
            let mut labels = 0;
            for sys in eng.pages.iter().flat_map(|p| &p.systems) {
                for it in &sys.items {
                    let Target::Syllable {
                        line,
                        syllable,
                        part: SyllablePart::Stanza,
                    } = it.addr.target
                    else {
                        continue;
                    };
                    let Shape::Text {
                        y,
                        style: TextStyle::Bold,
                        size,
                        ..
                    } = it.shape
                    else {
                        panic!("label must be bold text")
                    };
                    assert_eq!(size, LYRIC_SIZE);
                    assert_eq!(it.role, Role::Lyric);
                    let word = sys
                        .items
                        .iter()
                        .find(|s| {
                            s.addr.target
                                == Target::Syllable {
                                    line,
                                    syllable,
                                    part: SyllablePart::Text,
                                }
                        })
                        .unwrap();
                    let Shape::Text { y: word_y, .. } = word.shape else {
                        panic!("first word")
                    };
                    assert!((y - word_y).abs() < 1e-4);
                    let lb = item_bounds(&it.shape, font.font());
                    let wb = item_bounds(&word.shape, font.font());
                    assert!((wb.x0 - lb.x1 - STANZA_PAD).abs() < 1e-4);
                    assert!(eng.address(&it.addr).ends_with("/stanza"));
                    if name == "lyrics-stanza-break" {
                        let signs_end = sys
                            .items
                            .iter()
                            .filter(|s| matches!(s.role, Role::Clef | Role::KeySignature | Role::TimeSignature | Role::InstrumentName))
                            .map(|s| item_bounds(&s.shape, font.font()).x1)
                            .fold(0.0, f32::max);
                        assert!(lb.x0 >= signs_end, "{font:?}: label at {} before prefatory end {signs_end}", lb.x0);
                    }
                    labels += 1;
                }
            }
            assert!(labels > 0);
        }
    }
}

#[test]
fn a_verse_label_takes_its_room_once() {
    // The label stands after the bar line, so the bar before it keeps no second room for it:
    // eight such bars fill four lines, none of them of one bar.
    let label = |it: &&Item| matches!(it.addr.target, Target::Syllable { part: SyllablePart::Stanza, .. });
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        let eng = engraving(&fixture("lyrics-stanza-break"), font);
        let lines: Vec<_> = eng.pages.iter().flat_map(|p| &p.systems).collect();
        assert_eq!(lines.iter().map(|s| (s.first_measure, s.last_measure)).collect::<Vec<_>>(), [(0, 1), (2, 3), (4, 5), (6, 7)], "{font:?}");
        for sys in lines {
            let bounds = |it: &Item| item_bounds(&it.shape, font.font());
            for l in sys.items.iter().filter(label).map(bounds) {
                let words = sys.items.iter().filter(|it| it.role == Role::Lyric && !label(it)).map(bounds);
                let before = words.filter(|w| w.x1 < l.x0).map(|w| w.x1).fold(f32::MIN, f32::max);
                assert!(l.x0 - before >= WORD_GAP - 1e-3, "{font:?}: the word before ends at {before}, the label starts at {}", l.x0);
                let bar = sys.measure_x[0].1;
                assert!(l.x1 < bar || l.x0 > bar, "{font:?}: a label from {} to {} on the bar line at {bar}", l.x0, l.x1);
            }
        }
    }
}

#[test]
fn quoted_elisions_keep_one_anchor_and_choose_short_pairs_around_one_letter() {
    let src = source(r#"che~a "che~a" a~e~i "a~é~i" a~.~i a~é~i~o "po~è~me" fin"#);
    let expected = [
        vec![LYRICS_ELISION],
        vec![LYRICS_ELISION],
        vec![LYRICS_ELISION_NARROW; 2],
        vec![LYRICS_ELISION_NARROW; 2],
        vec![LYRICS_ELISION; 2],
        vec![LYRICS_ELISION_NARROW, LYRICS_ELISION_NARROW, LYRICS_ELISION],
        vec![LYRICS_ELISION_NARROW; 2],
        vec![],
    ];
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        let e = app::engrave(
            &src,
            &Request {
                font,
                ..Request::default()
            },
        )
        .unwrap();
        let mut anchor_count = vec![0; 8];
        for p in 0..e.engraving.pages.len() {
            for a in e.anchors(p, &Lines::new(&src)) {
                for (i, count) in anchor_count.iter_mut().enumerate() {
                    if a.addr == format!("l:0:{i}") {
                        *count += 1;
                    }
                }
            }
        }
        assert_eq!(anchor_count, vec![1; 8], "one click target per syllable, {font:?}");
        for (i, want) in expected.iter().enumerate() {
            let runs: Vec<_> = items(&e.engraving)
                .filter(|it| syllable(it, i as u32, SyllablePart::Text))
                .collect();
            let codes: Vec<_> = runs
                .iter()
                .filter_map(|it| match it.shape {
                    Shape::Glyph { code, .. } => Some(code),
                    _ => None,
                })
                .collect();
            assert_eq!(&codes, want, "{font:?}, syllable {i}");
            let baseline = runs
                .iter()
                .find_map(|it| match it.shape {
                    Shape::Text { y, .. } => Some(y),
                    _ => None,
                })
                .unwrap();
            for it in runs {
                match &it.shape {
                    Shape::Glyph { y, scale, .. } => {
                        assert_eq!(*y, baseline);
                        assert_eq!(*scale, 1.0);
                    }
                    Shape::Text { text, y, .. } => {
                        assert!(!text.contains('~'));
                        assert_eq!(*y, baseline);
                    }
                    _ => panic!("text or elision glyph"),
                }
            }
        }
    }
}

#[test]
fn labels_and_unicode_do_not_shift_the_following_syllable_sources() {
    let src = source("\\set stanza = \"0.\" \\set Lyrics.stanza = \"1.\" _ \"\" café -- naïve \\set stanza = \"2.\" % label comment\n été \"po~è~me\" fin \"été doux\"");
    let (piece, _, sources) = front::build_with_sources(&src).unwrap();
    let syls = &piece.lyrics[0].syllables;
    assert_eq!(
        syls.iter().map(|s| s.stanza.as_deref()).collect::<Vec<_>>(),
        [None, Some("1."), None, Some("2."), None, None, None]
    );
    let chars: Vec<char> = src.chars().collect();
    for (s, pos) in syls.iter().zip(&sources.lyrics[0]) {
        let at = pos.text.expect("every syllable has a source position");
        let tail: String = chars[at..].iter().take(12).collect();
        assert!(tail.starts_with(&s.text) || chars[at] == '"', "{} at {tail:?}", s.text);
        if let Some(label) = &s.stanza {
            let end = pos.stanza.expect("the label has its own source position");
            assert_eq!(chars[end], '"');
            assert_eq!(chars[end - label.chars().count()..end].iter().collect::<String>(), *label);
        }
    }
    assert_eq!(chars[sources.lyrics[0][1].hyphen.unwrap()], '-');
}

#[test]
fn internal_word_gaps_use_the_same_white_as_neighbouring_words() {
    let src = source(r#""a b" a_b "é té" a b c d e"#);
    let eng = engraving(&src, MusicFont::Emmentaler);
    for i in 0..3 {
        let mut words: Vec<_> = items(&eng)
            .filter(|it| syllable(it, i, SyllablePart::Text))
            .map(|it| item_bounds(&it.shape, MusicFont::Emmentaler.font()))
            .collect();
        words.sort_by(|a, b| a.x0.total_cmp(&b.x0));
        assert_eq!(words.len(), 2);
        assert!((words[1].x0 - words[0].x1 - WORD_GAP).abs() < 1e-4);
    }
}

#[test]
fn an_empty_label_clears_a_previous_setter_without_taking_space() {
    let plain = source("one two three four five six seven eight");
    let blank = source(r#"\set stanza = "1." \set stanza = "" one two three four five six seven eight"#);
    let (piece, _) = front::build(&blank).unwrap();
    assert_eq!(piece.lyrics[0].syllables[0].stanza.as_deref(), Some(""));
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        let a = engraving(&plain, font);
        let b = engraving(&blank, font);
        let shapes = |e: &Engraving| items(e).map(|i| i.shape.clone()).collect::<Vec<_>>();
        assert_eq!(shapes(&a), shapes(&b));
        assert!(!items(&b).any(|it| syllable(it, 0, SyllablePart::Stanza)));
    }
}

#[test]
fn extenders_and_hyphens_start_after_all_elision_runs() {
    let src = source(r#"\set stanza = "1." che~a __ _ ends -- now four five six seven"#);
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        let eng = engraving(&src, font);
        let text_end = items(&eng)
            .filter(|it| syllable(it, 0, SyllablePart::Text))
            .map(|it| item_bounds(&it.shape, font.font()).x1)
            .fold(f32::NEG_INFINITY, f32::max);
        let ext = items(&eng).find(|it| syllable(it, 0, SyllablePart::Extender)).unwrap();
        let Shape::Line { x0, .. } = ext.shape else { panic!("extender") };
        assert!((x0 - text_end - EXTENDER_PAD).abs() < 1e-4);
        assert!(items(&eng).any(|it| syllable(it, 1, SyllablePart::Hyphen)));
    }
}
