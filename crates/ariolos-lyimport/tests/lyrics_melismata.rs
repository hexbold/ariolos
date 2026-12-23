//! The engraver and MusicXML assign the same syllables through ties, slurs,
//! manual beams and per-verse ignoreMelismata changes. The expected onsets were
//! checked against LilyPond 2.26 MIDI lyric events.

use std::path::PathBuf;

use ariolos_engrave::front;
use ariolos_engrave::ir::{EventRef, Piece};

fn source(music: &str, verses: &[&str]) -> String {
    let names = [
        "verseOne",
        "verseTwo",
        "verseThree",
        "verseFour",
        "verseFive",
    ];
    let definitions: String = verses
        .iter()
        .zip(names)
        .map(|(text, name)| format!("{name} = \\lyricmode {{ {text} }}\n"))
        .collect();
    let lines: String = names
        .iter()
        .take(verses.len())
        .map(|name| format!("\\new Lyrics \\lyricsto \"melody\" \\{name}\n"))
        .collect();
    format!(
        "\\version \"2.26.0\"\n\\language \"english\"\n\\header {{ tagline = ##f }}\n\
         mel.1 = {{ {music} }}\n{definitions}\
         melody = {{ \\clef treble \\key c \\major \\time 4/4 \\mel.1 | }}\n\
         \\score {{ << \\new Staff << \\new Voice = \"melody\" \\melody >>\n\
         {lines} >> \\layout {{}} \\midi {{}} }}\n"
    )
}

fn fixture(name: &str) -> String {
    std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../ariolos-engrave/tests/fixtures/m8")
            .join(format!("{name}.ly")),
    )
    .unwrap()
}

fn event_index(piece: &Piece, at: EventRef) -> usize {
    let voice = piece.measures[at.measure].voices[at.voice].voice;
    piece.measures[..at.measure]
        .iter()
        .filter_map(|m| {
            m.voices
                .iter()
                .find(|v| v.voice == voice)
                .map(|v| v.events.len())
        })
        .sum::<usize>()
        + at.event
}

fn indices(piece: &Piece, verse: usize) -> Vec<usize> {
    piece.lyrics[verse]
        .syllables
        .iter()
        .map(|s| event_index(piece, s.at))
        .collect()
}

fn matches_musicxml(src: &str) -> Piece {
    let (piece, warnings) = front::build(src).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}\n{src}");
    let interpreted = ariolos_musicxml::interpret_source(src).unwrap();
    assert_eq!(interpreted.timeline.voices.len(), 1);
    let events = &interpreted.timeline.voices[0].events;
    for (verse, line) in piece.lyrics.iter().enumerate() {
        let engraved: Vec<_> = line
            .syllables
            .iter()
            .map(|s| (event_index(&piece, s.at), s.text.clone()))
            .collect();
        let exported: Vec<_> = events
            .iter()
            .enumerate()
            .flat_map(|(i, event)| {
                event
                    .lyrics
                    .iter()
                    .filter(move |s| s.verse == verse as u32 + 1)
                    .map(move |s| {
                        let text = s
                            .text
                            .iter()
                            .map(|runs| runs.iter().map(|r| r.text.as_str()).collect::<String>())
                            .collect::<Vec<_>>()
                            .join("~");
                        (i, text)
                    })
            })
            .collect();
        assert_eq!(engraved, exported, "verse {verse}\n{src}");
    }
    piece
}

#[test]
fn ignore_melismata_includes_tied_notes_but_never_rests_or_graces() {
    let piece = matches_musicxml(&source(
        "c'4~ c'4 d'4 e'4",
        &[
            "one two three",
            "\\set ignoreMelismata = ##t one two three four",
        ],
    ));
    assert_eq!(indices(&piece, 0), [0, 2, 3]);
    assert_eq!(indices(&piece, 1), [0, 1, 2, 3]);
    assert_eq!(piece.lyrics[0].syllables[0].last.event, 1);
    assert_eq!(piece.lyrics[1].syllables[0].last.event, 0);

    let piece = matches_musicxml(&source(
        "\\grace { d'8 } c'4~ c'4 r4 d'4",
        &["\\set ignoreMelismata = ##t one two three"],
    ));
    assert_eq!(indices(&piece, 0), [1, 2, 4]);
}

#[test]
fn a_spacer_ends_a_tie_melisma_like_a_rest() {
    for gap in ["s4", "r4"] {
        let piece = matches_musicxml(&source(&format!("c'4~ {gap} c'4 d'4"), &["one two three"]));
        assert_eq!(indices(&piece, 0), [0, 2, 3]);
    }
}

#[test]
fn changes_are_read_with_the_next_assigned_word_and_do_not_leak_between_verses() {
    let piece = matches_musicxml(&source(
        "c'8( d'8 e'8 f'8) g'8 a'8 b'8 c''8",
        &[
            "one two three four five",
            "one \\set ignoreMelismata = ##t two three four five",
            "\\set ignoreMelismata = ##t one \\set ignoreMelismata = ##f two three four five six",
            "\\set Lyrics.ignoreMelismata = ##t one \\unset Lyrics.ignoreMelismata two three four five six",
            "one two three four five",
        ],
    ));
    assert_eq!(indices(&piece, 0), [0, 4, 5, 6, 7]);
    assert_eq!(indices(&piece, 1), [0, 4, 5, 6, 7]);
    assert_eq!(indices(&piece, 2), [0, 1, 4, 5, 6, 7]);
    assert_eq!(indices(&piece, 3), [0, 1, 4, 5, 6, 7]);
    assert_eq!(indices(&piece, 4), [0, 4, 5, 6, 7]);
    assert_eq!(piece.lyrics[2].syllables[1].last.event, 3);
}

#[test]
fn manual_beam_melismata_depend_on_the_setting_at_the_beams_start() {
    let piece = matches_musicxml(&source(
        "\\autoBeamOn c'8[ d'8 \\autoBeamOff e'8 f'8] g'8[ a'8 \\autoBeamOn b'8 c''8]",
        &["one two three four five"],
    ));
    assert_eq!(indices(&piece, 0), [0, 1, 2, 3, 4]);
    assert_eq!(piece.lyrics[0].syllables[4].last.event, 7);
}

#[test]
fn skips_consume_their_note_and_keep_the_previous_syllables_extent() {
    let piece = matches_musicxml(&source(
        "\\autoBeamOff c'8[ d'8 e'8 f'8] g'8 a'8 b'8 c''8",
        &["\\set ignoreMelismata = ##t one _ \\unset ignoreMelismata two three four five six"],
    ));
    assert_eq!(indices(&piece, 0), [0, 2, 4, 5, 6, 7]);
    assert_eq!(piece.lyrics[0].syllables[0].last.event, 1);
    assert_eq!(piece.lyrics[0].syllables[1].last.event, 3);
}

#[test]
fn fixtures_cover_beams_and_independent_verse_settings_across_bars() {
    let beam = matches_musicxml(&fixture("lyrics-beam-melisma"));
    assert_eq!(
        indices(&beam, 0),
        [0, 1, 2, 3, 4, 5, 6, 7, 8, 12, 13, 14, 15]
    );
    assert_eq!(indices(&beam, 1), (0..16).collect::<Vec<_>>());
    let ignored = matches_musicxml(&fixture("lyrics-ignore-melismata"));
    assert_eq!(indices(&ignored, 0), (0..14).collect::<Vec<_>>());
    assert_eq!(indices(&ignored, 1), [0, 1, 2, 4, 8, 9, 10, 12, 13]);
    assert_eq!(indices(&ignored, 2), [0, 2, 4, 8, 9, 10, 12, 13]);
}

#[test]
fn switches_preserve_syllable_and_stanza_source_anchors() {
    let src = source(
        "c'4( d'4) e'4 f'4",
        &["\\set stanza = \"1.\" \\set Lyrics.ignoreMelismata = ##t \"one\" two \\unset Lyrics.ignoreMelismata three four"],
    );
    let (piece, warnings, map) = front::build_with_sources(&src).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(piece.lyrics[0].syllables[0].stanza.as_deref(), Some("1."));
    let offsets: Vec<_> = map.lyrics[0].iter().map(|s| s.text.unwrap()).collect();
    assert_eq!(
        offsets,
        [
            src.find("\"one\"").unwrap() + 4,
            src.find(" two ").unwrap() + 1,
            src.find(" three ").unwrap() + 1,
            src.find(" four ").unwrap() + 1,
        ]
    );
    assert_eq!(
        map.lyrics[0][0].stanza,
        Some(src.find("\"1.\"").unwrap() + 3)
    );
}

#[test]
fn settings_are_not_counted_as_leftover_syllables_and_only_booleans_are_accepted() {
    let src = source(
        "c'4 d'4 e'4 f'4",
        &["one two three four \\set ignoreMelismata = ##t"],
    );
    let (_, warnings) = front::build(&src).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    for setting in [
        "\\set ignoreMelismata = 1",
        "\\set ignoreMelismata = \"true\"",
    ] {
        let error = front::build(&source(
            "c'4 d'4 e'4 f'4",
            &[&format!("{setting} one two three four")],
        ))
        .unwrap_err();
        assert_eq!(error.code, "front.lyrics");
    }
}
