//! The MIDI reader through the public entry point `analyze(.., Stage::Read)`: the round trip
//! through `ariolos-midi`, the wrappers, damaged files, the input limits, and agreement with
//! the independent reader of `check.rs` on LilyPond's MIDI.
//!
//! The rule-by-rule tests of the tolerant reader live next to the code (`midi/smf.rs`,
//! `midi/events.rs`, `midi/container.rs`).

mod common;

use std::time::{Duration, Instant};

use ariolos_import::check::read_midi_tracks;
use ariolos_import::midi::sniff_midi;
use ariolos_import::{
    analyze, Analysis, FailureCode, ImportFailure, MidiOptions, Stage, MIDI_MAX_EVENTS,
    MIDI_MAX_NOTE_ONS, MIDI_MAX_OPEN_NOTES, MIDI_MAX_TEMPO_EVENTS, MIDI_MAX_TICK,
    MIDI_MAX_TIME_EVENTS, MIDI_MAX_TRACKS,
};
use common::smf::*;
use common::sources;

fn read(data: &[u8]) -> Result<Analysis, ImportFailure> {
    analyze(data, &MidiOptions::default(), Stage::Read)
}

fn ok(data: &[u8]) -> Analysis {
    read(data).unwrap_or_else(|e| panic!("{e}"))
}

/// `(key, on, off)` of every note, sorted.
fn key_on_off(a: &Analysis) -> Vec<(u8, u64, u64)> {
    let mut v: Vec<_> = a
        .source
        .notes
        .iter()
        .map(|n| (n.key, n.on, n.off))
        .collect();
    v.sort_unstable();
    v
}

/// The notes as `check.rs` reads them: `(key, on, off)`, sorted, over all tracks.
fn check_notes(midi: &[u8]) -> (i64, Vec<(u8, u64, u64)>) {
    let (ppq, tracks) = read_midi_tracks(midi).expect("check.rs reads the file");
    let mut v: Vec<_> = tracks
        .iter()
        .flat_map(|(_, notes)| {
            notes
                .iter()
                .map(|&(on, key, dur)| (key as u8, on as u64, (on + dur) as u64))
        })
        .collect();
    v.sort_unstable();
    (ppq, v)
}

// ---- round trip through ariolos-midi ---------------------------------------------------------

fn lily(music: &str) -> String {
    format!(
        "\\version \"2.24.0\"\n\\language \"english\"\n\\score {{\n{music}\n\\layout {{ }}\n\\midi {{ }}\n}}\n"
    )
}

fn rendered(music: &str, opts: &ariolos_midi::Options) -> Vec<u8> {
    ariolos_midi::render_source_with(&lily(music), opts)
        .unwrap_or_else(|e| panic!("{music}: {e:?}"))
        .midi
}

#[test]
fn rendered_notes_are_read_back_exactly() {
    // the expected ticks are the rendering's own (960 per quarter), written by hand
    let midi = rendered(
        "\\new Staff { c'4. d'8 <c' e' g'>2 | \\tuplet 3/2 { c'8 d' e' } c'4~ c'2 }",
        &ariolos_midi::Options::reference(),
    );
    let a = ok(&midi);
    assert_eq!(a.source.conductor.ppq, 960);
    assert_eq!(
        key_on_off(&a),
        [
            (60, 0, 1440),
            (60, 1920, 3840),
            (60, 3840, 4160),
            (60, 4800, 7680),
            (62, 1440, 1920),
            (62, 4160, 4480),
            (64, 1920, 3840),
            (64, 4480, 4800),
            (67, 1920, 3840),
        ]
    );
    // the same file, notes numbered in file order, nothing left pending but the fates
    assert!(a
        .source
        .notes
        .iter()
        .enumerate()
        .all(|(i, n)| n.id as usize == i));
    assert_eq!(a.note_map.len(), a.source.notes.len());
    assert_eq!(a.stage, Stage::Read);
}

#[test]
fn rendered_parts_keep_their_channels_programs_and_tempo() {
    let midi = rendered(
        "<< \\new Staff \\with { midiInstrument = \"flute\" } { \\tempo 4 = 90 \\time 3/4 \\key d \\major c''2. }\n\
         \\new Staff \\with { midiInstrument = \"cello\" } { \\clef bass c2. }\n\
         \\new DrumStaff \\drummode { bd4 sn bd } >>",
        &ariolos_midi::Options::reference(),
    );
    let a = ok(&midi);
    let channels: std::collections::BTreeSet<u8> = a.source.notes.iter().map(|n| n.ch).collect();
    assert_eq!(channels.len(), 3, "{channels:?}");
    assert!(channels.contains(&9), "drums on channel 10");
    let drum_keys: Vec<u8> = a
        .source
        .notes
        .iter()
        .filter(|n| n.ch == 9)
        .map(|n| n.key)
        .collect();
    assert_eq!(drum_keys, [36, 38, 36]);
    let programs: Vec<u8> = a
        .source
        .conductor
        .programs
        .iter()
        .map(|p| p.program)
        .collect();
    assert!(
        programs.contains(&73) && programs.contains(&42),
        "{programs:?}"
    );
    let c = &a.source.conductor;
    // 60,000,000 / 90 is 666,666.67; the rendering truncates it
    assert_eq!(c.tempo.first().map(|t| t.us_per_quarter), Some(666_666));
    assert!(c.time.iter().any(|t| (t.time.num, t.time.den) == (3, 4)));
    assert!(c.keys.iter().any(|k| k.fifths == 2 && !k.minor));
}

#[test]
fn the_reader_agrees_with_check_rs_on_rendered_midi() {
    for (music, opts) in [
        (
            "\\new Staff { c'4 d' e' f' | g'1 }",
            ariolos_midi::Options::reference(),
        ),
        (
            "\\new PianoStaff << \\new Staff { \\grace d'8 c'4 \\trill d'4 e'2 | f'1 } \\new Staff { \\clef bass c2 g,2 | c1 } >>",
            ariolos_midi::Options::default(),
        ),
        (
            "\\new Staff { \\tempo 4 = 100 c'4\\< d'4 e'4 f'4\\! | \\acciaccatura e'8 f'1 }",
            ariolos_midi::Options::default(),
        ),
        (
            "<< \\new Staff { c'1 } \\new DrumStaff \\drummode { hh8 hh hh hh sn4 bd4 } >>",
            ariolos_midi::Options::default(),
        ),
    ] {
        let midi = rendered(music, &opts);
        let (ppq, expected) = check_notes(&midi);
        let a = ok(&midi);
        assert_eq!(i64::from(a.source.conductor.ppq), ppq, "{music}");
        assert_eq!(key_on_off(&a), expected, "{music}");
    }
}

// ---- wrappers and sniff ----------------------------------------------------------------------

fn small_file() -> Vec<u8> {
    Smf::format1(480)
        .track(
            Track::new()
                .name(0, "T")
                .tempo(0, 500_000)
                .time_sig(0, 4, 4),
        )
        .track(Track::new().program(0, 0, 40).note(0, 480, 0, 60, 80))
        .bytes()
}

#[test]
fn rmid_and_macbinary_give_the_same_source_as_the_plain_file() {
    let plain = small_file();
    let expected = ok(&plain);
    assert_eq!(expected.source.notes.len(), 1);
    for (name, wrapped) in [("rmid", rmid(&plain)), ("macbinary", macbinary(&plain))] {
        assert!(sniff_midi(&wrapped), "{name}");
        assert_eq!(ok(&wrapped), expected, "{name}");
    }
}

#[test]
fn midi_2_clip_files_are_refused_with_their_reason() {
    let err = read(&smf2clip()).unwrap_err();
    assert_eq!(err.code, FailureCode::BadFile);
    assert!(err.detail.contains("MIDI 2.0"), "{}", err.detail);
    assert!(sniff_midi(&smf2clip()));
}

#[test]
fn the_sniff_knows_midi_and_nothing_else() {
    assert!(sniff_midi(&small_file()));
    for data in [
        &b""[..],
        b"<?xml version=\"1.0\"?><score-partwise/>",
        b"PK\x03\x04....",
        b"RIFF\x24\x00\x00\x00WAVEfmt ",
        b"just text",
    ] {
        assert!(!sniff_midi(data));
        assert!(read(data).is_err());
    }
}

#[test]
fn the_same_bytes_give_the_same_analysis() {
    let bytes = rich_file();
    assert_eq!(ok(&bytes), ok(&bytes));
}

// ---- mutation test ---------------------------------------------------------------------------

/// A file with every kind of data the reader knows, a few hundred bytes.
fn rich_file() -> Vec<u8> {
    let gs_rhythm = {
        let mut body = vec![0x41, 0x10, 0x42, 0x12, 0x40, 0x12, 0x15, 0x01];
        body.push(roland_checksum(&body[4..]));
        body.push(0xF7);
        body
    };
    let mut piano = Track::new()
        .running_status(true)
        .zero_velocity_offs(true)
        .name(0, "Piano")
        .port(0, 1)
        .program(0, 0, 0)
        .bank(0, 0, 0, 1)
        .sysex(0, &GM_RESET)
        .sysex(0, &gs_rhythm)
        .cc(0, 0, 7, 100)
        .lyric(0, "la")
        .bend(10, 0, 9000)
        .cc(20, 0, 64, 127)
        .cc(200, 0, 64, 0)
        .channel_pressure(30, 0, 40)
        .poly_pressure(31, 0, 60, 40);
    for i in 0..12u64 {
        piano = piano.note(i * 120, 100, 0, 60 + (i as u8 % 7), 70 + i as u8);
    }
    let drums = Track::new()
        .name(0, "Drums")
        .channel_prefix(0, 9)
        .text_bytes(0, 0x01, b"caf\xe9")
        .bank(0, 9, 120, 0)
        .note(0, 60, 9, 36, 90)
        .note(240, 60, 9, 38, 90)
        .note(480, 0, 9, 42, 90);
    Smf::format1(480)
        .track(
            Track::new()
                .name(0, "Conductor")
                .tempo(0, 500_000)
                .time_sig(0, 4, 4)
                .key_sig(0, -2, true)
                .marker(480, "A")
                .tempo(960, 600_000)
                .time_sig(960, 3, 4)
                .copyright(0, "(c)"),
        )
        .track(piano)
        .track(drums)
        .bytes()
}

/// Reads `data`; fails the test on `internal` or on a run of two seconds or more.
fn read_checked(data: &[u8], what: &str) -> bool {
    let start = Instant::now();
    let result = read(data);
    let took = start.elapsed();
    assert!(took < Duration::from_secs(2), "{what}: took {took:?}");
    match result {
        Ok(_) => true,
        Err(e) => {
            assert_ne!(e.code, FailureCode::Internal, "{what}: {e}");
            false
        }
    }
}

#[test]
fn truncated_and_flipped_files_never_crash_and_stay_fast() {
    let mut cases = 0usize;
    let mut accepted = 0usize;
    for (name, base) in [
        ("plain", rich_file()),
        ("rmid", rmid(&rich_file())),
        ("macbinary", macbinary(&rich_file())),
    ] {
        assert!(read_checked(&base, name), "{name}: the intact file reads");
        // truncated at every byte
        for len in 0..base.len() {
            accepted += usize::from(read_checked(&base[..len], &format!("{name} cut at {len}")));
            cases += 1;
        }
        // every bit flipped, and every byte set to a few edge values
        let mut data = base.clone();
        for at in 0..data.len() {
            let original = data[at];
            for bit in 0..8 {
                data[at] = original ^ (1 << bit);
                accepted += usize::from(read_checked(&data, &format!("{name} flip {at}.{bit}")));
                cases += 1;
            }
            for value in [0x00, 0x7F, 0x80, 0xFF] {
                data[at] = value;
                accepted += usize::from(read_checked(&data, &format!("{name} set {at}={value}")));
                cases += 1;
            }
            data[at] = original;
        }
    }
    assert!(cases > 10_000, "{cases} cases");
    assert!(accepted > cases / 4, "{accepted} of {cases} read");
}

#[test]
fn random_damage_never_crashes_and_stays_fast() {
    // a fixed pseudo-random sequence (an LCG), so a failure repeats
    let mut state = 0x2545_F491_4F6C_DD1Du64;
    let mut next = move || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (state >> 33) as usize
    };
    let base = rich_file();
    for case in 0..3000 {
        let mut data = base.clone();
        for _ in 0..1 + next() % 6 {
            let at = next() % data.len();
            data[at] = next() as u8;
        }
        match next() % 4 {
            0 => data.truncate(next() % data.len()),
            1 => {
                let at = next() % data.len();
                data.insert(at, next() as u8);
            }
            2 => {
                let at = next() % data.len();
                data.remove(at);
            }
            _ => {}
        }
        read_checked(&data, &format!("random case {case}"));
    }
}

// ---- input limits, at and one past -----------------------------------------------------------

/// A one-track file of `n` copies of `event` (delta time 0 included) and an end of track.
fn repeated(event: &[u8], n: usize) -> Vec<u8> {
    let mut body = Vec::with_capacity(event.len() * n + 4);
    for _ in 0..n {
        body.extend_from_slice(event);
    }
    body.extend_from_slice(&[0, 0xFF, 0x2F, 0]);
    let mut out = chunk(b"MThd", &[0, 1, 0, 1, 0x01, 0xE0]);
    out.extend(chunk(b"MTrk", &body));
    out
}

fn code(data: &[u8]) -> Option<FailureCode> {
    read(data).err().map(|e| e.code)
}

#[test]
fn the_input_limit_is_64_mib_inclusive() {
    let mut data = small_file();
    data.resize(64 * 1024 * 1024, 0);
    assert_eq!(ok(&data).source.notes.len(), 1);
    data.push(0);
    assert_eq!(code(&data), Some(FailureCode::TooLarge));
}

#[test]
fn the_event_limit_is_4_000_000() {
    let cc = [0x00, 0xB0, 0x07, 0x64];
    // 3,999,999 controllers and the end of track are 4,000,000 events
    assert_eq!(code(&repeated(&cc, MIDI_MAX_EVENTS - 1)), None);
    assert_eq!(
        code(&repeated(&cc, MIDI_MAX_EVENTS)),
        Some(FailureCode::TooLarge)
    );
}

#[test]
fn the_note_on_limit_is_400_000() {
    let on = [0x00, 0x90, 0x3C, 0x40];
    let a = ok(&repeated(&on, MIDI_MAX_NOTE_ONS));
    assert_eq!(a.source.notes.len(), MIDI_MAX_NOTE_ONS);
    assert_eq!(
        code(&repeated(&on, MIDI_MAX_NOTE_ONS + 1)),
        Some(FailureCode::TooLarge)
    );
}

#[test]
fn the_tempo_and_time_signature_limits_are_200_000_each() {
    let tempo = [0x00, 0xFF, 0x51, 0x03, 0x07, 0xA1, 0x20];
    let a = ok(&repeated(&tempo, MIDI_MAX_TEMPO_EVENTS));
    // all at tick 0: one is kept
    assert_eq!(a.source.conductor.tempo.len(), 1);
    assert_eq!(
        code(&repeated(&tempo, MIDI_MAX_TEMPO_EVENTS + 1)),
        Some(FailureCode::TooLarge)
    );
    let time = [0x00, 0xFF, 0x58, 0x04, 0x04, 0x02, 0x18, 0x08];
    assert_eq!(code(&repeated(&time, MIDI_MAX_TIME_EVENTS)), None);
    assert_eq!(
        code(&repeated(&time, MIDI_MAX_TIME_EVENTS + 1)),
        Some(FailureCode::TooLarge)
    );
}

#[test]
fn the_track_limit_is_65_535_and_the_rest_is_reported() {
    let mut data = chunk(b"MThd", &[0, 1, 0xFF, 0xFF, 0x01, 0xE0]);
    for _ in 0..MIDI_MAX_TRACKS {
        data.extend(chunk(b"MTrk", &[]));
    }
    let further = |a: &Analysis| {
        a.source
            .conductor
            .ignored
            .iter()
            .find(|(k, _)| k.token() == "further_tracks")
            .map_or(0, |(_, n)| *n)
    };
    assert_eq!(further(&ok(&data)), 0);
    data.extend(chunk(b"MTrk", &[0, 0x90, 0x3C, 0x40]));
    let a = ok(&data);
    assert_eq!(further(&a), 1);
    assert!(
        a.source.notes.is_empty(),
        "the track beyond the limit is not read"
    );
}

#[test]
fn the_tick_limit_is_2_pow_48() {
    let delta = vlq(0x0FFF_FFFF);
    let mut body = Vec::new();
    for _ in 0..(1usize << 20) {
        body.extend_from_slice(&delta);
        body.push(0xF8);
    }
    let wrap = |extra: u32| {
        let mut b = body.clone();
        b.extend(vlq(extra));
        b.push(0xF8);
        let mut out = chunk(b"MThd", &[0, 1, 0, 1, 0x01, 0xE0]);
        out.extend(chunk(b"MTrk", &b));
        out
    };
    // 2^20 deltas of 2^28-1 and one of 2^20 are exactly 2^48
    assert_eq!(code(&wrap(1 << 20)), None);
    assert_eq!(MIDI_MAX_TICK, 1 << 48);
    assert_eq!(code(&wrap((1 << 20) + 1)), Some(FailureCode::TooLarge));
}

#[test]
fn the_open_note_limit_is_128_per_key() {
    let ons = |n: usize| {
        let mut t = Track::new();
        for i in 0..n as u64 {
            t = t.note_on(i, 0, 60, 80);
        }
        Smf::format0(480).track(t.end_at(1000)).bytes()
    };
    let damaged = |a: &Analysis| {
        a.source
            .conductor
            .ignored
            .iter()
            .find(|(k, _)| k.token() == "damaged_data")
            .map_or(0, |(_, n)| *n)
    };
    let at = ok(&ons(MIDI_MAX_OPEN_NOTES));
    assert_eq!((at.source.notes.len(), damaged(&at)), (128, 0));
    let past = ok(&ons(MIDI_MAX_OPEN_NOTES + 1));
    assert_eq!((past.source.notes.len(), damaged(&past)), (129, 1));
    assert_eq!(past.source.notes[0].off, 128, "closed at the new onset");
}

#[test]
fn a_text_event_keeps_its_first_4_kib() {
    let long = vec![b'x'; 4096 + 1];
    let exact = vec![b'y'; 4096];
    let bytes = Smf::format1(480)
        .track(
            Track::new()
                .text_bytes(0, 0x01, &long)
                .text_bytes(1, 0x01, &exact)
                .note(0, 10, 0, 60, 80),
        )
        .bytes();
    let a = ok(&bytes);
    let lens: Vec<_> = a
        .source
        .conductor
        .texts
        .iter()
        .map(|t| t.bytes.len())
        .collect();
    assert_eq!(lens, [4096, 4096]);
}

// ---- agreement with check.rs on LilyPond's MIDI ----------------------------------------------

#[test]
fn the_reader_agrees_with_check_rs_on_lilypond_midi() {
    let mut shifted = Vec::new();
    for name in sources::names() {
        let midi = sources::lilypond_midi(&name);
        let (ppq, expected) = check_notes(&midi);
        assert!(!expected.is_empty(), "{name}");
        let a = ok(&midi);
        assert_eq!(i64::from(a.source.conductor.ppq), ppq, "{name}");
        assert_eq!(key_on_off(&a), expected, "{name}");
        let origin = a.source.conductor.origin;
        assert!(origin < ppq as u64, "{name}: origin {origin}");
        if origin > 0 {
            shifted.push(name);
        }
    }
    assert_eq!(shifted, ["grace_second_staff"]);
}

#[test]
fn lilypond_shifts_a_piece_that_starts_with_a_grace_note() {
    // LilyPond writes the time signature again at the end of the grace notes when a second
    // staff that sets its own meter starts there: that repeat is what marks the shift (a lone
    // staff gives no repeat, so no origin)
    let a = ok(&sources::lilypond_midi("grace_second_staff"));
    let origin = a.source.conductor.origin;
    assert!(
        origin > 0 && origin < u64::from(a.source.conductor.ppq),
        "{origin}"
    );
    let first_main = a.source.notes.iter().find(|n| n.key == 62).unwrap();
    assert_eq!(first_main.on, origin, "the main note starts at the origin");
    let grace = a.source.notes.iter().find(|n| n.key == 60).unwrap();
    assert!(grace.on < origin && grace.off <= origin);

    assert_eq!(
        ok(&sources::lilypond_midi("grace")).source.conductor.origin,
        0
    );
    assert_eq!(
        ok(&sources::lilypond_midi("ties")).source.conductor.origin,
        0
    );
}
