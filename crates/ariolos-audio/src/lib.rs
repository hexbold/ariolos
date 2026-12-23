//! Audio export without outside programs: [`mix`] plays a prepared plan of samples and voices,
//! [`mp3`] encodes its result.
//!
//! Studio reads the MIDI file and the sound bank and decides which sample plays when, at which
//! speed and level (`studio/engine-synth.cjs`), with the code its live player uses. This crate
//! decodes the samples and adds them up. It opens no file, device or connection.

mod mix;

pub use mix::mix;

/// Samples per second of everything here, in two channels of signed 16-bit little-endian.
pub const RATE: u32 = 44_100;
/// The longest render: 128 MiB as a WAV file, about 12 minutes.
pub const MAX_FRAMES: usize = (128 * 1024 * 1024 - 44) / 4;
/// The MP3 bitrate in kbit/s.
pub const MP3_KBPS: u32 = 256;

/// The plan or the audio is damaged, incomplete or beyond a limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Invalid;

/// Encodes stereo samples as an MP3 file of constant bitrate. Its first frame tells players the
/// exact length, so that no silence is added at either end.
pub fn mp3(pcm: &[u8]) -> Result<Vec<u8>, Invalid> {
    if pcm.is_empty() || pcm.len() % 4 != 0 || pcm.len() / 4 > MAX_FRAMES {
        return Err(Invalid);
    }
    let mut encoder = rusty_mp3::Mp3Encoder::new(rusty_mp3::Mp3EncoderConfig {
        bitrate_kbps: MP3_KBPS,
        vbr_quality: None,
    });
    encoder.push_pcm_s16le(pcm, 2, RATE).map_err(|_| Invalid)?;
    encoder.finish();
    let seconds = pcm.len() / 4 / RATE as usize + 1;
    let mut out = Vec::with_capacity(seconds * MP3_KBPS as usize * 125);
    loop {
        match encoder.next_packet() {
            Ok(packet) => out.extend_from_slice(&packet),
            Err(rusty_mp3::Error::Eof | rusty_mp3::Error::Again) => return Ok(out),
            Err(_) => return Err(Invalid),
        }
    }
}
