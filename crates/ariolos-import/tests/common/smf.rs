//! Standard MIDI File byte builder for the MIDI import tests.
//!
//! It writes bytes on purpose, independent of the importer and of `ariolos-midi`, so a test can
//! state exactly what a file contains, including malformed files: running status, a note-off as
//! note-on with velocity 0, a missing end-of-track, a wrong track count, a literal tail of
//! bytes, SMPTE division, and the RIFF RMID and MacBinary wrappers. Events are given at
//! absolute ticks; the builder sorts them (stable, so events of one tick stay in call order)
//! and writes the delta times.
//!
//! Uses only `std`, so the file can be included by any test crate (`mod smf;` in
//! `tests/common/mod.rs`, or `#[path]`).
//!
//! ```ignore
//! let bytes = Smf::format1(480)
//!     .track(Track::new().name(0, "Conductor").bpm(0, 90).time_sig(0, 3, 4))
//!     .track(Track::new().name(0, "Melody").program(0, 0, 40).note(0, 480, 0, 60, 80))
//!     .bytes();
//! ```

#![allow(dead_code)]

/// Ticks per quarter of [`Smf::format1`] and [`Smf::format0`] when a test does not care.
pub const PPQ: u16 = 480;

/// General MIDI system reset: the body after `F0`, up to and including `F7`.
pub const GM_RESET: [u8; 5] = [0x7E, 0x7F, 0x09, 0x01, 0xF7];
/// Roland GS reset.
pub const GS_RESET: [u8; 10] = [0x41, 0x10, 0x42, 0x12, 0x40, 0x00, 0x7F, 0x00, 0x41, 0xF7];
/// Yamaha XG system on.
pub const XG_RESET: [u8; 8] = [0x43, 0x10, 0x4C, 0x00, 0x00, 0x7E, 0x00, 0xF7];

/// Variable-length quantity (at most 28 bits, as the SMF specification allows).
pub fn vlq(value: u32) -> Vec<u8> {
    assert!(
        value <= 0x0FFF_FFFF,
        "a variable-length quantity has at most 28 bits"
    );
    let mut groups = vec![(value & 0x7F) as u8];
    let mut rest = value >> 7;
    while rest > 0 {
        groups.push((rest & 0x7F) as u8 | 0x80);
        rest >>= 7;
    }
    groups.reverse();
    groups
}

/// A chunk: its four-letter id, the length (big endian) and the body.
pub fn chunk(id: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut out = id.to_vec();
    out.extend_from_slice(&(body.len() as u32).to_be_bytes());
    out.extend_from_slice(body);
    out
}

/// Roland checksum of the bytes from the address to the last data byte: the value that makes
/// the sum a multiple of 128.
pub fn roland_checksum(bytes: &[u8]) -> u8 {
    let sum: u32 = bytes.iter().map(|b| u32::from(*b)).sum();
    ((128 - sum % 128) % 128) as u8
}

/// The header's time division.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Division {
    /// Ticks per quarter note.
    Ppq(u16),
    /// SMPTE: frames per second (24, 25, 29 for 29.97 or 30) and ticks per frame. The first
    /// header byte is the negative frame rate, as the specification stores it.
    Smpte { fps: u8, ticks_per_frame: u8 },
}

impl Division {
    fn bytes(self) -> [u8; 2] {
        match self {
            Division::Ppq(ppq) => ppq.to_be_bytes(),
            Division::Smpte {
                fps,
                ticks_per_frame,
            } => [(-(fps as i8)) as u8, ticks_per_frame],
        }
    }
}

/// One track chunk (`MTrk`): events at absolute ticks.
#[derive(Debug, Clone, Default)]
pub struct Track {
    /// `(tick, call order, bytes of the event without its delta time)`.
    events: Vec<(u64, usize, Vec<u8>)>,
    running_status: bool,
    zero_velocity_offs: bool,
    end: Option<u64>,
    no_end: bool,
    tail: Vec<u8>,
}

impl Track {
    pub fn new() -> Track {
        Track::default()
    }

    /// Writes a channel event after one with the same status byte without that byte again.
    pub fn running_status(mut self, on: bool) -> Track {
        self.running_status = on;
        self
    }

    /// Writes the note-off of every later [`Track::note`] as note-on with velocity 0 (what
    /// most DAWs write); set it before adding notes.
    pub fn zero_velocity_offs(mut self, on: bool) -> Track {
        self.zero_velocity_offs = on;
        self
    }

    /// Puts the end-of-track event at this tick (never before the last event).
    pub fn end_at(mut self, tick: u64) -> Track {
        self.end = Some(tick);
        self
    }

    /// Writes no end-of-track event.
    pub fn no_end_of_track(mut self) -> Track {
        self.no_end = true;
        self
    }

    /// Appends literal bytes after the last event and the end-of-track event, delta time
    /// included: a damaged tail (a five-byte variable-length number, a cut event).
    pub fn tail(mut self, bytes: &[u8]) -> Track {
        self.tail.extend_from_slice(bytes);
        self
    }

    /// An event as bytes: the status byte and its data, or `FF type length data` for a meta.
    pub fn raw(mut self, tick: u64, bytes: &[u8]) -> Track {
        let order = self.events.len();
        self.events.push((tick, order, bytes.to_vec()));
        self
    }

    /// A meta event of any type.
    pub fn meta(self, tick: u64, kind: u8, data: &[u8]) -> Track {
        let mut ev = vec![0xFF, kind];
        ev.extend(vlq(data.len() as u32));
        ev.extend_from_slice(data);
        self.raw(tick, &ev)
    }

    /// A text meta event (types 0x01-0x0F) with these bytes.
    pub fn text_bytes(self, tick: u64, kind: u8, text: &[u8]) -> Track {
        self.meta(tick, kind, text)
    }

    pub fn text(self, tick: u64, text: &str) -> Track {
        self.meta(tick, 0x01, text.as_bytes())
    }

    pub fn copyright(self, tick: u64, text: &str) -> Track {
        self.meta(tick, 0x02, text.as_bytes())
    }

    /// Sequence/track name (0x03).
    pub fn name(self, tick: u64, text: &str) -> Track {
        self.meta(tick, 0x03, text.as_bytes())
    }

    /// Instrument name (0x04).
    pub fn instrument(self, tick: u64, text: &str) -> Track {
        self.meta(tick, 0x04, text.as_bytes())
    }

    pub fn lyric(self, tick: u64, text: &str) -> Track {
        self.meta(tick, 0x05, text.as_bytes())
    }

    pub fn marker(self, tick: u64, text: &str) -> Track {
        self.meta(tick, 0x06, text.as_bytes())
    }

    pub fn cue(self, tick: u64, text: &str) -> Track {
        self.meta(tick, 0x07, text.as_bytes())
    }

    /// Program name (0x08).
    pub fn program_name(self, tick: u64, text: &str) -> Track {
        self.meta(tick, 0x08, text.as_bytes())
    }

    /// Channel prefix (0x20): scopes the metas that follow to one channel (0-based).
    pub fn channel_prefix(self, tick: u64, ch: u8) -> Track {
        self.meta(tick, 0x20, &[ch])
    }

    /// Port (0x21).
    pub fn port(self, tick: u64, port: u8) -> Track {
        self.meta(tick, 0x21, &[port])
    }

    /// Tempo (0x51) in microseconds per quarter note.
    pub fn tempo(self, tick: u64, us_per_quarter: u32) -> Track {
        assert!(us_per_quarter < 1 << 24);
        self.meta(tick, 0x51, &us_per_quarter.to_be_bytes()[1..])
    }

    /// Tempo in quarter notes per minute (rounded to microseconds).
    pub fn bpm(self, tick: u64, bpm: u32) -> Track {
        self.tempo(tick, 60_000_000 / bpm)
    }

    /// Time signature (0x58); `den` is the denominator (1, 2, 4, ..., 64), written as its
    /// power of two with 24 clocks per click and 8 thirty-seconds per quarter.
    pub fn time_sig(self, tick: u64, num: u8, den: u8) -> Track {
        assert!(den.is_power_of_two(), "the denominator is a power of two");
        self.meta(tick, 0x58, &[num, den.trailing_zeros() as u8, 24, 8])
    }

    /// Key signature (0x59): sharps (negative: flats), minor.
    pub fn key_sig(self, tick: u64, fifths: i8, minor: bool) -> Track {
        self.meta(tick, 0x59, &[fifths as u8, u8::from(minor)])
    }

    /// Program change (channel 0-based).
    pub fn program(self, tick: u64, ch: u8, program: u8) -> Track {
        self.raw(tick, &[0xC0 | (ch & 15), program & 127])
    }

    /// Control change.
    pub fn cc(self, tick: u64, ch: u8, controller: u8, value: u8) -> Track {
        self.raw(tick, &[0xB0 | (ch & 15), controller & 127, value & 127])
    }

    /// Bank select: controllers 0 and 32.
    pub fn bank(self, tick: u64, ch: u8, msb: u8, lsb: u8) -> Track {
        self.cc(tick, ch, 0, msb).cc(tick, ch, 32, lsb)
    }

    /// Pitch bend, 0..=16383 with 8192 as the centre.
    pub fn bend(self, tick: u64, ch: u8, value: u16) -> Track {
        self.raw(
            tick,
            &[
                0xE0 | (ch & 15),
                (value & 127) as u8,
                ((value >> 7) & 127) as u8,
            ],
        )
    }

    pub fn channel_pressure(self, tick: u64, ch: u8, value: u8) -> Track {
        self.raw(tick, &[0xD0 | (ch & 15), value & 127])
    }

    pub fn poly_pressure(self, tick: u64, ch: u8, key: u8, value: u8) -> Track {
        self.raw(tick, &[0xA0 | (ch & 15), key & 127, value & 127])
    }

    pub fn note_on(self, tick: u64, ch: u8, key: u8, vel: u8) -> Track {
        self.raw(tick, &[0x90 | (ch & 15), key & 127, vel & 127])
    }

    /// A note-off (`0x80`, release velocity 64).
    pub fn note_off(self, tick: u64, ch: u8, key: u8) -> Track {
        self.raw(tick, &[0x80 | (ch & 15), key & 127, 64])
    }

    /// A note-on with velocity 0, which also ends a note.
    pub fn note_on_zero(self, tick: u64, ch: u8, key: u8) -> Track {
        self.raw(tick, &[0x90 | (ch & 15), key & 127, 0])
    }

    /// A note: its on at `tick`, its off at `tick + dur` (a later call's on at that tick
    /// comes after this off; for the other order write [`Track::note_on`] and
    /// [`Track::note_off`] in the order wanted).
    pub fn note(self, tick: u64, dur: u64, ch: u8, key: u8, vel: u8) -> Track {
        let zero = self.zero_velocity_offs;
        let t = self.note_on(tick, ch, key, vel);
        if zero {
            t.note_on_zero(tick + dur, ch, key)
        } else {
            t.note_off(tick + dur, ch, key)
        }
    }

    /// A system-exclusive event: `body` is what follows `F0`, up to and including `F7`
    /// ([`GM_RESET`], [`GS_RESET`], [`XG_RESET`]).
    pub fn sysex(self, tick: u64, body: &[u8]) -> Track {
        let mut ev = vec![0xF0];
        ev.extend(vlq(body.len() as u32));
        ev.extend_from_slice(body);
        self.raw(tick, &ev)
    }

    /// The track chunk's body (without `MTrk` and the length).
    pub fn body(&self) -> Vec<u8> {
        let mut events: Vec<&(u64, usize, Vec<u8>)> = self.events.iter().collect();
        events.sort_by_key(|(tick, order, _)| (*tick, *order));
        let mut out = Vec::new();
        let (mut last, mut status) = (0u64, None::<u8>);
        for (tick, _, ev) in events {
            let delta = u32::try_from(tick - last).expect("a delta time fits 28 bits");
            out.extend(vlq(delta));
            last = *tick;
            let channel_event = (0x80..0xF0).contains(&ev[0]);
            if self.running_status && channel_event && status == Some(ev[0]) {
                out.extend_from_slice(&ev[1..]);
            } else {
                out.extend_from_slice(ev);
            }
            status = channel_event.then_some(ev[0]);
        }
        if !self.no_end {
            let end = self.end.unwrap_or(0).max(last);
            out.extend(vlq(
                u32::try_from(end - last).expect("a delta time fits 28 bits")
            ));
            out.extend_from_slice(&[0xFF, 0x2F, 0x00]);
        }
        out.extend_from_slice(&self.tail);
        out
    }

    /// The whole `MTrk` chunk.
    pub fn chunk(&self) -> Vec<u8> {
        chunk(b"MTrk", &self.body())
    }
}

/// A Standard MIDI File: header and track chunks.
#[derive(Debug, Clone)]
pub struct Smf {
    pub format: u16,
    pub division: Division,
    tracks: Vec<Track>,
    declared_tracks: Option<u16>,
    extra: Vec<Vec<u8>>,
}

impl Smf {
    pub fn new(format: u16, division: Division) -> Smf {
        Smf {
            format,
            division,
            tracks: Vec::new(),
            declared_tracks: None,
            extra: Vec::new(),
        }
    }

    /// Format 0 (one track), `ppq` ticks per quarter.
    pub fn format0(ppq: u16) -> Smf {
        Smf::new(0, Division::Ppq(ppq))
    }

    /// Format 1 (simultaneous tracks), `ppq` ticks per quarter.
    pub fn format1(ppq: u16) -> Smf {
        Smf::new(1, Division::Ppq(ppq))
    }

    /// Format 2 (independent patterns), `ppq` ticks per quarter.
    pub fn format2(ppq: u16) -> Smf {
        Smf::new(2, Division::Ppq(ppq))
    }

    pub fn track(mut self, track: Track) -> Smf {
        self.tracks.push(track);
        self
    }

    /// Writes this track count in the header instead of the real one (the count is advisory).
    pub fn declared_tracks(mut self, n: u16) -> Smf {
        self.declared_tracks = Some(n);
        self
    }

    /// Appends a chunk after the tracks, in order with them: an unknown chunk, a chunk with a
    /// length beyond the file.
    pub fn chunk(mut self, bytes: Vec<u8>) -> Smf {
        self.extra.push(bytes);
        self
    }

    /// The file.
    pub fn bytes(&self) -> Vec<u8> {
        let count = self.declared_tracks.unwrap_or(self.tracks.len() as u16);
        let mut head = Vec::new();
        head.extend_from_slice(&self.format.to_be_bytes());
        head.extend_from_slice(&count.to_be_bytes());
        head.extend_from_slice(&self.division.bytes());
        let mut out = chunk(b"MThd", &head);
        for t in &self.tracks {
            out.extend(t.chunk());
        }
        for e in &self.extra {
            out.extend_from_slice(e);
        }
        out
    }

    /// The file inside a RIFF RMID container.
    pub fn rmid(&self) -> Vec<u8> {
        rmid(&self.bytes())
    }

    /// The file inside a MacBinary container (`MThd` at offset 128).
    pub fn macbinary(&self) -> Vec<u8> {
        macbinary(&self.bytes())
    }
}

/// `RIFF` size `RMID` `data` size, the SMF, and a pad byte when its length is odd.
pub fn rmid(smf: &[u8]) -> Vec<u8> {
    let pad = smf.len() % 2;
    let mut data = b"RMID".to_vec();
    data.extend_from_slice(b"data");
    data.extend_from_slice(&(smf.len() as u32).to_le_bytes());
    data.extend_from_slice(smf);
    data.resize(data.len() + pad, 0);
    let mut out = b"RIFF".to_vec();
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend(data);
    out
}

/// A MacBinary II header of 128 bytes (version 0, a name, the data fork length at offset 83,
/// version bytes at 122 and 123), the data fork padded to a multiple of 128.
pub fn macbinary(smf: &[u8]) -> Vec<u8> {
    let name = b"song.mid";
    let mut head = vec![0u8; 128];
    head[1] = name.len() as u8;
    head[2..2 + name.len()].copy_from_slice(name);
    head[65..69].copy_from_slice(b"Midi");
    head[69..73].copy_from_slice(b"Midi");
    head[83..87].copy_from_slice(&(smf.len() as u32).to_be_bytes());
    head[122] = 129;
    head[123] = 129;
    let mut out = head;
    out.extend_from_slice(smf);
    out.resize(out.len() + (128 - smf.len() % 128) % 128, 0);
    out
}

/// The first bytes of a MIDI 2.0 clip file (`SMF2CLIP`) followed by an empty header chunk.
pub fn smf2clip() -> Vec<u8> {
    let mut out = b"SMF2CLIP".to_vec();
    out.extend_from_slice(&[0, 0, 0, 0]);
    out
}
