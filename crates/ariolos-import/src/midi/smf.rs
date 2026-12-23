//! S0, the Standard MIDI File reader: chunks, tracks and events with running status, metas,
//! sysex; every damaged-data rule ends a track and reports instead of failing.
//!
//! Input: the SMF bytes (after `container`). Output: the header (format, division) and
//! per track the timed events, for `events`. Limits: `crate::MIDI_MAX_*`.
//!
//! What this stage decides, and what it leaves to S1:
//!
//! - **Header.** `MThd` of at least 6 bytes inside the file; extra header bytes are skipped.
//!   Division 0 and SMPTE with 0 ticks per frame are `bad_file`. The track count in the header
//!   is advisory.
//! - **Chunks.** Read in order until the bytes stop looking like chunks (an id of four
//!   printable ASCII bytes and a length). Unknown chunks are skipped by length; a length beyond
//!   the file is clipped. A valid header followed by bytes that are no chunk at all is
//!   `bad_file`; a header alone (no tracks) is a valid, empty SMF.
//! - **Events.** Ticks are absolute `u64` (checked; beyond 2^48 is `too_large`). Running status
//!   survives meta and sysex events (the specification cancels it; files in the wild do not).
//!   A data byte where a status is expected without any earlier channel status, a variable
//!   length quantity of more than 4 bytes, a meta or sysex length beyond the chunk, and an
//!   event cut by the chunk's end all end the track and set [`Track::damaged`]. A byte above
//!   127 where data is expected drops the incomplete event, sets `damaged` and is read as the
//!   status of the next event. The bytes 0xF4-0xF6 and 0xF8-0xFE are skipped.
//! - **Meta events.** Texts 0x01-0x0F, channel prefix 0x20, port 0x21, end of track 0x2F
//!   (the track ends there, whatever follows), tempo 0x51, time signature 0x58 and key
//!   signature 0x59 are kept; a tempo of 0 or of the wrong size, a time signature with a
//!   numerator outside 1..=32, a denominator beyond 2^6 or fewer than 4 bytes, and a key
//!   outside -7..=7 are dropped. Everything else (0x54, 0x7F, unknown) is skipped.
//! - **Limits**: events in the file, note-ons, tempo events and time-signature events
//!   are counted while reading; one more than the limit is `too_large`. `MTrk` chunks beyond
//!   [`MIDI_MAX_TRACKS`] are counted, not read. A text is cut to [`MIDI_MAX_META_BYTES`].

use super::model::{Meter, TextKind};
use crate::failure::{FailureCode, ImportFailure};
use crate::{
    MIDI_MAX_EVENTS, MIDI_MAX_META_BYTES, MIDI_MAX_NOTE_ONS, MIDI_MAX_TEMPO_EVENTS, MIDI_MAX_TICK,
    MIDI_MAX_TIME_EVENTS, MIDI_MAX_TRACKS,
};

/// The header's time division.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Division {
    /// Ticks per quarter note, 1..=32767.
    Ppq(u16),
    /// SMPTE: frames per second as the header names them (24, 25, 29 for 29.97, 30; any other
    /// value 1..=128 is taken as it is) and ticks per frame, 1..=255.
    Smpte { fps: u8, ticks_per_frame: u8 },
}

/// A system-exclusive message, decoded as far as S1 needs it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Sysex {
    /// Universal non-real-time: General MIDI system on.
    GmOn,
    /// General MIDI system off.
    GmOff,
    /// General MIDI 2 system on.
    Gm2On,
    /// Roland GS reset.
    GsReset,
    /// Yamaha XG system on.
    XgOn,
    /// Roland GS "use for rhythm part" with a valid checksum: the channel (0-based, with the
    /// default part-to-channel mapping) and the value (0 off, 1 map 1, 2 map 2).
    GsRhythm { ch: u8, value: u8 },
    /// Any other message (length only).
    Other,
}

/// What an event says. Channels are 0-based.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Msg {
    /// A note-on with velocity above 0.
    NoteOn {
        ch: u8,
        key: u8,
        vel: u8,
    },
    /// A note-off, or a note-on with velocity 0.
    NoteOff {
        ch: u8,
        key: u8,
    },
    PolyPressure {
        ch: u8,
    },
    Controller {
        ch: u8,
        cc: u8,
        value: u8,
    },
    Program {
        ch: u8,
        program: u8,
    },
    ChannelPressure {
        ch: u8,
    },
    /// 14-bit value, 8192 is the centre.
    PitchBend {
        ch: u8,
        value: u16,
    },
    Sysex(Sysex),
    /// Text meta 0x01-0x0F, cut to [`MIDI_MAX_META_BYTES`].
    Text {
        kind: TextKind,
        bytes: Box<[u8]>,
    },
    /// Meta 0x20 (a one-byte payload); the value is not range-checked here.
    ChannelPrefix(u8),
    /// Meta 0x21 (a one-byte payload).
    Port(u8),
    /// Microseconds per quarter, above 0.
    Tempo(u32),
    Time(Meter),
    /// Sharps (negative: flats) within -7..=7.
    Key {
        fifths: i8,
        minor: bool,
    },
}

/// An event at an absolute tick of its track.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Event {
    pub tick: u64,
    pub msg: Msg,
}

/// One `MTrk` chunk.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct Track {
    pub events: Vec<Event>,
    /// Tick of the last complete event (the end-of-track event when there is one): where an
    /// unterminated note ends.
    pub end_tick: u64,
    /// An event was cut or invalid and the track ends before its chunk does.
    pub damaged: bool,
}

/// The Standard MIDI File: header and tracks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Smf {
    /// The header's format word as it is (0, 1, 2, or an invalid number).
    pub format: u16,
    pub division: Division,
    /// The `MTrk` chunks in file order, at most [`MIDI_MAX_TRACKS`].
    pub tracks: Vec<Track>,
    /// `MTrk` chunks beyond the limit (not read).
    pub further_tracks: u32,
}

fn bad(detail: &str) -> ImportFailure {
    ImportFailure::new(FailureCode::BadFile, detail)
}

fn too_large(detail: &str) -> ImportFailure {
    ImportFailure::new(FailureCode::TooLarge, detail)
}

fn be16(d: &[u8], at: usize) -> u16 {
    u16::from_be_bytes([d[at], d[at + 1]])
}

fn be32(d: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([d[at], d[at + 1], d[at + 2], d[at + 3]])
}

/// Reads the file. See the module comment for the rules.
pub(super) fn read(data: &[u8]) -> Result<Smf, ImportFailure> {
    if data.len() < 8 || &data[..4] != b"MThd" {
        return Err(bad("not a MIDI file"));
    }
    let header_len = be32(data, 4) as usize;
    if header_len < 6 {
        return Err(bad("the header chunk is shorter than 6 bytes"));
    }
    let after_header = 8usize.saturating_add(header_len);
    if after_header > data.len() {
        return Err(bad("the header chunk reaches beyond the file"));
    }
    let format = be16(data, 8);
    let raw = be16(data, 12);
    let division = if raw & 0x8000 != 0 {
        let ticks_per_frame = (raw & 0xFF) as u8;
        if ticks_per_frame == 0 {
            return Err(bad("the SMPTE division has 0 ticks per frame"));
        }
        // The first byte is the negative frame rate: 0xE8 = -24.
        let fps = (0x100 - (raw >> 8)) as u8;
        Division::Smpte {
            fps,
            ticks_per_frame,
        }
    } else if raw == 0 {
        return Err(bad("the division is 0 ticks per quarter"));
    } else {
        Division::Ppq(raw)
    };

    let mut tracks = Vec::new();
    let mut further_tracks = 0u32;
    let mut budget = Budget::default();
    let mut pos = after_header;
    let mut chunks_seen = 0usize;
    while let Some(head) = data.get(pos..pos.saturating_add(8)) {
        if !head[..4].iter().all(|b| (0x20..=0x7E).contains(b)) {
            break;
        }
        chunks_seen += 1;
        let len = be32(head, 4) as usize;
        let body_start = pos + 8;
        let body_end = body_start.saturating_add(len).min(data.len());
        if &head[..4] == b"MTrk" {
            if tracks.len() < MIDI_MAX_TRACKS {
                tracks.push(read_track(&data[body_start..body_end], &mut budget)?);
            } else {
                further_tracks = further_tracks.saturating_add(1);
            }
        }
        pos = body_start.saturating_add(len);
    }
    if chunks_seen == 0 && after_header < data.len() {
        return Err(bad("no chunk follows the header"));
    }
    Ok(Smf {
        format,
        division,
        tracks,
        further_tracks,
    })
}

/// The counters of the limits, shared by all tracks of a file.
#[derive(Default)]
struct Budget {
    events: usize,
    note_ons: usize,
    tempo: usize,
    time: usize,
}

impl Budget {
    fn event(&mut self) -> Result<(), ImportFailure> {
        self.events += 1;
        if self.events > MIDI_MAX_EVENTS {
            return Err(too_large("the MIDI file has too many events"));
        }
        Ok(())
    }

    fn note_on(&mut self) -> Result<(), ImportFailure> {
        self.note_ons += 1;
        if self.note_ons > MIDI_MAX_NOTE_ONS {
            return Err(too_large("the MIDI file has too many notes"));
        }
        Ok(())
    }

    fn tempo(&mut self) -> Result<(), ImportFailure> {
        self.tempo += 1;
        if self.tempo > MIDI_MAX_TEMPO_EVENTS {
            return Err(too_large("the MIDI file has too many tempo events"));
        }
        Ok(())
    }

    fn time(&mut self) -> Result<(), ImportFailure> {
        self.time += 1;
        if self.time > MIDI_MAX_TIME_EVENTS {
            return Err(too_large(
                "the MIDI file has too many time signature events",
            ));
        }
        Ok(())
    }
}

/// A variable-length quantity of at most 4 bytes; `None` when it is longer or the chunk ends
/// inside it.
fn read_vlq(body: &[u8], at: &mut usize) -> Option<u32> {
    let mut value = 0u32;
    for _ in 0..4 {
        let b = *body.get(*at)?;
        *at += 1;
        value = (value << 7) | u32::from(b & 0x7F);
        if b < 0x80 {
            return Some(value);
        }
    }
    None
}

/// The length of a meta or sysex event and its payload, `None` when either is cut.
fn read_payload<'a>(body: &'a [u8], at: &mut usize) -> Option<&'a [u8]> {
    let len = read_vlq(body, at)? as usize;
    let payload = body.get(*at..at.checked_add(len)?)?;
    *at += len;
    Some(payload)
}

fn read_track(body: &[u8], budget: &mut Budget) -> Result<Track, ImportFailure> {
    let mut track = Track::default();
    let (mut i, mut tick) = (0usize, 0u64);
    let mut running: Option<u8> = None;
    // The byte at `i` is the status of the next event and has no delta time of its own: set
    // after an event whose data ran into a status byte.
    let mut resync = false;
    'events: while i < body.len() {
        let delta = if resync {
            resync = false;
            0
        } else {
            match read_vlq(body, &mut i) {
                Some(d) => u64::from(d),
                None => {
                    track.damaged = true;
                    break;
                }
            }
        };
        let next_tick = tick + delta;
        if next_tick > MIDI_MAX_TICK {
            return Err(too_large("a tick is beyond the limit"));
        }
        let Some(&first) = body.get(i) else {
            // a delta time and no event
            track.damaged = true;
            break;
        };
        let status = if first >= 0x80 {
            i += 1;
            first
        } else if let Some(s) = running {
            s
        } else {
            track.damaged = true;
            break;
        };
        budget.event()?;
        let mut msg = None;
        match status {
            0x80..=0xEF => {
                running = Some(status);
                let wanted = if matches!(status & 0xF0, 0xC0 | 0xD0) {
                    1
                } else {
                    2
                };
                let mut data = [0u8; 2];
                let mut complete = true;
                for slot in data.iter_mut().take(wanted) {
                    match body.get(i) {
                        None => {
                            track.damaged = true;
                            break 'events;
                        }
                        Some(&b) if b >= 0x80 => {
                            track.damaged = true;
                            resync = true;
                            complete = false;
                            break;
                        }
                        Some(&b) => {
                            *slot = b;
                            i += 1;
                        }
                    }
                }
                if !complete {
                    // the incomplete event is dropped; its tick still counts as read
                    tick = next_tick;
                    continue;
                }
                let ch = status & 0x0F;
                msg = Some(match status & 0xF0 {
                    0x80 => Msg::NoteOff { ch, key: data[0] },
                    0x90 if data[1] == 0 => Msg::NoteOff { ch, key: data[0] },
                    0x90 => {
                        budget.note_on()?;
                        Msg::NoteOn {
                            ch,
                            key: data[0],
                            vel: data[1],
                        }
                    }
                    0xA0 => Msg::PolyPressure { ch },
                    0xB0 => Msg::Controller {
                        ch,
                        cc: data[0],
                        value: data[1],
                    },
                    0xC0 => Msg::Program {
                        ch,
                        program: data[0],
                    },
                    0xD0 => Msg::ChannelPressure { ch },
                    _ => Msg::PitchBend {
                        ch,
                        value: u16::from(data[0]) | (u16::from(data[1]) << 7),
                    },
                });
            }
            0xF0 => {
                let Some(payload) = read_payload(body, &mut i) else {
                    track.damaged = true;
                    break;
                };
                msg = Some(Msg::Sysex(decode_sysex(payload)));
            }
            0xF7 => {
                // an escape or continuation packet: its bytes are skipped, length only
                let skipped = read_payload(body, &mut i).is_some();
                if !skipped {
                    track.damaged = true;
                    break;
                }
            }
            0xFF => {
                let Some(&kind) = body.get(i) else {
                    track.damaged = true;
                    break;
                };
                i += 1;
                let Some(payload) = read_payload(body, &mut i) else {
                    track.damaged = true;
                    break;
                };
                if kind == 0x2F {
                    tick = next_tick;
                    track.end_tick = tick;
                    return Ok(track);
                }
                msg = meta(kind, payload, budget)?;
            }
            0xF1 | 0xF3 => skip_data(body, &mut i, 1),
            0xF2 => skip_data(body, &mut i, 2),
            // 0xF4-0xF6 and 0xF8-0xFE: undefined, tune request and real-time bytes
            _ => {}
        }
        tick = next_tick;
        track.end_tick = tick;
        if let Some(msg) = msg {
            track.events.push(Event { tick, msg });
        }
    }
    Ok(track)
}

/// Skips up to `n` data bytes of a system-common byte.
fn skip_data(body: &[u8], at: &mut usize, n: usize) {
    for _ in 0..n {
        match body.get(*at) {
            Some(&b) if b < 0x80 => *at += 1,
            _ => break,
        }
    }
}

/// The message of a meta event, `None` for the ones that are skipped or invalid.
fn meta(kind: u8, payload: &[u8], budget: &mut Budget) -> Result<Option<Msg>, ImportFailure> {
    Ok(match kind {
        0x01..=0x0F => TextKind::from_meta(kind).map(|kind| Msg::Text {
            kind,
            bytes: payload[..payload.len().min(MIDI_MAX_META_BYTES)].into(),
        }),
        0x20 if payload.len() == 1 => Some(Msg::ChannelPrefix(payload[0])),
        0x21 if payload.len() == 1 => Some(Msg::Port(payload[0])),
        0x51 if payload.len() == 3 => {
            let us = u32::from_be_bytes([0, payload[0], payload[1], payload[2]]);
            if us == 0 {
                None
            } else {
                budget.tempo()?;
                Some(Msg::Tempo(us))
            }
        }
        0x58 if payload.len() >= 4 => {
            // the denominator is 2^payload[1]; a power above 6 is no denominator
            let den = 1u8.checked_shl(u32::from(payload[1])).filter(|d| *d <= 64);
            match den.and_then(|den| Meter::new(payload[0], den)) {
                Some(time) => {
                    budget.time()?;
                    Some(Msg::Time(time))
                }
                None => None,
            }
        }
        0x59 if payload.len() >= 2 => {
            let fifths = payload[0] as i8;
            (-7..=7).contains(&fifths).then_some(Msg::Key {
                fifths,
                minor: payload[1] == 1,
            })
        }
        _ => None,
    })
}

/// Roland's checksum of the bytes from the address to the last data byte.
fn roland_checksum(bytes: &[u8]) -> u8 {
    let sum: u32 = bytes.iter().map(|b| u32::from(*b)).sum();
    ((128 - sum % 128) % 128) as u8
}

/// Recognises the resets and the GS rhythm-part message by their fixed bytes; the device byte
/// is ignored. The payload is what follows `F0`; the closing `F7` may be missing.
fn decode_sysex(p: &[u8]) -> Sysex {
    // universal non-real-time: 7E <device> 09 <01 GM on | 02 GM off | 03 GM 2 on>
    if p.len() >= 4 && p[0] == 0x7E && p[2] == 0x09 {
        match p[3] {
            0x01 => return Sysex::GmOn,
            0x02 => return Sysex::GmOff,
            0x03 => return Sysex::Gm2On,
            _ => {}
        }
    }
    // Yamaha XG system on: 43 1n 4C 00 00 7E 00
    if p.len() >= 7
        && p[0] == 0x43
        && p[1] & 0xF0 == 0x10
        && p[2..7] == [0x4C, 0x00, 0x00, 0x7E, 0x00]
    {
        return Sysex::XgOn;
    }
    // Roland GS data set: 41 <device> 42 12 <address: 3> <data> <checksum>
    if p.len() >= 9 && p[0] == 0x41 && p[2] == 0x42 && p[3] == 0x12 {
        let data_end = p.len() - usize::from(p.last() == Some(&0xF7)) - 1;
        // the checksum covers the address and the data
        if data_end >= 8 && roland_checksum(&p[4..data_end]) == p[data_end] {
            if p[4..data_end] == [0x40, 0x00, 0x7F, 0x00] {
                return Sysex::GsReset;
            }
            // 40 1X 15 vv: use for rhythm part; block 0 is part 10, 1-9 parts 1-9, A-F 11-16
            if data_end == 8 && p[4] == 0x40 && p[5] & 0xF0 == 0x10 && p[6] == 0x15 {
                let block = p[5] & 0x0F;
                let part = match block {
                    0 => 10,
                    1..=9 => block,
                    _ => block + 1,
                };
                return Sysex::GsRhythm {
                    ch: part - 1,
                    value: p[7],
                };
            }
        }
    }
    Sysex::Other
}

#[cfg(test)]
mod tests {
    use super::super::test_smf::{
        chunk, vlq, Division as BDivision, Smf as Build, Track as BTrack, GM_RESET, GS_RESET,
        XG_RESET,
    };
    use super::*;

    /// A one-track file around raw event bytes (delta times included).
    fn raw_track(events: &[u8]) -> Vec<u8> {
        let mut out = chunk(b"MThd", &[0, 1, 0, 1, 0x01, 0xE0]);
        out.extend(chunk(b"MTrk", events));
        out
    }

    fn only_track(data: &[u8]) -> Track {
        let smf = read(data).unwrap();
        assert_eq!(smf.tracks.len(), 1);
        smf.tracks.into_iter().next().unwrap()
    }

    fn msgs(t: &Track) -> Vec<(u64, Msg)> {
        t.events.iter().map(|e| (e.tick, e.msg.clone())).collect()
    }

    fn on(ch: u8, key: u8, vel: u8) -> Msg {
        Msg::NoteOn { ch, key, vel }
    }

    fn off(ch: u8, key: u8) -> Msg {
        Msg::NoteOff { ch, key }
    }

    // ---- header -------------------------------------------------------------------------

    #[test]
    fn the_header_gives_format_division_and_tracks() {
        let bytes = Build::format1(96)
            .track(BTrack::new().note(0, 96, 0, 60, 80))
            .track(BTrack::new().note(0, 96, 1, 64, 80))
            .bytes();
        let smf = read(&bytes).unwrap();
        assert_eq!((smf.format, smf.division), (1, Division::Ppq(96)));
        assert_eq!(smf.tracks.len(), 2);
        assert_eq!(smf.further_tracks, 0);
        assert_eq!(msgs(&smf.tracks[0]), [(0, on(0, 60, 80)), (96, off(0, 60))]);
        assert_eq!(smf.tracks[0].end_tick, 96);
    }

    #[test]
    fn smpte_divisions_name_frames_and_subframes() {
        for (fps, sub) in [(24u8, 4u8), (25, 40), (29, 100), (30, 80)] {
            let bytes = Build::new(
                1,
                BDivision::Smpte {
                    fps,
                    ticks_per_frame: sub,
                },
            )
            .track(BTrack::new().note(0, 10, 0, 60, 80))
            .bytes();
            assert_eq!(
                read(&bytes).unwrap().division,
                Division::Smpte {
                    fps,
                    ticks_per_frame: sub
                }
            );
        }
    }

    #[test]
    fn an_unusable_header_is_bad_file() {
        let good = Build::format1(480)
            .track(BTrack::new().note(0, 480, 0, 60, 80))
            .bytes();
        let mut zero_division = good.clone();
        zero_division[12..14].copy_from_slice(&[0, 0]);
        let mut zero_subframes = good.clone();
        zero_subframes[12..14].copy_from_slice(&[0xE8, 0]);
        let mut short_header = good.clone();
        short_header[4..8].copy_from_slice(&3u32.to_be_bytes());
        let mut huge_header = good.clone();
        huge_header[4..8].copy_from_slice(&u32::MAX.to_be_bytes());
        for (name, data) in [
            ("empty", Vec::new()),
            ("tag only", b"MThd".to_vec()),
            ("text", b"Hello, this is not a MIDI file.".to_vec()),
            ("cut header", good[..10].to_vec()),
            ("division 0", zero_division),
            ("smpte 0 subframes", zero_subframes),
            ("header length 3", short_header),
            ("header length 4 GiB", huge_header),
        ] {
            let err = read(&data).unwrap_err();
            assert_eq!(err.code, FailureCode::BadFile, "{name}");
        }
    }

    #[test]
    fn extra_header_bytes_are_skipped() {
        let mut data = chunk(b"MThd", &[0, 1, 0, 1, 0x01, 0xE0, 0xAA, 0xBB]);
        data.extend(BTrack::new().note(0, 480, 0, 60, 80).chunk());
        assert_eq!(only_track(&data).events.len(), 2);
    }

    #[test]
    fn the_track_count_in_the_header_is_advisory() {
        for declared in [0u16, 1, 5, 65535] {
            let bytes = Build::format1(480)
                .track(BTrack::new())
                .track(BTrack::new().note(0, 480, 0, 60, 80))
                .declared_tracks(declared)
                .bytes();
            let smf = read(&bytes).unwrap();
            assert_eq!(smf.tracks.len(), 2, "declared {declared}");
            assert_eq!(smf.tracks[1].events.len(), 2);
        }
    }

    #[test]
    fn an_invalid_format_number_is_kept_for_the_caller() {
        let mut bytes = Build::format1(480)
            .track(BTrack::new().note(0, 480, 0, 60, 80))
            .bytes();
        bytes[8..10].copy_from_slice(&3u16.to_be_bytes());
        assert_eq!(read(&bytes).unwrap().format, 3);
    }

    // ---- chunks -------------------------------------------------------------------------

    #[test]
    fn a_header_alone_is_an_smf_without_tracks() {
        let data = chunk(b"MThd", &[0, 1, 0, 0, 0x01, 0xE0]);
        let smf = read(&data).unwrap();
        assert!(smf.tracks.is_empty());
    }

    #[test]
    fn a_header_followed_by_noise_is_bad_file() {
        let mut data = chunk(b"MThd", &[0, 1, 0, 1, 0x01, 0xE0]);
        data.extend([
            0x0D, 0xB4, 0x5B, 0x02, 0xA9, 0x50, 0xF7, 0x9E, 0x45, 0xEC, 0x93,
        ]);
        assert_eq!(read(&data).unwrap_err().code, FailureCode::BadFile);
        // fewer bytes than a chunk header
        let mut short = chunk(b"MThd", &[0, 1, 0, 1, 0x01, 0xE0]);
        short.extend(b"MTr");
        assert_eq!(read(&short).unwrap_err().code, FailureCode::BadFile);
    }

    #[test]
    fn unknown_chunks_are_skipped_by_length() {
        let track = BTrack::new().note(0, 480, 0, 60, 80);
        let mut data = chunk(b"MThd", &[0, 1, 0, 2, 0x01, 0xE0]);
        data.extend(chunk(b"JUNK", &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]));
        data.extend(track.chunk());
        data.extend(chunk(b"XFIH", &[0; 7]));
        data.extend(track.chunk());
        let smf = read(&data).unwrap();
        assert_eq!(smf.tracks.len(), 2);
    }

    #[test]
    fn an_only_unknown_chunk_is_a_file_without_tracks() {
        let mut data = chunk(b"MThd", &[0, 1, 0, 0, 0x01, 0xE0]);
        data.extend(chunk(b"JUNK", &[1, 2, 3]));
        assert!(read(&data).unwrap().tracks.is_empty());
    }

    #[test]
    fn bytes_after_the_last_chunk_are_ignored() {
        let mut data = Build::format0(480)
            .track(BTrack::new().note(0, 480, 0, 60, 80))
            .bytes();
        data.extend([0u8; 1000]);
        let smf = read(&data).unwrap();
        assert_eq!(smf.tracks.len(), 1);
        assert!(!smf.tracks[0].damaged);
    }

    #[test]
    fn a_chunk_length_beyond_the_file_is_clipped() {
        let mut data = Build::format0(480)
            .track(BTrack::new().note(0, 480, 0, 60, 80))
            .bytes();
        let at = 14 + 4;
        data[at..at + 4].copy_from_slice(&(5000u32 + 20).to_be_bytes());
        let t = only_track(&data);
        assert_eq!(t.events.len(), 2);
        assert!(!t.damaged);
    }

    #[test]
    fn a_chunk_length_that_is_too_short_cuts_the_track() {
        let mut data = Build::format0(480)
            .track(BTrack::new().note(0, 480, 0, 60, 80))
            .bytes();
        // the body is 4 + 5 + 4 = 13 bytes; claim 4: only the note-on is inside
        let at = 14 + 4;
        data[at..at + 4].copy_from_slice(&4u32.to_be_bytes());
        let t = only_track(&data);
        assert_eq!(msgs(&t), [(0, on(0, 60, 80))]);
        assert!(!t.damaged);
    }

    #[test]
    fn a_track_chunk_of_length_zero_is_an_empty_track() {
        let mut data = chunk(b"MThd", &[0, 1, 0, 2, 0x01, 0xE0]);
        data.extend(chunk(b"MTrk", &[]));
        data.extend(BTrack::new().note(0, 480, 0, 60, 80).chunk());
        let smf = read(&data).unwrap();
        assert_eq!(smf.tracks.len(), 2);
        assert!(smf.tracks[0].events.is_empty());
        assert_eq!(smf.tracks[1].events.len(), 2);
    }

    // ---- events -------------------------------------------------------------------------

    #[test]
    fn running_status_repeats_the_channel_status() {
        // every event is a note-on (the offs have velocity 0), so a status byte repeats
        let plain = Build::format0(480)
            .track(
                BTrack::new()
                    .zero_velocity_offs(true)
                    .note(0, 100, 0, 60, 80)
                    .note(100, 100, 0, 62, 80)
                    .note(200, 50, 0, 64, 80),
            )
            .bytes();
        let running = Build::format0(480)
            .track(
                BTrack::new()
                    .running_status(true)
                    .zero_velocity_offs(true)
                    .note(0, 100, 0, 60, 80)
                    .note(100, 100, 0, 62, 80)
                    .note(200, 50, 0, 64, 80),
            )
            .bytes();
        assert!(running.len() < plain.len());
        assert_eq!(only_track(&running), only_track(&plain));
    }

    #[test]
    fn note_on_with_velocity_zero_is_a_note_off() {
        let zero = Build::format0(480)
            .track(
                BTrack::new()
                    .zero_velocity_offs(true)
                    .note(0, 480, 0, 60, 80),
            )
            .bytes();
        let t = only_track(&zero);
        assert_eq!(msgs(&t), [(0, on(0, 60, 80)), (480, off(0, 60))]);
    }

    #[test]
    fn running_status_survives_a_meta_event() {
        // 00 90 3C 50 | 83 60 FF 01 01 'x' | 00 3E 50 (no status: the note-on continues)
        let data = raw_track(&[
            0x00, 0x90, 0x3C, 0x50, 0x83, 0x60, 0xFF, 0x01, 0x01, b'x', 0x00, 0x3E, 0x50, 0x83,
            0x60, 0x80, 0x3E, 0x00, 0x00, 0xFF, 0x2F, 0x00,
        ]);
        let t = only_track(&data);
        let notes: Vec<_> = msgs(&t)
            .into_iter()
            .filter(|(_, m)| matches!(m, Msg::NoteOn { .. } | Msg::NoteOff { .. }))
            .collect();
        assert_eq!(
            notes,
            [(0, on(0, 60, 80)), (480, on(0, 62, 80)), (960, off(0, 62))]
        );
        assert!(!t.damaged);
    }

    #[test]
    fn a_data_byte_without_any_status_ends_the_track() {
        let data = raw_track(&[0x00, 0x3C, 0x50, 0x00, 0xFF, 0x2F, 0x00]);
        let t = only_track(&data);
        assert!(t.events.is_empty());
        assert!(t.damaged);
    }

    #[test]
    fn a_data_byte_above_127_drops_the_incomplete_event() {
        // note-on with the key byte 200 (0xC8): dropped; 0xC8 is then a program change
        let data = raw_track(&[
            0x00, 0x90, 0x3C, 0x50, 0x00, 0x90, 0xC8, 0x50, 0x83, 0x60, 0x80, 0x3C, 0x40, 0x00,
            0xFF, 0x2F, 0x00,
        ]);
        let t = only_track(&data);
        assert!(t.damaged);
        assert_eq!(
            msgs(&t),
            [
                (0, on(0, 60, 80)),
                (
                    0,
                    Msg::Program {
                        ch: 8,
                        program: 0x50
                    }
                ),
                (480, off(0, 60)),
            ]
        );
    }

    #[test]
    fn an_event_cut_by_the_chunk_end_is_dropped() {
        // the file ends after the status byte of a note-on
        let data = raw_track(&[
            0x00, 0x90, 0x3C, 0x50, 0x83, 0x60, 0x80, 0x3C, 0x40, 0x83, 0x60, 0x90,
        ]);
        let t = only_track(&data);
        assert!(t.damaged);
        assert_eq!(msgs(&t), [(0, on(0, 60, 80)), (480, off(0, 60))]);
        assert_eq!(t.end_tick, 480);
        // a delta time and nothing after it
        let data = raw_track(&[0x00, 0x90, 0x3C, 0x50, 0x10]);
        assert!(only_track(&data).damaged);
        // a delta time cut inside the quantity
        let data = raw_track(&[0x00, 0x90, 0x3C, 0x50, 0x81]);
        assert!(only_track(&data).damaged);
    }

    #[test]
    fn a_five_byte_quantity_ends_the_track() {
        // 2^35-1 as a five-byte delta time: invalid; the note before it stays
        let data = raw_track(&[
            0x00, 0x90, 0x3C, 0x50, 0x8F, 0xFF, 0xFF, 0xFF, 0x7F, 0x80, 0x3C, 0x40,
        ]);
        let t = only_track(&data);
        assert!(t.damaged);
        assert_eq!(msgs(&t), [(0, on(0, 60, 80))]);
    }

    #[test]
    fn a_four_byte_quantity_is_valid() {
        let data = raw_track(&[
            0x00, 0x90, 0x3C, 0x50, 0xFF, 0xFF, 0xFF, 0x7F, 0x80, 0x3C, 0x40, 0x00, 0xFF, 0x2F,
            0x00,
        ]);
        let t = only_track(&data);
        assert!(!t.damaged);
        assert_eq!(t.events[1].tick, 0x0FFF_FFFF);
    }

    #[test]
    fn a_meta_or_sysex_length_beyond_the_chunk_ends_the_track() {
        for tail in [
            // a text meta claiming 16,777,215 bytes
            vec![0x00, 0xFF, 0x01, 0xFF, 0xFF, 0xFF, 0x7F, b'x'],
            // a sysex claiming 100,000 bytes in a short chunk
            vec![0x00, 0xF0, 0x86, 0xA0, 0x20, 0x7E, 0x7F],
            // a meta with a type and no length
            vec![0x00, 0xFF, 0x01],
            // a meta with nothing after the status
            vec![0x00, 0xFF],
        ] {
            let mut events = vec![0x00, 0x90, 0x3C, 0x50];
            events.extend(&tail);
            let t = only_track(&raw_track(&events));
            assert!(t.damaged, "{tail:?}");
            assert_eq!(msgs(&t), [(0, on(0, 60, 80))], "{tail:?}");
        }
    }

    #[test]
    fn the_end_of_track_event_ends_the_track() {
        let data = raw_track(&[
            0x00, 0x90, 0x3C, 0x50, 0x83, 0x60, 0x80, 0x3C, 0x40, 0x00, 0xFF, 0x2F, 0x00, 0x00,
            0x90, 0x3E, 0x50, 0x83, 0x60, 0x80, 0x3E, 0x40, 0x00, 0xFF, 0x2F, 0x00,
        ]);
        let t = only_track(&data);
        assert_eq!(t.events.len(), 2);
        assert_eq!(t.end_tick, 480);
        assert!(!t.damaged);
    }

    #[test]
    fn the_end_of_track_event_sets_where_the_track_ends() {
        let t = only_track(
            &Build::format0(480)
                .track(BTrack::new().note(0, 480, 0, 60, 80).end_at(2000))
                .bytes(),
        );
        assert_eq!(t.end_tick, 2000);
        // without one, the last event
        let t = only_track(
            &Build::format0(480)
                .track(BTrack::new().no_end_of_track().note(0, 480, 0, 60, 80))
                .bytes(),
        );
        assert_eq!(t.end_tick, 480);
        assert!(!t.damaged);
    }

    #[test]
    fn undefined_and_real_time_bytes_are_skipped() {
        // 0xF4 and 0xF8, 0xFA, 0xFE between events; a note stays intact
        let data = raw_track(&[
            0x00, 0xF8, 0x00, 0x90, 0x3C, 0x50, 0x00, 0xFA, 0x00, 0xF4, 0x83, 0x60, 0x80, 0x3C,
            0x40, 0x00, 0xFE, 0x00, 0xFF, 0x2F, 0x00,
        ]);
        let t = only_track(&data);
        assert!(!t.damaged);
        assert_eq!(msgs(&t), [(0, on(0, 60, 80)), (480, off(0, 60))]);
    }

    #[test]
    fn every_channel_message_is_read() {
        let t = only_track(
            &Build::format0(480)
                .track(
                    BTrack::new()
                        .program(0, 2, 40)
                        .cc(1, 2, 64, 127)
                        .bend(2, 2, 9000)
                        .channel_pressure(3, 2, 10)
                        .poly_pressure(4, 2, 60, 11)
                        .note_on(5, 2, 60, 99)
                        .note_off(6, 2, 60),
                )
                .bytes(),
        );
        assert_eq!(
            msgs(&t),
            [
                (0, Msg::Program { ch: 2, program: 40 }),
                (
                    1,
                    Msg::Controller {
                        ch: 2,
                        cc: 64,
                        value: 127
                    }
                ),
                (2, Msg::PitchBend { ch: 2, value: 9000 }),
                (3, Msg::ChannelPressure { ch: 2 }),
                (4, Msg::PolyPressure { ch: 2 }),
                (5, on(2, 60, 99)),
                (6, off(2, 60)),
            ]
        );
    }

    #[test]
    fn ticks_are_summed_without_wrapping() {
        // 20 deltas of 0x0FFFFFFF: beyond 2^32
        let mut events = Vec::new();
        for _ in 0..20 {
            events.extend([0xFF, 0xFF, 0xFF, 0x7F, 0xFF, 0x01, 0x00]);
        }
        let t = only_track(&raw_track(&events));
        assert_eq!(t.end_tick, 20 * 0x0FFF_FFFF);
        assert!(!t.damaged);
    }

    // ---- metas --------------------------------------------------------------------------

    #[test]
    fn the_meta_events_are_decoded() {
        let t = only_track(
            &Build::format1(480)
                .track(
                    BTrack::new()
                        .name(0, "Piano")
                        .instrument(0, "Steinway")
                        .copyright(0, "(c)")
                        .lyric(10, "la")
                        .marker(20, "A")
                        .cue(20, "cue")
                        .text(30, "hi")
                        .program_name(30, "Grand")
                        .meta(31, 0x09, b"dev")
                        .meta(31, 0x0A, b"other")
                        .port(0, 2)
                        .channel_prefix(0, 5)
                        .tempo(0, 600_000)
                        .time_sig(0, 6, 8)
                        .key_sig(0, -3, true),
                )
                .bytes(),
        );
        let text = |kind, s: &str| Msg::Text {
            kind,
            bytes: s.as_bytes().into(),
        };
        assert_eq!(
            msgs(&t),
            [
                (0, text(TextKind::TrackName, "Piano")),
                (0, text(TextKind::InstrumentName, "Steinway")),
                (0, text(TextKind::Copyright, "(c)")),
                (0, Msg::Port(2)),
                (0, Msg::ChannelPrefix(5)),
                (0, Msg::Tempo(600_000)),
                (0, Msg::Time(Meter::new(6, 8).unwrap())),
                (
                    0,
                    Msg::Key {
                        fifths: -3,
                        minor: true
                    }
                ),
                (10, text(TextKind::Lyric, "la")),
                (20, text(TextKind::Marker, "A")),
                (20, text(TextKind::CuePoint, "cue")),
                (30, text(TextKind::Text, "hi")),
                (30, text(TextKind::ProgramName, "Grand")),
                (31, text(TextKind::DeviceName, "dev")),
                (31, text(TextKind::Other(0x0A), "other")),
            ]
        );
    }

    #[test]
    fn invalid_tempo_meter_and_key_events_are_dropped() {
        let t = only_track(
            &Build::format1(480)
                .track(
                    BTrack::new()
                        .meta(0, 0x51, &[0, 0, 0]) // tempo 0
                        .meta(0, 0x51, &[0x07, 0xA1]) // two bytes
                        .meta(0, 0x51, &[0, 7, 0xA1, 0x20]) // four bytes
                        .meta(0, 0x58, &[0, 2, 24, 8]) // 0/4
                        .meta(0, 0x58, &[33, 2, 24, 8]) // 33/4
                        .meta(0, 0x58, &[255, 2, 24, 8]) // 255/4
                        .meta(0, 0x58, &[4, 7, 24, 8]) // 4/128
                        .meta(0, 0x58, &[4, 31, 24, 8]) // 4/2^31
                        .meta(0, 0x58, &[4, 255, 24, 8]) // 4/2^255
                        .meta(0, 0x58, &[4, 2]) // short payload
                        .meta(0, 0x59, &[100, 0]) // +100 sharps
                        .meta(0, 0x59, &[0x80, 0]) // -128
                        .meta(0, 0x59, &[8, 0]) // 8 sharps
                        .meta(0, 0x59, &[2]) // short payload
                        .meta(0, 0x20, &[1, 2]) // prefix with two bytes
                        .meta(0, 0x21, &[]) // empty port
                        .meta(0, 0x54, &[1, 2, 3, 4, 5]) // SMPTE offset
                        .meta(0, 0x7F, &[1, 2, 3]) // sequencer specific
                        .meta(0, 0x77, &[1]) // unknown
                        .meta(0, 0x00, &[0, 1]), // sequence number
                )
                .bytes(),
        );
        assert!(t.events.is_empty(), "{:?}", t.events);
        assert!(!t.damaged);
    }

    #[test]
    fn meter_edge_values_are_kept() {
        let t = only_track(
            &Build::format1(480)
                .track(
                    BTrack::new()
                        .time_sig(0, 1, 1)
                        .time_sig(1, 32, 64)
                        .time_sig(2, 7, 8),
                )
                .bytes(),
        );
        let meters: Vec<_> = t
            .events
            .iter()
            .filter_map(|e| match &e.msg {
                Msg::Time(m) => Some((m.num, m.den)),
                _ => None,
            })
            .collect();
        assert_eq!(meters, [(1, 1), (32, 64), (7, 8)]);
    }

    #[test]
    fn a_text_is_cut_to_4_kib() {
        let long = vec![b'a'; MIDI_MAX_META_BYTES + 10];
        let exact = vec![b'b'; MIDI_MAX_META_BYTES];
        let t = only_track(
            &Build::format1(480)
                .track(
                    BTrack::new()
                        .text_bytes(0, 0x01, &long)
                        .text_bytes(1, 0x01, &exact),
                )
                .bytes(),
        );
        let lens: Vec<_> = t
            .events
            .iter()
            .map(|e| match &e.msg {
                Msg::Text { bytes, .. } => bytes.len(),
                _ => 0,
            })
            .collect();
        assert_eq!(lens, [MIDI_MAX_META_BYTES, MIDI_MAX_META_BYTES]);
    }

    // ---- sysex --------------------------------------------------------------------------

    fn sysex_of(body: &[u8]) -> Sysex {
        let t = only_track(
            &Build::format1(480)
                .track(BTrack::new().sysex(0, body))
                .bytes(),
        );
        match &t.events[0].msg {
            Msg::Sysex(s) => *s,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn the_resets_are_recognised() {
        assert_eq!(sysex_of(&GM_RESET), Sysex::GmOn);
        assert_eq!(sysex_of(&[0x7E, 0x00, 0x09, 0x02, 0xF7]), Sysex::GmOff);
        assert_eq!(sysex_of(&[0x7E, 0x7F, 0x09, 0x03, 0xF7]), Sysex::Gm2On);
        assert_eq!(sysex_of(&GS_RESET), Sysex::GsReset);
        assert_eq!(sysex_of(&XG_RESET), Sysex::XgOn);
        // without the closing F7
        assert_eq!(sysex_of(&GM_RESET[..4]), Sysex::GmOn);
    }

    fn gs_rhythm(block: u8, value: u8) -> Vec<u8> {
        let mut body = vec![0x41, 0x10, 0x42, 0x12, 0x40, 0x10 | block, 0x15, value];
        body.push(super::super::test_smf::roland_checksum(&body[4..]));
        body.push(0xF7);
        body
    }

    #[test]
    fn the_gs_rhythm_part_message_maps_blocks_to_channels() {
        // block 0 is part 10, blocks 1-9 parts 1-9, blocks A-F parts 11-16
        for (block, ch) in [(0u8, 9u8), (1, 0), (2, 1), (9, 8), (0xA, 10), (0xF, 15)] {
            assert_eq!(
                sysex_of(&gs_rhythm(block, 1)),
                Sysex::GsRhythm { ch, value: 1 },
                "block {block}"
            );
        }
        assert_eq!(
            sysex_of(&gs_rhythm(1, 0)),
            Sysex::GsRhythm { ch: 0, value: 0 }
        );
    }

    #[test]
    fn a_gs_message_with_a_wrong_checksum_is_nothing() {
        let mut body = gs_rhythm(1, 1);
        let n = body.len();
        body[n - 2] ^= 0x01;
        assert_eq!(sysex_of(&body), Sysex::Other);
        let mut reset = GS_RESET;
        reset[8] ^= 0x01;
        assert_eq!(sysex_of(&reset), Sysex::Other);
    }

    #[test]
    fn other_sysex_and_escape_packets_are_skipped_by_length() {
        assert_eq!(sysex_of(&[0x43, 0x12, 0x00, 0xF7]), Sysex::Other);
        // a sysex without the closing F7 followed by a note
        let data = raw_track(&[
            0x00, 0xF0, 0x04, 0x7E, 0x7F, 0x09, 0x01, 0x00, 0x90, 0x3C, 0x50, 0x83, 0x60, 0x80,
            0x3C, 0x40, 0x00, 0xFF, 0x2F, 0x00,
        ]);
        let t = only_track(&data);
        assert!(!t.damaged);
        assert_eq!(t.events.len(), 3);
        // an F7 packet is skipped and leaves no event
        let mut events = vec![0x00, 0xF7, 0x03, 1, 2, 3];
        events.extend([0x00, 0x90, 0x3C, 0x50]);
        let t = only_track(&raw_track(&events));
        assert_eq!(msgs(&t), [(0, on(0, 60, 80))]);
    }

    // ---- limits -------------------------------------------------------------------------

    /// A track chunk of `n` copies of `event` (delta time 0 included), then end-of-track.
    fn repeated(event: &[u8], n: usize) -> Vec<u8> {
        let mut body = Vec::with_capacity(event.len() * n + 4);
        for _ in 0..n {
            body.extend_from_slice(event);
        }
        body.extend_from_slice(&[0, 0xFF, 0x2F, 0]);
        raw_track(&body)
    }

    #[test]
    fn the_event_limit_counts_every_event_including_end_of_track() {
        let cc = [0x00, 0xB0, 0x07, 0x64];
        let at = repeated(&cc, MIDI_MAX_EVENTS - 1);
        assert_eq!(only_track(&at).events.len(), MIDI_MAX_EVENTS - 1);
        let past = repeated(&cc, MIDI_MAX_EVENTS);
        assert_eq!(read(&past).unwrap_err().code, FailureCode::TooLarge);
    }

    #[test]
    fn the_note_on_limit_is_400_000() {
        let on = [0x00, 0x90, 0x3C, 0x40];
        let at = repeated(&on, MIDI_MAX_NOTE_ONS);
        assert_eq!(only_track(&at).events.len(), MIDI_MAX_NOTE_ONS);
        let past = repeated(&on, MIDI_MAX_NOTE_ONS + 1);
        assert_eq!(read(&past).unwrap_err().code, FailureCode::TooLarge);
        // a note-on with velocity 0 is a note-off and not counted
        let zero = repeated(&[0x00, 0x90, 0x3C, 0x00], MIDI_MAX_NOTE_ONS + 1);
        assert!(read(&zero).is_ok());
    }

    #[test]
    fn the_tempo_and_time_limits_are_200_000_each() {
        let tempo = [0x00, 0xFF, 0x51, 0x03, 0x07, 0xA1, 0x20];
        assert!(read(&repeated(&tempo, MIDI_MAX_TEMPO_EVENTS)).is_ok());
        assert_eq!(
            read(&repeated(&tempo, MIDI_MAX_TEMPO_EVENTS + 1))
                .unwrap_err()
                .code,
            FailureCode::TooLarge
        );
        let time = [0x00, 0xFF, 0x58, 0x04, 0x04, 0x02, 0x18, 0x08];
        assert!(read(&repeated(&time, MIDI_MAX_TIME_EVENTS)).is_ok());
        assert_eq!(
            read(&repeated(&time, MIDI_MAX_TIME_EVENTS + 1))
                .unwrap_err()
                .code,
            FailureCode::TooLarge
        );
        // invalid events do not count
        let bad_tempo = [0x00, 0xFF, 0x51, 0x03, 0x00, 0x00, 0x00];
        assert!(read(&repeated(&bad_tempo, MIDI_MAX_TEMPO_EVENTS + 1)).is_ok());
    }

    #[test]
    fn the_limits_count_across_tracks() {
        let on = [0x00, 0x90, 0x3C, 0x40];
        let half = MIDI_MAX_NOTE_ONS / 2;
        let mut data = chunk(b"MThd", &[0, 1, 0, 2, 0x01, 0xE0]);
        for n in [half, half + 1] {
            let mut body = on.repeat(n);
            body.extend_from_slice(&[0, 0xFF, 0x2F, 0]);
            data.extend(chunk(b"MTrk", &body));
        }
        assert_eq!(read(&data).unwrap_err().code, FailureCode::TooLarge);
    }

    #[test]
    fn the_tick_limit_is_2_pow_48() {
        // 2^20 deltas of 2^28-1 and one of 2^20 make exactly 2^48
        let delta = vlq(0x0FFF_FFFF);
        let mut body = Vec::new();
        for _ in 0..(1usize << 20) {
            body.extend_from_slice(&delta);
            body.extend_from_slice(&[0xF8]);
        }
        let mut at = body.clone();
        at.extend(vlq(1 << 20));
        at.push(0xF8);
        let t = only_track(&raw_track(&at));
        assert_eq!(t.end_tick, MIDI_MAX_TICK);
        let mut past = body;
        past.extend(vlq((1 << 20) + 1));
        past.push(0xF8);
        assert_eq!(
            read(&raw_track(&past)).unwrap_err().code,
            FailureCode::TooLarge
        );
    }

    #[test]
    fn mtrk_chunks_beyond_the_limit_are_counted_not_read() {
        let mut head = chunk(b"MThd", &[0, 1, 0xFF, 0xFF, 0x01, 0xE0]);
        let empty = chunk(b"MTrk", &[]);
        for _ in 0..MIDI_MAX_TRACKS {
            head.extend_from_slice(&empty);
        }
        let smf = read(&head).unwrap();
        assert_eq!((smf.tracks.len(), smf.further_tracks), (MIDI_MAX_TRACKS, 0));
        head.extend_from_slice(&chunk(b"MTrk", &[0, 0x90, 0x3C, 0x40]));
        head.extend_from_slice(&empty);
        let smf = read(&head).unwrap();
        assert_eq!((smf.tracks.len(), smf.further_tracks), (MIDI_MAX_TRACKS, 2));
    }

    #[test]
    fn the_hostile_bytes_of_a_garbage_track_stay_bounded() {
        // every byte value in every position: no panic, no endless loop
        for seed in 0..=255u8 {
            let body: Vec<u8> = (0..300u32)
                .map(|i| (i as u8).wrapping_mul(seed | 1).wrapping_add(seed))
                .collect();
            let _ = read(&raw_track(&body));
        }
    }
}
