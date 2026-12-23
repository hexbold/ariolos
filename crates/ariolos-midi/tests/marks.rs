//! Marks the expressive reading performs: pitched trills on their named note and trill lines,
//! rolled arpeggios, let-ring notes, glissandi, marcato lengths, delayed turns, sostenuto and
//! una corda pedals, pizz. on strings. The reference reading plays them as written, like
//! LilyPond.

mod common;

use ariolos_midi::{render_source, render_source_with, Options};

use common::{notes, read, Ev};

fn src(music: &str) -> String {
    format!("\\version \"2.24.0\"\n\\language \"english\"\n\\score {{\n\\new Staff {{ {music} }}\n\\layout {{ }}\n\\midi {{ }}\n}}\n")
}

/// (key, on, off) of the expressive reading, sorted by onset then key.
fn played(music: &str) -> Vec<(u8, u64, u64)> {
    let r = render_source(&src(music)).unwrap();
    notes(&read(&r.midi).1)
        .into_iter()
        .map(|n| (n.2, n.3, n.4))
        .collect()
}

fn reference(music: &str) -> Vec<(u8, u64, u64)> {
    let r = render_source_with(&src(music), &Options::reference()).unwrap();
    notes(&read(&r.midi).1)
        .into_iter()
        .map(|n| (n.2, n.3, n.4))
        .collect()
}

#[test]
fn a_pitched_trill_alternates_with_its_named_note() {
    let got = played("\\pitchedTrill e''2\\startTrillSpan fs'' d''2\\stopTrillSpan");
    let keys: Vec<u8> = got.iter().map(|n| n.0).collect();
    // E5 with F sharp 5, never the key's F natural; the auxiliary is no note of its own.
    assert!(keys.contains(&78) && keys.contains(&76), "{got:?}");
    assert!(!keys.contains(&77), "{got:?}");
    assert_eq!(
        reference("\\pitchedTrill e''2\\startTrillSpan fs'' d''2\\stopTrillSpan"),
        vec![(76, 0, 1920), (74, 1920, 3840)]
    );
}

#[test]
fn arpeggios_roll_by_their_arrow_and_brackets_do_not() {
    let onsets = |music: &str| -> Vec<(u8, u64)> {
        let mut got: Vec<(u8, u64)> = played(music).into_iter().map(|n| (n.0, n.1)).collect();
        got.sort();
        got
    };
    let up = onsets("<c' e' g'>1\\arpeggio");
    assert!(
        up[0].1 == 0 && up[0].1 < up[1].1 && up[1].1 < up[2].1,
        "{up:?}"
    );
    // About thirty milliseconds a note, far less than the whole note.
    assert!(up[2].1 < 480, "{up:?}");
    let down = onsets("\\arpeggioArrowDown <c' e' g'>1\\arpeggio");
    assert!(
        down[2].1 == 0 && down[2].1 < down[1].1 && down[1].1 < down[0].1,
        "{down:?}"
    );
    let bracket = onsets("\\arpeggioBracket <c' e' g'>1\\arpeggio");
    assert!(bracket.iter().all(|n| n.1 == 0), "{bracket:?}");
    // The reference reading plays the chord together, as LilyPond's MIDI does.
    assert!(reference("<c' e' g'>1\\arpeggio").iter().all(|n| n.1 == 0));
}

#[test]
fn let_ring_notes_sound_until_the_next_note() {
    let got = played("c'2\\laissezVibrer r2 | d'1");
    let c = got.iter().find(|n| n.0 == 60).unwrap();
    let d = got.iter().find(|n| n.0 == 62).unwrap();
    assert_eq!(c.2, d.1, "{got:?}");
    assert_eq!(
        reference("c'2\\laissezVibrer r2 | d'1"),
        vec![(60, 0, 1920), (62, 3840, 7680)]
    );
}

#[test]
fn repeat_tie_preserves_real_ties_and_does_not_invent_sustain() {
    for render in [played, reference] {
        assert_eq!(render("c'2~ c'2\\repeatTie"), [(60, 0, 3840)]);
        assert_eq!(render("c'4~ c'4\\repeatTie~ c'2"), [(60, 0, 3840)]);
        assert_eq!(
            render("c'2 c'2\\repeatTie"),
            [(60, 0, 1920), (60, 1920, 3840)]
        );
        assert_eq!(render("c'2\\repeatTie~ c'2"), [(60, 0, 3840)]);
        assert_eq!(
            render("<c' e'>2~ <c' e'>2\\repeatTie"),
            [(60, 0, 3840), (64, 0, 3840)]
        );
        assert_eq!(
            render("<c'~ e'>2 <c' e'>2\\repeatTie"),
            [(60, 0, 3840), (64, 0, 1920), (64, 1920, 3840)]
        );
    }
}

#[test]
fn let_ring_is_per_head_and_can_extend_the_end_of_a_tie_chain() {
    assert_eq!(
        played("<c'\\laissezVibrer e'>4 r4 d'2"),
        [(60, 0, 1920), (64, 0, 960), (62, 1920, 3840)]
    );
    assert_eq!(
        reference("<c'\\laissezVibrer e'>4 r4 d'2"),
        [(60, 0, 960), (64, 0, 960), (62, 1920, 3840)]
    );
    assert_eq!(
        played("c'4~ c'4\\laissezVibrer r2 | d'1"),
        [(60, 0, 3840), (62, 3840, 7680)]
    );
    assert_eq!(
        reference("c'4~ c'4\\laissezVibrer r2 | d'1"),
        [(60, 0, 1920), (62, 3840, 7680)]
    );
    assert_eq!(
        played("c'4\\laissezVibrer~ c'4 r2 | d'1"),
        [(60, 0, 1920), (62, 3840, 7680)]
    );
}

#[test]
fn a_connected_arpeggio_rolls_both_staves_as_one() {
    let piano = |connect: &str| {
        format!(
            "\\version \"2.24.0\"\n\\language \"english\"\n\\score {{\n\\new PianoStaff \\with {{ connectArpeggios = {connect} }} <<\n\\new Staff {{ <c' e' g'>1\\arpeggio }}\n\\new Staff {{ \\clef bass <c e g>1\\arpeggio }}\n>>\n\\layout {{ }}\n\\midi {{ }}\n}}\n"
        )
    };
    let onsets = |src: &str| -> Vec<(u8, u64)> {
        let r = render_source(src).unwrap();
        let mut got: Vec<(u8, u64)> = notes(&read(&r.midi).1)
            .into_iter()
            .map(|n| (n.2, n.3))
            .collect();
        got.sort();
        got
    };
    // Connected: one roll from C3 up to G4, every note later than the one below it.
    let joined = onsets(&piano("##t"));
    assert_eq!(joined.len(), 6, "{joined:?}");
    assert!(joined.windows(2).all(|w| w[0].1 < w[1].1), "{joined:?}");
    // Separate: each staff rolls on its own from the downbeat.
    let apart = onsets(&piano("##f"));
    assert_eq!(apart[0].1, 0, "{apart:?}");
    assert_eq!(apart[3].1, 0, "{apart:?}");
    assert_eq!(apart[1].1, apart[4].1, "{apart:?}");
}

fn staff(instrument: &str, music: &str) -> String {
    format!("\\version \"2.24.0\"\n\\language \"english\"\n\\score {{\n\\new Staff \\with {{ midiInstrument = \"{instrument}\" }} {{ {music} }}\n\\layout {{ }}\n\\midi {{ }}\n}}\n")
}

fn events(source: &str) -> Vec<(u64, Ev)> {
    let r = render_source(source).unwrap();
    let mut all: Vec<(u64, Ev)> = read(&r.midi).1.into_iter().flatten().collect();
    all.sort_by_key(|e| e.0);
    all
}

#[test]
fn a_trombone_glissando_bends_and_a_piano_glissando_steps() {
    let evs = events(&staff("trombone", "c'2\\glissando g'2"));
    let bends: Vec<(u64, i16)> = evs
        .iter()
        .filter_map(|(t, e)| match e {
            Ev::Bend(_, v) => Some((*t, *v)),
            _ => None,
        })
        .collect();
    // From the centre up to seven semitones (an octave range) by the note's end, then back.
    assert_eq!(bends.first(), Some(&(0, 0)));
    assert!(bends.iter().any(|b| b == &(1920, 4779)), "{bends:?}");
    assert_eq!(bends.last(), Some(&(1920, 0)));
    let keys: Vec<u8> = notes(
        &read(
            &render_source(&staff("trombone", "c'2\\glissando g'2"))
                .unwrap()
                .midi,
        )
        .1,
    )
    .iter()
    .map(|n| n.2)
    .collect();
    assert_eq!(keys, vec![60, 67]);
    // The piano holds two thirds of the note, then steps chromatically to the target.
    let got = played("c'2\\glissando g'2");
    let keys: Vec<u8> = got.iter().map(|n| n.0).collect();
    assert_eq!(keys, vec![60, 61, 62, 63, 64, 65, 66, 67]);
    assert_eq!(got[0], (60, 0, 1280));
    assert_eq!(got[6].2, 1920);
}

#[test]
fn a_marcato_plays_two_thirds_and_slurred_notes_end_at_the_next() {
    assert_eq!(
        played("c'4-^ d'4( e'4)"),
        vec![(60, 0, 640), (62, 960, 1920), (64, 1920, 2880)]
    );
}

#[test]
fn notes_under_a_trill_line_are_trilled_until_the_stop() {
    let got = played("c'4\\startTrillSpan d'4 e'4\\stopTrillSpan f'4");
    // D4 trills with E4; E4 (the stop) and F4 sound once.
    let d4 = got.iter().filter(|n| n.0 == 62).count();
    assert!(d4 > 2, "{got:?}");
    assert_eq!(got.iter().filter(|n| n.0 == 65).count(), 1, "{got:?}");
    assert!(got.contains(&(64, 1920, 2880)), "{got:?}");
}

#[test]
fn a_delayed_turn_plays_at_its_moment() {
    let got = played("\\after 2. \\turn c''1");
    // C5 alone until the third beat, then the turn D5 C5 B4 and C5 again.
    assert_eq!(got[0], (72, 0, 2880));
    let keys: Vec<u8> = got.iter().map(|n| n.0).collect();
    assert_eq!(keys, vec![72, 74, 72, 71, 72]);
}

#[test]
fn sostenuto_and_una_corda_are_controllers_66_and_67() {
    let evs = events(&src(
        "c4\\sostenutoOn e4 g4 c'4\\sostenutoOff | a'2\\unaCorda b'2\\treCorde",
    ));
    let cc = |n: u8| -> Vec<(u64, u8)> {
        evs.iter()
            .filter_map(|(t, e)| match e {
                Ev::Cc(_, c, v) if *c == n => Some((*t, *v)),
                _ => None,
            })
            .collect()
    };
    assert_eq!(cc(66), vec![(0, 127), (2880, 0)]);
    assert_eq!(cc(67), vec![(3840, 127), (5760, 0)]);
}

#[test]
fn every_channel_starts_from_a_known_state() {
    let evs = events(&src("c'1"));
    let head: Vec<(u8, u8)> = evs
        .iter()
        .take_while(|e| e.0 == 0)
        .filter_map(|(_, e)| match e {
            Ev::Cc(0, c, v) => Some((*c, *v)),
            _ => None,
        })
        .collect();
    // Reset first; the bend range is selected, set and deselected in that order.
    let want = [
        (121, 0),
        (7, 100),
        (10, 64),
        (91, 0),
        (93, 0),
        (101, 0),
        (100, 0),
        (6, 12),
        (38, 0),
        (101, 127),
        (100, 127),
    ];
    assert_eq!(head, want);
    // The drum channel gets no bend range.
    let drums = events(
        "\\version \"2.24.0\"\n\\language \"english\"\n\\score { \\new DrumStaff \\drummode { bd1 } \\midi { } }\n",
    );
    let head: Vec<(u8, u8)> = drums
        .iter()
        .take_while(|e| e.0 == 0)
        .filter_map(|(_, e)| match e {
            Ev::Cc(9, c, v) => Some((*c, *v)),
            _ => None,
        })
        .collect();
    assert_eq!(head, want[..5]);
}

#[test]
fn pizz_notes_sound_on_a_pizzicato_channel_in_their_own_voice() {
    // Bar 1: the lower voice plays pizz. while the upper keeps bowing; bar 2 arco again.
    let music = "<< { a'2 bf'2 } \\\\ { f'2 d'4^\"pizz.\" d'4 } >> | << { g'1 } \\\\ { c'2^\"arco\" c'2 } >>";
    let r = render_source(&staff("viola", music)).unwrap();
    let tracks = read(&r.midi).1;
    assert!(tracks[1].contains(&(0, Ev::Program(0, 41))));
    assert!(tracks[1].contains(&(0, Ev::Program(1, 45))));
    let got: Vec<(u8, u8, u64)> = notes(&tracks).iter().map(|n| (n.1, n.2, n.3)).collect();
    assert_eq!(
        got,
        vec![
            (0, 65, 0),
            (0, 69, 0),
            (1, 62, 1920),
            (0, 70, 1920),
            (1, 62, 2880),
            (0, 60, 3840),
            (0, 67, 3840),
            (0, 60, 5760),
        ]
    );
    // Not on a piano, and not in the reference reading.
    let piano = render_source(&src("c'4^\"pizz.\" d'4")).unwrap();
    assert!(notes(&read(&piano.midi).1).iter().all(|n| n.1 == 0));
    let plain = render_source_with(&staff("viola", music), &Options::reference()).unwrap();
    assert!(notes(&read(&plain.midi).1).iter().all(|n| n.1 == 0));
}

#[test]
fn an_open_trill_covers_the_last_note_but_an_explicit_stop_leaves_it_plain() {
    let open = r"c'4\startTrillSpan d'4 e'4 f'4";
    let closed = r"c'4\startTrillSpan d'4 e'4 f'4\stopTrillSpan";
    let a = played(open);
    let b = played(closed);
    let earlier =
        |v: &[(u8, u64, u64)]| v.iter().copied().filter(|n| n.1 < 2880).collect::<Vec<_>>();
    assert_eq!(earlier(&a), earlier(&b));
    assert!(a.iter().any(|n| n.1 >= 2880 && n.0 == 67), "{a:?}");
    assert!(b.contains(&(65, 2880, 3840)), "{b:?}");
    assert_eq!(reference(open), reference(closed));
    assert_eq!(reference(open).len(), 4);
}

#[test]
fn a_trill_restart_remains_open_across_the_bar_line() {
    let restart = r"c'2\startTrillSpan d'2\stopTrillSpan\startTrillSpan | e'1";
    let reversed = r"c'2\startTrillSpan d'2\startTrillSpan\stopTrillSpan | e'1";
    let a = played(restart);
    assert_eq!(a, played(reversed));
    assert!(a.iter().any(|n| n.1 >= 3840 && n.0 == 65), "{a:?}");
}
