# Studio engine

The engine is the `ariolos` command-line program built from the Rust crates in [`crates/`](../../crates) (package `ariolos-studio-cli`). It checks and engraves scores, imports MusicXML, MIDI and LilyPond files, writes MIDI, MusicXML and MuseScore files and renders audio from a sound bank. The Studio CLI and the desktop app start it as a separate process through [engine-process.cjs](../engine-process.cjs).

## Build

Run `npm run build:engine` in `studio/`. You need Node.js 22.17 or later (not 24.0 or 24.1) and a Rust toolchain installed with rustup. The script runs `cargo build --release --locked -p ariolos-studio-cli` in the repository root.

## Output

The build writes these files to `studio/bin/`, which Git ignores:

- `ariolos` (`ariolos.exe` on Windows): the engine.
- `Rust.txt`: the license texts of the Rust dependencies.
- `Rust-library.html`: the notices of the Rust standard library, copied from the toolchain.
- `texgyreschola-*.otf`: the four TeX Gyre Schola text fonts of the engraver.
- `engine.json`: a receipt with a hash of each file above and one hash over [build.cjs](build.cjs) and `Cargo.lock`.

The Mac package builds read the receipt and refuse an engine that does not match it. Build the engine again after a change to `Cargo.lock` or the build script.

To use an engine at another place, set `ARIOLOS_ENGINE` to its absolute path.
