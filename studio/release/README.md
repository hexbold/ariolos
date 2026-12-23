# Building the Ariolos Studio apps

The release build produces a self-contained app for macOS on Apple silicon, for 64-bit Windows and for 64-bit Linux. Electron, the engine, the sound bank, playback and export to WAV and MP3 are inside. The target computer needs no Homebrew, Electron, FluidSynth or FFmpeg.

Each app is built on its own system. The commands below are for the Mac, which also produces the texts and the source archive of the release. [Windows and Linux](#windows-and-linux) follow after them.

Ariolos Studio and the engine are licensed under the [PolyForm Noncommercial License 1.0.0](../../LICENSE.md). The bundled third-party components keep their own licenses, listed in [THIRD-PARTY.txt](THIRD-PARTY.txt).

Keep the Electron version in [inputs.json](inputs.json) and [package.json](../package.json) in sync. When you update Electron, verify the runtime and codec archives, refresh the [source manifest](runtime/sources.lock.json) and update the [notices](THIRD-PARTY.txt).

## Prerequisites

- An Apple-silicon Mac with the Xcode Command Line Tools (clang, codesign, `/usr/bin/python3`) and Node.js 22.17 or later (not 24.0 or 24.1).
- Rust for the [engine build](../native/README.md).
- The sound bank at `studio/assets/MuseScore_General_HQ.sf3`. `npm run fetch:sounds` downloads and verifies it. The build stops if it is missing.
- Network access.

## Commands

```sh
cd studio
npm ci
npm run fetch:sounds
npm run build:engine
npm test
npm run release:mac -- "$HOME/Downloads/Ariolos-Studio-release"
npm run release:check -- "$HOME/Downloads/Ariolos-Studio-release"
```

The release folder must not exist yet. Its parent folder must exist.

## Inputs

- `release:mac` downloads the Electron runtime, Electron's FFmpeg library without proprietary codecs and the [runtime sources](runtime/README.md).
- These downloads are cached in `output/studio/` in the repository root. Set `ARIOLOS_RELEASE_INPUTS` to an absolute path to use another folder.
- An offline build needs the cache folders `runtime-inputs` and `runtime-sources`.
- Every input is checked against the versions and hashes in [inputs.json](inputs.json) and the Git objects in [runtime/sources.lock.json](runtime/sources.lock.json).

## What comes out

- `Ariolos-Studio-<version>-macOS-arm64.zip`: the app. It is the only download a user needs.
- `Ariolos-Studio-<version>-Third-Party-Sources.zip`: corresponding sources, patches and build instructions for the LGPL and MPL components. It holds the Electron and Chromium sources with FFmpeg and Symphonia. [SOURCES.txt](SOURCES.txt) becomes its `README.txt` and explains how to replace the FFmpeg library.
- `install.sh`: the [install script](install.sh). It downloads the app from the latest release, checks it against `SHA256SUMS`, puts it into the Applications folder and links the `ariolos` command in `~/.local/bin`. The same script updates and uninstalls.
- `README.md`: the release notes, generated from [GITHUB.md](GITHUB.md).
- `THIRD-PARTY.txt`: the notices that are also in the app under **Help → Licenses and sources**.
- `SHA256SUMS`: checksums of the five files above.

## Windows and Linux

Build on Windows 10 or later with the MSVC tools, and on Ubuntu 22.04 with a C compiler and `unzip`. The engine then runs with glibc 2.35 and later. Run the first four commands above, then:

```sh
node release/pack.cjs /absolute/path/to/a/new/folder
```

- `Ariolos-Studio-<version>-Windows-x64.zip` with [install.ps1](install.ps1), or `Ariolos-Studio-<version>-Linux-x64.tar.gz` with [install.sh](install.sh), and `SHA256SUMS`.
- `install.ps1` puts the app into `%LOCALAPPDATA%\Programs`, adds it to the Start menu and puts the `ariolos` command on the `PATH` of the account.
- `install.sh` puts it into `~/.local/share`, adds a menu entry and links the command in `~/.local/bin`.
- Neither app is signed.

## One release

Join the three folders on any of the systems:

```sh
node release/join.cjs /absolute/new-folder MAC-FOLDER WINDOWS-FOLDER LINUX-FOLDER
```

It checks every file and writes one `SHA256SUMS`. Publish all files on the same GitHub release page and use the release notes as its description. The sources archive has to be offered at the same place as the app ([LGPL 2.1 section 6](https://www.gnu.org/licenses/old-licenses/lgpl-2.1.html), [MPL 2.0 section 3.2](https://www.mozilla.org/en-US/MPL/2.0/)).

## Checks

- The build verifies the signed app again after it is zipped and unpacked.
- `release:check` verifies the release folder, the signatures, the symbols Electron imports from its FFmpeg library and the linked system libraries.
- It then runs the packaged command line under Node in a temporary project and exports PDF, MusicXML, MIDI, WAV and MP3. It fails if a program outside the app is started.
- `npm test` runs `install.sh` against a small stand-in for a release. To try it with a built release, set `ARIOLOS_RELEASE_URL` to the `file://` address of the release folder and pass `--dir` with a test folder.
- None of these opens the app window or an audio device.
- [packed-windows.ps1](../test/packed-windows.ps1) and [packed-linux.sh](../test/packed-linux.sh) test a finished download on a fresh machine: install, export, open the window, update and uninstall. They change the account they run in, so use a throwaway machine.

## Signing and notarization

By default the app gets an ad hoc signature, and the release notes say that Apple has not notarized it. For a [notarized build](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution), set `ARIOLOS_SIGN_IDENTITY` to the full `Developer ID Application: …` identity and `ARIOLOS_NOTARY_PROFILE` to the name of a `notarytool` keychain profile, then pass `--notarize`:

```sh
npm run release:mac -- "$HOME/Downloads/Ariolos-Studio-signed" --notarize
```

Only this call sends the app to Apple. The build signs from the inside out with the hardened runtime, staples the ticket and checks the unpacked result with `stapler` and `spctl`. Without `--notarize` the two variables are ignored.

## What is not done

- These scripts upload nothing. Create the GitHub release and attach the files by hand.
- There is no build for Macs with Intel processors or for Windows and Linux on ARM.
- The build does not test a real installation. Before a wide release, test the browser download, Gatekeeper, the first and second start, playback and export on a fresh Mac.
- The checks cover versions, hashes, notices and signatures. They are not a legal review.
