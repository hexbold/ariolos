# Ariolos

[Ariolos](https://ariolos.com/) is a CLI tool for composing music with your own AI assistant. It gives Claude Code, Codex and other AI agents a way to read a score, write music and check what they’ve written.

You decide how much of the piece to write together. You might ask for a different harmony under a melody you’ve written, turn a piano sketch into a string quartet or describe an entire orchestral piece and let the agent write the first draft.

**Ariolos Studio** is the desktop interface. You can follow the score as it changes, hear the parts together and edit the music by hand.

[Listen to the music](https://ariolos.com/examples) · [Install Ariolos](#install) · [CLI reference](docs/cli.md) · [Studio guide](docs/studio.md)

## Composing with an AI agent

The music lives in a text file called `score.ly`. An AI agent that can edit files and run commands can work directly on it. Each project includes a [guide to the notation](studio/templates/ARIOLOS.md) and [instructions for the agent](studio/templates/AGENTS.md).

For example, you could open a copy of the [string quartet](examples/string-quartet/) in Claude Code or Codex and ask for a variation.

> Give the opening melody to the cello for the first four bars. Let the first violin answer it in the next four. Keep the viola part as it is.

The agent can use the **Ariolos CLI** to find the parts and bars, read individual notes and check the revised score. If a bar has too many beats, for example, the checker tells the agent where the problem is so it can correct the passage.

## How Ariolos works

```text
   Compose with AI          Import a score           Edit by hand
     Ariolos CLI       MIDI, MusicXML, LilyPond     Ariolos Studio
          |                       |                       |
          +-----------------------+-----------------------+
                                  |
                         Ariolos score engine
                                  |
          +-----------------------+-----------------------+
          |                       |                       |
View and print scores   Play and export audio     Edit in other apps
       PDF, SVG             MIDI, WAV, MP3       MusicXML, MuseScore
```

Studio and the CLI share a [score engine written in Rust](docs/architecture.md). Ariolos has its own parser for [Strict LilyPond](docs/notation.md). Its engraver lays out the pages you see in Studio and export as PDF or SVG.

An AI assistant can use the CLI to check the score, export individual parts or render a WAV or MP3 recording, even when Studio is closed.

## Ariolos Studio

Studio watches the project folder and redraws the score whenever your AI assistant saves a change. You can listen to a passage, revise it yourself or ask the agent to try a different idea. The agent can pick up where you left off.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/studio-main-dark.png">
  <img src="docs/images/studio-main.png" alt="Night Ferry open in Ariolos Studio with the upper note of a piano chord selected in bar four.">
</picture>

[*Night Ferry*](examples/night-ferry/score.ly), one of the [example scores](examples/).

The **Compose with AI** button gives you the project path and a starter message to paste into your AI app. You choose which folder the agent can access. Studio keeps earlier versions of the score so you can return to a draft or compare two arrangements.

## Install

One line installs **Ariolos Studio and the CLI** in your account. The app brings everything it needs, and the script never asks for an administrator password.

**macOS 13 or later on Apple silicon, or 64-bit Linux** (Ubuntu 22.04, Debian 12, Fedora 36 or later). Run in a terminal:

```sh
curl -fsSL https://github.com/hexbold/ariolos/releases/latest/download/install.sh | sh
```

Ubuntu comes without `curl`. Install it first with `sudo apt install curl`, not from snap.

**64-bit Windows 10 or later.** Run in PowerShell:

```powershell
irm https://github.com/hexbold/ariolos/releases/latest/download/install.ps1 | iex
```

Open **Ariolos Studio** from Applications, the Start menu or the applications menu on Linux. In a new terminal, `ariolos studio` opens it too. On Ubuntu 24.04 and later the script prints two `sudo` commands. Run them once, so that Studio can use its sandbox.

Run the same line again to update. The [macOS and Linux script](studio/release/install.sh) and the [Windows script](studio/release/install.ps1) list their options in the first lines, including how to uninstall. You can also download the app from the [releases page](https://github.com/hexbold/ariolos/releases/latest). The apps are not signed with a developer certificate, so your system may warn about a copy downloaded in the browser.

### Build from source

To work on Ariolos itself, or on a system without a finished app, build it from source. Studio and the CLI then run from the folder you download, so keep it where you want to use it. Each release replaces the history of this repository, so clone it again for a new version instead of pulling. Ariolos is developed on Macs with Apple silicon and also tested on 64-bit Windows and Ubuntu 24.04.

You’ll need [Git](https://git-scm.com/downloads), [Node.js](https://nodejs.org/en/download) 22.17 or later (not 24.0 or 24.1) and stable Rust from [rustup](https://rustup.rs/).

| Platform | Build requirements |
| --- | --- |
| macOS | Xcode Command Line Tools |
| Windows | MSVC Rust toolchain, Visual Studio C++ Build Tools and Windows SDK |
| Linux | C compiler and linker. Studio also needs a desktop with the system libraries required by Electron. |

Open Terminal on macOS or Linux, or PowerShell on Windows. These commands install Ariolos in your home folder. On a Mac, this keeps the app outside protected folders such as Documents and Downloads.

```sh
cd ~
git clone https://github.com/hexbold/ariolos.git
cd ariolos/studio
npm ci
npm run setup
npm link
ariolos studio
```

- **Windows:** if PowerShell says that running scripts is disabled, type `npm.cmd` instead of `npm` and `ariolos.cmd` instead of `ariolos`.
- **Ubuntu 24.04 and later:** setup prints two `sudo` commands. Run them once. They allow Studio to use its sandbox, which Ubuntu blocks for programs it does not know.
- **Linux, if `npm link` reports `EACCES`:** Node.js is installed for the whole system. Run `npm config set prefix ~/.local`, then `npm link` again, and log in again if `ariolos` is not found. Do not set the prefix if you use nvm. Studio also opens from its icon or with `npm start` without this step.

Setup builds the score engine, downloads Electron and the sound bank, and adds a shortcut to your desktop. `npm link` makes the `ariolos` command available from any folder. The last line opens Studio.

To hear *Night Ferry*, choose **Open…** and select `examples/night-ferry/Project.ariolos` in the downloaded folder.

### Open Studio again

After a build from source, double-click **Ariolos Studio** on your desktop. On Linux you can also find it in the applications menu. Some Linux desktops ask you to allow launching the shortcut the first time.

From a terminal, run **`ariolos studio`** anywhere or **`ariolos studio .`** inside a project to open that piece.

See the [Studio guide](docs/studio.md#opening-studio) if you move the folder or the shortcut is missing.

### Try the CLI

Run these commands in a terminal or ask your AI agent to run them.

```sh
ariolos --version
ariolos new "My first piece" --template example
ariolos check "My first piece"
```

The first command prints the version. The second creates a project with a short example, and the third checks its score. If your terminal or AI app can’t find `ariolos`, see [how to check the command path](docs/cli.md#running-the-command).

If you only need the CLI, you can [skip Studio and the sound bank](docs/cli.md#build-only-the-cli).

## Documentation

[Composing with an AI agent](docs/studio.md#composing-with-an-ai-agent) · [Studio manual](docs/studio.md) · [CLI reference](docs/cli.md) · [Score format](docs/notation.md) · [Architecture](docs/architecture.md)

## License

Ariolos is available under the [PolyForm Noncommercial License 1.0.0](LICENSE.md). You retain the rights to your own compositions. Fonts, sounds and other third-party components have their own terms.

[Licensing guide](docs/licensing.md) · [Required notice](NOTICE) · [Third-party notices](THIRD-PARTY-NOTICES.md)
