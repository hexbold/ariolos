# Third-party notices

Ariolos's own code and documentation are licensed under the [PolyForm Noncommercial License 1.0.0](LICENSE.md). The copyright line is in [NOTICE](NOTICE). The works listed here belong to other authors and keep their own licenses. The PolyForm license does not apply to them.

Copyright holders are named here without years. The linked license files carry the full copyright lines.

The repository includes Emmentaler, the music font of GNU LilyPond, under the font's SIL Open Font License option.

## In this repository

### Engraver fonts

The engine compiles these font files in. They are unmodified copies.

| Font | Used for | Location | License | License text |
| --- | --- | --- | --- | --- |
| Emmentaler 2.26.0 (`emmentaler-20.otf`, `emmentaler-brace.otf`), the music font of GNU LilyPond. Copyright: the LilyPond authors. | Default music font of the engraver | [crates/ariolos-engrave/fonts/emmentaler](crates/ariolos-engrave/fonts/emmentaler) | SIL Open Font License 1.1, Reserved Font Names "Emmentaler" and "Feta". GNU LilyPond offers the font under the GPL with a font exception or under the OFL. Ariolos uses the OFL. | [LICENSE.OFL](crates/ariolos-engrave/fonts/emmentaler/LICENSE.OFL), [Emmentaler.txt](studio/licenses/Emmentaler.txt) |
| Bravura 1.482 (`Bravura.otf` and its metadata `Bravura.json`). Copyright: Steinberg Media Technologies GmbH. | Music font selected with `--font bravura`. It also supplies the glyphs that Emmentaler lacks. | [crates/ariolos-engrave/fonts/bravura](crates/ariolos-engrave/fonts/bravura) | SIL Open Font License 1.1, Reserved Font Name "Bravura" | [OFL.txt](crates/ariolos-engrave/fonts/bravura/OFL.txt), [FONTLOG.txt](crates/ariolos-engrave/fonts/bravura/FONTLOG.txt), [Bravura.txt](studio/licenses/Bravura.txt) |
| TeX Gyre Schola 2.005, the four OpenType faces (regular, italic, bold, bold italic). Copyright: B. Jackowski and J. M. Nowacki, on behalf of TeX users groups. | Text in scores: titles, tempo marks, expressions, instrument names, lyrics | [crates/ariolos-engrave/fonts/texgyre-schola](crates/ariolos-engrave/fonts/texgyre-schola) | GUST Font License 1.0, which is the LaTeX Project Public License 1.3c or later with one added request | [GUST-FONT-LICENSE.txt](crates/ariolos-engrave/fonts/texgyre-schola/GUST-FONT-LICENSE.txt), [lppl.txt](crates/ariolos-engrave/fonts/texgyre-schola/lppl.txt), [TeX-Gyre-Schola.txt](studio/licenses/TeX-Gyre-Schola.txt) |

The repository holds a selection of the TeX Gyre Schola package: the four fonts and the license. The [README](crates/ariolos-engrave/fonts/texgyre-schola/README.md) in that folder and [TeX-Gyre-Schola.txt](studio/licenses/TeX-Gyre-Schola.txt) carry the notices the LPPL asks for when part of a work is distributed.

`emmentaler-20.json` and `make_metadata.py` in the Emmentaler folder are Ariolos's own files. The script writes the metadata from the font's glyph names and outlines and from measurements of GNU LilyPond's printed output.

### Interface fonts of Ariolos Studio

| Font | Files | Copyright |
| --- | --- | --- |
| Geist Mono | `geist-mono-*.woff2` | The Geist Project Authors |
| Hanken Grotesk | `hanken-grotesk-*.woff2` | The Hanken Grotesk Project Authors |
| Instrument Serif | `instrument-serif-*.woff2` | The Instrument Serif Project Authors |

The files are in [studio/assets/fonts](studio/assets/fonts). All three fonts are licensed under the SIL Open Font License 1.1. [LICENSES.txt](studio/assets/fonts/LICENSES.txt) in that folder holds the copyright lines and the license text and names Google Fonts as the source. The files are WOFF2 subsets for Latin and Latin Extended. Their version numbers are not recorded in the repository. Studio uses these fonts for its interface. They do not appear in exported scores.

### Data taken from third-party sources

| Data | Location | Stated source | License |
| --- | --- | --- | --- |
| Unicode Character Database 16.0: ranges of letters and numbers, of decimal digits and of lowercase characters | [crates/ariolos-lex/src/ucd.rs](crates/ariolos-lex/src/ucd.rs) | Read from the Unicode data of the Swift 6.1 standard library and cross-checked against Perl 5.44 | Unicode License v3, [Unicode-3.0.txt](studio/licenses/Unicode-3.0.txt) |
| Unicode Character Database 16.0: character classes, decimal digit values and compatibility decompositions, with tables of XML name characters | [crates/ariolos-import/src/unicode.rs](crates/ariolos-import/src/unicode.rs) | The Unicode data was read from the `unicodedata` module of CPython 3.14, the XML name tables from expat 2.7.3 | Unicode License v3 for the Unicode data, [Unicode-3.0.txt](studio/licenses/Unicode-3.0.txt) |
| GNU LilyPond 2.26.0 vocabulary: reserved words, commands, articulations, dynamics, key modes, length units, context names, markup commands with their argument counts, note names of every note-name language and drum names | The generated lists in [crates/ariolos-lex/words](crates/ariolos-lex/words). Each names its source in the first line. `own_earlier_markup_commands.txt` is written by hand: markup commands of GNU LilyPond 2.24 that 2.26.0 does not define. | Written by [generate.ly](crates/ariolos-lex/words/generate/generate.ly), which is run with an installed GNU LilyPond and writes out the names that program defines. A few names that the program does not expose are entered in the script by hand, as the GNU LilyPond manual gives them. | The lists hold names only. GNU LilyPond itself is licensed under the GNU GPL, version 3 or later. |
| SMuFL glyph names and code points | [crates/ariolos-engrave/src/smufl.rs](crates/ariolos-engrave/src/smufl.rs) | `glyphnames.json` of the SMuFL specification (W3C Music Notation Community Group) | The file holds names and code points only. |

### Standards and file formats

Ariolos implements these formats and uses their identifiers. The repository contains no schema files for them.

- General MIDI Level 1: the program numbers in `crates/ariolos-gm` and the percussion key numbers in `crates/ariolos-engrave/src/ir.rs`. The instrument names in `crates/ariolos-gm` are the `midiInstrument` names of the LilyPond input language.
- Standard MIDI File format: read by the MIDI import in `crates/ariolos-import` and by the MIDI comparison in `crates/ariolos-lyimport`, written by `crates/ariolos-midi`.
- MusicXML 4.0: written by `crates/ariolos-musicxml`, read by `crates/ariolos-import`. Element names and the instrument sound identifiers in `crates/ariolos-gm` come from the specification, which the W3C Music Notation Community Group publishes under the W3C Community Final Specification Agreement.
- MuseScore file format (`.mscz`): written by `crates/ariolos-mscz`. The instrument identifiers in `crates/ariolos-mscz/src/instruments.rs` are the template identifiers MuseScore uses, so that MuseScore picks a matching sound when it opens the file.
- SoundFont: Studio's player reads the SF3 sound bank. So does audio export, which can also hand a sound bank of your own to FluidSynth.

## Fetched when building from source

None of the following is stored in the repository.

### Sound bank

MuseScore General HQ, version 0.2, in SF3 form. Studio plays scores with it, and WAV and MP3 export render with it.

- Fetched by `npm run fetch:sounds` in `studio/` from the MuseScore extension archive at https://s3.amazonaws.com/extensions.musescore.org/3.5/extensions/MUSFE.muxt. The script checks the SHA-256 of the archive and of the bank and writes `studio/assets/MuseScore_General_HQ.sf3`, which Git ignores.
- License: MIT. The bank is a fork of FluidR3Mono, which is a mono conversion of Fluid (R3).
- Credits as given in its license file: Fluid (R3) by Frank Wen, mono conversion by Michael Cowgill, adaptation for MuseScore General HQ by S. Christian Collins, Temple Blocks instrument by Ethan Winer, Drumline Cymbals by Michael Schorsch.
- The license file asks that these acknowledgements and copyright notices be included in any derivative work.
- License text and full credits: [MuseScore_General_HQ.txt](studio/licenses/MuseScore_General_HQ.txt). The copyright file of the Debian package, which also lists the public-domain and CC0 sample sources, is in [MuseScore_General_HQ-Debian.txt](studio/licenses/MuseScore_General_HQ-Debian.txt).

Without the bank, Studio plays scores with synthesized tones, and audio export stops with a message unless `ARIOLOS_HQ_SOUNDFONT` names another SoundFont.

### Rust crates linked into the engine

Cargo downloads these from crates.io when the engine is built. Versions are pinned in [Cargo.lock](Cargo.lock). The license column is the crate's own declaration.

| Crate | Version | Used for | License |
| --- | --- | --- | --- |
| serde | 1.0.228 | Reading and writing data structures | MIT OR Apache-2.0 |
| serde_json | 1.0.150 | JSON input and output | MIT OR Apache-2.0 |
| ttf-parser | 0.25.1 | Reading font files and glyph outlines | MIT OR Apache-2.0 |
| pdf-writer | 0.15.0 | Writing PDF files | MIT OR Apache-2.0 |
| subsetter | 0.2.6 | Subsets of the text font for PDF files. Its NOTICE file names code adapted from ttf-parser and fonttools, both MIT. | MIT OR Apache-2.0 |
| miniz_oxide | 0.9.1 | Unpacking compressed MusicXML files | MIT OR Zlib OR Apache-2.0 |
| roxmltree | 0.21.1 | Reading XML | MIT OR Apache-2.0 |
| lewton | 0.10.2 | Decoding the samples of the sound bank for audio export | MIT OR Apache-2.0 |
| rusty_mp3 | 1.7.1 | MP3 encoding. It contains mathematical functions from the Rust project's libm, a port of musl's. | Apache-2.0. The functions: MIT |
| libc | 0.2.186 | System calls on Unix: child processes, resource limits and the confinement of the audio renderer | MIT OR Apache-2.0 |

These crates bring in further ones:

| Crate | Version | License |
| --- | --- | --- |
| adler2 | 2.0.1 | 0BSD OR MIT OR Apache-2.0 |
| bitflags | 2.13.2 | MIT OR Apache-2.0 |
| byteorder | 1.5.1 | Unlicense OR MIT |
| itoa | 1.0.18 | MIT OR Apache-2.0 |
| memchr | 2.8.2 | Unlicense OR MIT |
| ogg | 0.8.0 | BSD-3-Clause |
| rustc-hash | 2.1.3 | Apache-2.0 OR MIT |
| ryu | 1.0.23 | Apache-2.0 OR BSL-1.0 |
| serde_core | 1.0.228 | MIT OR Apache-2.0 |
| tinyvec | 1.13.3 | Zlib OR Apache-2.0 OR MIT |
| zmij | 1.0.21 | MIT |
| serde_derive, proc-macro2, quote, syn | 1.0.228, 1.0.106, 1.0.46, 2.0.118 | MIT OR Apache-2.0. Used at build time. |
| unicode-ident | 1.0.24 | (MIT OR Apache-2.0) AND Unicode-3.0. Used at build time. |

The engine also links the Rust standard library, which is licensed under MIT OR Apache-2.0 and carries notices for the components inside it.

`npm run build:engine` in `studio/` writes the list for the engine it has built. `studio/bin/Rust.txt` holds the name, version, repository address and license text of every crates.io package in the build. `studio/bin/Rust-library.html` holds the notices of the standard library, copied from the Rust toolchain. Git ignores `studio/bin`.

The engraver's tests use resvg 0.48.1 (Apache-2.0 OR MIT) to turn SVG output into images. The other 30 crates.io packages in `Cargo.lock` are resvg and the crates it needs, among them tiny-skia (BSD-3-Clause), zlib-rs (Zlib), arrayref (BSD-2-Clause) and simd-adler32 (MIT). They are compiled for tests only and are not part of the engine.

### npm packages

`npm ci` in `studio/` installs these development dependencies of [studio/package.json](studio/package.json). The ariolos command loads none of them. It needs only Node.js and the engine.

| Package | Version | Used for | License |
| --- | --- | --- | --- |
| electron | 44.13.3 | Runtime used when running Studio from source. Its binary contains Chromium 152.0.7977.169, Node.js 24.24.0 and an FFmpeg library. `npx install-electron` downloads the binary, and `npm run setup` runs that step. | MIT for Electron. The binary comes with `LICENSE` and `LICENSES.chromium.html`, which list the licenses of Chromium and its components. |
| esbuild | 0.25.11 | Bundles Studio's scripts for the release apps | MIT, [esbuild.txt](studio/licenses/esbuild.txt) |
| jsdom | 26.1.0 | Tests of the interface without a window | MIT |
| playwright-core | 1.61.1 | Desktop tests that drive Electron | Apache-2.0, with its own `NOTICE` and `ThirdPartyNotices.txt` |

[studio/package-lock.json](studio/package-lock.json) pins these four and 74 packages they depend on. Of the 74, 26 are the per-platform binaries of esbuild, and npm installs the one for the current platform. The licenses recorded in the lock file for all 78 are MIT (67), ISC (3), Apache-2.0 (3), BSD-2-Clause (2), BSD-3-Clause (1), BlueOak-1.0.0 (1) and MIT-0 (1).

## Added by the release builds

The scripts in [studio/release](studio/release/README.md) build self-contained apps for macOS, Windows and Linux. They download and build further components. The notices that ship inside those apps are in [studio/release/THIRD-PARTY.txt](studio/release/THIRD-PARTY.txt), and the license texts it refers to are in [studio/licenses](studio/licenses). The versions below are the ones that the files under [studio/release](studio/release) pin.

| Component | Used for | License | Where to read more |
| --- | --- | --- | --- |
| Electron 44.13.3 runtime with Chromium, including Blink | The app's window and scripting runtime | Electron: MIT. Chromium has BSD and LGPL portions in Blink and many further components, listed in `LICENSES.chromium.html` inside the app. | [THIRD-PARTY.txt](studio/release/THIRD-PARTY.txt) |
| FFmpeg library of Electron, the build without proprietary codecs | Media decoding inside Chromium | LGPL 2.1 or later | [LGPL-2.1.txt](studio/licenses/LGPL-2.1.txt) |
| Symphonia 0.6.0 crates inside Chromium | Media decoding inside Chromium | Mozilla Public License 2.0 | [MPL-2.0.txt](studio/licenses/MPL-2.0.txt) |
| libusb inside Electron for macOS | Access to USB devices in Chromium | LGPL 2.1 | [LGPL-2.1.txt](studio/licenses/LGPL-2.1.txt) |
| Mozilla certificate code and ISimpleDOM interfaces inside Electron for Windows | Certificates and accessibility in Chromium | MPL 2.0 (certificate code), MPL 1.1, GPL 2.0 or LGPL 2.1 (ISimpleDOM) | [THIRD-PARTY.txt](studio/release/THIRD-PARTY.txt) |
| plasma-wayland-protocols inside Electron for Linux | Window menus and idle detection on KDE | LGPL 2.1 or later | [THIRD-PARTY.txt](studio/release/THIRD-PARTY.txt) |
| Mantle, ReactiveObjC and Proton inside Electron for macOS | Parts of the Electron runtime | MIT (Mantle, ReactiveObjC), BSD-style (Proton) | [Mantle.txt](studio/licenses/Mantle.txt), [ReactiveObjC.txt](studio/licenses/ReactiveObjC.txt) |

The release build also produces an archive with the corresponding sources, patches and build instructions for the LGPL and MPL components. [SOURCES.txt](studio/release/SOURCES.txt) and [runtime/README.md](studio/release/runtime/README.md) describe its contents and how to replace those components in the app.

## Installed programs that Ariolos calls

These programs are neither in the repository nor fetched by it. Each has its own license.

- Node.js 22.17 or later (not 24.0 or 24.1) runs the ariolos command.
- FluidSynth renders audio when `ARIOLOS_HQ_SOUNDFONT` names a sound bank of your own. With the supplied bank no such program is needed.
- GNU LilyPond is run by two development tools and by tests in `crates/ariolos-lyimport` that compare results with it. The tools are `crates/ariolos-lex/words/generate/generate.ly` and the `--check` mode of `crates/ariolos-engrave/fonts/emmentaler/make_metadata.py`. The engine, the ariolos command and Studio never start it.
- Tests of the engraver check PDF output with the Poppler tools (`pdftoppm`, `pdffonts`, `pdftotext`) and with Ghostscript when these are installed.
