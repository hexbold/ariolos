# Architecture

The Ariolos CLI and Ariolos Studio share the same score engine. Both work on `score.ly`, a text file that holds the music in [Strict LilyPond](notation.md). An AI agent can read and edit that file directly and use the CLI to check its changes. Studio watches the file and displays each saved revision.

## Overview

The program has three layers.

| Layer | Location | Written in | Job |
| --- | --- | --- | --- |
| Engine | `crates/`, built to `studio/bin/ariolos` | Rust | Parse, check, engrave, export, import, render audio |
| Ariolos CLI and library modules | `studio/ariolos`, `studio/*.cjs` | JavaScript (Node.js) | Project files, history, edit operations, engine calls |
| Ariolos Studio | `studio/main.cjs`, `studio/preload.cjs`, `studio/renderer/` | JavaScript (Electron) | Window, score view, playback, manual editing |

```text
renderer (sandboxed page)
   |  IPC: named commands with JSON arguments, state events back
main process (main.cjs) ------+
                              +-- session.cjs, project.cjs, operations.cjs, edit modules, engine.cjs
ariolos command (cli.cjs) ----+       |
                                      |  one child process per call: source on stdin, result on stdout
                                  engine binary (studio/bin/ariolos)
```

Two programs are called `ariolos`. `studio/ariolos` is the Node command that a user or an agent runs. `studio/bin/ariolos` is the engine binary, which only the Node layer starts.

The engine keeps no state between calls, and the Node layer never gives it a path into the project folder. The commands read stdin and write stdout. None of them takes the path of a file to write.

### The engine protocol

Every `score` command reads its input from stdin (UTF-8 source of at most 4 MiB, or the bytes of a file to import) and writes one result to stdout: a line of JSON, or the bytes of a PDF, MIDI or `.mscz` file. A refusal writes one line to stderr that starts with a fixed code, for example `unsupported:unterminated`.

| Exit code | `score` commands | `audio` commands |
| --- | --- | --- |
| 2 | The input or the arguments are refused | The plan or the samples are damaged, empty or too long |
| 3 | The gate or a read mode stopped on an internal error, or the LilyPond importer refused the file (the list of refusals is then on stdout as JSON) | Not used |
| 4 | Stdin could not be read or stdout not written | The same |

| Engine command | Result |
| --- | --- |
| `score check --ly` | Verdict of the strict gate as JSON |
| `score parse [--full \| --slices \| --parts]` | Score model, model with source positions, bar slices, part list |
| `score engrave --ly [--font F] [--display JSON]` | SVG pages with click targets and measure boxes |
| `score pdf --ly [--font F] [--display JSON]` | PDF bytes |
| `score midi --ly [--json] [--options JSON]` | Standard MIDI File, or base64 MIDI with a bar map |
| `score musicxml --ly` | MusicXML document and a source map |
| `score mscz --ly` | MuseScore 4 file, with `--muse-sounds` set to play with Muse Sounds |
| `score import --musicxml \| --midi \| --ly` | LilyPond text with an import report. Only `--ly` guarantees Strict LilyPond |
| `audio mix` | Stereo samples (44.1 kHz, 16 bit) from a plan of samples and voices |
| `audio mp3` | MP3 file (256 kbit/s) from such samples |

`score check --ly` exits 0 whenever it reaches a verdict. A score whose last left-hand bar is too short gives this line:

```json
{"engravable":false,"errors":[{"at":"lower.4","code":"L1.bar_length","line":19,"message":"The bar is a half note too short: it lasts 2/4 and its \\time is 4/4. Write the missing notes or rests until the durations add up to exactly one bar.","what":null}],"parsed":true,"warnings":[]}
```

The next sample is the reply of `score engrave --ly --font emmentaler --display '{"paper":"a4","staff_space_mm":1.75,"fit":true}'` for the four-bar piano score of the `example` template. The engine writes it as one line. Here it is broken into lines, the `svg` string is cut and both lists show their first entry.

```json
{"display":{"endless":false,"fit":{"engravings":1,"fits":true},"paper":"a4","staff_space_mm":1.75},
 "engraver":"0.1.0+layout.14.cursor1","font":"emmentaler","format":1,
 "pages":[{"anchors":[{"a":"n:upper.1:0/h0","col":12,"end_col":13,"height":0.006411,"left":0.215274,
                       "line":9,"role":"note_head","top":0.122017,"width":0.010867}],
           "height_mm":297.0,
           "measures":[{"height":0.088384,"k":0,"left":0.207774,"n":1,"top":0.095761,"width":0.147061}],
           "svg":"<svg ...>","width_mm":210.0}],
 "warnings":[]}
```

An anchor is a click target. Its address `a` names the stream, bar label, event index and note head. `line` and `col` give the place in the source, and the box is a fraction of the page. The measure boxes drive bar selection and the playback cursor.

### How the Node layer calls the engine

`engine-process.cjs` starts the binary with `spawn`, without a shell, once per engine command. On Unix the child is the leader of its own process group. The engine calls of one operation share a new private working folder (mode 0700 on Unix). The child's environment holds only that folder as home and temporary folder, a locale and a fixed `PATH`. Each call has a timeout (60 seconds, 120 for engraving and export, 240 for audio) and a cap on stdout and stderr. On a timeout or an abort the process group is killed on Unix, and the child alone on Windows. The folder is removed afterwards.

`engine.cjs` wraps the commands as functions (`check`, `inspect`, `engrave`, `playback`, `exportScore`, `importScore`) and checks the shape of every reply. `engine-svg.cjs` accepts an SVG page only if it uses the small set of elements and attributes that the engraver writes.

Engine calls on one text run side by side: the check, the engraver, the part list, the model and the MIDI. The check decides. If it refuses the score, its message is reported, the other calls are stopped and nothing they returned is used. Two shortcuts save repeated work and never change a result:

- `engine.cjs` keeps the replies of `score parse --full` and `--parts` for the last two texts in memory.
- The first engraving starts with the staff count found in the text. When the part list arrives and asks for another paper or staff size, the score is engraved again with that size.

### Example: exporting a PDF

With the ariolos command on the `PATH` (see the [README](../README.md)):

```bash
ariolos new first-score --template example
ariolos export first-score --pdf
```

The second command takes this path:

1. `studio/ariolos` loads `cli.cjs`, which parses the arguments.
2. `project.readScore` reads `score.ly` through a checked file handle and returns the text with its SHA-256 hash.
3. `operations.exportFile` calls `engine.exportScore`, which runs four engine processes on the same text side by side: `score check --ly`, `score parse --parts` to count staves, `score engrave` to choose paper and staff size (a second time on larger paper if the engraver advises it), and `score pdf` with the expected size. If the engraver chose another size, the PDF is drawn again with it.
4. The Node layer checks that the bytes start with `%PDF-`, reads `score.ly` again and compares the hash, and writes `first-score/exports/first-score.pdf`. An existing file is never replaced. If the name is taken, the file gets a number, as in `first-score (2).pdf`.

### Example: changing a note in Studio

1. The renderer finds the clicked anchor, builds a change object such as `{"action":"input","stream":"upper","bar":"1","index":0,"head":0,"pitch":"c'","duration":"4"}` and calls `window.studio.edit({file, hash, change})`.
2. The preload script forwards it over IPC. The main process checks the sender and calls `Session.edit` in `session.cjs`.
3. `propose` hands the current text and the change to an operation module. The module asks the engine for the model with source positions (`score parse --full`) and returns a new text.
4. The session runs the gate and the engraver on the whole new text, and beside them the MIDI for playback and the list of events. A failure of the gate or the engraver rejects the edit and leaves the file alone.
5. `project.commitEdit` saves both versions to the history and renames a temporary file over `score.ly`.
6. The main process sends a `ready` event with the changed pages, MIDI, bar map, source text and hash.

## The score file as the single source of truth

Everything Ariolos shows or exports is computed from `score.ly`. There is no database. The history, the exports and the performances are copies of earlier states or outputs. Nothing reads them back into the score unless the user restores a snapshot.

| Path in the project folder | Content |
| --- | --- |
| `score.ly` | The score, Strict LilyPond, UTF-8 |
| `Project.ariolos` | Marker `{"format":"ariolos-project","version":1}`. It holds no score data |
| `AGENTS.md`, `ARIOLOS.md` | Instructions and reference for an agent working in the folder |
| `.ariolos/history/` | Snapshots named `<UTC time>-<SHA-256 of the content>.ly`. A snapshot that branches off an older one has `from-<SHA-256 of the parent's file name>-` before the content hash |
| `exports/` | Exported PDF, SVG, MIDI, MusicXML, `.mscz`, WAV and MP3 files |
| `performances/` | Dated folders, written on request with an audio export, with the audio, its MIDI and the score text of that moment |

`project.cjs` reads and writes the files of a project. It refuses symbolic links and hard-linked files, checks every folder on the path, compares file metadata before and after a read, and creates files with exclusive flags. Display settings such as paper size are chosen per call and are not stored in the project. Studio remembers the paper for exports in its profile.

### How an edit is applied

The ariolos command and Studio share one edit path:

```text
change object -> operation module -> new text of score.ly -> gate -> engraver -> history -> rename
```

An operation changes text. For an edit of a note, rest or chord, the parser reports the offset of each event, and the module replaces the matching tokens in the text it was given. All other characters of the file stay as they are, including comments and whitespace. Operations with a wider reach (adding or removing bars, changing the ensemble or the score settings) rewrite the regions they concern and leave the rest of the text alone. The action `source` replaces the whole text. No edit module prints the score from its model, so an edit does not reformat the rest of the file.

The candidate text must then pass the strict gate and engrave to at least one page. `ariolos preview-edit` stops there and prints the candidate. `ariolos edit` and Studio go on to save.

### The file hash

`ariolos events`, `ariolos ensemble` and `ariolos settings` print the SHA-256 hash of the file they read. `ariolos edit <project> <hash> <change-json>` applies the change only if the file still has that hash, and prints the new hash. Studio sends the hash of the revision on screen with every edit and restore.

`replaceScore` in `project.cjs` checks again before writing: the identity of the folder, the inode and timestamps of `score.ly`, and its content hash. It then creates `.ariolos/write.lock` with an exclusive open, so a CLI call and an open Studio window cannot commit at the same moment. It writes the snapshots and a temporary file, verifies once more, renames the temporary file over `score.ly` and removes the lock. A lock left behind by an interrupted save blocks later saves until it is deleted by hand.

The lock binds only Ariolos processes. An agent or a text editor writes `score.ly` directly and takes no lock. The hash makes sure that Ariolos never saves an edit that was computed from an older text. A write by another program in the short interval between the last check and the rename is lost.

### How Studio notices outside changes

`Session` in `session.cjs` reads the metadata of `score.ly` every 250 ms. It reads the file when device, inode, size or a timestamp differs, and at least every 15 seconds. A new hash starts a refresh: check, engrave, MIDI, part list. Before the result is shown the file is read once more, so pages, sound and labels always belong to one revision.

An invalid file produces an error event with the gate's message, and the renderer keeps the last valid pages. Each valid revision that Studio observes is saved as a snapshot.

## Engine crates

The Cargo workspace at the repository root has fourteen crates. The table lists the dependencies between them, taken from the `Cargo.toml` files.

| Crate | Depends on |
| --- | --- |
| `ariolos-lex`, `ariolos-core`, `ariolos-gm`, `ariolos-audio`, `ariolos-process` | none |
| `ariolos-score` | lex |
| `ariolos-engrave` | lex, score |
| `ariolos-musicxml` | lex, score, engrave, gm |
| `ariolos-midi` | score, musicxml |
| `ariolos-mscz` | gm |
| `ariolos-import` | score, engrave, gm |
| `ariolos-lyimport` | lex, score, engrave, musicxml, midi, import |
| `ariolos-render` | process |
| `ariolos-cli` | audio, core, lex, score, engrave, musicxml, midi, mscz, import, lyimport, and render on Unix |

External crates are few: `serde` and `serde_json`, `ttf-parser`, `pdf-writer` and `subsetter` in the engraver, `roxmltree` and `miniz_oxide` for reading MusicXML, `lewton` and `rusty_mp3` for WAV and MP3 export, `libc` on Unix. All `unsafe` code is in `ariolos-process` and `ariolos-render`, around `libc` calls.

### The input side: parser first, gate second

The parser (`ariolos-lex` and `ariolos-score`) turns any text into a model and does not judge it. The lexer never fails. Every character except a byte order mark at the start lies in a token or in whitespace. A character that no other kind takes becomes an `Other` token of its own, and an unterminated string, comment, Scheme datum or markup runs to the end of the input. The parser refuses a file only for nine structural reasons, such as an unbalanced brace, a note-name language other than English or a file that is too large. Everything else is kept. A bar that contains something outside the bar grammar is stored as text, and so is an unknown construct outside the bars. Comments are part of the model.

The parser does not store whitespace, so printing a model gives a canonical layout that can differ from the original bytes. Edits therefore work on the source text.

The strict gate (`ariolos_lyimport::strict::check_source`) decides whether a parsed file is Strict LilyPond. It has three layers:

1. The parser's findings become errors: normalized spellings, missing durations, bars kept as text.
2. The file is checked against the rules of the notation: order of the file, header, bar lengths against the meter, part declarations, repeats, lyrics. Command names must come from closed lists that are tied to the engraver's tables.
3. The engraver's front end must read the file without dropping music.

A source guard also reports embedded Scheme and directives that read other files. The result is a `Verdict` with errors, warnings and the flag `engravable`. Each issue has a fixed code, a line, a place such as `lower.4` and a message that says what to write instead.

With this split the parser also reads files that are not strict yet. The importers, the exporters and the edit modules read through the same parser, and only the gate knows the rules of the notation.

### ariolos-lex

`tokenize(source) -> Vec<Token>` runs in linear time without recursion. A token has a kind (its lexical shape), the mode it is read in (file level and blocks such as `\header`, the `\paper`, `\layout` and `\midi` blocks, notes, chords, drums, figures or lyrics), its text, offsets in code points and flags for the whitespace before it. The lists in `words/` hold the vocabulary of LilyPond 2.26.0, written by `words/generate`, and, kept by hand, the markup commands of 2.24 that 2.26.0 does not define. The lexer asks them three things: whether a backslash word is defined (`Command`) or a variable (`Reference`), whether a word is a note name of the language in force or a drum name, and how many arguments a markup command takes. Beyond that, `words::is` answers whether a word is a dynamic, an articulation, a key mode, a unit or a context name. The module `guard` is the source guard that the gate and the LilyPond importer use.

### ariolos-score

Holds the score model, the parser and the printer. `Score` in `model.rs` is a set of serde types that serialize to canonical JSON with sorted keys. A `Score` has a list of streams, measures with one bar per stream, and a head and a tail of top-level items such as the header, the assemblies and the `\score` block.

`parse_detailed` returns `Parsed`: the model, the findings and a list of JSON pointers with the source offset of each note, rest and chord. `parse_export` is a wider reading for the exporters and the LilyPond importer. It also takes relative pitch, German and Dutch note names and files without a `\language` line. `print_score` writes a model as text with one bar variable per line. The importers use it.

### ariolos-core

Holds the display setting that `score engrave --display` and `score pdf` accept (`display::ScoreDisplay`: paper, staff size, fit, endless strip, hiding of resting staves, combining of player pairs) with its validation, and the error code for invalid arguments.

### ariolos-gm

One table of the 128 General MIDI program names that Strict LilyPond accepts as `midiInstrument`, each with a MusicXML sound id. MusicXML export, import and `.mscz` export share it.

### ariolos-engrave

The engraver. `engrave(source, options)` runs the whole chain. `app::reply` and `app::pdf` are the entry points behind `score engrave` and `score pdf`.

1. `front.rs` walks the score model and builds the intermediate representation, `ir::Piece`: staves, voices, measures and events with exact onsets as fractions. It holds musical facts and no geometry. Anything it cannot draw is refused with a `front.*` code.
2. `combine.rs` is an optional pass that shows two players of a pair on one staff.
3. `notation.rs` decides, measure by measure and without x positions, the staff positions, printed accidentals, stem directions, flags, beam groups, tuplet brackets and rest positions.
4. `layout/columns.rs` builds the rhythmic columns of a measure. `layout/spacing.rs` gives each gap a spring with an ideal length from the note values and a minimum length from the glyphs.
5. `layout/breaking.rs` breaks lines by dynamic programming over the bar lines. The cost of a line is the square of the force that justifies it, with terms that keep neighboring lines alike.
6. `layout/system.rs` draws one system and calls the detail stages: `stems.rs`, `beams.rs` (slope from the interval of the outer notes, ends snapped to the staff lines), `ties.rs`, `slurs.rs` (a curve fitted around the notes between its ends), `tuplets.rs`, `lyrics.rs`, `voltas.rs`, `ottavas.rs`, `trills.rs`, `glissandi.rs` and `labels.rs` for names, braces and brackets.
7. `layout/marks.rs` and `layout/outside.rs` place articulations, fingerings, dynamics, hairpins, texts, tempo and pedal marks. Collisions are avoided with an outline of the ink already on the staff: a mark takes the nearest free place, and marks of one kind share rows. A skyline of each staff's ink then sets the distance to the next staff.
8. `layout/pages.rs` breaks pages by dynamic programming over the system heights and adds the title block. `layout/fit.rs` searches the largest staff size at which the score fits its paper. `layout/visibility.rs` hides resting staves when asked.

The result is a `scene::Engraving`: pages of systems of drawing items (glyphs, lines, polygons, paths, text) in staff spaces, each with a role and an address. Three writers read the scene:

- `svg.rs` writes one document per page with every glyph outline defined once and all colors set to `currentColor`.
- `pdf.rs` writes the same outlines and embeds a subset of the text font, so text can be searched. The PDF has no date and no compression, so equal input gives equal bytes.
- `dump.rs` writes one text line per item for tests.

`checks.rs` tests invariants of a scene, for example that note heads do not overlap and that every stem touches its head. `source.rs` finds the source position of each engraved object for the anchors.

Two music fonts are compiled into the binary: Emmentaler, the default, and Bravura. `font.rs` reads glyph outlines with `ttf-parser` and the glyph metadata from a JSON file per font. Bravura is addressed by SMuFL code point. Emmentaler has no SMuFL code points, so its metadata maps SMuFL names to glyph names, and a few glyphs it lacks come from Bravura. Text is set in TeX Gyre Schola, also compiled in, through `text.rs`, which measures strings with the font's advances and pair kerning. The fonts keep their own licenses, which are in `crates/ariolos-engrave/fonts/`.

### ariolos-musicxml

`export_source` reads the text with `parse_export`, interprets it into a `Timeline` (contexts, variables, voices and timing resolved to events with exact times) and a measure grid, and writes MusicXML 4.0 partwise. It writes what a reader of the file would otherwise have to work out: printed accidentals, beams by meter, explicit voices. A source map links notes back to source positions. The drum tables come from the engraver.

### ariolos-midi

`render_source_with` produces a format 1 Standard MIDI File at 960 ticks per quarter note and a bar map. It uses the timeline and measure grid of `ariolos-musicxml`, so bars and ticks agree with the MusicXML export. Track 0 holds tempo and time signatures, then one track follows per staff. A part plays on one channel, drums on channel 10. Pizzicato notes of bowed strings get a channel of their own. Repeats are played out.

Playback follows these rules:

- Dynamics and hairpins become a loudness curve that sets velocities and, on sustained sounds, controller 11.
- Tempo marks, ritardando and fermatas become tempo events.
- Staccato plays half the written length, staccatissimo a quarter, portato three quarters.
- Grace notes, trills, mordents, turns, tremolos, arpeggios and glissandi are played as notes or pitch bend.
- The sustain pedal is controller 64.

`Performance` scales these effects and is read from `--options`.

### ariolos-mscz

`convert` takes the MusicXML that `ariolos-musicxml` writes, builds the score model of MuseScore 4 and writes `score.mscx`, a style file and the container file into a ZIP. A construct it cannot express refuses the whole score with a code. It never writes a partial file. MuseScore is not needed.

`score mscz --ly --muse-sounds` also assigns each part a sound from the free Muse Sounds packs, and `--list` prints the assignment as JSON instead of writing the file. A part without a matching sound plays with MuseScore's own MS Basic.

### ariolos-import

`read_musicxml` reads `.musicxml`, `.xml` and compressed `.mxl` files and prints a score at sounding pitch with a report of its changes. `midi::read_midi` imports a Standard MIDI File in stages: events, parts, tempo, meter, key, ornaments, quantization, staff split, voices, pitch spelling and notation. Both are bounded (64 parts, 5000 measures, 200,000 note heads, 64 MiB input).

### ariolos-lyimport

`import_ly` converts a general LilyPond file to Strict LilyPond. A guard refuses what must not be read, such as embedded Scheme. The file is read with `parse_export`, which resolves relative pitch to absolute pitch. A fixed list of transforms then rewrites what it knows. For example, `\transpose` is applied to its notes, and music written outside bar variables is cut into one variable per bar.

The result must pass the strict gate and a meaning check: the original and the result are both interpreted and rendered to MIDI by the engine's own code and must give the same notation and the same sound. A file that needs no change is returned byte for byte. The Node layer sends the output of the MusicXML and MIDI importers through this importer too, so every imported project has passed the same gate.

This crate also contains the strict gate, because the importer runs the gate on its own result.

### ariolos-audio

Turns prepared audio data into sound for `audio mix` and `audio mp3`. `mix` reads a plan: compressed samples and a list of voices, each with its start, length, speed, level and loop. It decodes the samples and adds the voices up. `mp3` encodes the result. The crate opens no file and starts no program.

Which sample plays when and how loud is decided in the Node layer by `studio/engine-synth.cjs`. It reads the sound bank and the MIDI file with the code of Studio's live player.

### ariolos-process

Holds the resource limits of a score worker and the watch that ends a worker whose parent process is gone. The crate is compiled on Unix only (`#![cfg(unix)]`).

### ariolos-render

Contains the self-confinement of a score worker (`sandbox`). Like `ariolos-process`, it is compiled on Unix only.

Confinement of the engine differs by platform:

- On every platform the Node layer applies the limits described under "How the Node layer calls the engine".
- On Unix every `score` command first calls `sandbox::worker::enter`. The Node layer sets `ARIOLOS_PARENT_WATCH`, and a watch thread ends the worker when its parent process is gone.
- On macOS the Node layer also sets `ARIOLOS_WORKER_LIMITS`. The worker then sets a CPU time limit and turns off core dumps. It has no file system or network isolation.
- For Linux on x86_64 the crate contains a full confinement: user, network, IPC and PID namespaces, resource limits, a capability drop, Landlock rules and a seccomp filter. A caller requests it with the environment variable `ARIOLOS_WORKER_CONFINE`. The ariolos command and Studio do not set it.
- On Windows the engine has no worker limits and no parent watch, because `ariolos-process` and `ariolos-render` are not compiled there. The Node layer kills only the child process.

### ariolos-cli

The package `ariolos-studio-cli` builds the binary `ariolos`. `main.rs` dispatches the commands in the table above to the modules `score`, `engrave`, `midi`, `musicxml`, `mscz`, `import` and `audio`. Panics in the gate and the engraver are caught and reported as one line with a fixed code.

## Studio

### Processes and IPC

The main process (`main.cjs`) owns the window, one `Session` for the open project, the folder browser (`library.cjs`) and a table of commands. The renderer runs with `sandbox: true`, context isolation and no Node integration. `preload.cjs` exposes `window.studio` with one async function per command and `subscribe` for state events.

A call goes through `ipcRenderer.invoke('studio', name, argument)`. The handler accepts it only from the main frame of the window at `studio://app/index.html` and only for a name in the table. Commands that write (`edit`, `restore`, `export`, `archive`, `clear`) never overlap.

The renderer sends change objects, a file path and a hash. The main process sends state events (`open`, `pending`, `ready`, `error`, `notice`, `files`, `library`, `action`). A `ready` event carries the SVG pages with anchors and measure boxes (for a page that did not change only its number, see `page-transfer.js`), the MIDI bytes, the bar map, the source text and a summary of parts and bars. The renderer has no file or process access. Pages are shown as images from blob URLs and are never inserted as markup. An unchanged page keeps its image.

The renderer is plain ES modules without a framework. `app.js` handles state events and the transport, `score.js` the pages, zoom and measure boxes, `editor.js` selection, note input and the change objects.

### Content security policy and custom protocol

The page is served through the scheme `studio://app/`. The handler answers GET requests for `index.html`, for script and style files directly in `renderer/`, and for the icon and the interface fonts in `assets/`. Every file it serves carries this policy:

```text
default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; font-src 'self';
img-src 'self' blob:; media-src blob:; connect-src 'none'; frame-src 'none'; object-src 'none';
base-uri 'none'; form-action 'none'
```

With `connect-src 'none'` the page cannot open network connections. New windows, navigation and downloads are blocked. Permission requests are denied, except Web MIDI for five seconds after a click on the MIDI input picker. Studio contains two fixed help links that open in the system browser.

### Playback

Playback runs in the renderer on Web Audio. The main process supplies the MIDI file and bar map from `score midi --ly --json`. `player-midi.js` parses the file into notes with their controller curves. `player.js` schedules notes against the clock of the `AudioContext` with a short lookahead, follows the cursor through the bar map and loops a selected range of bars.

If `assets/MuseScore_General_HQ.sf3` exists, the renderer receives its bytes over IPC. `player-samples.js` reads the SoundFont tables and decodes only the Ogg Vorbis samples that the notes ahead need. Without the bank a built-in additive synthesizer in `player.js` plays instead.

A typed note sounds at the key press, before the engine has seen it. If the check refuses the note, the window reports the error and the score stays as it was.

### Operation modules

The files in `studio/` named after a notation topic (`edit.cjs`, `rhythm.cjs`, `voices.cjs`, `lyrics.cjs`, `harmony.cjs`, `repeats.cjs`, `ensemble.cjs`, `score-settings.cjs`, `append-bar.cjs` and others) are the shared edit layer. Each takes the score text and a change object and returns a new text with the place to focus next. `propose` in `session.cjs` routes a change by its `action` field: bar, ensemble and settings changes go to their own modules, and every other action goes to `editScore` in `edit.cjs`, which calls the topic modules.

`ariolos edit` and Studio call the same function, so every manual edit in Studio is also a CLI operation that an agent can run. A module that cannot handle a construct fails with `unsupported_edit`, and the passage has to be edited in `score.ly`.

### Undo and history

Studio has no in-memory undo stack. Every edit makes sure that the history holds the text before and the text after. Undo and redo restore a neighboring snapshot through the same path as an edit: hash check, gate, engraver, lock, rename. A new edit after an undo starts a branch, and the snapshot name records its parent.

The history keeps the 50 newest snapshots. A snapshot whose content no longer matches the hash in its name is refused. `ariolos history` lists snapshots, and `ariolos restore` writes one as a new `.ly` file beside the score.

### Build and packaging

`native/build.cjs` builds the engine with Cargo from the locked dependency versions and copies the binary, the notices of its dependencies and the four text font files to `studio/bin/`. It writes a receipt, `engine.json`, with a hash of each file and one hash over the build script and `Cargo.lock`. The packaging scripts refuse an engine that does not match its receipt.

`scripts/fetch-sounds.cjs` downloads the sound bank from one fixed address and checks the SHA-256 of the archive and of the bank. `release/` builds the apps for macOS, Windows and Linux: it bundles the entry points with esbuild, takes the Electron runtime and the other inputs by pinned hash from `release/inputs.json`, and checks the finished archive file by file.

## Testing

- Unit tests sit beside the code in the crates. Rust tests run with Cargo per crate.
- Engraver tests in `crates/ariolos-engrave/tests/` engrave small scores from `tests/fixtures/` and assert on the geometry of the scene: positions, distances and overlaps. They also run the invariants of `checks.rs` over the fixtures. One test renders a hand-made scene to SVG and PDF and checks the pixels (the PDF only when `pdftoppm` is installed).
- Lexer and parser tests check tokens and models against fixture files, behavior on malformed input and linear running time.
- Importer tests are round trips: a score is exported with the engine's own exporters, imported again and compared. Strict fixtures must come back from the LilyPond importer unchanged. Some importer tests use a GNU LilyPond binary when one is installed and are skipped otherwise.
- `crates/ariolos-cli/tests/` runs the built binary and checks stdout, stderr and exit codes.
- `studio/test/*.test.cjs` are Node tests of the project files, the session, the operation modules and the ariolos command against the real engine. The `renderer-*.test.cjs` files load the real page in jsdom and drive the editor without a window.
- `studio/test/large-score.test.cjs` guards the speed with large scores. It counts the engine calls of one edit and the pages sent to the window, and compares the processor time of a score with that of one four times as long. It has no time limits in seconds.
- `studio/test/*.e2e.cjs` start Electron through Playwright and use real pointer and keyboard events.

The Studio tests need the built engine in `studio/bin/` and run with npm. `npm test` runs every `*.test.cjs` file, `test:renderer` only the `renderer-*.test.cjs` files, and `test:desktop` the Electron tests.

```bash
cd studio
npm test
npm run test:renderer
npm run test:desktop
```

### Speed with large scores

`studio/bench/` builds three scores (piano with 120 bars, string quartet with 200, orchestra with 30 staves and 400 bars) and measures them. It reports the shortest of several runs and the processor time.

```bash
cd studio
node bench/bench.cjs                      # commands and edits, all three scores
node bench/bench.cjs orchestra --calls    # and list the engine calls of each step
node bench/bench.cjs path/to/score.ly     # a score of your own, which is only read
node bench/desktop.cjs                    # the window: heard, visible, scrolling, zoom
```

The targets, on a recent Mac without other load:

- A typed note is heard at once, below 50 ms, whatever the size of the score. A later sound disturbs playing.
- The new page is visible within 300 ms for piano and quartet, and within 1 second for the orchestra. Typing then keeps its flow.
- The work for one edit grows in step with the score, not with its square.
- Scrolling and zooming keep the frame rate of the screen.

On an Apple M1 with other programs running, a note is visible after 0.11 s in the piano score, 0.21 s in the quartet and 1.4 s in the orchestra. The orchestra still misses its target. About 0.9 s of that is the engraving, which lays out the whole score, and 0.25 s the index of notes and marks that the window builds for every revision (`makeIndex`).

## Limits and known gaps

- Strict LilyPond has no Scheme code, includes, `\relative`, `\transpose`, `\override`, `\paper` blocks or manual breaks. Note names are English and pitches are absolute sounding pitches. Quarter tones are refused. A file has one `\score`.
- The engraver sets A4, B4, A3, A2, Letter, Legal and Tabloid paper, upright or sideways (`paper` and `landscape` in `score engrave --display`). Text has no ligatures and no complex scripts. A character missing from the text font is drawn as an empty glyph.
- Known drawing defects are kept as fixtures named `later-*` in `crates/ariolos-engrave/tests/fixtures/m4/`. On a page that carries the warning `layout.overfull` the page is made longer than its paper. The endless strip has no title block.
- The engraver has no incremental layout. Every request lays out the whole piece, so the time of an edit grows with the length of the score.
- `.mscz` export and the LilyPond importer refuse a score they cannot convert in full.
- Outside writers are not locked. See "The file hash".
- The history holds only revisions that Studio observed or that `ariolos edit` wrote.
- Audio export needs the sound bank. Without it Studio plays with the built-in synthesizer.
- The release scripts in `studio/release/` build apps for macOS on Apple silicon, 64-bit Windows and 64-bit Linux, each on its own system. The full Linux confinement is not used by the shipped programs, and Windows has the gaps listed under "ariolos-render".
- The ariolos commands and the engine samples in this document were run on macOS on Apple silicon. The engine tests, the Studio tests and the installation have also been run on 64-bit Windows and Ubuntu 24.04.
