//! `ariolos score mscz --ly`: LilyPond source on stdin, a MuseScore file on stdout, or one
//! stable refusal line.

mod support;

use support::run;

/// The score inside a written archive.
fn score_of(mscz: &[u8]) -> String {
    let members = ariolos_mscz::zip::read(mscz).expect("a readable archive");
    let names: Vec<&str> = members.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        names,
        ["score.mscx", "score_style.mss", "META-INF/container.xml"]
    );
    String::from_utf8(members[0].1.clone()).unwrap()
}

const SOURCE: &str = "\\version \"2.24.0\"\n\\language \"english\"\n\\header { title = \"Probe\" tagline = ##f }\n\
    \\score { \\new Staff { \\clef treble \\time 3/4 c'4( d'4 e'4) | g'2.~ | g'2. \\bar \"|.\" } \\layout {} }\n";

#[test]
fn converts_lilypond_source_to_a_musescore_file() {
    let (code, stdout, stderr) = run(&["score", "mscz", "--ly"], SOURCE.as_bytes());
    assert_eq!(code, 0, "{stderr}");
    let score = score_of(&stdout);
    assert!(score.contains("<museScore version=\"4.60\">"));
    assert!(score.contains("<style>title</style>"));
    assert!(score.contains("<Spanner type=\"Slur\">"));
    assert!(score.contains("<Spanner type=\"Tie\">"));
    assert!(score.contains("<subtype>end</subtype>"));
}

#[test]
fn a_midi_instrument_without_a_gm_name_and_a_drum_staff_of_rests_convert() {
    // An unknown `midiInstrument` plays as the piano, and a drum staff without a note is still
    // the drum set.
    let source = "\\version \"2.24.0\"\n\\language \"english\"\n\\score { <<\n\
        \\new Staff \\with { midiInstrument = \"theremin\" instrumentName = \"Violin\" } { c'1 | d'1 }\n\
        \\new DrumStaff \\drummode { R1 | r1 }\n>> \\layout { } \\midi { } }\n";
    let (code, mscz, stderr) = run(&["score", "mscz", "--ly"], source.as_bytes());
    assert_eq!(code, 0, "{stderr}");
    let score = score_of(&mscz);
    let piano = &score[score.find("<Instrument id=\"piano\">").expect("the piano")..];
    assert!(
        piano
            .trim_start_matches(|c| c != '\n')
            .trim_start()
            .starts_with("<longName>Violin</longName>"),
        "{score}"
    );
    assert!(score.contains("<Instrument id=\"drumset\">"), "{score}");
}

fn one_part(mark: &str, midi: &str) -> String {
    format!(
        "\\version \"2.24.0\"\n\\language \"english\"\n\\score {{ <<\n{mark}\n\
         \\new Staff \\with {{ instrumentName = \"Part\" midiInstrument = \"{midi}\" }} {{ c'1 }}\n\
         >> \\layout {{ }} }}\n"
    )
}

fn instrument(score: &str) -> &str {
    let open = "<Instrument id=\"";
    let start = score.find(open).expect("an instrument") + open.len();
    &score[start..start + score[start..].find('"').unwrap()]
}

#[test]
fn an_annotated_voice_type_converts_with_its_choir_sound() {
    // A `%@instrument` line names the voice; its `midiInstrument` stays the General MIDI
    // program (53, written 0-based).
    let source = one_part("%@instrument voice.alto", "choir aahs");
    let (code, mscz, stderr) = run(&["score", "mscz", "--ly"], source.as_bytes());
    assert_eq!(code, 0, "{stderr}");
    let score = score_of(&mscz);
    assert_eq!(instrument(&score), "alto");
    assert!(score.contains("<instrumentId>voice.alto</instrumentId>"));
    assert!(score.contains("<program value=\"52\"/>"));
}

#[test]
fn an_annotated_sound_without_a_template_converts_what_converts_without_it() {
    // The id of a `%@instrument` line is free. One the writer has no template for leaves the
    // part the instrument of its `midiInstrument`, whether or not that name converts.
    for midi in [
        "acoustic grand",
        "clav",
        "violin",
        "choir aahs",
        "flute",
        "gunshot",
        "bass drum",
        "crash cymbals",
        "theremin",
        "Violin",
    ] {
        let plain = run(
            &["score", "mscz", "--ly"],
            one_part("% a part", midi).as_bytes(),
        );
        let annotated = run(
            &["score", "mscz", "--ly"],
            one_part("%@instrument other.unknown-sound", midi).as_bytes(),
        );
        assert_eq!(annotated.0, plain.0, "{midi}: {}", annotated.2);
        assert_eq!(annotated.2, plain.2, "{midi}");
        if plain.0 != 0 {
            assert_eq!(plain.2, "unsupported_mscz:instrument_unmapped\n", "{midi}");
            continue;
        }
        let (plain, annotated) = (score_of(&plain.1), score_of(&annotated.1));
        assert_eq!(instrument(&annotated), instrument(&plain), "{midi}");
        assert!(
            annotated.contains("<instrumentId>other.unknown-sound</instrumentId>"),
            "{midi}"
        );
    }
    // A changed instrument's sound without a template still refuses, whatever its name: the
    // exporter labels it by its `instrumentName`.
    let change = "\\version \"2.24.0\"\n\\language \"english\"\n\\score { \\new Staff \\with { \
        instrumentName = \"Violin\" midiInstrument = \"violin\" } { c'1 \
        \\set Staff.instrumentName = \"Flute\" \\set Staff.midiInstrument = \"music box\" d'1 } \
        \\layout { } }\n";
    let (code, stdout, stderr) = run(&["score", "mscz", "--ly"], change.as_bytes());
    assert_eq!(
        (code, stdout.is_empty(), stderr.as_str()),
        (2, true, "unsupported_mscz:instrument_unmapped\n")
    );
}

#[test]
fn failures_write_no_stdout_and_never_echo_input() {
    let (code, stdout, stderr) = run(&["score", "mscz", "--ly"], b"\xff\xfe");
    assert_eq!(
        (code, stdout.len(), stderr.as_str()),
        (2, 0, "invalid_source\n")
    );
    let refused = b"\\language \"italiano\"\nrh.1 = { do'4 secret-token }\n";
    let (code, stdout, stderr) = run(&["score", "mscz", "--ly"], refused);
    assert_eq!(
        (code, stdout.len(), stderr.as_str()),
        (2, 0, "unsupported:language\n")
    );
    let big = vec![b'%'; ariolos_score::parser::MAX_SOURCE_BYTES + 1];
    let (code, stdout, stderr) = run(&["score", "mscz", "--ly"], &big);
    assert_eq!(
        (code, stdout.len(), stderr.as_str()),
        (2, 0, "unsupported:too_large\n")
    );
    // `--ly` is the only form.
    for args in [
        &["score", "mscz"][..],
        &["score", "mscz", "--musicxml"],
        &["score", "mscz", "--ly", "--ly"],
    ] {
        let (code, stdout, stderr) = run(args, SOURCE.as_bytes());
        assert_eq!((code, stdout.len()), (2, 0), "{args:?}");
        assert!(stderr.starts_with(support::USAGE), "{args:?}: {stderr}");
    }
}

/// A note of a MIDI file: channel, key, start tick, length in ticks, velocity.
type MidiNote = (u8, u8, u64, u64, u8);

/// Every note of a Standard MIDI File without running status, and its ticks per quarter.
fn midi_notes(data: &[u8]) -> (u32, Vec<MidiNote>) {
    fn vlq(d: &[u8], pos: &mut usize) -> u64 {
        let mut v = 0u64;
        loop {
            let b = d[*pos];
            *pos += 1;
            v = (v << 7) | u64::from(b & 0x7f);
            if b & 0x80 == 0 {
                return v;
            }
        }
    }
    assert_eq!(&data[..4], b"MThd");
    let tracks = u16::from_be_bytes([data[10], data[11]]);
    let ppq = u32::from(u16::from_be_bytes([data[12], data[13]]));
    let (mut pos, mut notes) = (14, Vec::new());
    for _ in 0..tracks {
        assert_eq!(&data[pos..pos + 4], b"MTrk");
        let end = pos + 8 + u32::from_be_bytes(data[pos + 4..pos + 8].try_into().unwrap()) as usize;
        pos += 8;
        let (mut tick, mut on) = (0u64, std::collections::HashMap::new());
        while pos < end {
            tick += vlq(data, &mut pos);
            let status = data[pos];
            pos += 1;
            match status & 0xf0 {
                0xf0 => {
                    pos += 1;
                    let n = vlq(data, &mut pos) as usize;
                    pos += n;
                }
                0x80 | 0x90 => {
                    let (key, vel) = (data[pos], data[pos + 1]);
                    pos += 2;
                    let ch = status & 0x0f;
                    if status & 0xf0 == 0x90 && vel > 0 {
                        on.insert((ch, key), (tick, vel));
                    } else if let Some((t0, v)) = on.remove(&(ch, key)) {
                        notes.push((ch, key, t0, tick - t0, v));
                    }
                }
                0xc0 | 0xd0 => pos += 1,
                _ => pos += 2,
            }
        }
    }
    notes.sort_by_key(|n| (n.2, n.0, n.1));
    (ppq, notes)
}

/// (velocity, gate time) of an articulation row (`None`: the unnamed one) of an instrument.
fn table_row(score: &str, instrument: &str, name: Option<&str>) -> (u32, u32) {
    let start = score
        .find(&format!("<Instrument id=\"{instrument}\">"))
        .unwrap_or_else(|| panic!("no {instrument}"));
    let block = &score[start..start + score[start..].find("</Instrument>").unwrap()];
    let open = match name {
        Some(n) => format!("<Articulation name=\"{n}\">"),
        None => "<Articulation>".to_string(),
    };
    let row = &block[block.find(&open).unwrap_or_else(|| panic!("no row {open}"))..];
    let row = &row[..row.find("</Articulation>").unwrap()];
    let value = |tag: &str| -> u32 {
        let from = row.find(&format!("<{tag}>")).unwrap() + tag.len() + 2;
        row[from..from + row[from..].find('<').unwrap()]
            .parse()
            .unwrap()
    };
    (value("velocity"), value("gateTime"))
}

/// The written file plays in MuseScore as `score midi` plays the source: its articulation table
/// holds the MIDI export's note lengths and, at mf, its velocity offsets.
#[test]
fn the_articulation_table_matches_the_midi_export() {
    let source = "\\version \"2.24.0\"\n\\language \"english\"\n\\score { <<\n\
        \\new Staff \\with { midiInstrument = \"flute\" } { \\tempo 4 = 60 c''4\\mf d''-! e''-_ f''-. | g''4-^ a''-> b'' r | }\n\
        \\new Staff \\with { midiInstrument = \"cello\" } { \\clef bass c4\\mf d-! e-_ f-. | g4-^ a-> b r | }\n\
        >> \\layout { } \\midi { } }\n";
    let (code, midi, stderr) = run(&["score", "midi", "--ly"], source.as_bytes());
    assert_eq!(code, 0, "{stderr}");
    let (code, mscz, stderr) = run(&["score", "mscz", "--ly"], source.as_bytes());
    assert_eq!(code, 0, "{stderr}");
    let score = score_of(&mscz);
    let (ppq, notes) = midi_notes(&midi);
    for (instrument, low) in [("flute", 72u8), ("violoncello", 48)] {
        // The seven notes of the staff, a quarter each: plain, staccatissimo, portato,
        // staccato, marcato, accent, plain.
        let ns: Vec<_> = notes
            .iter()
            .filter(|n| (low..low + 24).contains(&n.1))
            .collect();
        assert_eq!(ns.len(), 7, "{instrument}: {ns:?}");
        let gate = |i: usize| (ns[i].3 as f64 * 100.0 / f64::from(ppq)).round() as u32;
        let velocity = |i: usize| (f64::from(ns[i].4) * 100.0 / f64::from(ns[0].4)).round() as u32;
        assert_eq!(
            table_row(&score, instrument, None).1,
            gate(0),
            "{instrument}"
        );
        for (i, name) in [
            (1, "staccatissimo"),
            (2, "portato"),
            (3, "staccato"),
            (4, "marcato"),
        ] {
            assert_eq!(
                table_row(&score, instrument, Some(name)).1,
                gate(i),
                "{instrument} {name}"
            );
        }
        assert_eq!(
            table_row(&score, instrument, Some("marcato")).0,
            velocity(4)
        );
        assert_eq!(table_row(&score, instrument, Some("accent")).0, velocity(5));
    }
}

#[test]
fn muse_sounds_are_added_or_listed() {
    let source = one_part("", "violin");
    let (code, plain, stderr) = run(&["score", "mscz", "--ly"], source.as_bytes());
    assert_eq!(code, 0, "{stderr}");
    let (code, with, stderr) = run(
        &["score", "mscz", "--ly", "--muse-sounds"],
        source.as_bytes(),
    );
    assert_eq!(code, 0, "{stderr}");
    let plain = ariolos_mscz::zip::read(&plain).unwrap();
    let with = ariolos_mscz::zip::read(&with).unwrap();
    assert_eq!(with[..3], plain[..]);
    assert_eq!(with[3].0, "audiosettings.json");
    let (code, list, stderr) = run(
        &["score", "mscz", "--ly", "--muse-sounds", "--list"],
        source.as_bytes(),
    );
    assert_eq!(code, 0, "{stderr}");
    let list: serde_json::Value = serde_json::from_slice(&list).unwrap();
    assert_eq!(
        list,
        serde_json::json!([{"instrument": "violin", "pack": "Muse Strings", "part": "Part", "sound": "Violin 1 Solo"}])
    );
    let (code, _, _) = run(&["score", "mscz", "--ly", "--list"], source.as_bytes());
    assert_eq!(code, 2);
}
