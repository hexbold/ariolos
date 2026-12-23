//! The mixer and the MP3 encoder, with a tenth of a second of a 440 Hz sine as the sample.

use ariolos_audio::{mix, mp3, Invalid, MAX_FRAMES, RATE};

const SINE: &[u8] = include_bytes!("fixtures/sine.ogg");
const LENGTH: usize = 4410;

/// One voice: its start, end, release, attack, offset, loop start and loop end, then its segments.
fn plan(frames: u32, voice: [u32; 7], segments: &[(u32, f32, f32, f32)]) -> Vec<u8> {
    let mut out = b"AOS1".to_vec();
    let ints = |out: &mut Vec<u8>, values: &[u32]| {
        out.extend(values.iter().flat_map(|v| v.to_le_bytes()));
    };
    ints(&mut out, &[frames, 1, SINE.len() as u32, 1]);
    out.extend_from_slice(SINE);
    ints(&mut out, &voice);
    ints(&mut out, &[segments.len() as u32]);
    for &(through, step, left, right) in segments {
        ints(
            &mut out,
            &[through, step.to_bits(), left.to_bits(), right.to_bits()],
        );
    }
    out
}

fn channel(pcm: &[u8], offset: usize) -> Vec<f64> {
    pcm.chunks_exact(4)
        .map(|f| f64::from(i16::from_le_bytes([f[offset], f[offset + 1]])))
        .collect()
}

fn peak(samples: &[f64]) -> f64 {
    samples.iter().fold(0.0, |peak, x| peak.max(x.abs()))
}

/// The frequency by its upward zero crossings.
fn pitch(samples: &[f64]) -> f64 {
    let up: Vec<_> = (1..samples.len())
        .filter(|&i| samples[i - 1] < 0.0 && samples[i] >= 0.0)
        .collect();
    f64::from(RATE) * (up.len() - 1) as f64 / (up[up.len() - 1] - up[0]) as f64
}

#[test]
fn a_voice_plays_at_its_place_speed_and_level() {
    let voice = [1000, 3000, 100, 10, 0, 0, 0];
    let pcm = mix(&plan(5000, voice, &[(3100, 1.5, 1.0, 0.25)])[..]).unwrap();
    assert_eq!(pcm.len(), 5000 * 4);
    let (left, right) = (channel(&pcm, 0), channel(&pcm, 2));
    assert_eq!(peak(&left[..1000]), 0.0);
    assert_eq!(peak(&left[3100..]), 0.0);
    assert!((pitch(&left[1100..3000]) - 660.0).abs() < 5.0);
    assert!((peak(&left) / peak(&right) - 4.0).abs() < 0.01);
    // The release fades out.
    assert!(peak(&left[3080..3100]) < peak(&left[2900..3000]) / 1000.0);
}

#[test]
fn a_sample_ends_at_its_stated_length_and_a_loop_goes_on() {
    let whole = [(20_100, 1.0, 1.0, 1.0)];
    let once = mix(&plan(20_100, [0, 20_000, 100, 1, 0, 0, 0], &whole)[..]).unwrap();
    let once = channel(&once, 0);
    assert_eq!(peak(&once[LENGTH..]), 0.0);
    assert!(peak(&once[LENGTH - 100..LENGTH]) > 10_000.0);
    // The loop of 1002 samples holds ten periods.
    let looped = mix(&plan(20_100, [0, 20_000, 100, 1, 0, 1000, 2002], &whole)[..]).unwrap();
    let looped = channel(&looped, 0);
    assert!(peak(&looped[19_000..20_000]) > 25_000.0);
    assert!((pitch(&looped[..20_000]) - 440.0).abs() < 3.0);
}

#[test]
fn quiet_music_stays_quiet_and_loud_music_does_not_clip() {
    let voice = [0, 4000, 100, 1, 0, 0, 0];
    let quiet = mix(&plan(4100, voice, &[(4100, 1.0, 0.01, 0.01)])[..]).unwrap();
    let loud = mix(&plan(4100, voice, &[(4100, 1.0, 16.0, 16.0)])[..]).unwrap();
    assert!((100.0..500.0).contains(&peak(&channel(&quiet, 0))));
    assert_eq!(peak(&channel(&loud, 0)), 31_000.0);
}

#[test]
fn a_damaged_plan_is_refused() {
    let voice = [0, 4000, 100, 1, 0, 0, 0];
    let good = plan(4100, voice, &[(4100, 1.0, 1.0, 1.0)]);
    assert!(mix(&good[..]).is_ok());
    for end in (0..good.len()).step_by(97) {
        assert_eq!(mix(&good[..end]), Err(Invalid), "cut at {end}");
    }
    assert_eq!(mix(&[&good[..], b"x"].concat()[..]), Err(Invalid));
    let too_long = plan(MAX_FRAMES as u32 + 1, voice, &[(4100, 1.0, 1.0, 1.0)]);
    assert_eq!(mix(&too_long[..]), Err(Invalid));
    for segment in [
        (4100, f32::NAN, 1.0, 1.0),
        (4100, 0.0, 1.0, 1.0),
        (4100, 1.0, -1.0, 1.0),
        (4100, 1.0, 1.0, f32::INFINITY),
        (4101, 1.0, 1.0, 1.0),
        (4099, 1.0, 1.0, 1.0),
    ] {
        assert_eq!(
            mix(&plan(4100, voice, &[segment])[..]),
            Err(Invalid),
            "{segment:?}"
        );
    }
    for voice in [
        [4000, 4000, 100, 1, 0, 0, 0],
        [0, 4001, 100, 1, 0, 0, 0],
        [0, 4000, 0, 1, 0, 0, 0],
        [0, 4000, u32::MAX, 1, 0, 0, 0],
        [0, 4000, 100, 0, 0, 0, 0],
    ] {
        let plan = plan(4100, voice, &[(4100, 1.0, 1.0, 1.0)]);
        assert_eq!(mix(&plan[..]), Err(Invalid), "{voice:?}");
    }
    // Damage inside the sample is refused or heard, but never a panic.
    for at in (16..20 + SINE.len()).step_by(11) {
        let mut bad = good.clone();
        bad[at] ^= 0x55;
        let _ = mix(&bad[..]);
    }
}

#[test]
fn an_mp3_file_holds_the_same_sound_at_the_same_length() {
    let frames = RATE as usize * 2 + 123;
    let wave = |i: usize, hz: f64| (hz * i as f64 * std::f64::consts::TAU / f64::from(RATE)).sin();
    let pcm: Vec<u8> = (0..frames)
        .flat_map(|i| {
            [
                (wave(i, 440.0) * 12_000.0) as i16,
                (wave(i, 660.0) * 6_000.0) as i16,
            ]
        })
        .flat_map(i16::to_le_bytes)
        .collect();
    let file = mp3(&pcm).unwrap();
    // MPEG-1 Layer III, 256 kbit/s, 44.1 kHz.
    assert_eq!(
        (file[0], file[1] & 0xfe, file[2] & 0xfc),
        (0xff, 0xfa, 0xd0)
    );
    let seconds = frames as f64 / f64::from(RATE);
    assert!((file.len() as f64 / (seconds * 32_000.0) - 1.0).abs() < 0.05);

    let mut decoder = rusty_mp3::Mp3Decoder::new();
    decoder.push(&file);
    decoder.flush();
    let mut heard = Vec::new();
    while let Ok(frame) = decoder.next_frame() {
        assert_eq!((frame.sample_rate, frame.channels), (RATE, 2));
        heard.extend(frame.samples.iter().map(|x| f64::from(*x) * 32_768.0));
    }
    // The first frame holds no sound (this decoder plays it as silence, players skip it). It
    // states what the encoder added at both ends. A decoder adds 529 more.
    heard.drain(..1152 * 2);
    let tag = file.windows(4).position(|w| w == b"LAME").unwrap() + 21;
    let [a, b, c] = [file[tag], file[tag + 1], file[tag + 2]].map(usize::from);
    let (delay, padding) = (a << 4 | b >> 4, (b & 15) << 8 | c);
    assert_eq!(heard.len() / 2 - delay - padding, frames);
    heard.drain(..(delay + 529) * 2);
    let error: f64 = heard
        .chunks_exact(2)
        .zip(channel(&pcm, 0).iter().zip(channel(&pcm, 2)))
        .map(|(h, (l, r))| (h[0] - l).powi(2) + (h[1] - r).powi(2))
        .sum();
    assert!((error / frames as f64).sqrt() < 100.0);
}

#[test]
fn empty_and_incomplete_audio_is_no_mp3() {
    for bytes in [&[][..], &[0; 6]] {
        assert_eq!(mp3(bytes), Err(Invalid));
    }
}
