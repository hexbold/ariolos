# Ariolos CLI

The `ariolos` command works on score projects from a shell. It checks a score, lists its contents, applies edits as operations, and exports and imports files. Ariolos Studio, the desktop editor ([manual](studio.md)), calls the same code for these tasks, so the command and Studio accept the same scores.

The score format is Strict LilyPond, a defined subset of the GNU LilyPond input language, described in the [notation reference](notation.md). Ariolos does not contain or run GNU LilyPond. The command starts the engine, a separate binary that contains the parser and the engraver, and passes it the score text.

## Running the command

The [install script](../README.md#install) sets up the `ariolos` command: in `~/.local/bin` on macOS and Linux, and in the app folder under `%LOCALAPPDATA%\Programs` on Windows. Open a new terminal after the installation.

A [build from source](../README.md#build-from-source) also contains both Studio and the CLI. From the `studio` directory, `node ariolos --version` runs the CLI in this checkout. From any other folder, you can give Node the full path to the `studio/ariolos` script.

The [`npm link`](https://docs.npmjs.com/cli/commands/npm-link/) step of that build links the `ariolos` command to this checkout. If you move the checkout, run `npm link` again from the new `studio` directory and [update the shortcut](studio.md#opening-studio).

If you already have Ariolos installed, check which copy your shell uses before linking another one. The same check helps if the command is missing.

| System | Find the command | Directory to include in `PATH` |
| --- | --- | --- |
| macOS and Linux | `command -v ariolos` | `~/.local/bin`, or for a build from source the `bin` directory under the path printed by `npm prefix -g` |
| Windows PowerShell | `Get-Command ariolos` | `%LOCALAPPDATA%\Programs\Ariolos Studio\resources\bin`, or for a build from source the directory printed by `npm prefix -g` |

If PowerShell says that running scripts is disabled, type `ariolos.cmd`. `Set-ExecutionPolicy -Scope CurrentUser RemoteSigned` allows the short name for your user account.

After changing `PATH`, restart your terminal and AI app. Ask the agent to run `ariolos --version` in the project folder. Its environment may differ from your terminal. If necessary, give it the full path of the command: `~/.local/bin/ariolos` on macOS and Linux, `%LOCALAPPDATA%\Programs\Ariolos Studio\resources\bin\ariolos.cmd` on Windows. With a build from source, ask it to run the `studio/ariolos` script with Node.

The examples below assume the short command is available.

### Open Studio

With the full installation, `ariolos studio` opens the desktop app and returns control to your terminal. If Studio is already running, it brings the window to the front.

| Command | Opens |
| --- | --- |
| `ariolos studio` | Studio from any folder |
| `ariolos studio .` | The project in the current folder |
| `ariolos studio "My Quartet"` | A project or a folder of projects |
| `ariolos studio "My Quartet/Project.ariolos"` | A specific project file |

### Build only the CLI

For a terminal or AI agent that works without Studio, you can skip Electron and the sound bank. You’ll need Node.js 22.17 or later (not 24.0 or 24.1) and the [Rust build tools](../README.md#build-from-source). From the repository root, build the engine and check an example score.

```sh
cd studio
npm run build:engine
node ariolos inspect ../examples/night-ferry --json
node ariolos check ../examples/night-ferry
node ariolos export ../examples/night-ferry --pdf
```

The same `npm link` step works for this setup. See [audio and the sound bank](#audio-and-the-sound-bank) for WAV and MP3 export.

## The project folder

A project is a folder. `ariolos new` creates it with these entries:

| Entry | Content |
| --- | --- |
| `score.ly` | The score in Strict LilyPond. This is the only file that holds music. |
| `Project.ariolos` | A marker with the text `{"format":"ariolos-project","version":1}`. It identifies the folder as a project and opens it in Studio. |
| `ARIOLOS.md` | The project guide: file layout, notation, check results and the main commands. |
| `AGENTS.md` | Short instructions for an AI agent working in the folder. |
| `exports/` | Exported files. |
| `performances/` | Saved recordings, one dated folder each. |
| `.ariolos/history/` | Snapshots of earlier versions of `score.ly`. |

`Project.ariolos`, `ARIOLOS.md` and `AGENTS.md` are copied from [studio/templates/](../studio/templates). The score comes from the chosen template. The folder name becomes the title.

Most commands take a `<score>` argument. It can be a project folder, a `Project.ariolos` file or any `.ly` file. Use `.` for the current folder. `check`, `inspect`, `events`, `ensemble`, `settings` and `export` also work on a `.ly` file outside a project. `edit`, `preview-edit`, `history`, `restore`, `archive`, `docs` with an argument and `export --save-recording` need a project.

A score file is UTF-8 text of at most 4 MiB.

## Output and exit codes

Without `--json`, a command prints its result as text on standard output. A failure goes to standard error as a message that starts with `ariolos:`. With `--json`, a command prints one JSON object on standard output in every case and nothing on standard error. `--json` can stand anywhere on the line. A `--` ends the options, so a folder named `--help` can follow it.

| Exit code | Meaning |
| --- | --- |
| 0 | Success. |
| 1 | The score is not valid Strict LilyPond or cannot be engraved. This is also the code when an edit would produce such a score. |
| 2 | Wrong usage: unknown command or option, wrong number of arguments, a project command on a `.ly` file outside a project. |
| 3 | The operation failed: a file is missing or already exists, the hash is stale, an edit or an import is refused, a tool is missing. |

A failure in JSON mode has the shape below. Test `exit` to tell the cases apart. `code` is `usage` for exit code 2. Otherwise it names the cause, such as `invalid_score`, `ENOENT`, `EEXIST`, `invalid_edit` or `import_refused`, and it is `operation_failed` when the cause has no code of its own. A failed score check adds the check result as `details`, and a refused import adds its list of refusals.

```json
{"error":"The score changed. Refresh before editing.","code":"operation_failed","exit":3}
```

`ariolos --help` prints the command list (`{"help"}` with `--json`), and `ariolos --version` prints the version (`{"version"}`).

## Commands

### new

```bash
ariolos new Nocturne --template piano
```

Creates a project in a new folder. The parent folder must exist and the folder itself must not. `--template` takes one of these keys, and `empty` is the default.

| Key | Score |
| --- | --- |
| `empty` | One unnamed staff with a piano sound |
| `piano` | Piano, two staves |
| `violin-piano`, `cello-piano` | Solo instrument and piano |
| `quartet` | Two violins, viola and cello |
| `jazz` | Trumpet, tenor saxophone, piano, upright bass and drum kit |
| `orchestra` | 30 parts in woodwind, brass, percussion and string groups |
| `example` | A four-bar piano piece with notes |

All templates except `example` start with one empty 4/4 bar. The command prints the path of the new `score.ly`. With `--json`:

```json
{"path":"/path/to/Nocturne/score.ly","warnings":[],"report":[]}
```

### check

```bash
ariolos check Nocturne
```

Checks that the score is valid Strict LilyPond and that the engraver can lay it out. A valid score prints `OK` and the path and exits with 0. An invalid score prints one line per error with line number, bar variable, error code and message, and exits with 1. Warnings follow as `Warning` lines and do not change the exit code. The message says what is wrong and what to write instead. The JSON form for a score whose first bar is too short:

```json
{"engravable":false,"errors":[{"at":"upper.1","code":"L1.bar_length","line":9,"message":"The bar is a half note too short: it lasts 2/4 and its \\time is 4/4. Write the missing notes or rests until the durations add up to exactly one bar.","what":null}],"parsed":true,"warnings":[],"valid":false,"path":"/path/to/Nocturne/score.ly"}
```

`valid` is true when `parsed` and `engravable` are true and `errors` is empty.

### inspect

```bash
ariolos inspect Nocturne
```

Prints the title, the number of bars and one line per part with its streams. A stream is one line of music on a staff, such as one hand of a piano, and its name is the prefix of its bar variables (`upper.1`, `upper.2`). See [Terms](notation.md#terms). The JSON form adds the bar labels:

```json
{"title":"Nocturne","bars":1,"barLabels":["1"],"parts":[{"instrument":"acoustic grand","name":"Piano","percussion":false,"short_name":"Pno.","staves":2,"stream_staves":{"lower":2,"upper":1},"streams":["upper","lower"]}],"streams":["upper","lower"],"warnings":[],"path":"/path/to/Nocturne/score.ly"}
```

### events

```bash
ariolos events Nocturne
```

Prints the file hash and then one line per note, chord or rest: stream, bar label, event index, pitches (`r` for a rest) and duration.

```text
5b693dacc23f90baaf7a68c3daedef4e1a8f01dabe0dd96a53d27809311fa69c
upper.1:0  r  1
lower.1:0  r  1
```

The JSON form is `{"path", "hash", "events"}`. Each event carries its address and what is attached to it. This is one event, shortened:

```json
{"stream":"upper","bar":"1","index":0,"pitches":[],"duration":"1","dynamic":"","articulation":"","fingering":"","postMarks":[],"tied":false,"chord":false,"fullRest":true,"line":9,"col":12,"clef":"treble","onset":0,"tempo":{"bpm":96,"unit":"4","label":"","explicit":true},"meter":{"meter":"4/4","explicit":true},"barline":{"value":"|."}}
```

`index` counts the events of one stream in one bar from zero, across all voices. `onset` is the position in the bar in 512ths of a whole note. `line` and `col` point into `score.ly`. On a drum staff, `drums` lists the instruments of the event. [Edit actions](editing.md) describes the fields that edits use.

### ensemble

```bash
ariolos ensemble Nocturne
```

Prints the file hash and one line per part: part ID, name and streams. A leading `+` marks a part that shares a bracket with the part above it. A part is one player, so a piano is one part with two streams. The ID is what `export --part` and the `ensemble` edit take. The JSON form is `{"path", "hash", "parts", "catalog"}`. `catalog` lists the instruments that an `ensemble` edit can add. One entry of `parts`:

```json
{"kind":"piano","join":false,"name":"Piano","short":"Pno.","sound":"acoustic grand","streams":["upper","lower"],"id":"upper"}
```

### settings

```bash
ariolos settings Nocturne --json
```

Prints the file hash and the score settings that the `settings` edit can change.

```json
{"path":"/path/to/Nocturne/score.ly","hash":"5b693dac...","settings":{"title":"Nocturne","subtitle":"","poet":"","composer":"","opus":"","tempo":96,"key":"c","mode":"major","meter":"4/4","meterEditable":true}}
```

### edit

```bash
ariolos edit Nocturne 5b693dacc23f90baaf7a68c3daedef4e1a8f01dabe0dd96a53d27809311fa69c '{"action":"settings","tempo":72}'
```

With `-` in place of the change, the command reads it from standard input. Use this in Windows PowerShell 5.1, which removes the quotes from a JSON argument:

```powershell
'{"action":"settings","tempo":72}' | ariolos edit Nocturne 5b693dacc23f90baaf7a68c3daedef4e1a8f01dabe0dd96a53d27809311fa69c -
```

PowerShell 5.1 sends plain ASCII, so write other characters as `\u` escapes there.

Applies one change to a project and saves it. The arguments are the project, the hash of the file the change was planned against, and the change as one JSON object. See [Edit operations](#edit-operations). The command prints the new hash and the path. With `--json`:

```json
{"path":"/path/to/Nocturne/score.ly","hash":"b46216c8...","id":"<time>-b46216c8....ly","focus":null}
```

`id` is the history snapshot of the new version. `focus` is the event that the change ends on as `{"stream","bar","index","head"}`, or null for a change without one, as here.

### preview-edit

Takes the same arguments as `edit`, runs the same checks and writes nothing. It prints the score text that `edit` would save. The JSON form is `{"path", "hash", "source", "focus"}` with the unchanged hash. Some operations add a `summary`, for example the bar counts before and after a change of meter.

### export

```bash
ariolos export Nocturne --pdf
```

Writes the score in one format and prints the path of the new file. See [Exports](#exports).

```json
{"path":"/path/to/Nocturne/exports/Nocturne.pdf","format":"pdf"}
```

### import

```bash
ariolos new Tune --template example
ariolos export Tune --midi --output sketch.mid
ariolos import sketch.mid Sketch
```

Creates a new project from a MIDI, MusicXML or LilyPond file. The example makes a project with notes, exports it as MIDI and imports that file into the new folder `Sketch`. See [Importing files](#importing-files).

### history

```bash
ariolos history Nocturne
```

Lists the snapshots in `.ariolos/history/`, newest first, as time and ID. `edit` stores the score before and after each change. Studio stores each valid version it sees while the project is open. The folder keeps the 50 newest snapshots. The JSON form is `{"versions":[{"id","time"}]}`. The command also works when `score.ly` is missing or damaged.

### restore

```bash
ariolos restore Nocturne "$(ariolos history Nocturne | awk 'NR==1 {print $2}')"
```

Copies a snapshot into the project folder as `Restored <date> <time>.ly` and prints its path (`{"path"}` with `--json`). It never replaces `score.ly`. To go back to that version, check the copy and save it as `score.ly`. The second argument is a snapshot ID from `ariolos history`. The example takes the newest one.

### archive

```bash
ariolos archive Nocturne --history
```

Packs the project into a ZIP file and prints its path (`{"path"}` with `--json`). The archive holds `score.ly`, `Project.ariolos`, the two guides and the empty standard folders. `--exports`, `--performances` and `--history` add the files of those folders. Other files in the project folder are left out. Without `--output path.zip` the file is written next to the project folder as `<folder>.zip`. An archive holds at most 1,024 entries and 512 MiB of data.

### docs

```bash
ariolos docs
```

Prints the project guide, the file [studio/templates/ARIOLOS.md](../studio/templates/ARIOLOS.md). `ariolos docs --notation` prints the [notation reference](notation.md) and `ariolos docs --edit` the [edit actions](editing.md). With a project argument (`ariolos docs Nocturne`) it copies `ARIOLOS.md` and `AGENTS.md` into the project if they are missing, prints the names it restored and leaves existing files alone. The JSON forms are `{"manual"}` with the whole text and `{"files"}` with the restored names.

## Edit operations

An edit is one JSON object with an `action` and the fields of that action. `edit` and `preview-edit` take it as a single argument, so quote it for the shell.

The file hash is the SHA-256 of `score.ly` as 64 hexadecimal characters. `events`, `ensemble` and `settings` return it. `edit` compares the hash it is given with the file on disk and stops with exit code 3 if they differ. Pass the hash from the read on which the change was planned. Every successful `edit` returns the new hash.

`edit` checks the current score, applies the change to the text, checks the result and engraves it. Only then does it replace `score.ly`, in one step, and store both versions in the history. A result that is not valid ends with exit code 1 and leaves the file as it was. An operation that cannot be applied to the addressed music ends with exit code 3 and the code `invalid_edit` or `unsupported_edit`. The message says why. For such music, edit `score.ly` as text.

Most actions address one event with `stream`, `bar` and `index` from `events`. `bar` is the label as a string. `head` selects a chord tone, counted from zero in the order of `pitches`. Indices change when an edit adds or removes events, so read `events` again after each edit.

Pitches are absolute, with English note names: `c'` is middle C, `fs'` the F sharp above it and `bf` the B flat below it. Durations are strings such as `"4"`, `"8."` or `"2.."`.

Notes, rests and voices:

| Action | What it does |
| --- | --- |
| `input` | Writes a note (`pitch`), a rest (`"r"`) or a chord (`pitches`) with a `duration`. `offset` starts inside a rest. `"acrossBars":true` continues over the barline with a tie. `"mode":"insert"` shifts the following music, into later bars unless `"acrossBars"` is false. |
| `pitch` | Replaces the pitch of one head. |
| `transpose` | Moves one head by `semitones`: 1, -1, 12 or -12. |
| `add` | Adds a chord tone. |
| `delete` | Removes a chord tone. Removing the only tone leaves a rest. |
| `rest` | Replaces the event with a rest. |
| `duration` | Changes the note value. A shorter value leaves rests, a longer one takes the rests that follow. |
| `accidental` | Sets the accidental, respells the pitch enharmonically, or forces, parenthesizes or resets the printed sign. |
| `tie` | Adds or removes a tie on the whole note or chord. |
| `headTie` | Adds or removes a tie on one chord tone. |
| `commonTies` | Ties or unties the pitches that adjacent events share, up to `end`. |
| `tiedDuration` | Sets the total length of a chain of tied notes. |
| `tuplet` | Turns `duration` at the event into a tuplet of `actual` notes in the time of `normal`. |
| `untuplet` | Dissolves the tuplet around the event. |
| `grace` | Sets or removes the grace notes before the event. |
| `addVoice` | Adds the next voice to the bar, filled with rests. |
| `removeVoice` | Removes the last voice of the bar if it is empty. |
| `moveToVoice` | Moves the selected events into another voice of the same staff. |
| `swapVoices` | Exchanges two voices in whole bars. |
| `restVisibility` | Hides or shows one rest. |
| `batchRestVisibility` | Hides or shows the listed rests. |
| `drum` | Edits an event on a drum staff. `operation` is `input` (with `drums`, a list of drum names such as `["bd","hh"]`, and `duration`), `duration`, `replace` or `add` (with the drum name in `value`), `delete`, `rest` or `toggleArticulation` (with `value`). |

Markings and text:

| Action | What it does |
| --- | --- |
| `dynamic` | Sets, replaces, removes or moves a dynamic mark. |
| `articulation` | Sets, replaces, removes or moves an articulation or ornament sign. |
| `fingering` | Sets, removes, moves or flips a fingering digit on the note or chord. |
| `headFingering` | Sets or removes the digit of one chord tone. |
| `text` | Adds, changes, removes or moves a text instruction above or below the staff. |
| `harmony` | Adds, changes, transposes, moves or removes a chord symbol. |
| `lyrics` | Writes a whole verse (`text`) or one syllable (`value`), or removes a verse. |
| `tremolo` | Sets or removes tremolo strokes on one note or chord. |
| `alternating` | Turns two equal notes into a two-note tremolo, or back. |
| `arpeggio` | Sets or removes the arpeggio sign of a chord. |
| `laissezVibrer` | Sets or removes a laissez vibrer tie. |
| `glissando` | Sets or removes a glissando to the next note. |
| `breath` | Sets or removes a breath mark or caesura after the event. |
| `copyDynamics` | Copies the dynamics and hairpins of a passage to one or more other staves. |
| `moveHairpinTransition` | Moves a dynamic together with the two hairpins that meet at it. |
| `batchPitches` | Transposes or respells a list of heads. |
| `batchArticulation` | Adds an articulation to a list of notes, or removes it if all of them have it. |
| `batchMarks` | Changes or removes a list of dynamics, articulations or fingerings. |

Passages. `range` works on the events from the address to an inclusive `end` (`{"bar","index"}`) in one voice. Its `operation` selects what happens:

| `operation` | What it does |
| --- | --- |
| `transpose` | Moves the passage by a semitone or an octave. |
| `interval` | Transposes by diatonic `steps`, optionally with exact `semitones`, or to a `targetKey`. |
| `respell` | Respells the pitches by key, with sharps or with flats. |
| `clear` | Replaces the passage with rests. |
| `copy` | Copies the passage onto rests at `to`. |
| `place`, `move` | Copies or moves the passage to `to`, optionally at an `offset` inside a rest and at half or double note values. |
| `exchange` | Swaps the passage with the music of equal length at `to`. |
| `articulation` | Adds an articulation to every note, or removes it if all have it. |
| `slur`, `phraseSlur` | Adds or removes a slur or a phrasing slur over the passage. |
| `crescendo`, `decrescendo` | Adds or removes a hairpin. |
| `trillSpan`, `pedal` | Adds or removes a trill line or a sustain pedal span. |
| `beam`, `noBeam`, `unbeam` | Joins the notes under one beam, gives each its own flag, or returns to automatic beams. |
| `regroup` | Groups existing events into a tuplet or changes its ratio. |
| `regroupRests` | Rewrites the rests of the passage to follow the meter. |

For the six line operations, `moveStart` or `moveEnd` moves one end of an existing line.

Bars and structure. These act on all staves unless the description says otherwise:

| Action | What it does |
| --- | --- |
| `append` | Adds one empty bar at the end. |
| `insertBar`, `duplicateBar`, `removeBar` | Inserts an empty bar after `bar`, duplicates it or removes it. |
| `bars` | The same for several bars. `operation` is `insertBefore`, `insert`, `append`, `duplicate` or `remove`, with `count` or `endBar`. |
| `splitBar` | Splits a bar before the event. |
| `joinBars` | Joins a bar with the following bars up to `endBar`. |
| `staffRange` | Works on whole bars of the listed `streams`. `operation` is `clear`, `place`, `move`, `exchange`, `explode` (chords to single lines on several staves) or `implode` (the reverse). |
| `staffMarks` | Applies an articulation to every note, or a dynamic to the first note, of whole bars on the listed `streams`. |
| `transposeBars` | Transposes whole bars with their key signatures. |
| `clef` | Sets or removes a clef change before the event, on its staff only. |
| `keyChange` | Sets or removes a key signature from the start of the bar. |
| `meterChange` | Sets or removes a time signature from the start of the bar. `"rebar":true` redistributes the existing music. |
| `tempo` | Sets or removes a tempo mark at the start of the bar or, with `"atBeat":true`, at the event. |
| `pickup` | Adds, resizes or removes the pickup bar. |
| `barline` | Sets the barline at the end of the bar: single, double or final. |
| `repeat` | Adds, changes or removes a repeat with optional alternative endings. |
| `rehearsal` | Sets, moves or removes a rehearsal mark or section label at the bar. |

Whole score. These take no event address:

| Action | What it does |
| --- | --- |
| `settings` | Changes `title`, `subtitle`, `composer`, `poet`, `opus`, the opening `tempo`, `key` and `mode`, and the `meter` while `meterEditable` is true. |
| `ensemble` | Sets the list of parts: adds instruments from the catalog, reorders, renames, groups and removes empty parts. |
| `source` | Replaces the whole score with the text in `source`. The result passes the same checks as any other edit. |

The fields, limits and conditions of each action are described in [Edit actions](editing.md), with an example for most of them. The code is in `studio/session.cjs` (function `propose`), `studio/edit.cjs` and the module that each of them names.

An action that reads or writes pitches can work at the written pitch of a transposing part. Add `"part"` (the part ID) and `"written"` (`bb`, `a`, `eb`, `f`, `bb8`, `8va` or `8vb`) to the change. The score always stores sounding pitch.

### Example: enter a chord

Create a piano project and list its events.

```bash
ariolos new Study --template piano
ariolos events Study
```

```text
6327e31c30658c2e3d789ca402d50a981aa59250beacae0688432630af8f545d
upper.1:0  r  1
lower.1:0  r  1
```

Write a C major chord as a half note at the start of the left hand, then list the events again.

```bash
ariolos edit Study 6327e31c30658c2e3d789ca402d50a981aa59250beacae0688432630af8f545d '{"action":"input","stream":"lower","bar":"1","index":0,"pitches":["c","e","g"],"duration":"2"}'
ariolos events Study
```

```text
1237875bb4742d9c6561029123854e3405b96c555d062fdd1302f6608c632667  /path/to/Study/score.ly
1237875bb4742d9c6561029123854e3405b96c555d062fdd1302f6608c632667
upper.1:0  r  1
lower.1:0  c e g  2
lower.1:1  r  2
```

In `score.ly` the bar now reads `lower.1 = { <c e g>2 r2 }`. The whole-bar rest became the chord and a half rest. A second `edit` with the first hash fails with exit code 3 and the message `The score changed. Refresh before editing.`

Pitches from middle C upward contain apostrophes, which end a single-quoted shell string. Put such a change in a file and pass it as `"$(cat change.json)"`.

### Example: add an instrument

Continue with the same project. Read the parts, preview the change, then apply it with the same hash.

```bash
ariolos ensemble Study
ariolos preview-edit Study 1237875bb4742d9c6561029123854e3405b96c555d062fdd1302f6608c632667 '{"action":"ensemble","parts":[{"instrument":"flute"},{"id":"upper"}]}' --json
ariolos edit Study 1237875bb4742d9c6561029123854e3405b96c555d062fdd1302f6608c632667 '{"action":"ensemble","parts":[{"instrument":"flute"},{"id":"upper"}]}'
ariolos inspect Study
```

`parts` lists every part of the new score from top to bottom. An existing part is named by its `id`, a new one by an `instrument` key from the catalog. The preview returns the proposed text and this summary (the `source` text is left out here):

```json
{"path":"/path/to/Study/score.ly","hash":"1237875b...","source":"...","focus":{"stream":"flutePart","bar":"1","index":0,"head":0},"summary":{"before":1,"after":2,"staves":3,"previousStaves":2,"parts":[{"streams":["flutePart"],"staves":1,"name":"Flute","short_name":"Fl."},{"streams":["upper","lower"],"staves":2,"name":"Piano","short_name":"Pno."}],"added":1,"removed":0,"label":"Flute"}}
```

After the edit, `inspect` prints:

```text
Study
1 bar
1. Flute  flutePart
2. Piano  upper, lower
```

The new stream `flutePart` has a bar variable for every bar of the score, and the tempo mark moved to it because it is now the first staff.

## Exports

`export` takes exactly one format flag.

| Flag | File | Content |
| --- | --- | --- |
| `--pdf` | `.pdf` | The engraved score. |
| `--svg` | `.svg` | The engraved score as one SVG document with the pages stacked vertically. |
| `--midi` | `.mid` | A Standard MIDI File of the playback, with repeats played out. |
| `--musicxml` | `.musicxml` | Uncompressed MusicXML. |
| `--mscz` | `.mscz` | A MuseScore file. |
| `--wav`, `--audio` | `.wav` | Audio. |
| `--mp3` | `.mp3` | Audio. |

Without `--output`, the file is written to `exports/` next to the score and named after the project folder (or the `.ly` file). If the name is taken, a number is added: `Nocturne (2).pdf`. `--output path` names the file. Its folder must exist and the file must not. The score is checked first, and an invalid score exports nothing (exit code 1).

PDF and SVG use A4 for up to 14 staves, A3 for up to 22 and A2 above that. If the engraver reports that the music needs more room, the export moves to a larger size.

`export` has these options:

- `--font emmentaler` or `--font bravura` selects the music font for PDF and SVG. Emmentaler is the default.
- `--paper a4|a3|a2|b4|letter|legal|tabloid` sets the paper of PDF and SVG, and `--landscape` turns the pages. Without `--paper` the number of staves decides between A4, A3 and A2. The staves shrink to fit the paper down to a readable size.
- `--combine` (PDF and SVG) prints pairs of adjacent woodwind or brass players with numbered names, such as Flute 1 and Flute 2, on one shared staff where their music allows it. The score file does not change.
- `--part ID` exports one part. Take the ID from `ariolos ensemble`. The part name is added to the file name. `--part` also works with the other formats and cannot be used with `--combine` or `--save-recording`.
- `--written bb|a|eb|f|bb8|8va|8vb` prints a part at written pitch for a transposing instrument, for example `ariolos export Symphony --pdf --part clarinetTwo --written bb` in a project made from the `orchestra` template. It needs `--part` and works for PDF and SVG only. All other formats stay at sounding pitch.

### Audio and the sound bank

WAV and MP3 are rendered from the score's MIDI with the sounds you hear in Studio. The WAV file is 44.1 kHz, 16 bit, stereo, and the MP3 file has 256 kbit/s. An audio file can last about 12 minutes.

The sound bank is MuseScore General HQ at `studio/assets/MuseScore_General_HQ.sf3`. `npm run fetch:sounds` in `studio/` downloads it and verifies its hash. The finished apps for macOS, Windows and Linux already contain it. Without it the export ends with exit code 3 and the code `soundfont_missing`.

To use a sound bank of your own, set `ARIOLOS_HQ_SOUNDFONT` to the absolute path of an `.sf2` or `.sf3` file and install FluidSynth. The command looks for FluidSynth in `/opt/homebrew/bin`, `/usr/local/bin`, `/usr/bin` and `/bin`. On Windows, or for any other place, set `ARIOLOS_FLUIDSYNTH_BIN` to its absolute path. If it is not found, the code is `tool_missing`.

`--save-recording` with `--wav` or `--mp3` in a project also writes a folder `performances/<time>/` with three files: the audio, the MIDI file it was rendered from and the `score.ly` of that moment. The JSON result names the folder as `recording`.

## Importing files

```bash
ariolos export Tune --musicxml --output song.musicxml
ariolos import song.musicxml Song --json
```

`import` reads one file and creates a new project folder from it. The source file is not changed. The format follows from the file extension. A MIDI or MusicXML file without notes is refused with the code `empty`.

| Extension | Limit | What happens |
| --- | --- | --- |
| `.ly` | 4 MiB | A file that already is valid Strict LilyPond is copied byte for byte. Any other LilyPond file is converted. |
| `.musicxml`, `.xml`, `.mxl` | 64 MiB | The parts, staves, voices, notes and markings are written as Strict LilyPond at sounding pitch. |
| `.mid`, `.midi` | 64 MiB | MIDI has no notation. The importer derives bars, note values, voices, staves, key and pitch spelling from the events. |

The LilyPond converter makes a fixed set of rewrites. It turns relative pitch into absolute pitch and other note-name languages into English names. It cuts the music into one variable per bar and moves clef, key, time signature and tempo out of the bars into each staff's list of bar references. It writes out unfolded repeats and transpositions and removes layout settings. Then it compares the result with the original and accepts it only if the notation and the playback are the same. A file with a construct outside these rewrites is refused, for example Scheme code or `\include` of another file. The command then exits with 3, names the line and a code, and creates no folder:

```json
{"error":"LilyPond import refused at line 1 (include).","code":"import_refused","exit":3,"details":{"refusals":[{"at":null,"code":"include","line":1}]}}
```

A successful import prints the path of the new `score.ly`. Every change the importer made is listed in the report, one entry per kind of change with its count and the bars it occurred in. Without `--json` the first 20 entries go to standard error as `Import` lines. The second command above prints this report:

```json
{"path":"/path/to/Song/score.ly","warnings":[],"report":[{"bars":["1","2","3","4"],"code":"ly.bar_header","count":4,"details":[]},{"bars":["1"],"code":"ly.heads_added","count":7,"details":["\\clef","\\key","\\time","\\tempo"]},{"bars":["1"],"code":"ly.heads_moved","count":7,"details":["\\clef","\\key","\\time","\\tempo"]},{"bars":[],"code":"ly.with","count":1,"details":["midiInstrument"]}]}
```

Compare the new score with the source before working on it, in particular after a MIDI import.

## Working with an agent

Ariolos is built for composing with an AI agent that has file access, such as Claude Code or Codex. The agent runs in the project folder with its own tools. Ariolos gives it two files and this command.

- `AGENTS.md` is the entry point. Some agents read a file of this name on their own, and the starter text that Studio offers for an agent names it. It is a few lines long: edit `score.ly`, read `ARIOLOS.md` first, keep changes inside the requested passage, run the check and report its result.
- `ARIOLOS.md` is a short guide to the layout of `score.ly`, the notation and the main commands. It names `ariolos docs --notation` and `ariolos docs --edit` for the details.

`ariolos docs Nocturne` puts both files back if they were deleted.

The loop an agent follows:

1. Read. `ariolos inspect . --json` gives the parts, streams and bar labels. `ariolos events . --json` gives the notes with their addresses and the file hash. The agent can also read `score.ly` directly, since the file is plain text with one line per bar and staff.
2. Change. For a local, well-defined change, call `ariolos edit` with the hash and one operation. For anything larger, such as new bars of music, edit `score.ly` as text.
3. Check. `ariolos check . --json` returns the errors with line, bar variable and a message that says what to correct. An `edit` has already run this check. After a text edit the agent runs it, corrects the file and runs it again until `valid` is true.
4. Export. `ariolos export . --pdf` to read the engraving, `--mp3` or `--midi` to listen.

If Studio has the project open, it reloads `score.ly` after each save and shows the new engraving, or the error while the last valid version stays visible. Nothing locks the file between a read and an edit. The hash is the guard: an `edit` planned on an older version is refused.
