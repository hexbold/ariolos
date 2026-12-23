//! Standard MIDI File (format 1) writer: absolute-tick events per track, sorted into a fixed
//! same-tick order and written as delta times without running status.

use ariolos_musicxml::ExportError;

/// Largest absolute tick (the largest delta a variable-length quantity holds).
pub const MAX_TICK: u64 = 0x0FFF_FFFF;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Body {
    TrackName(String),
    InstrumentName(String),
    Port(u8),
    /// Microseconds per quarter note.
    Tempo(u32),
    /// Numerator, denominator as a power of two, MIDI clocks per metronome click.
    TimeSig(u8, u8, u8),
    /// Sharps (negative: flats), minor.
    KeySig(i8, bool),
    Program(u8, u8),
    Control(u8, u8, u8),
    /// Pitch bend, -8192 to 8191 around the centre.
    PitchBend(u8, i16),
    NoteOn(u8, u8, u8),
    NoteOff(u8, u8),
}

impl Body {
    /// Same-tick order: meta events, note-offs, pedal releases, programs, other controllers
    /// and pitch bends, sustain and una corda presses, note-ons, sostenuto presses. Note
    /// releases therefore reach a synthesizer before a pedal change at the same moment, the
    /// sustain pedal goes down before new notes sound and the sostenuto pedal after them.
    fn rank(&self) -> u8 {
        match self {
            Body::TrackName(_)
            | Body::InstrumentName(_)
            | Body::Port(_)
            | Body::Tempo(_)
            | Body::TimeSig(..)
            | Body::KeySig(..) => 0,
            Body::NoteOff(..) => 1,
            Body::Control(_, 64 | 66 | 67, v) if *v < 64 => 2,
            Body::Program(..) => 3,
            Body::Control(_, 64 | 67, _) => 5,
            // The sostenuto pedal catches the notes struck at its moment.
            Body::Control(_, 66, _) => 7,
            Body::Control(..) | Body::PitchBend(..) => 4,
            Body::NoteOn(..) => 6,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    pub tick: u64,
    pub body: Body,
}

#[derive(Debug, Default, Clone)]
pub struct Track {
    pub events: Vec<Event>,
    /// The track ends here at the earliest.
    pub end: u64,
}

impl Track {
    pub fn push(&mut self, tick: u64, body: Body) {
        self.events.push(Event { tick, body });
    }
}

fn vlq(out: &mut Vec<u8>, mut v: u64) {
    let mut buf = [0u8; 5];
    let mut i = 4;
    buf[i] = (v & 0x7f) as u8;
    v >>= 7;
    while v > 0 {
        i -= 1;
        buf[i] = 0x80 | (v & 0x7f) as u8;
        v >>= 7;
    }
    out.extend_from_slice(&buf[i..]);
}

/// At most 255 bytes, cut at a character boundary.
fn text_bytes(s: &str) -> &[u8] {
    let mut end = s.len().min(255);
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s.as_bytes()[..end]
}

fn meta(out: &mut Vec<u8>, kind: u8, data: &[u8]) {
    out.push(0xff);
    out.push(kind);
    vlq(out, data.len() as u64);
    out.extend_from_slice(data);
}

fn body_bytes(out: &mut Vec<u8>, b: &Body) {
    match b {
        Body::TrackName(s) => meta(out, 0x03, text_bytes(s)),
        Body::InstrumentName(s) => meta(out, 0x04, text_bytes(s)),
        Body::Port(p) => meta(out, 0x21, &[*p]),
        Body::Tempo(us) => {
            let us = (*us).clamp(1, 0xFF_FFFF);
            meta(out, 0x51, &[(us >> 16) as u8, (us >> 8) as u8, us as u8]);
        }
        Body::TimeSig(n, d, c) => meta(out, 0x58, &[*n, *d, *c, 8]),
        Body::KeySig(sf, minor) => meta(out, 0x59, &[*sf as u8, u8::from(*minor)]),
        Body::Program(ch, p) => out.extend_from_slice(&[0xc0 | (ch & 0x0f), p & 0x7f]),
        Body::Control(ch, c, v) => out.extend_from_slice(&[0xb0 | (ch & 0x0f), c & 0x7f, v & 0x7f]),
        Body::PitchBend(ch, v) => {
            let v = (i32::from(*v).clamp(-8192, 8191) + 8192) as u16;
            out.extend_from_slice(&[0xe0 | (ch & 0x0f), (v & 0x7f) as u8, (v >> 7) as u8]);
        }
        Body::NoteOn(ch, k, v) => out.extend_from_slice(&[0x90 | (ch & 0x0f), k & 0x7f, v & 0x7f]),
        Body::NoteOff(ch, k) => out.extend_from_slice(&[0x80 | (ch & 0x0f), k & 0x7f, 64]),
    }
}

/// Sorts each track into its fixed order (tick, rank, then insertion) and writes the file.
pub fn write(ppq: u16, tracks: Vec<Track>) -> Result<Vec<u8>, ExportError> {
    if tracks.len() > u16::MAX as usize {
        return Err(ExportError::limit("the score has too many staves"));
    }
    let mut out = Vec::new();
    out.extend_from_slice(b"MThd");
    out.extend_from_slice(&6u32.to_be_bytes());
    out.extend_from_slice(&1u16.to_be_bytes());
    out.extend_from_slice(&(tracks.len() as u16).to_be_bytes());
    out.extend_from_slice(&ppq.to_be_bytes());
    for mut t in tracks {
        t.events.sort_by_key(|e| (e.tick, e.body.rank()));
        let mut data = Vec::with_capacity(t.events.len() * 4 + 8);
        let mut last = 0u64;
        for e in &t.events {
            if e.tick > MAX_TICK {
                return Err(ExportError::limit("the performance is too long"));
            }
            vlq(&mut data, e.tick - last);
            last = e.tick;
            body_bytes(&mut data, &e.body);
        }
        let end = t.end.max(last);
        if end > MAX_TICK {
            return Err(ExportError::limit("the performance is too long"));
        }
        vlq(&mut data, end - last);
        meta(&mut data, 0x2f, &[]);
        let len =
            u32::try_from(data.len()).map_err(|_| ExportError::limit("a track is too large"))?;
        out.extend_from_slice(b"MTrk");
        out.extend_from_slice(&len.to_be_bytes());
        out.extend_from_slice(&data);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variable_length_quantities() {
        let enc = |v| {
            let mut o = Vec::new();
            vlq(&mut o, v);
            o
        };
        assert_eq!(enc(0), vec![0]);
        assert_eq!(enc(0x7f), vec![0x7f]);
        assert_eq!(enc(0x80), vec![0x81, 0x00]);
        assert_eq!(enc(0x0FFF_FFFF), vec![0xff, 0xff, 0xff, 0x7f]);
    }

    #[test]
    fn same_tick_order_releases_before_pedal() {
        let mut t = Track::default();
        t.push(10, Body::NoteOn(0, 60, 80));
        t.push(10, Body::Control(0, 64, 127));
        t.push(10, Body::Control(0, 64, 0));
        t.push(10, Body::NoteOff(0, 55));
        let bytes = write(960, vec![t]).unwrap();
        let body = &bytes[22..];
        // delta 10, note-off; then pedal up, pedal down, note-on, each with delta 0.
        assert_eq!(
            body,
            &[
                10, 0x80, 55, 64, 0, 0xb0, 64, 0, 0, 0xb0, 64, 127, 0, 0x90, 60, 80, 0, 0xff, 0x2f,
                0
            ]
        );
    }

    #[test]
    fn names_are_cut_at_character_boundaries() {
        let long = "ä".repeat(200);
        assert_eq!(text_bytes(&long).len(), 254);
    }
}
