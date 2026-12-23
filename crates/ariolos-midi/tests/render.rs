//! Rendering LilyPond sources to playback MIDI: timing, channels, pedal order, repeats, bar
//! map alignment with the MusicXML export, determinism.

mod common;

use ariolos_midi::{render_source, render_source_with, Options};

use common::{notes, read, Ev};

fn src(music: &str) -> String {
    format!("\\version \"2.24.0\"\n\\language \"english\"\n\\score {{\n{music}\n\\layout {{ }}\n\\midi {{ }}\n}}\n")
}

fn plain(music: &str) -> Vec<(u8, u64, u64)> {
    let r = render_source_with(&src(music), &Options::reference()).unwrap();
    notes(&read(&r.midi).1)
        .into_iter()
        .map(|n| (n.2, n.3, n.4))
        .collect()
}

#[test]
fn ties_dots_chords_and_tuplets() {
    let got = plain("\\new Staff { c'4. d'8 <c' e' g'>2 | \\tuplet 3/2 { c'8 d' e' } c'4~ c'2 }");
    assert_eq!(
        got,
        vec![
            (60, 0, 1440),
            (62, 1440, 1920),
            (60, 1920, 3840),
            (64, 1920, 3840),
            (67, 1920, 3840),
            (60, 3840, 4160),
            (62, 4160, 4480),
            (64, 4480, 4800),
            (60, 4800, 7680),
        ]
    );
}

#[test]
fn voices_and_unisons() {
    // Two voices meeting on a unison sound it once, as long as the longer one.
    let got = plain("\\new Staff << { e'4 c'2. } \\\\ { c'4 c'4 b2 } >>");
    assert_eq!(
        got,
        vec![
            (60, 0, 960),
            (64, 0, 960),
            (60, 960, 3840),
            (59, 1920, 3840)
        ]
    );
}

#[test]
fn parts_channels_programs_and_drums() {
    let music = "<< \\new Staff \\with { instrumentName = \"Flute\" midiInstrument = \"flute\" } { c''1 }\n\
                 \\new Staff \\with { midiInstrument = \"cello\" } { \\clef bass c1 }\n\
                 \\new DrumStaff \\drummode { bd4 sn bd sn } >>";
    let r = render_source(&src(music)).unwrap();
    let (ppq, tracks) = read(&r.midi);
    assert_eq!(ppq, 960);
    assert_eq!(tracks.len(), 4);
    assert!(tracks[1].contains(&(0, Ev::Program(0, 73))));
    assert!(tracks[1].contains(&(0, Ev::Meta(0x03, b"Flute".to_vec()))));
    assert!(tracks[2].contains(&(0, Ev::Program(1, 42))));
    let ns = notes(&tracks);
    let drums: Vec<_> = ns.iter().filter(|n| n.0 == 3).map(|n| (n.1, n.2)).collect();
    assert_eq!(drums, vec![(9, 36), (9, 38), (9, 36), (9, 38)]);
}

#[test]
fn drums_without_a_general_midi_key_are_silent() {
    // General MIDI has no tam-tam key; LilyPond plays nothing for it.
    let got = plain("\\new DrumStaff \\drummode { bd4 tt4 sn4 <tt cymc>4 }");
    assert_eq!(got, vec![(36, 0, 960), (38, 1920, 2880), (49, 2880, 3840)]);
}

#[test]
fn tempo_marks_and_midi_block() {
    let s = "\\version \"2.24.0\"\n\\language \"english\"\n\\score { \\new Staff { c'1 \\tempo 4. = 60 c'1 } \\layout { } \\midi { \\tempo 4 = 120 } }\n";
    let r = render_source(s).unwrap();
    let (_, tracks) = read(&r.midi);
    let tempos: Vec<(u64, Vec<u8>)> = tracks[0]
        .iter()
        .filter_map(|(t, e)| match e {
            Ev::Meta(0x51, b) => Some((*t, b.clone())),
            _ => None,
        })
        .collect();
    // 500000 and 666666 microseconds per quarter.
    assert_eq!(
        tempos,
        vec![(0, vec![0x07, 0xa1, 0x20]), (3840, vec![0x0a, 0x2c, 0x2a])]
    );
    let bars = r.bar_map["bars"].as_array().unwrap();
    assert_eq!(bars[1]["seconds"], 2.0);
    assert!((bars[1]["end_seconds"].as_f64().unwrap() - 4.666664).abs() < 1e-6);
}

#[test]
fn a_tempo_range_plays_its_mean_and_a_text_alone_keeps_the_tempo() {
    // `4 = 60-70` plays 65 (923076 microseconds per quarter), "Andante" alone keeps it,
    // `2 = 40-50` plays 45 half notes (666666).
    let s = "\\version \"2.24.0\"\n\\language \"english\"\n\\score { \\new Staff { \\tempo 4 = 60-70 c'1 \
             \\tempo \"Andante\" c'1 \\tempo \"Lento\" 2 = 40-50 c'1 } \\layout { } \\midi { } }\n";
    let r = render_source(s).unwrap();
    let (_, tracks) = read(&r.midi);
    let tempos: Vec<(u64, Vec<u8>)> = tracks[0]
        .iter()
        .filter_map(|(t, e)| match e {
            Ev::Meta(0x51, b) => Some((*t, b.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(
        tempos,
        vec![(0, vec![0x0e, 0x15, 0xc4]), (7680, vec![0x0a, 0x2c, 0x2a])]
    );
    let bars = r.bar_map["bars"].as_array().unwrap();
    let at = |i: usize| bars[i]["seconds"].as_f64().unwrap();
    assert!((at(1) - 4.0 * 60.0 / 65.0).abs() < 1e-3, "{}", at(1));
    assert!((at(2) - 8.0 * 60.0 / 65.0).abs() < 1e-3, "{}", at(2));
}

#[test]
fn key_and_time_signatures() {
    let r = render_source(&src(
        "\\new Staff { \\key d \\minor \\time 3/4 c'2. | \\time 6/8 c'2. }",
    ))
    .unwrap();
    let (_, tracks) = read(&r.midi);
    let sigs: Vec<_> = tracks[0]
        .iter()
        .filter_map(|(t, e)| match e {
            Ev::Meta(0x58, b) => Some((*t, b[0], b[1])),
            _ => None,
        })
        .collect();
    assert_eq!(sigs, vec![(0, 3, 2), (2880, 6, 3)]);
    assert!(tracks[1].contains(&(0, Ev::Meta(0x59, vec![0xff, 1]))));
}

#[test]
fn pedal_changes_follow_note_releases() {
    let music = "\\new PianoStaff << \\new Staff = \"up\" { c''2 d''2 | e''1 }\n\
                 \\new Staff = \"down\" << \\new Voice = \"leftHand\" { \\clef bass c2 g,2 | c1 }\n\
                 \\new Voice = \"pedalControl\" { s2\\sustainOn s2\\sustainOff\\sustainOn | s1\\sustainOff } >> >>";
    for opts in [Options::reference(), Options::default()] {
        let r = render_source_with(&src(music), &opts).unwrap();
        let (_, tracks) = read(&r.midi);
        // The pedal lives in the part's last staff track, after the note releases there.
        assert!(!tracks[1].iter().any(|(_, e)| matches!(e, Ev::Cc(_, 64, _))));
        let lower = &tracks[2];
        let at_half: Vec<&Ev> = lower
            .iter()
            .filter(|(t, _)| *t == 1920)
            .map(|(_, e)| e)
            .collect();
        assert_eq!(at_half.first(), Some(&&Ev::Off(0, 48)));
        assert_eq!(at_half.get(1), Some(&&Ev::Cc(0, 64, 0)));
        let press = lower
            .iter()
            .find(|(t, e)| *t >= 1920 && matches!(e, Ev::Cc(0, 64, 127)))
            .unwrap()
            .0;
        assert_eq!(press, if opts.expressive { 1960 } else { 1920 });
        assert!(lower.contains(&(3840, Ev::Cc(0, 64, 0))));
    }
}

#[test]
fn volta_repeats_unfold_and_map_to_measures() {
    let music = "\\new Staff { \\repeat volta 2 { c'1 } \\alternative { { d'1 } { e'1 } } f'1 }";
    let r = render_source_with(&src(music), &Options::reference()).unwrap();
    let keys: Vec<u8> = notes(&read(&r.midi).1).iter().map(|n| n.2).collect();
    assert_eq!(keys, vec![60, 62, 60, 64, 65]);
    let measures: Vec<u64> = r.bar_map["bars"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["measure"].as_u64().unwrap())
        .collect();
    assert_eq!(measures, vec![0, 1, 0, 2, 3]);
    assert_eq!(r.bar_map["unfolded"], true);
    assert_eq!(r.bar_map["measures"].as_array().unwrap().len(), 4);
}

#[test]
fn bar_map_matches_musicxml_measures() {
    let music = "\\new Staff { \\partial 4 g'4 | c''2 c'' | \\time 3/4 d''2. | \\time 2/4 e''2 }";
    let r = render_source(&src(music)).unwrap();
    let xml = ariolos_musicxml::export_source(&src(music)).unwrap();
    let count = xml.matches("<measure ").count();
    let ms = r.bar_map["measures"].as_array().unwrap();
    assert_eq!(ms.len(), count);
    let ends: Vec<f64> = ms.iter().map(|m| m["end"].as_f64().unwrap()).collect();
    assert_eq!(ends, vec![1.0, 5.0, 8.0, 10.0]);
    assert_eq!(ms[0]["n"], 0);
    assert_eq!(r.bar_map["bars"][0]["start"], 0.0);
}

#[test]
fn expressive_articulations_and_graces() {
    let music = "\\new Staff { c'4-. d'4-! e'4-- f'4( | g'4) \\acciaccatura b'8 c''2. }";
    let r = render_source(&src(music)).unwrap();
    let ns: Vec<(u8, u64, u64)> = notes(&read(&r.midi).1)
        .iter()
        .map(|n| (n.2, n.3, n.4))
        .collect();
    assert_eq!(ns[0], (60, 0, 480));
    assert_eq!(ns[1], (62, 960, 1200));
    assert_eq!(ns[2], (64, 1920, 2880));
    // Slurred into g': back to back, no overlap.
    assert_eq!(ns[3], (65, 2880, 3840));
    assert_eq!(ns[4], (67, 3840, 4800));
    // The acciaccatura plays on the beat and delays c''.
    assert_eq!(ns[5].0, 71);
    assert_eq!(ns[5].1, 4800);
    assert_eq!(ns[6].0, 72);
    assert_eq!(ns[6].1, ns[5].2);
    assert_eq!(ns[6].2, 7680);
}

#[test]
fn hairpins_change_velocity_smoothly() {
    let r = render_source(&src("\\new Staff { c'4\\p\\< d' e' f' | g'1\\f }")).unwrap();
    let v: Vec<u8> = notes(&read(&r.midi).1).iter().map(|n| n.5).collect();
    assert!(v.windows(2).all(|w| w[0] < w[1]), "{v:?}");
    assert_eq!(v[0], 49);
    assert_eq!(v[4], 95);
}

#[test]
fn output_is_deterministic() {
    let music = "\\new PianoStaff << \\new Staff { \\repeat volta 2 { c''4\\trill d''8 e'' f''2\\fermata } }\n\
                 \\new Staff { \\clef bass c4:16 e8 g c2 } >>";
    let a = render_source(&src(music)).unwrap();
    let b = render_source(&src(music)).unwrap();
    assert_eq!(a.midi, b.midi);
    assert_eq!(a.bar_map, b.bar_map);
}

#[test]
fn refusals_name_their_code() {
    let e = render_source(&src("\\new Staff { s1 }")).err().unwrap();
    assert!(e.to_string().starts_with("unsupported_score: "));
    let e = render_source("\\language \"klingon\"\n{ c'4 }")
        .err()
        .unwrap();
    assert_eq!(e.to_string(), "unsupported:language");
}
