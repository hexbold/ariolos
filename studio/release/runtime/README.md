# Electron 44.13.3 source companion

This archive accompanies applications built with the [official runtimes](https://github.com/electron/electron/releases/tag/v44.13.3) for macOS (arm64), Windows (x64) and Linux (x64). It contains upstream source files and the patches applied by Electron. The source files retain their original licenses. On each system Ariolos Studio packages Electron's official standalone FFmpeg library in place of the default media library. For macOS this is the [asset for Darwin arm64](https://github.com/electron/electron/releases/download/v44.13.3/ffmpeg-v44.13.3-darwin-arm64.zip). It has SHA-256 `6ff4921f24e966ec036dd0cf194ab1c17af46a76cefb492610adbcb822d93a91` before extraction and local signing.

## Contents and provenance

All paths below start in `src/`. The Git object IDs in `sources.lock.json` identify unpatched upstream trees and individual files. Git identifiers cover file contents, relative names, executable bits and symbolic links. The release checksum covers the compressed archive.

* [Electron 44.13.3](https://github.com/electron/electron/tree/d08824bbf911dfe2cb78fde33935b3a2e01ba8a8) is in `electron/`, including its MIT license, dependency pins, GN configuration, release workflows, patch lists, patches and application scripts. `electron/DEPS` selects Chromium 152.0.7977.169 and Node.js 24.24.0.
* [Chromium 152.0.7977.169](https://chromium.googlesource.com/chromium/src/+/92a6f15143569cf59b340472d0b5030465d95722/) provides `.gn`, `BUILD.gn`, `DEPS`, `chrome/VERSION`, `build/`, `buildtools/`, selected `tools/` and media build files. `third_party/blink/` includes the renderer, common source, public interfaces, tools, dependency file, readme and [license notices](https://chromium.googlesource.com/chromium/src/+/92a6f15143569cf59b340472d0b5030465d95722/third_party/blink/LICENSE_FOR_ABOUT_CREDITS). See the individual file headers for BSD and GNU Library/Lesser GPL terms.
* [Chromium FFmpeg](https://chromium.googlesource.com/chromium/third_party/ffmpeg/+/2b68d2babae73714846961fb0ee47e3b3d2e39a9/) is in `third_party/ffmpeg/`. Read `README.chromium`, `CREDITS.chromium`, `COPYING.LGPLv2.1`, `BUILD.gn` and `ffmpeg_generated.gni` there. The macOS arm64 configuration for the replacement library is under `chromium/config/Chromium/mac/arm64/` in that directory. Its `config.h` identifies LGPL 2.1 or later and disables GPL, nonfree and version 3 switches. `media/ffmpeg/scripts/` includes the configuration generation tools.
* The eight Symphonia 0.6.0 crates from [Chromium's vendor tree](https://chromium.googlesource.com/chromium/src/+/92a6f15143569cf59b340472d0b5030465d95722/third_party/rust/chromium_crates_io/vendor/) are in `third_party/rust/chromium_crates_io/vendor/symphonia*` with their MPL 2.0 licenses. Their GN files are under `third_party/rust/symphonia*`. The Chromium Cargo manifest and lockfile accompany them.
* [libusb](https://chromium.googlesource.com/chromium/src/+/92a6f15143569cf59b340472d0b5030465d95722/third_party/libusb/) (LGPL 2.1) is in `third_party/libusb/` with Chromium's patches. The macOS runtime contains it.
* The Windows runtime uses `net/third_party/mozilla_win` (MPL 2.0) and the interfaces in `third_party/isimpledom` (MPL 1.1, GPL 2.0 or LGPL 2.1). The Linux runtime uses protocol files from [plasma-wayland-protocols](https://chromium.googlesource.com/external/github.com/KDE/plasma-wayland-protocols.git/+/0b07950714b3a36c9b9f71fc025fc7783e82926e/) (`appmenu.xml` and `idle.xml`, LGPL 2.1 or later) in `third_party/wayland-protocols/kde/`.
* Additional sources include `base/third_party/nspr`, `net/third_party/mozilla_security_manager`, `url/third_party/mozilla`, `third_party/axe-core`, `third_party/hunspell`, `third_party/hyphenation-patterns` and [Eigen](https://chromium.googlesource.com/external/gitlab.com/libeigen/eigen.git/+/d53ac33805ba0a23fa139adaf24227fb6707e6fa/) under `third_party/eigen3/src`. These retain the notices, license terms and Chromium changes shown in the respective trees. Inclusion of a source file does not establish that it was compiled into a particular binary.

## Patches and build configuration

The files under `electron/patches/` are separate from the upstream trees. `electron/patches/config.json` assigns each patch directory to a repository. Each hidden `.patches` file specifies its application order. The `gclient` hooks in `electron/DEPS` call `electron/script/apply_all_patches.py` during a full checkout. This includes patches to Chromium and the FFmpeg patches in `electron/patches/ffmpeg/`, among them the [install-name patch](https://github.com/electron/electron/blob/d08824bbf911dfe2cb78fde33935b3a2e01ba8a8/patches/ffmpeg/link_with_loader_path.patch). Apply patches only once.

`electron/build/args/release.gn` imports `all.gn`, sets `is_official_build = true`, `is_component_build = false` and `is_component_ffmpeg = true`. `all.gn` enables `proprietary_codecs` and selects FFmpeg branding `Chrome`. See `electron/.github/workflows/release-build.yml`, `electron/.github/workflows/pipeline-segment-electron-build.yml` and [electron/.github/actions/build-electron/action.yml](https://github.com/electron/electron/blob/d08824bbf911dfe2cb78fde33935b3a2e01ba8a8/.github/actions/build-electron/action.yml) for the Darwin arm64 release job, including ThinLTO and V8 snapshot settings. The Mac App Store variant is a separate build.

For the standalone library, the workflow's **Generate FFMpeg** step imports [ffmpeg.gn](https://github.com/electron/electron/blob/d08824bbf911dfe2cb78fde33935b3a2e01ba8a8/build/args/ffmpeg.gn). It overrides the defaults with `ffmpeg_branding = "Chromium"` and `proprietary_codecs = false`, sets `enable_dsyms = false` and keeps the separate shared library. These settings apply to the replacement library. The main Electron Framework retains the upstream release configuration.

## Rebuilding or modifying the runtime

This is a source companion with selected Chromium subtrees. A complete build also downloads the remaining Chromium tree, dependencies, toolchains and profiles. Use a separate, empty directory on a machine with ample space, network access, Xcode, Python 3.9 or newer, Node.js 22.18 or newer, Git and [depot_tools](https://chromium.googlesource.com/chromium/tools/depot_tools.git/+/HEAD/README.md) on your PATH. Consult the included [macOS prerequisites](https://github.com/electron/electron/blob/d08824bbf911dfe2cb78fde33935b3a2e01ba8a8/docs/development/build-instructions-macos.md) and [GN instructions](https://github.com/electron/electron/blob/d08824bbf911dfe2cb78fde33935b3a2e01ba8a8/docs/development/build-instructions-gn.md) under `electron/docs/development/`.

The following commands are for macOS. They select the pinned checkout and the arm64 release settings for a local build. For Windows and Linux set `target_cpu="x64"`, leave out `v8_snapshot_toolchain` and follow the build instructions for these systems in the same folder. They run upstream dependency hooks and require network access.

```sh
set -e
mkdir electron-build && cd electron-build
gclient config --name src/electron --unmanaged https://github.com/electron/electron
git clone --branch v44.13.3 --single-branch https://github.com/electron/electron src/electron
test "$(git -C src/electron rev-parse HEAD)" = "d08824bbf911dfe2cb78fde33935b3a2e01ba8a8"
gclient sync --with_branch_heads --with_tags
cd src
git merge-base --is-ancestor 92a6f15143569cf59b340472d0b5030465d95722 HEAD
git -C third_party/ffmpeg merge-base --is-ancestor 2b68d2babae73714846961fb0ee47e3b3d2e39a9 HEAD
gn gen out/Release --args='import("//electron/build/args/release.gn") target_cpu="arm64" thin_lto_enable_cache=false v8_snapshot_toolchain="//electron/build/toolchain/mac:clang_arm64_snapshot"'
ninja -C out/Release electron:electron_dist_zip

# Generate the standalone library in a different output directory.
gn gen out/ffmpeg --args='import("//electron/build/args/ffmpeg.gn") target_cpu="arm64" thin_lto_enable_cache=false v8_snapshot_toolchain="//electron/build/toolchain/mac:clang_arm64_snapshot"'
ninja -C out/ffmpeg electron:electron_ffmpeg_zip
```

Edit the desired files in the synced, patched checkout. Repeat the Ninja command to relink the Electron framework with modified Blink, Symphonia or libusb code. For just the replacement library use `ninja -C out/ffmpeg third_party/ffmpeg:ffmpeg`. The `electron:electron_ffmpeg_zip` target puts `libffmpeg.dylib` in `out/ffmpeg/ffmpeg.zip`. Extract this library and replace the one at `Contents/Frameworks/Electron Framework.framework/Versions/A/Libraries/libffmpeg.dylib` in the development app copy before signing. The main upstream CI build uses the larger `electron:release_build` target. Tools, profiles and signing can change the resulting binaries. A local rebuild is not guaranteed to be byte-identical to the official archive.

Changes to signed code invalidate signatures. Work with a separate development copy and sign your local build as appropriate for macOS. Leave security protections enabled. The application publisher provides the app-specific notices and guidance on replacing runtime components.
