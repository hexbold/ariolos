//! The mixer. A plan is little-endian: `AOS1`, the number of frames, the number of samples;
//! then per sample its length in bytes, its number of voices, a mono Ogg Vorbis stream and the
//! voices. A voice is eight `u32` ([`Voice`]) and its segments, each `u32` and three `f32`
//! ([`Segment`]). All positions are frames of the output, except those within a sample.

use std::io::{Cursor, ErrorKind, Read};

use lewton::{inside_ogg::OggStreamReader, samples::InterleavedSamples};

use crate::{Invalid, MAX_FRAMES};

/// Sample streams the bank has.
const MAX_GROUPS: u32 = 2194;
const MAX_STREAM: u32 = 262_144;
const MAX_VOICES: u32 = 500_000;
const MAX_SEGMENTS: u32 = 100_000;
/// Decoded length of one sample.
const MAX_SAMPLE: usize = 1 << 20;
/// Level of the loudest moment, and the peak below which a quiet piece is not raised further.
const LOUDEST: f32 = 31_000.0;
const QUIETEST_PEAK: f32 = 0.5;

struct Voice {
    start: usize,
    end: usize,
    release: usize,
    attack: usize,
    offset: u32,
    /// The loop within the sample, from `first` up to `limit`; none when `first >= limit`.
    first: usize,
    limit: usize,
    segments: u32,
}

/// The controls up to the frame `through`.
struct Segment {
    through: usize,
    step: f32,
    left: f32,
    right: f32,
}

struct Plan<R>(R);

impl<R: Read> Plan<R> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N], Invalid> {
        let mut bytes = [0; N];
        self.0.read_exact(&mut bytes).map_err(|_| Invalid)?;
        Ok(bytes)
    }

    fn int(&mut self) -> Result<u32, Invalid> {
        self.take().map(u32::from_le_bytes)
    }

    fn at(&mut self) -> Result<usize, Invalid> {
        self.int().map(|n| n as usize)
    }

    fn float(&mut self) -> Result<f32, Invalid> {
        self.take().map(f32::from_le_bytes)
    }

    fn voice(&mut self) -> Result<Voice, Invalid> {
        Ok(Voice {
            start: self.at()?,
            end: self.at()?,
            release: self.at()?,
            attack: self.at()?,
            offset: self.int()?,
            first: self.at()?,
            limit: self.at()?,
            segments: self.int()?,
        })
    }

    fn segment(&mut self) -> Result<Segment, Invalid> {
        Ok(Segment {
            through: self.at()?,
            step: self.float()?,
            left: self.float()?,
            right: self.float()?,
        })
    }

    fn finished(&mut self) -> bool {
        loop {
            match self.0.read(&mut [0]) {
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                result => return matches!(result, Ok(0)),
            }
        }
    }
}

fn check(ok: bool) -> Result<(), Invalid> {
    ok.then_some(()).ok_or(Invalid)
}

fn decode(stream: Vec<u8>) -> Result<Vec<f32>, Invalid> {
    let mut reader = OggStreamReader::new(Cursor::new(stream)).map_err(|_| Invalid)?;
    check(reader.ident_hdr.audio_channels == 1)?;
    let mut pcm = Vec::new();
    while let Some(packet) = reader
        .read_dec_packet_generic::<InterleavedSamples<f32>>()
        .map_err(|_| Invalid)?
    {
        pcm.extend(packet.samples);
        check(pcm.len() < MAX_SAMPLE)?;
    }
    // The last packet is padded. The stream's final position says how long the sample is.
    if let Some(length) = reader.get_last_absgp() {
        pcm.truncate(usize::try_from(length).map_err(|_| Invalid)?);
    }
    check(!pcm.is_empty())?;
    Ok(pcm)
}

/// Cubic interpolation, across the end of a loop with the loop's first samples.
fn interpolate(pcm: &[f32], pos: f64, first: usize, limit: usize, looped: bool) -> f32 {
    let i = pos as usize;
    let after = |n: usize| match n + 1 {
        next if next < limit => next,
        _ if looped => first,
        _ => n,
    };
    let next = after(i);
    let last = if looped || next != i { after(next) } else { i };
    let (a, b, c, d) = (pcm[i.saturating_sub(1)], pcm[i], pcm[next], pcm[last]);
    let t = (pos - i as f64) as f32;
    b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)))
}

fn play<R: Read>(out: &mut [f32], pcm: &[f32], plan: &mut Plan<R>) -> Result<(), Invalid> {
    let frames = out.len() / 2;
    let v = plan.voice()?;
    check(v.start < v.end && v.end <= frames)?;
    check(v.release > 0 && v.release <= frames - v.end && v.attack > 0)?;
    check(v.segments > 0 && v.segments <= MAX_SEGMENTS)?;
    let stop = v.end + v.release;
    let looped = v.first < v.limit && v.first < pcm.len();
    let limit = if looped {
        v.limit.min(pcm.len())
    } else {
        pcm.len()
    };
    let fade = (-12.0 / v.release as f32).exp();
    let mut frame = v.start;
    let mut pos = f64::from(v.offset);
    let mut envelope = 0.0_f32;
    for _ in 0..v.segments {
        let control = plan.segment()?;
        check(control.through >= frame && control.through <= stop)?;
        check(control.step > 0.0 && control.step < 65_536.0)?;
        check((0.0..=16.0).contains(&control.left) && (0.0..=16.0).contains(&control.right))?;
        for at in frame..control.through {
            if pos >= limit as f64 {
                if !looped {
                    break;
                }
                pos = v.first as f64 + (pos - v.first as f64) % (limit - v.first) as f64;
            }
            if at >= v.end {
                envelope *= fade;
            } else if at - v.start < v.attack {
                envelope = (at - v.start + 1) as f32 / v.attack as f32;
            }
            let sample = interpolate(pcm, pos, v.first, limit, looped) * envelope;
            out[2 * at] += sample * control.left;
            out[2 * at + 1] += sample * control.right;
            pos += f64::from(control.step);
        }
        frame = control.through;
    }
    check(frame == stop)
}

/// Plays the plan and returns its samples, in the format of [`crate::RATE`].
pub fn mix(plan: impl Read) -> Result<Vec<u8>, Invalid> {
    let mut plan = Plan(plan);
    check(plan.take()? == *b"AOS1")?;
    let (frames, groups) = (plan.at()?, plan.int()?);
    check(frames > 0 && frames <= MAX_FRAMES && groups <= MAX_GROUPS)?;
    let mut out = vec![0.0_f32; frames * 2];
    for _ in 0..groups {
        let (size, voices) = (plan.int()?, plan.int()?);
        check((32..=MAX_STREAM).contains(&size) && (1..=MAX_VOICES).contains(&voices))?;
        let mut stream = vec![0; size as usize];
        plan.0.read_exact(&mut stream).map_err(|_| Invalid)?;
        let pcm = decode(stream)?;
        for _ in 0..voices {
            play(&mut out, &pcm, &mut plan)?;
        }
    }
    check(plan.finished() && out.iter().all(|x| x.is_finite()))?;
    // One gain for both channels and the whole piece keeps its dynamics.
    let peak = out.iter().fold(QUIETEST_PEAK, |peak, x| peak.max(x.abs()));
    let scale = LOUDEST / peak;
    Ok(out
        .iter()
        .flat_map(|x| ((x * scale).round_ties_even() as i16).to_le_bytes())
        .collect())
}
