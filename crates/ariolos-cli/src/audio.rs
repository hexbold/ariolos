//! `ariolos audio mix`: a plan of samples and voices on stdin to stereo samples on stdout.
//! `ariolos audio mp3`: such samples (44.1 kHz, signed 16-bit little-endian) to an MP3 file.
//!
//! A damaged, incomplete or too long input writes no stdout, exits 2 and prints
//! `synth_failed: <fixed message>` or `encode_failed: <fixed message>`. Exit 4 is a stdin or
//! stdout failure.

use std::{
    io::{self, BufReader, Read, Write},
    process::ExitCode,
};

fn fail(line: &str, code: u8) -> ExitCode {
    let _ = writeln!(io::stderr().lock(), "{line}");
    ExitCode::from(code)
}

fn reply(bytes: &[u8]) -> ExitCode {
    let mut out = io::stdout().lock();
    match out.write_all(bytes).and_then(|()| out.flush()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => fail("runtime_failed: stdout could not be written", 4),
    }
}

pub fn mix() -> ExitCode {
    match ariolos_audio::mix(BufReader::new(io::stdin().lock())) {
        Ok(pcm) => reply(&pcm),
        Err(_) => fail("synth_failed: Invalid or incomplete audio render.", 2),
    }
}

pub fn mp3() -> ExitCode {
    let mut pcm = Vec::new();
    let limit = ariolos_audio::MAX_FRAMES as u64 * 4 + 1;
    if io::stdin()
        .lock()
        .take(limit)
        .read_to_end(&mut pcm)
        .is_err()
    {
        return fail("runtime_failed: stdin could not be read", 4);
    }
    match ariolos_audio::mp3(&pcm) {
        Ok(bytes) => reply(&bytes),
        Err(_) => fail(
            "encode_failed: The audio is empty, incomplete or too long.",
            2,
        ),
    }
}
