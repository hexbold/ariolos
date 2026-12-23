# Ariolos Studio @VERSION@

Editing, playback and export to PDF, WAV and MP3 work offline, without other programs. The app contains the `ariolos` command.

**macOS 13 or later on Apple silicon, or 64-bit Linux with glibc 2.35 or later (Ubuntu 22.04, Debian 12, Fedora 36).** Run in a terminal:

```sh
curl -fsSL https://github.com/hexbold/ariolos/releases/latest/download/install.sh | sh
```

Ubuntu comes without `curl`. Install it first with `sudo apt install curl`, not from snap.

**Windows 10 or later, 64-bit.** Run in PowerShell:

```powershell
irm https://github.com/hexbold/ariolos/releases/latest/download/install.ps1 | iex
```

Run the same line again to update. Each script puts the app into your account, needs no administrator password and lists its options in its first lines, also the one that uninstalls.

You can also download the app yourself and unpack it: **`@ZIP@`**, **`@WINDOWS@`** or **`@LINUX@`**. On a Mac, drag **Ariolos Studio** into Applications.

@STATUS@ The Windows app is not signed, so Windows may warn about a copy that was downloaded in the browser. Leave the security settings of your system enabled.

## Licenses and source code

The app includes [Electron @ELECTRON@](https://github.com/electron/electron/releases/tag/v@ELECTRON@), Chromium and the MuseScore General HQ sound bank. Electron uses [FFmpeg](https://ffmpeg.org/legal.html) under the [LGPL 2.1 or later](https://www.gnu.org/licenses/old-licenses/lgpl-2.1.html).

Download **`@SOURCES@`** from the same GitHub release for the corresponding third-party sources, patches and build instructions. This archive is optional for users of the app. See [Third-party notices](https://github.com/hexbold/ariolos/releases/download/v@VERSION@/THIRD-PARTY.txt) and **Help → Licenses and sources** in the app. File checksums are listed in `SHA256SUMS`.

Ariolos Studio and the Ariolos engine are licensed under the [PolyForm Noncommercial License 1.0.0](https://polyformproject.org/licenses/noncommercial/1.0.0). Their source code is in this repository, at the tag of this release. The third-party components keep their own licenses.
