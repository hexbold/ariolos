//! Shared by the command tests: running the binary, reading its replies, and building small
//! Standard MIDI Files.
#![allow(dead_code)]

use std::io::Write;
use std::process::{Command, Stdio};

use serde_json::Value;

/// Runs `ariolos` with `args` and `input` on stdin: exit code, stdout, stderr.
pub fn run(args: &[&str], input: &[u8]) -> (i32, Vec<u8>, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_ariolos"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn ariolos");
    // A refusal may exit before reading everything.
    let _ = child.stdin.take().unwrap().write_all(input);
    let out = child.wait_with_output().unwrap();
    (
        out.status.code().unwrap_or(-1),
        out.stdout,
        String::from_utf8(out.stderr).unwrap(),
    )
}

/// [`run`] with stdout as text.
pub fn run_text(args: &[&str], input: &[u8]) -> (i32, String, String) {
    let (code, stdout, stderr) = run(args, input);
    (code, String::from_utf8(stdout).unwrap(), stderr)
}

/// The reply, checked to be exactly one line of compact JSON with sorted keys everywhere.
pub fn reply(stdout: &str) -> Value {
    let line = stdout.strip_suffix('\n').expect("a trailing newline");
    assert!(!line.contains('\n'));
    let mut v: Value = serde_json::from_str(line).unwrap();
    fn sort(v: &mut Value) {
        match v {
            Value::Object(m) => {
                m.sort_keys();
                m.values_mut().for_each(sort);
            }
            Value::Array(a) => a.iter_mut().for_each(sort),
            _ => {}
        }
    }
    sort(&mut v);
    assert_eq!(serde_json::to_string(&v).unwrap(), line, "not canonical");
    v
}

pub fn keys(v: &Value) -> Vec<&str> {
    v.as_object().unwrap().keys().map(String::as_str).collect()
}

/// The usage line every unknown argument shape prints, with exit 2.
pub const USAGE: &str = "Usage: ariolos score ";

/// A strict score for violin and piano, four bars.
pub const DUO: &str = include_str!("../fixtures/duo.ly");

/// A MusicXML score: a clarinet in B flat, a piano on two staves and a triangle, two bars,
/// with a chord symbol and a figured bass.
pub const TRIO_XML: &[u8] = include_bytes!("../fixtures/trio.musicxml");

/// One track of a Standard MIDI File: events at absolute ticks, kept in the order given
/// within a tick.
#[derive(Clone, Default)]
pub struct Track(Vec<(u64, Vec<u8>)>);

impl Track {
    pub fn new() -> Self {
        Self::default()
    }

    fn event(mut self, tick: u64, bytes: Vec<u8>) -> Self {
        self.0.push((tick, bytes));
        self
    }

    fn meta(self, tick: u64, kind: u8, data: &[u8]) -> Self {
        let mut bytes = vec![0xff, kind];
        bytes.extend(variable_length(data.len() as u64));
        bytes.extend_from_slice(data);
        self.event(tick, bytes)
    }

    /// The track name.
    pub fn name(self, text: &str) -> Self {
        self.meta(0, 0x03, text.as_bytes())
    }

    /// A tempo in quarter notes per minute.
    pub fn tempo(self, tick: u64, bpm: u32) -> Self {
        let micros = 60_000_000 / bpm;
        self.meta(tick, 0x51, &micros.to_be_bytes()[1..])
    }

    /// A time signature; the denominator is a power of two.
    pub fn time_signature(self, tick: u64, numerator: u8, denominator: u8) -> Self {
        let power = denominator.trailing_zeros() as u8;
        self.meta(tick, 0x58, &[numerator, power, 24, 8])
    }

    /// A key signature: sharps (negative: flats) and the mode.
    pub fn key_signature(self, tick: u64, fifths: i8, minor: bool) -> Self {
        self.meta(tick, 0x59, &[fifths as u8, u8::from(minor)])
    }

    pub fn program(self, tick: u64, channel: u8, program: u8) -> Self {
        self.event(tick, vec![0xc0 | channel, program])
    }

    /// A note of `length` ticks.
    pub fn note(self, tick: u64, length: u64, channel: u8, key: u8, velocity: u8) -> Self {
        self.event(tick, vec![0x90 | channel, key, velocity])
            .event(tick + length, vec![0x80 | channel, key, 0])
    }

    fn chunk(&self) -> Vec<u8> {
        let mut events = self.0.clone();
        events.sort_by_key(|(tick, _)| *tick);
        let (mut body, mut at) = (Vec::new(), 0);
        for (tick, bytes) in events {
            body.extend(variable_length(tick - at));
            body.extend(bytes);
            at = tick;
        }
        body.extend([0x00, 0xff, 0x2f, 0x00]);
        let mut out = b"MTrk".to_vec();
        out.extend((body.len() as u32).to_be_bytes());
        out.extend(body);
        out
    }
}

fn variable_length(mut value: u64) -> Vec<u8> {
    let mut bytes = vec![(value & 0x7f) as u8];
    value >>= 7;
    while value > 0 {
        bytes.insert(0, 0x80 | (value & 0x7f) as u8);
        value >>= 7;
    }
    bytes
}

/// A Standard MIDI File of `format` with `ppq` ticks per quarter note.
pub fn smf(format: u16, ppq: u16, tracks: &[Track]) -> Vec<u8> {
    let mut out = b"MThd".to_vec();
    out.extend(6u32.to_be_bytes());
    out.extend(format.to_be_bytes());
    out.extend((tracks.len() as u16).to_be_bytes());
    out.extend(ppq.to_be_bytes());
    for track in tracks {
        out.extend(track.chunk());
    }
    out
}

/// The file inside a RIFF RMID container: `RIFF` size `RMID` `data` size, the file, and a pad
/// byte when its length is odd.
pub fn rmid(smf: &[u8]) -> Vec<u8> {
    let mut data = b"RMIDdata".to_vec();
    data.extend((smf.len() as u32).to_le_bytes());
    data.extend_from_slice(smf);
    data.resize(data.len() + smf.len() % 2, 0);
    let mut out = b"RIFF".to_vec();
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(data);
    out
}

/// The file as the data fork of a MacBinary II container: a 128-byte header (a name, the fork
/// length at offset 83, the version bytes at 122 and 123), the fork padded to 128 bytes.
pub fn macbinary(smf: &[u8]) -> Vec<u8> {
    let name = b"song.mid";
    let mut out = vec![0u8; 128];
    out[1] = name.len() as u8;
    out[2..2 + name.len()].copy_from_slice(name);
    out[65..69].copy_from_slice(b"Midi");
    out[69..73].copy_from_slice(b"Midi");
    out[83..87].copy_from_slice(&(smf.len() as u32).to_be_bytes());
    out[122] = 129;
    out[123] = 129;
    out.extend_from_slice(smf);
    out.resize(out.len() + (128 - smf.len() % 128) % 128, 0);
    out
}
