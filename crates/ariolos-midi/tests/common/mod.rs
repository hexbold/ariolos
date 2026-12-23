//! Reads the Standard MIDI Files this crate writes (its subset of SMF), for the tests.

#![allow(dead_code)]

#[derive(Debug, Clone, PartialEq)]
pub enum Ev {
    On(u8, u8, u8),
    Off(u8, u8),
    Cc(u8, u8, u8),
    Program(u8, u8),
    /// Channel, value around the centre (-8192 to 8191).
    Bend(u8, i16),
    Meta(u8, Vec<u8>),
}

pub fn vlq(data: &[u8], pos: &mut usize) -> u64 {
    let mut v = 0u64;
    loop {
        let b = data[*pos];
        *pos += 1;
        v = (v << 7) | u64::from(b & 0x7f);
        if b & 0x80 == 0 {
            return v;
        }
    }
}

/// (ppq, tracks of (tick, event)); panics on anything but this writer's subset of SMF.
pub fn read(data: &[u8]) -> (u16, Vec<Vec<(u64, Ev)>>) {
    assert_eq!(&data[..4], b"MThd");
    let ntrks = u16::from_be_bytes([data[10], data[11]]);
    let ppq = u16::from_be_bytes([data[12], data[13]]);
    let mut pos = 14;
    let mut tracks = Vec::new();
    for _ in 0..ntrks {
        assert_eq!(&data[pos..pos + 4], b"MTrk");
        let len = u32::from_be_bytes(data[pos + 4..pos + 8].try_into().unwrap()) as usize;
        let end = pos + 8 + len;
        pos += 8;
        let mut tick = 0;
        let mut evs = Vec::new();
        while pos < end {
            tick += vlq(data, &mut pos);
            let status = data[pos];
            pos += 1;
            let ev = match status {
                0xff => {
                    let kind = data[pos];
                    pos += 1;
                    let n = vlq(data, &mut pos) as usize;
                    let body = data[pos..pos + n].to_vec();
                    pos += n;
                    Ev::Meta(kind, body)
                }
                s if s & 0xf0 == 0x90 => {
                    pos += 2;
                    Ev::On(s & 0x0f, data[pos - 2], data[pos - 1])
                }
                s if s & 0xf0 == 0x80 => {
                    pos += 2;
                    Ev::Off(s & 0x0f, data[pos - 2])
                }
                s if s & 0xf0 == 0xb0 => {
                    pos += 2;
                    Ev::Cc(s & 0x0f, data[pos - 2], data[pos - 1])
                }
                s if s & 0xf0 == 0xc0 => {
                    pos += 1;
                    Ev::Program(s & 0x0f, data[pos - 1])
                }
                s if s & 0xf0 == 0xe0 => {
                    pos += 2;
                    let v = i16::from(data[pos - 2]) | (i16::from(data[pos - 1]) << 7);
                    Ev::Bend(s & 0x0f, v - 8192)
                }
                s => panic!("unexpected status {s:#x}"),
            };
            evs.push((tick, ev));
        }
        assert_eq!(evs.last().map(|e| &e.1), Some(&Ev::Meta(0x2f, vec![])));
        tracks.push(evs);
    }
    assert_eq!(pos, data.len());
    (ppq, tracks)
}

/// (track, channel, key, on, off, velocity), sorted by onset then key.
pub fn notes(tracks: &[Vec<(u64, Ev)>]) -> Vec<(usize, u8, u8, u64, u64, u8)> {
    let mut out = Vec::new();
    for (i, t) in tracks.iter().enumerate() {
        let mut open: Vec<(u8, u8, u64, u8)> = Vec::new();
        for (tick, e) in t {
            match e {
                Ev::On(c, k, v) => {
                    assert!(!open.iter().any(|o| o.0 == *c && o.1 == *k), "overlap");
                    open.push((*c, *k, *tick, *v));
                }
                Ev::Off(c, k) => {
                    let i2 = open
                        .iter()
                        .position(|o| o.0 == *c && o.1 == *k)
                        .expect("orphan off");
                    let o = open.remove(i2);
                    out.push((i, o.0, o.1, o.2, *tick, o.3));
                }
                _ => {}
            }
        }
        assert!(open.is_empty(), "stuck note");
    }
    out.sort_by_key(|n| (n.3, n.2, n.0));
    out
}
