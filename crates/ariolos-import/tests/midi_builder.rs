//! The SMF byte builder of the MIDI import tests (`tests/common/smf.rs`), checked
//! against hand-written bytes and against the independent reader of `check.rs`.

mod common;

use ariolos_import::check::read_midi_tracks;
use common::smf::*;

#[test]
fn a_tiny_file_has_exactly_these_bytes() {
    let bytes = Smf::format0(480)
        .track(Track::new().tempo(0, 500_000).note(0, 480, 0, 60, 100))
        .bytes();
    #[rustfmt::skip]
    let expected: Vec<u8> = vec![
        b'M', b'T', b'h', b'd', 0, 0, 0, 6, 0, 0, 0, 1, 0x01, 0xE0,
        b'M', b'T', b'r', b'k', 0, 0, 0, 20,
        0x00, 0xFF, 0x51, 0x03, 0x07, 0xA1, 0x20, // tempo
        0x00, 0x90, 60, 100,                      // note on
        0x83, 0x60, 0x80, 60, 64,                 // 480 ticks later: note off
        0x00, 0xFF, 0x2F, 0x00,                   // end of track
    ];
    assert_eq!(bytes, expected);
}

#[test]
fn variable_length_quantities_follow_the_specification() {
    assert_eq!(vlq(0), [0x00]);
    assert_eq!(vlq(0x7F), [0x7F]);
    assert_eq!(vlq(0x80), [0x81, 0x00]);
    assert_eq!(vlq(0x2000), [0xC0, 0x00]);
    assert_eq!(vlq(0x3FFF), [0xFF, 0x7F]);
    assert_eq!(vlq(0x4000), [0x81, 0x80, 0x00]);
    assert_eq!(vlq(0x0FFF_FFFF), [0xFF, 0xFF, 0xFF, 0x7F]);
}

#[test]
fn the_independent_reader_finds_the_notes_and_names_back() {
    let bytes = Smf::format1(PPQ)
        .track(
            Track::new()
                .name(0, "Conductor")
                .bpm(0, 90)
                .time_sig(0, 6, 8)
                .key_sig(0, -3, true),
        )
        .track(
            Track::new()
                .name(0, "Melody")
                .program(0, 0, 40)
                .bank(0, 0, 0, 0)
                .cc(240, 0, 64, 127)
                .bend(240, 0, 8192)
                .note(0, 240, 0, 60, 80)
                .note(240, 480, 0, 62, 90)
                .note(720, 120, 3, 64, 70)
                .sysex(0, &GM_RESET)
                .lyric(0, "la")
                .end_at(2000),
        )
        .bytes();
    let (ppq, tracks) = read_midi_tracks(&bytes).unwrap();
    assert_eq!(ppq, 480);
    assert_eq!(tracks.len(), 2);
    assert_eq!(tracks[0], ("Conductor".to_string(), vec![]));
    assert_eq!(
        tracks[1],
        (
            "Melody".to_string(),
            vec![(0, 60, 240), (240, 62, 480), (720, 64, 120)]
        )
    );
}

#[test]
fn running_status_and_zero_velocity_offs_read_the_same_notes() {
    let notes = |t: Track| {
        t.note(0, 100, 0, 60, 80)
            .note(100, 100, 0, 62, 80)
            .note(200, 50, 0, 64, 80)
    };
    let file = |t: Track| Smf::format0(PPQ).track(t).bytes();
    let plain = file(notes(Track::new()));
    let running = file(notes(Track::new().running_status(true)));
    let zero = file(notes(Track::new().zero_velocity_offs(true)));
    let both = file(notes(
        Track::new().running_status(true).zero_velocity_offs(true),
    ));
    // on and off alternate between two status bytes, so running status alone saves nothing;
    // with note-ons of velocity 0 as offs every event has one status and five of six are omitted
    assert_eq!((running.len(), zero.len()), (plain.len(), plain.len()));
    assert_eq!(both.len(), zero.len() - 5);
    assert_ne!(plain, zero);
    let read = |bytes: &[u8]| read_midi_tracks(bytes).unwrap().1[0].1.clone();
    let expect = vec![(0, 60, 100), (100, 62, 100), (200, 64, 50)];
    for bytes in [&plain, &running, &zero, &both] {
        assert_eq!(read(bytes), expect);
    }
}

#[test]
fn events_of_one_tick_keep_call_order_and_later_ticks_sort_after() {
    // the next note's on follows the previous note's off at tick 100: call order
    let t = Track::new()
        .note(0, 100, 0, 60, 80)
        .note(100, 100, 0, 60, 80);
    #[rustfmt::skip]
    assert_eq!(t.body(), vec![
        0x00, 0x90, 60, 80,
        100,  0x80, 60, 64,
        0x00, 0x90, 60, 80,
        100,  0x80, 60, 64,
        0x00, 0xFF, 0x2F, 0x00,
    ]);
    // events given out of tick order are sorted; a tie keeps the call order (on, then off)
    let t = Track::new()
        .note(100, 100, 0, 60, 80)
        .note(0, 100, 0, 60, 80);
    #[rustfmt::skip]
    assert_eq!(t.body(), vec![
        0x00, 0x90, 60, 80,
        100,  0x90, 60, 80,
        0x00, 0x80, 60, 64,
        100,  0x80, 60, 64,
        0x00, 0xFF, 0x2F, 0x00,
    ]);
}

#[test]
fn a_damaged_file_can_be_built_on_purpose() {
    let t = Track::new().note(0, 10, 0, 60, 80);
    let no_end = Smf::format0(PPQ).track(t.clone().no_end_of_track()).bytes();
    assert!(!no_end.ends_with(&[0xFF, 0x2F, 0x00]));
    let tail = Smf::format0(PPQ)
        .track(t.clone().tail(&[0x80, 0x80, 0x80, 0x80, 0x01]))
        .bytes();
    assert!(tail.ends_with(&[0x80, 0x80, 0x80, 0x80, 0x01]));
    // the header counts 7 tracks, the file holds 1
    let counted = Smf::format1(PPQ).track(t).declared_tracks(7).bytes();
    assert_eq!(&counted[10..12], [0, 7]);
    assert_eq!(read_midi_tracks(&counted).unwrap().1.len(), 1);
}

#[test]
fn metas_and_the_division_have_their_specified_encodings() {
    let t = Track::new()
        .time_sig(0, 6, 8)
        .key_sig(0, -3, true)
        .port(0, 2)
        .channel_prefix(0, 9);
    assert_eq!(
        t.body(),
        vec![
            0x00, 0xFF, 0x58, 0x04, 6, 3, 24, 8, //
            0x00, 0xFF, 0x59, 0x02, 0xFD, 1, //
            0x00, 0xFF, 0x21, 0x01, 2, //
            0x00, 0xFF, 0x20, 0x01, 9, //
            0x00, 0xFF, 0x2F, 0x00,
        ]
    );
    let smpte = Smf::new(
        1,
        Division::Smpte {
            fps: 25,
            ticks_per_frame: 40,
        },
    )
    .bytes();
    assert_eq!(&smpte[12..14], [0xE7, 40]);
    assert_eq!(&Smf::format2(96).bytes()[8..14], [0, 2, 0, 0, 0, 96]);
}

#[test]
fn rmid_and_macbinary_wrap_the_same_file() {
    let smf = Smf::format0(PPQ).track(Track::new().note(0, 10, 0, 60, 80));
    let inner = smf.bytes();
    let rmid = smf.rmid();
    assert_eq!(&rmid[..4], b"RIFF");
    assert_eq!(&rmid[8..16], b"RMIDdata");
    assert_eq!(
        u32::from_le_bytes(rmid[16..20].try_into().unwrap()) as usize,
        inner.len()
    );
    assert_eq!(&rmid[20..20 + inner.len()], &inner[..]);
    assert_eq!(rmid.len() % 2, 0);
    assert_eq!(
        u32::from_le_bytes(rmid[4..8].try_into().unwrap()) as usize,
        rmid.len() - 8
    );
    let mac = smf.macbinary();
    assert_eq!(&mac[128..132], b"MThd");
    assert_eq!(
        u32::from_be_bytes(mac[83..87].try_into().unwrap()) as usize,
        inner.len()
    );
    assert_eq!(mac.len() % 128, 0);
    assert_eq!(&smf2clip()[..8], b"SMF2CLIP");
}

#[test]
fn the_roland_checksum_makes_the_gs_reset_valid() {
    // F0 41 10 42 12 | address 40 00 7F | data 00 | checksum 41 | F7
    assert_eq!(roland_checksum(&[0x40, 0x00, 0x7F, 0x00]), 0x41);
    assert_eq!(GS_RESET[GS_RESET.len() - 2], 0x41);
    assert_eq!(roland_checksum(&[]), 0);
    assert_eq!(GM_RESET.last(), Some(&0xF7));
    assert_eq!(XG_RESET.last(), Some(&0xF7));
}
