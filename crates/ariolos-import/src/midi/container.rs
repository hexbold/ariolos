//! Wrapped files: RIFF RMID and MacBinary unwrapped to the Standard MIDI File inside,
//! `SMF2CLIP` (MIDI 2.0 clip files) recognised and refused with its reason, and the content
//! sniff for `--sniff`.
//!
//! Input: the file bytes. Output: the bytes of the Standard MIDI File, or `bad_file` /
//! `too_large`. The plain `MThd` case needs no unwrapping and is the common one.
//!
//! Nothing here reads the SMF itself; `smf` checks the header. A wrapper is recognised by its
//! fixed bytes only, so a text file or a WAVE file stays `bad_file`.

use crate::failure::{FailureCode, ImportFailure};
use crate::MAX_INPUT_BYTES;

/// How the file reached us.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Wrapper {
    /// The bytes are the SMF.
    None,
    /// RIFF `RMID` (`.rmi`): the SMF is the `data` chunk.
    Rmid,
    /// MacBinary I/II/III: the SMF is the data fork after the 128-byte header.
    MacBinary,
}

/// The SMF inside a file and how it was wrapped.
#[derive(Debug, Clone, Copy)]
pub(super) struct Unwrapped<'a> {
    pub smf: &'a [u8],
    pub wrapper: Wrapper,
}

const SMF2CLIP: &[u8] = b"SMF2CLIP";
const MACBINARY_HEADER: usize = 128;

fn bad(detail: &str) -> ImportFailure {
    ImportFailure::new(FailureCode::BadFile, detail)
}

/// The SMF inside `data`.
///
/// - Over [`MAX_INPUT_BYTES`] (64 MiB): `too_large`.
/// - `MThd` first: the bytes themselves.
/// - `SMF2CLIP` first: `bad_file` with the reason (MIDI 2.0 clip files).
/// - `RIFF` .. `RMID`: the `data` chunk, which must start with `MThd`.
/// - MacBinary (zero bytes at 0, 74 and 82, a name length of 1..=63 at byte 1 and `MThd` at
///   offset 128): the data fork, as far as the header's length (offset 83) is consistent,
///   else the rest of the file.
/// - Anything else: `bad_file`.
pub(super) fn unwrap(data: &[u8]) -> Result<Unwrapped<'_>, ImportFailure> {
    if data.len() > MAX_INPUT_BYTES {
        return Err(ImportFailure::new(
            FailureCode::TooLarge,
            "the MIDI file is larger than 64 MiB",
        ));
    }
    if data.starts_with(b"MThd") {
        return Ok(Unwrapped {
            smf: data,
            wrapper: Wrapper::None,
        });
    }
    if data.starts_with(SMF2CLIP) {
        return Err(bad("MIDI 2.0 clip files (SMF2CLIP) are not supported"));
    }
    if is_rmid(data) {
        return rmid_payload(data).map(|smf| Unwrapped {
            smf,
            wrapper: Wrapper::Rmid,
        });
    }
    if is_macbinary(data) {
        return Ok(Unwrapped {
            smf: macbinary_fork(data),
            wrapper: Wrapper::MacBinary,
        });
    }
    Err(bad("not a MIDI file"))
}

/// Whether the content is a MIDI file the importer can open: a plain SMF, RIFF RMID,
/// MacBinary-wrapped SMF, or a MIDI 2.0 clip file (recognised so that the import can refuse it
/// with its reason instead of answering "not MIDI"). The `--sniff` answer `midi`.
pub fn sniff_midi(data: &[u8]) -> bool {
    data.starts_with(b"MThd") || data.starts_with(SMF2CLIP) || is_rmid(data) || is_macbinary(data)
}

/// `RIFF` size `RMID`.
fn is_rmid(data: &[u8]) -> bool {
    data.len() >= 12 && &data[..4] == b"RIFF" && &data[8..12] == b"RMID"
}

/// The `data` chunk of an RMID file, clipped to the file. Sub-chunks are `id`, little-endian
/// length, body, and a pad byte when the length is odd; the RIFF size itself is not trusted.
fn rmid_payload(data: &[u8]) -> Result<&[u8], ImportFailure> {
    let mut pos = 12usize;
    while let Some(head) = data.get(pos..pos.saturating_add(8)) {
        let len = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
        let body = pos + 8;
        if &head[..4] == b"data" {
            let end = body.saturating_add(len).min(data.len());
            let payload = &data[body.min(data.len())..end];
            return if payload.starts_with(b"MThd") {
                Ok(payload)
            } else {
                Err(bad("the RMID file holds no MIDI data"))
            };
        }
        pos = body.saturating_add(len).saturating_add(len & 1);
    }
    Err(bad("the RMID file holds no MIDI data"))
}

/// The fixed bytes of a MacBinary header in front of an SMF.
fn is_macbinary(data: &[u8]) -> bool {
    data.len() >= MACBINARY_HEADER + 4
        && data[0] == 0
        && (1..=63).contains(&data[1])
        && data[74] == 0
        && data[82] == 0
        && &data[MACBINARY_HEADER..MACBINARY_HEADER + 4] == b"MThd"
}

/// The data fork: from byte 128 for the length at offset 83 when it holds a header at least and
/// fits the file, else the rest of the file (a wrong length must not cut the music).
fn macbinary_fork(data: &[u8]) -> &[u8] {
    let rest = &data[MACBINARY_HEADER..];
    let len = u32::from_be_bytes([data[83], data[84], data[85], data[86]]) as usize;
    if len >= 14 && len <= rest.len() {
        &rest[..len]
    } else {
        rest
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_smf::{macbinary, rmid, smf2clip, Smf, Track};
    use super::*;

    fn small() -> Vec<u8> {
        Smf::format0(480)
            .track(Track::new().note(0, 480, 0, 60, 80))
            .bytes()
    }

    #[test]
    fn a_plain_file_is_its_own_smf() {
        let bytes = small();
        let got = unwrap(&bytes).unwrap();
        assert_eq!(got.smf, &bytes[..]);
        assert_eq!(got.wrapper, Wrapper::None);
    }

    #[test]
    fn rmid_is_unwrapped_to_the_data_chunk() {
        let bytes = small();
        let wrapped = rmid(&bytes);
        let got = unwrap(&wrapped).unwrap();
        assert_eq!(got.wrapper, Wrapper::Rmid);
        assert_eq!(got.smf, &bytes[..]);
        assert!(sniff_midi(&wrapped));
        // an odd-length SMF gets a pad byte that is not part of the payload
        let mut odd = bytes.clone();
        odd.push(0);
        let wrapped = rmid(&odd);
        assert_eq!(unwrap(&wrapped).unwrap().smf, &odd[..]);
    }

    #[test]
    fn rmid_skips_other_chunks_and_clips_a_wrong_size() {
        let bytes = small();
        // a LIST chunk (odd length, padded) in front of the data chunk
        let mut body = b"RMID".to_vec();
        body.extend_from_slice(b"LIST");
        body.extend_from_slice(&3u32.to_le_bytes());
        body.extend_from_slice(&[1, 2, 3, 0]);
        body.extend_from_slice(b"data");
        // a data length beyond the file is clipped
        body.extend_from_slice(&(bytes.len() as u32 + 1000).to_le_bytes());
        body.extend_from_slice(&bytes);
        let mut file = b"RIFF".to_vec();
        file.extend_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
        file.extend(body);
        let got = unwrap(&file).unwrap();
        assert_eq!(got.smf, &bytes[..]);
    }

    #[test]
    fn rmid_without_midi_data_is_bad_file() {
        let mut file = b"RIFF".to_vec();
        file.extend_from_slice(&12u32.to_le_bytes());
        file.extend_from_slice(b"RMID");
        assert_eq!(unwrap(&file).unwrap_err().code, FailureCode::BadFile);
        let mut text = b"RIFF".to_vec();
        text.extend_from_slice(&20u32.to_le_bytes());
        text.extend_from_slice(b"RMIDdata");
        text.extend_from_slice(&4u32.to_le_bytes());
        text.extend_from_slice(b"nope");
        assert_eq!(unwrap(&text).unwrap_err().code, FailureCode::BadFile);
    }

    #[test]
    fn a_wave_file_is_not_midi() {
        let mut wav = b"RIFF".to_vec();
        wav.extend_from_slice(&36u32.to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.resize(44, 0);
        assert_eq!(unwrap(&wav).unwrap_err().code, FailureCode::BadFile);
        assert!(!sniff_midi(&wav));
    }

    #[test]
    fn macbinary_is_unwrapped_to_the_data_fork() {
        let bytes = small();
        let wrapped = macbinary(&bytes);
        let got = unwrap(&wrapped).unwrap();
        assert_eq!(got.wrapper, Wrapper::MacBinary);
        assert_eq!(got.smf, &bytes[..]);
        assert!(sniff_midi(&wrapped));
    }

    #[test]
    fn a_wrong_macbinary_fork_length_does_not_cut_the_music() {
        let bytes = small();
        for wrong in [0u32, 5, 0xFFFF_FFFF] {
            let mut wrapped = macbinary(&bytes);
            wrapped[83..87].copy_from_slice(&wrong.to_be_bytes());
            let got = unwrap(&wrapped).unwrap();
            assert!(got.smf.starts_with(&bytes), "length {wrong}");
        }
    }

    #[test]
    fn macbinary_needs_its_fixed_bytes() {
        let bytes = small();
        let ok = macbinary(&bytes);
        for (at, value) in [(0usize, 1u8), (1, 0), (1, 64), (74, 1), (82, 1)] {
            let mut broken = ok.clone();
            broken[at] = value;
            assert!(unwrap(&broken).is_err(), "byte {at} = {value}");
            assert!(!sniff_midi(&broken));
        }
    }

    #[test]
    fn midi_2_clip_files_are_refused_with_their_reason() {
        let err = unwrap(&smf2clip()).unwrap_err();
        assert_eq!(err.code, FailureCode::BadFile);
        assert!(err.detail.contains("MIDI 2.0"), "{}", err.detail);
        // recognised as MIDI by the sniff, so the import can say why it refuses
        assert!(sniff_midi(&smf2clip()));
    }

    #[test]
    fn other_bytes_are_not_midi() {
        for data in [
            &b""[..],
            b"MTh",
            b"<score-partwise/>",
            b"PK\x03\x04",
            &[0u8; 300],
        ] {
            assert_eq!(unwrap(data).unwrap_err().code, FailureCode::BadFile);
            assert!(!sniff_midi(data));
        }
    }

    #[test]
    fn the_size_limit_is_64_mib_inclusive() {
        let mut at = small();
        at.resize(MAX_INPUT_BYTES, 0);
        assert!(unwrap(&at).is_ok());
        at.push(0);
        assert_eq!(unwrap(&at).unwrap_err().code, FailureCode::TooLarge);
    }
}
