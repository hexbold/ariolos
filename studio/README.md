# Ariolos CLI and Studio

This folder contains the `ariolos` command line tool and Ariolos Studio, its desktop interface. Both use the same Rust engine to check, engrave and export the music in `score.ly`. An AI agent can work on the score through the CLI while Studio displays the result.

- User manual: [docs/studio.md](../docs/studio.md)
- CLI reference: [docs/cli.md](../docs/cli.md)
- Notation: [docs/notation.md](../docs/notation.md)

## Layout

| Path | Content |
| --- | --- |
| `ariolos`, `cli.cjs` | The ariolos command: launcher script and command dispatch |
| `launch.cjs`, `start.cjs`, `main.cjs`, `preload.cjs`, `desktop-mode.cjs` | Studio: launcher, Electron main process, preload bridge, launch checks |
| `renderer/` | The user interface: `index.html`, style sheets and ES modules, one per dialog or tool |
| `engine.cjs`, `engine-process.cjs`, `engine-svg.cjs`, `engine-audio.cjs`, `engine-synth.cjs` | Access to the engine: requests, process handling, SVG pages, audio rendering |
| `project.cjs`, `session.cjs`, `library.cjs`, `archive.cjs`, `operations.cjs` | Project folders and history, the open document and its file watcher, the project list, ZIP packages, export and import |
| `edit.cjs` and the other `*.cjs` files in this folder | Edit operations on the score text, one topic per file, for example `rhythm.cjs`, `voices.cjs`, `lyrics.cjs`, `repeats.cjs`, `rebar.cjs`, `ensemble.cjs` |
| `templates.cjs`, `templates/` | Project templates and the files copied into a new project (`score.ly`, `Project.ariolos`, `ARIOLOS.md`, `AGENTS.md`) |
| `test/` | Node tests (`*.test.cjs`), among them the jsdom tests of the interface (`renderer-*.test.cjs`), and Electron tests (`*.e2e.cjs`) |
| `bench/` | Speed measurements with generated large scores, see [Speed with large scores](../docs/architecture.md#speed-with-large-scores) |
| `native/` | Build script for the engine, see [native/README.md](native/README.md) |
| `build-mac.cjs`, `release/` | Local Mac bundle and the release build, see [release/README.md](release/README.md) |
| `scripts/fetch-sounds.cjs`, `scripts/shortcut.cjs` | Sound bank download and desktop shortcut |
| `assets/`, `licenses/` | Icons and interface fonts, and the license texts of third-party components |
| `bin/` | Build output of the engine. Git ignores it. |

`ariolos docs` prints `templates/ARIOLOS.md`, the guide that is also copied into each project. The **Manual** dialog of Studio shows [docs/studio.md](../docs/studio.md).

## Setup

You need Node.js 22.17 or later (not 24.0 or 24.1) and a Rust toolchain installed with rustup. The first block starts in the repository root. All later commands are run in `studio/`.

```bash
cd studio
npm ci
npm run setup
npm link
```

`npm ci` installs the development dependencies. `npm run setup` downloads the Electron binary, builds the engine into `bin/`, downloads the MuseScore General HQ sound bank into `assets/` and creates a desktop shortcut. You can also run `npm run build:engine`, `npm run fetch:sounds` and `npm run shortcut` separately.

`npm link` lets you and your AI agent run `ariolos` from a score project. See the [CLI guide](../docs/cli.md#running-the-command) if the command is missing.

The ariolos command needs only Node.js and the engine. Without the sound bank Studio plays with a built-in synthesizer.

## Run

Double-click **Ariolos Studio** on your desktop or run `ariolos studio` from any directory. Linux also has an applications menu entry. See [Opening Studio](../docs/studio.md#opening-studio) to recreate a missing shortcut.

```bash
ariolos --help
ariolos new "$HOME/ariolos-demo" --template piano
ariolos check "$HOME/ariolos-demo" --json
ariolos export "$HOME/ariolos-demo" --pdf
ariolos studio "$HOME/ariolos-demo"
```

For development, `npm start` in this directory keeps Studio attached to the terminal. Use `npm start -- <project>` to open a project folder or a `Project.ariolos` file.

Audio export needs the sound bank and nothing else, see [docs/cli.md](../docs/cli.md#audio-and-the-sound-bank).

| Variable | Use |
| --- | --- |
| `ARIOLOS_ENGINE` | Absolute path of an engine binary to use in place of `bin/ariolos` |
| `ARIOLOS_HQ_SOUNDFONT` | Absolute path of your own `.sf2` or `.sf3` sound bank for audio export, which FluidSynth then plays |
| `ARIOLOS_FLUIDSYNTH_BIN` | Absolute path of FluidSynth, in place of the search |
| `ARIOLOS_STUDIO_PROFILE` | Profile folder of Studio when it runs from source |

## Test

```bash
npm test
npm run test:renderer
npm run test:desktop
```

`npm test` runs all `test/*.test.cjs` files in Node without Electron. It needs the engine in `bin/`. `npm run test:renderer` runs only the interface tests. They load the interface into jsdom and work on temporary project folders.

`npm run test:desktop` runs `test/*.e2e.cjs` in Electron through playwright-core. It needs the Electron binary, the engine and a session in which Electron can open a window. On macOS the test windows stay hidden. The tests replace the file dialogs, the clipboard, the reveal in the file manager and links to the browser. `ARIOLOS_TEST_AUDIO=1` adds checks of the sound bank and of audio export. `ARIOLOS_TEST_PICTURES` names a folder for screenshots.

## Build the engine

```bash
npm run build:engine
```

The script runs `cargo build --release --locked -p ariolos-studio-cli` in the repository root and copies the binary, its license notices and the text fonts to `bin/`. Run it again after a change under `crates/`. Details are in [native/README.md](native/README.md).

## Build the app

```bash
npm run build:mac -- --check
npm run build:mac -- "$HOME/Desktop/Ariolos Studio.app"
npm run build:mac -- --preview "$HOME/Desktop/Ariolos Studio Preview.app"
```

`build:mac` makes a local bundle from the installed Electron and the engine in `bin/`. `--check` only verifies the inputs. The target is an absolute path that ends in `.app`, in an existing folder, and must not exist yet. `--preview` builds a separate app with its own profile. The self-contained release for Apple silicon, with sound bank, synthesizer and MP3 encoder, is built with `npm run release:mac` and verified with `npm run release:check`, see [release/README.md](release/README.md), which also covers the Windows and Linux builds. Studio is developed on macOS on Apple silicon and also tested on 64-bit Windows and Ubuntu 24.04.

## License

Copyright 2026 Lukas Bold. Ariolos is available under the [PolyForm Noncommercial License 1.0.0](../LICENSE.md). See [third-party notices](../THIRD-PARTY-NOTICES.md) and [licenses](licenses/) for the terms of the bundled components.
