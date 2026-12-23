//! Standard MIDI File comparison for the sound check.
//!
//! Both files are decoded per track, in order (running status, SysEx and unknown chunks are
//! read; a file that does not decode is `unreadable`). Compared: note-on ticks, keys,
//! velocities and channels, note-off ticks, keys and channels, program changes, controllers,
//! pitch bends and other channel messages, SysEx, tempo, meter, key and port meta events, and
//! where each track ends (a C major key event at tick 0 counts as none). Text meta events
//! (names, lyrics, markers) are ignored, and so is the velocity of a note-off (a note-on with
//! velocity 0 is a note-off), which no General MIDI synthesizer plays.
//!
//! Within one tick, the order of note events among themselves does not matter (voices may be
//! walked in another order), but their order against every other event does: a note-off after
//! a sustain-pedal change at the same tick re-latches the note, a note-on before a program
//! change plays the old sound. So each run of consecutive note-ons, and each run of consecutive
//! note-offs, is compared as a sorted run.

/// The first difference between two SMFs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Difference {
    /// Track index (0 when the files differ before any track).
    pub track: usize,
    /// Absolute tick of the first differing event (PPQ of the files).
    pub tick: u64,
    /// What differs, a fixed word: `note`, `program`, `controller`, `bend`, `channel`,
    /// `sysex`, `tempo`, `meter`, `key`, `meta`, `end`, `order` (the same events at that tick
    /// in another order), `tracks` (track count or timing division) or `unreadable`.
    pub what: &'static str,
}

/// `None` when `a` and `b` sound the same, else their first difference.
pub fn compare(a: &[u8], b: &[u8]) -> Option<Difference> {
    compare_with(a, b, &|_, _| false)
}

/// [`compare`], with the note-offs of track `k` at tick `t` left out of both files where
/// `free(k, t)`: where only how long the notes there sound may differ.
pub fn compare_with(a: &[u8], b: &[u8], free: &dyn Fn(usize, u64) -> bool) -> Option<Difference> {
    let unreadable = Difference {
        track: 0,
        tick: 0,
        what: "unreadable",
    };
    let (Some(fa), Some(fb)) = (decode(a), decode(b)) else {
        return Some(unreadable);
    };
    if fa.division != fb.division || fa.tracks.len() != fb.tracks.len() {
        return Some(Difference {
            track: 0,
            tick: 0,
            what: "tracks",
        });
    }
    for (k, (ta, tb)) in fa.tracks.iter().zip(&fb.tracks).enumerate() {
        let keep = |t: &Vec<(u64, Ev)>| -> Vec<(u64, Ev)> {
            t.iter()
                .filter(|(tick, e)| !(matches!(e, Ev::NoteOff { .. }) && free(k, *tick)))
                .cloned()
                .collect()
        };
        let (ca, cb) = (canonical(&keep(ta)), canonical(&keep(tb)));
        let n = ca.len().max(cb.len());
        for i in 0..n {
            let (x, y) = (ca.get(i), cb.get(i));
            if x == y {
                continue;
            }
            let tick = match (x, y) {
                (Some(x), Some(y)) => x.0.min(y.0),
                (Some(x), None) | (None, Some(x)) => x.0,
                (None, None) => 0,
            };
            let what = match (x, y) {
                (Some(x), Some(y)) if x.0 == y.0 && same_tick_multiset(&ca, &cb, x.0) => "order",
                (Some(x), Some(y)) => {
                    // The event at the earlier tick names the difference.
                    let e = if x.0 <= y.0 { &x.1 } else { &y.1 };
                    e.word()
                }
                (Some(x), None) | (None, Some(x)) => x.1.word(),
                (None, None) => "end",
            };
            return Some(Difference {
                track: k,
                tick,
                what,
            });
        }
    }
    None
}

/// A decoded event, without the parts that do not sound (see the module documentation).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Ev {
    NoteOff {
        ch: u8,
        key: u8,
    },
    NoteOn {
        ch: u8,
        key: u8,
        vel: u8,
    },
    Control {
        ch: u8,
        cc: u8,
        val: u8,
    },
    Program {
        ch: u8,
        prog: u8,
    },
    Bend {
        ch: u8,
        val: u16,
    },
    /// Poly and channel pressure.
    Pressure {
        status: u8,
        data: Vec<u8>,
    },
    Sysex(Vec<u8>),
    Tempo(Vec<u8>),
    Meter(Vec<u8>),
    Key(Vec<u8>),
    /// Other non-text meta events (port, channel prefix, sequencer data).
    Meta(u8, Vec<u8>),
    End,
}

impl Ev {
    fn word(&self) -> &'static str {
        match self {
            Ev::NoteOff { .. } | Ev::NoteOn { .. } => "note",
            Ev::Control { .. } => "controller",
            Ev::Program { .. } => "program",
            Ev::Bend { .. } => "bend",
            Ev::Pressure { .. } => "channel",
            Ev::Sysex(_) => "sysex",
            Ev::Tempo(_) => "tempo",
            Ev::Meter(_) => "meter",
            Ev::Key(_) => "key",
            Ev::Meta(..) => "meta",
            Ev::End => "end",
        }
    }

    /// 1 for note-ons, 2 for note-offs: runs of these compare sorted.
    fn run(&self) -> u8 {
        match self {
            Ev::NoteOn { .. } => 1,
            Ev::NoteOff { .. } => 2,
            _ => 0,
        }
    }
}

struct File {
    division: u16,
    tracks: Vec<Vec<(u64, Ev)>>,
}

fn be32(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(d.get(at..at + 4)?.try_into().ok()?))
}

fn be16(d: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(d.get(at..at + 2)?.try_into().ok()?))
}

fn vlq(d: &[u8], i: &mut usize) -> Option<u64> {
    let mut v = 0u64;
    for _ in 0..4 {
        let b = *d.get(*i)?;
        *i += 1;
        v = (v << 7) | u64::from(b & 0x7f);
        if b < 0x80 {
            return Some(v);
        }
    }
    None
}

fn decode(d: &[u8]) -> Option<File> {
    if d.get(0..4)? != b"MThd" {
        return None;
    }
    let hlen = be32(d, 4)? as usize;
    let ntrks = be16(d, 10)?;
    let division = be16(d, 12)?;
    let mut at = 8usize.checked_add(hlen)?;
    let mut tracks = Vec::new();
    while tracks.len() < usize::from(ntrks) {
        let id = d.get(at..at + 4)?;
        let len = be32(d, at + 4)? as usize;
        let body = d.get(at + 8..(at + 8).checked_add(len)?)?;
        at = at + 8 + len;
        if id == b"MTrk" {
            tracks.push(track(body)?);
        }
    }
    Some(File { division, tracks })
}

fn track(d: &[u8]) -> Option<Vec<(u64, Ev)>> {
    let mut out = Vec::new();
    let mut i = 0;
    let mut tick = 0u64;
    let mut status: Option<u8> = None;
    while i < d.len() {
        tick = tick.checked_add(vlq(d, &mut i)?)?;
        let mut b = *d.get(i)?;
        if b >= 0x80 {
            i += 1;
        } else {
            // Running status: the data byte belongs to the last channel message.
            b = status?;
        }
        match b {
            0xff => {
                let kind = *d.get(i)?;
                i += 1;
                let len = vlq(d, &mut i)? as usize;
                let data = d.get(i..i.checked_add(len)?)?.to_vec();
                i += len;
                match kind {
                    0x01..=0x0f => {}
                    0x2f => {
                        out.push((tick, Ev::End));
                        break;
                    }
                    0x51 => out.push((tick, Ev::Tempo(data))),
                    0x58 => out.push((tick, Ev::Meter(data))),
                    // C major at the start is what a player assumes without one: a written
                    // `\key c \major` there (strict assembly heads) sounds the same.
                    0x59 if tick == 0 && data == [0, 0] => {}
                    0x59 => out.push((tick, Ev::Key(data))),
                    k => out.push((tick, Ev::Meta(k, data))),
                }
                status = None;
            }
            0xf0 | 0xf7 => {
                let len = vlq(d, &mut i)? as usize;
                out.push((tick, Ev::Sysex(d.get(i..i.checked_add(len)?)?.to_vec())));
                i += len;
                status = None;
            }
            0x80..=0xef => {
                status = Some(b);
                let ch = b & 0x0f;
                let n = if matches!(b & 0xf0, 0xc0 | 0xd0) {
                    1
                } else {
                    2
                };
                let data = d.get(i..i + n)?;
                i += n;
                out.push((
                    tick,
                    match (b & 0xf0, data) {
                        (0x80, [key, _]) => Ev::NoteOff { ch, key: *key },
                        (0x90, [key, 0]) => Ev::NoteOff { ch, key: *key },
                        (0x90, [key, vel]) => Ev::NoteOn {
                            ch,
                            key: *key,
                            vel: *vel,
                        },
                        (0xb0, [cc, val]) => Ev::Control {
                            ch,
                            cc: *cc,
                            val: *val,
                        },
                        (0xc0, [prog]) => Ev::Program { ch, prog: *prog },
                        (0xe0, [lo, hi]) => Ev::Bend {
                            ch,
                            val: u16::from(*lo) | (u16::from(*hi) << 7),
                        },
                        _ => Ev::Pressure {
                            status: b,
                            data: data.to_vec(),
                        },
                    },
                ));
            }
            _ => return None,
        }
    }
    Some(out)
}

/// The track with each same-tick run of note-ons and of note-offs sorted.
fn canonical(t: &[(u64, Ev)]) -> Vec<(u64, Ev)> {
    let mut out = t.to_vec();
    let mut i = 0;
    while i < out.len() {
        let mut j = i + 1;
        let run = out[i].1.run();
        if run > 0 {
            while j < out.len() && out[j].0 == out[i].0 && out[j].1.run() == run {
                j += 1;
            }
            out[i..j].sort();
        }
        i = j;
    }
    out
}

/// Whether both tracks hold the same events at `tick`, in whatever order.
fn same_tick_multiset(a: &[(u64, Ev)], b: &[(u64, Ev)], tick: u64) -> bool {
    fn at(t: &[(u64, Ev)], tick: u64) -> Vec<&Ev> {
        let mut v: Vec<&Ev> = t.iter().filter(|e| e.0 == tick).map(|e| &e.1).collect();
        v.sort();
        v
    }
    at(a, tick) == at(b, tick)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A format-1 file of `tracks`, each a list of (delta, bytes).
    fn smf(tracks: &[&[(u8, &[u8])]]) -> Vec<u8> {
        let mut out = b"MThd\0\0\0\x06\0\x01".to_vec();
        out.extend_from_slice(&(tracks.len() as u16).to_be_bytes());
        out.extend_from_slice(&960u16.to_be_bytes());
        for t in tracks {
            let mut body = Vec::new();
            for (delta, bytes) in *t {
                body.push(*delta);
                body.extend_from_slice(bytes);
            }
            body.extend_from_slice(&[0, 0xff, 0x2f, 0]);
            out.extend_from_slice(b"MTrk");
            out.extend_from_slice(&(body.len() as u32).to_be_bytes());
            out.extend_from_slice(&body);
        }
        out
    }

    #[test]
    fn equal_files_and_ignored_parts() {
        let a = smf(&[&[
            (0, &[0xff, 0x03, 2, b'v', b'n']),
            (0, &[0x90, 60, 80]),
            (10, &[0x80, 60, 64]),
        ]]);
        // another name, a note-on with velocity 0 as the note-off, running status
        let b = smf(&[&[
            (0, &[0xff, 0x03, 1, b'x']),
            (0, &[0x90, 60, 80]),
            (10, &[60, 0]),
        ]]);
        assert_eq!(compare(&a, &b), None);
    }

    #[test]
    fn notes_at_one_tick_compare_as_a_set() {
        let a = smf(&[&[(0, &[0x90, 60, 80]), (0, &[0x90, 64, 80])]]);
        let b = smf(&[&[(0, &[0x90, 64, 80]), (0, &[0x90, 60, 80])]]);
        assert_eq!(compare(&a, &b), None);
    }

    #[test]
    fn a_note_off_after_the_pedal_is_an_order_difference() {
        let a = smf(&[&[
            (5, &[0x80, 55, 64]),
            (0, &[0xb0, 64, 0]),
            (0, &[0xb0, 64, 127]),
        ]]);
        let b = smf(&[&[
            (5, &[0xb0, 64, 0]),
            (0, &[0xb0, 64, 127]),
            (0, &[0x80, 55, 64]),
        ]]);
        assert_eq!(
            compare(&a, &b),
            Some(Difference {
                track: 0,
                tick: 5,
                what: "order"
            })
        );
    }

    #[test]
    fn differences_are_named() {
        let base = smf(&[
            &[(0, &[0xff, 0x51, 3, 7, 0xa1, 0x20])],
            &[(0, &[0xc0, 40]), (0, &[0x90, 60, 80])],
        ]);
        let tempo = smf(&[
            &[(0, &[0xff, 0x51, 3, 7, 0xa1, 0x21])],
            &[(0, &[0xc0, 40]), (0, &[0x90, 60, 80])],
        ]);
        let velocity = smf(&[
            &[(0, &[0xff, 0x51, 3, 7, 0xa1, 0x20])],
            &[(0, &[0xc0, 40]), (0, &[0x90, 60, 81])],
        ]);
        let program = smf(&[
            &[(0, &[0xff, 0x51, 3, 7, 0xa1, 0x20])],
            &[(0, &[0xc0, 41]), (0, &[0x90, 60, 80])],
        ]);
        let later = smf(&[
            &[(0, &[0xff, 0x51, 3, 7, 0xa1, 0x20])],
            &[(0, &[0xc0, 40]), (1, &[0x90, 60, 80])],
        ]);
        let what = |b: &[u8]| compare(&base, b).map(|d| (d.track, d.what));
        assert_eq!(what(&tempo), Some((0, "tempo")));
        assert_eq!(what(&velocity), Some((1, "note")));
        assert_eq!(what(&program), Some((1, "program")));
        assert_eq!(what(&later), Some((1, "note")));
        assert_eq!(compare(&base, &smf(&[&[]])).map(|d| d.what), Some("tracks"));
        assert_eq!(compare(&base, b"MThd").map(|d| d.what), Some("unreadable"));
    }
}
