# ariolos-lyimport

Converts a LilyPond file to strict Ariolos notation v1
([notation.md](../../docs/notation.md)) and reports every change.
It only makes known rewrites. Anything it cannot place is refused with a code. The gate is the
self-check at the end: the result must be strict and must mean and sound the same as the
original. The converter never runs LilyPond; only the tests do.

## Command line

`ariolos score import --ly [--title TEXT]`. Stdin is the file: UTF-8, at most 4 MiB (the score
parser's limit).

| Exit | Output |
|---|---|
| 0 | One line of JSON, keys sorted: `bar_starts`, `check` (`{"engravable", "notation": "same", "sound": "same"}`), `parts`, `report`, `staff_parts`, `stats`, `text`, `title`, `warnings`. `parts`, `staff_parts`, `bar_starts`, `stats` and `report` have the MusicXML import's shapes. |
| 3 | Refused: stdout `{"refusals": [{"at", "code", "line"}]}`, at most 20, in source order. |
| 2 | One stderr line `<code>: <fixed message>`: `bad_file` (not UTF-8, a NUL character, or a carriage return without a line feed: LilyPond ends a `%` comment there, our reader would not), `too_large` (also music that would hold more than 200 000 items with every `\repeat unfold` and reference written out, a duration with a repeat factor such as `R1*N` counted N times and a chord once per head, checked before anything writes it out), `empty`, `internal` (a bug), `invalid_options`. |
| 4 | stdin or stdout failed. |

Nothing carries input text: codes are fixed; `at` (`stream.label`, a context id or a variable
name), bar labels and report details are kept only as ASCII identifiers of at most 64 bytes.
`line` is 1-based in the input. `title` is the header's title, else `--title`. Successful imports have
`check.engravable: true`. Direct checking applies the same strict rules to the original
source. Run `ariolos score check --ly < score.ly` and read `errors` and `warnings`.
A check never rewrites the input.

A file no stage changes comes back byte for byte with an empty report (the 198 engraver
fixtures, `tests/identity.rs`). A changed file is the printed model: print, parse, print again
must give the same text. A leading UTF-8 byte order mark (one U+FEFF) is removed first and
reported as `ly.bom`; lines stay as they are.

`ariolos score import --sniff` answers `ly` (`sniff.rs`) when the MusicXML import's sniff finds
nothing and the first 1 MiB, comments and strings blanked, starts like LilyPond (`\command`,
`{`, `<<`, `#(`, `name =`) and has one structure or music command at a code position; RTF,
LaTeX, NUL bytes and UTF-16 are not LilyPond; bare music without a command is not recognised.

Codes: `report::REPORT_CODES` (every `ly.*` code), `REFUSAL_CODES` (refusals and strict
errors, `unsupported:<category>` included) and `WARNING_CODES` (strict warnings). Debug builds assert that every code used is listed;
`tests/codes.rs` checks that each report and refusal code has its text in the six locales
(`importDialog.codes.ly.*`, `importDialog.refusals.*`) and that no locale keeps a stale one.
An issue may carry `what`, the refused token (`\longa`, `*3/2`, `soprano`), kept as
`report::token`; the reply above leaves it out, `json::strict` writes it. `report::hint(code)`
gives every refusal and warning code one or two sentences for the composing model (what is
refused, what to write instead); `report::message(issue)` fills in `what` and adds the fix
of that token (`report::fix`): after `music.unsupported`, and for `L1.syntax` in place of the
hint's generic second sentence (a markup command of the lexer's list is named as one, and
without a fix of its own told to write plain text). A refusal of a form rather than a word, or
of a word whose name is right but whose place or form is not, gives a key of `FIX_KEYS` as
`what` (`time:form`, `key:mode`, `context:nested`, `drums:pitched_staff`, `finger:form`,
`markup:scheme`, `barcheck:bar`), whose text is the whole message. Every message is one or two
sentences.

`explain.rs` writes the message of one occurrence where the tokens show the mistake: the word at
which reading a bar stopped and its likely spelling (`fis`, `\mff`), by how much a bar is too long
or too short, the bar an assembly leaves out, the bracket that is still open. It becomes
`Issue::detail`, which `report::message` prefers to the hint. `explain::refusal` does the same for
a text the parser refuses, with its line and bar. A message quotes only short tokens and names of
the notation, never a text of the file, and it changes no verdict and no code.

## Pipeline

`lib.rs` runs one function per stage; each transform has the signature
`fn(&mut Doc) -> Result<(), LyError>` and records its changes in `doc.report`.

| Stage | File | Does | Refusal codes |
|---|---|---|---|
| T0 guard | `guard.rs` | `rewrite` first, on the same lines: page-size Scheme removed (`ly.layout_removed`), a note-name `\include` to `\language` (`ly.include_language`), part books to the full score (`ly.books_dropped`), a printed and a played `\score` merged (`ly.scores_merged`; only with nothing but comments and `\include "articulate.ly"` between them, when the first note, rest or chord of their music writes its own duration and neither holds `\language`: LilyPond carries both from one `\score` into the next). A dropped part book must be a view of the kept score: references to its variables in contexts, `\transpose` and print-only commands, no Scheme call, `\language` or `\include`. Then the shared guard (`ariolos_lex::guard`) on comment- and string-blanked text (a line comment ends at a carriage return too; `#` or `$` before a Guile comment, `;`, `#;`, `#\|` or `#!`, is a gateway too) | `scheme`, `directive`, `include`, `book`, `scores` |
| T1 read | `read.rs` | `expand_references` first: variables whose notes `\relative`/`\fixed` read written out (`ly.relative_expanded`; not a variable defined twice, nor one defined under another `\language` than the reference's: `relative.reference`). `parse_export`: deutsch / nederlands to english (`ly.language`), `\relative` `\fixed` `\absolute` to absolute pitch (`ly.absolute`), level-1 spellings (`ly.duration`, `ly.chord_repeat`, `ly.spelling`; `ly.late_post`: a post-event written apart from its note moved onto the event LilyPond engraves it on, also the first one inside `{ }`, a grace group or a tuplet, or the event after such music), one top-level music expression into a `\score` (`ly.score_wrapped`). `parse_export` also reads `<>` (its post-events onto the event that starts there, `ly.late_post`), post-events after `{ }` onto its last event (`ly.late_post`), `\resetRelativeOctave` inside `\relative`, comments between a command and its argument (moved before it, `ly.comments_moved`), strings' escapes as LilyPond's lexer reads them (`\n`, `\t`; the transforms' own string readers too), and takes `q` and bare durations only from their own definition or `\score` | `L1.q` / `L1.duration` (a `q` or bare duration with nothing before it in its own definition or `\score`: what LilyPond repeats there depends on the music played before it), `unsupported:language` (`\language` inside music), `unsupported:malformed` (`\addlyrics \with`), `name.keyword` (a top-level variable named like a note of the `\language` in force, `r`, `R`, `s`, `q` or a keyword: LilyPond does not compile it), `music.breath_post` (a post-event on `\caesura` or `\breathe`: LilyPond puts `\caesura ^\fermata` on the caesura, the model cannot), `unsupported:<category>`, `relative.reference`, `text_only` (`\drummode` bars with voices excepted), `music.unattached` (a post-event apart from its note that LilyPond engraves on no note, at the end of the music, or next to `<< >>`, `\repeat`, `\new` or a reference; also one before a whole-bar rest `R`), `no_score` |
| T3 tree | `transforms/tree.rs`, `transforms/bars.rs` | Helpers that take no time written out, pickup helpers to bar `0`, `\drummode` assemblies unwrapped; music outside bar variables cut into bars on the original's grid (`ly.barified`, `ly.voices_split`, `ly.assembly_named`, `ly.staff_added`, `ly.commands_merged`) | `context`, `inline`, `helper`, `pickup`, `drummode`, `drums.voice`, `cross_bar`, `bar_length`, `barcheck`, `bar.placement`, `repeat.kind`, `repeat.bounds`, `repeat.alternative`, `asm.coverage`, `asm.streams` |
| T5/T6 unfold | `transforms/unfold.rs` | `\repeat unfold` written out; repeated references and multi-bar variables to fresh bars, relabelled by position | `repeat.kind`, `asm.coverage`, `asm.streams`, `asm.undefined`, `cross_bar`, `bar_length` |
| T4 pitch | `transforms/pitch.rs` | `\transpose` to spelled transposed notes (after `unfold`, so the bars it transposes are its own); `\transposition` at a staff's start to sounding pitch (`ly.sounding`) | `transposition` |
| T7 heads | `transforms/heads.rs` | Clef names in strict spelling (`ly.spelling`); `\clef \key \time \tempo \partial \bar` and marks into the assemblies, `\|` after references; voice roles from `\score` to the assembly head; repeats in strict notation's spelling (`ly.alternative_lifted`, `ly.volta_removed`) | `key.differs`, `time.differs`, `clef.differs`, `bar.differs`, `tempo.differs`, `mark.differs`, `score_music`, `asm.streams`, `asm.coverage`, `asm.shape`, `repeat.bounds`, `repeat.alternative`, `repeat.volta`, `pitch_function` |
| T7b ties | `transforms/ties.rs` | Ties as LilyPond draws them: a chord tie split onto the heads that continue (`ly.ties_split`), a tie no head continues removed (`ly.tie_removed`) | – |
| T7c staves | `transforms/staves.rs` | `\change Staff` written bar by bar, the staves of the part named (`ly.staff_change`) | – |
| T8 parts | `transforms/parts.rs` | Names and `midiInstrument` into `\with`, keyboard instrument on the `PianoStaff`, `"acoustic grand"` where none is given; a name that differs only in case lowercased (`ly.midi_name`), an unknown name to `"acoustic grand"` (`ly.midi_unknown`) or, for a drum name on one pitch, a DrumStaff (`ly.drum_part`); any DrumStaff `midiInstrument` goes (`ly.drums_midi`, `ly.drums_kit`); `ly.midi_equalizer`; inline lyrics to a lyric variable, `\addlyrics` to `\lyricsto` (`ly.addlyrics`), lyric aliases (`ly.lyrics_alias`) | `inst.gm`, `piano.midi`, `piano.name`, `part.conflict`, `part.markup`, `staff.kind`, `set.midpiece`, `lyrics.inline`, `lyrics.addlyrics` (also `ly.piano_name`) |
| T9 spelling | `transforms/spelling.rs` | Braced grace notes; `\mark "text"` and one-text `\mark \markup` to `\sectionLabel` (`ly.mark_markup`); "cresc."/"dim." text to `\cresc`/`\dim` (`ly.text_cresc`) | `mark.markup`, `text.cresc` |
| T9b slurs | `transforms/slurs.rs` | Slurs as LilyPond pairs them (`ly.slur_removed`, `ly.slur_order`) | – |
| T9c voices | `transforms/voices.rs` | A voice that ends before the longest one of its `<< \\ >>` gets spacers up to there (`ly.voices_filled`) | – |
| T10 layout | `transforms/layout.rs` | Removes layout-only content (`ly.layout_removed`; a `\midi` tempo only where the music sets a tempo at its start), the MIDI channel mapping (`ly.midi_channels`) | `layout.override`, `layout.block`, `midi.channels` |
| T11 file | `transforms/file.rs` | Version 2.26.0 (first: `ly.reordered` when a comment or `\language` stood before it), one plain header with `tagline = ##f` (`ly.header_markup`), `\layout {}` `\midi {}`, the strict file order, unused variables removed | `header.markup`, `header.field`, `header.collision`, `score.music` |
| T12 comments | `transforms/comments.rs` | Bar headers to plain comments (ranges, pickup and own-bar headers, bar numbers of relabelled bars: `ly.comment_renumbered`), one comment block per measure, repeated per-stream lines merged (`ly.comments_merged`), lines named after their streams `% [stream]` (`ly.comments_tagged`), `%{ %}` to `%`; line comments after music above their line (`line_comments`) and stream banners above their assemblies (`stream_banners`, `ly.stream_banner`) run first | `comment.place` |
| emit | `emit.rs` | The input when nothing changed, else print, parse, print | `self_check.print`, `self_check.fixpoint`, `unsupported:<category>` |
| strict | `strict.rs` | The write-level checks and the engraver front | the check's own codes, `self_check.strict` |
| meaning | `meaning.rs`, `smf.rs` | Timeline and MIDI comparison of the read text and the result | `meaning.notation`, `meaning.sound`, `unverifiable` |

Each transform file's module documentation is its contract (report codes, refusals); they run in
`transforms::ORDER`: `line_comments`, `stream_banners`, `tree` (with `bars`), `unfold`, `pitch`,
`heads`, `ties`, `staves`, `parts`, `spelling`, `slurs`, `layout`, `file`, `comments`. A refusal without a
line gets the line of its place (`transforms::visit::fill_lines`). The guard's `rewrite` and
`expand_references` keep every line, so refusals name the input's lines, and the meaning check
compares the result with the text they made. Rules: layout-only content is removed and reported;
a refusal at a place a transform made (a bar cut from music outside bar variables, a new
assembly) names the source line its music was written on: the bar's line when the source marks
every bar line there (`|`, `\bar`, `\section`, no repeat or variable in between), else the
stream's (`Doc::made_lines`); a `\transposition` at a staff's start is written at sounding pitch
(an octave instrument gets `"treble_8"` / `"bass_8"`); clefs under LilyPond's other names
(`violin`, `G`, `F`, `C`, `"G_8"` …) get the strict name (`heads`, `ly.spelling`); unknown or
wrongly cased MIDI names are written as LilyPond plays them. Unused variables are dropped and
listed.

## Structure transforms (`tree`, `bars`, `unfold`, `heads`, `ties`, `staves`)

They turn the `\score` into contexts that each show one assembly, and every assembly into a
plain `{ }` of bar references with its changes where strict notation places them. Music outside
bar variables is cut into bars on the original's grid first (`tree` -> `bars`).

- `tree`: helpers that take no time (`globalMusic`, `\global`) are written out where they are
  used (`\score` music, assemblies, bars) and dropped (`ly.inlined`); their comments stay. A
  pickup helper after `\partial` with that length becomes bar `0` (`ly.pickup`), with the
  comment lines directly above it in the file head. A `\drummode` assembly loses the
  `\drummode` when its bars are drum music or hold no notes (`ly.drummode`). Contexts the
  front does not draw stay, and the strict check refuses them (`staff.context`); a
  `\change Staff` stays for `staves`.
  Refused: `context` (`\context` music), `inline`, `helper` (a variable it cannot write out,
  such as an assembly of assemblies), `pickup`, `drummode`.
- `bars` (called by `tree`): a stream is a variable the `\score` shows that holds music, or
  music written in a staff or voice context. Its music is flattened, music variables in it
  written out and `\repeat unfold` unfolded, then cut at the original's bar lines
  (`unfold::cut`; `ly.barified`); a `<< \\ >>` across bar lines becomes one group per bar
  (`ly.voices_split`). Music written in a context becomes an assembly named after the context
  id or instrument (`ly.assembly_named`), music outside any context gets the staff LilyPond
  makes (`ly.staff_added`; also each `\new Voice` outside a staff), bar references written in
  a staff get an assembly too, and
  `<< \global \melody >>` with members of only commands and spacers becomes the music with the
  commands at their moments (`ly.commands_merged`; a command at a moment where the music starts
  with grace notes is refused, `bar.placement`: LilyPond acts on it after them, written before
  them it would act at their time). New names are never LilyPond note, rest, spacer or
  chord-repeat words (`s`, `a`, `es`, `r`, `R`, `q`: such a variable does not compile; the
  `staffA` style is taken instead). Comments and `\volta` numbers between inline endings stay
  in the `\alternative` list for `heads`; an `\alternative` that ends an inline repeat body
  goes after it (`ly.alternative_lifted`). A function that takes the music after it
  (`\xNote`, `\parenthesize`, `\reduceChords`, … `MUSIC_FUNCTIONS`, from LilyPond 2.26's
  `ly/*.ly`) stays with that music: at a stream's start it ends the assembly head, before
  `{ }`, `<< >>`, a repeat or a variable it is refused (`inline`), and so is `\pitchedTrill`
  (its second note takes no time). `\breathe`, `\caesura` and `\textEndMark` stay in the bar
  they end. A grace note that opens a tuplet starts the bar with grace notes, and a merged
  `\time` or `\partial` that would stand in an ending other than the last is refused
  (`bar.placement`: LilyPond starts every later ending with the timing of the first one's
  start). A `\new DrumVoice` outside a staff is refused (`drums.voice`). Refused: `cross_bar` (also a whole-bar rest of
  several measures when the file compresses empty measures: one numbered rest in LilyPond, one
  rest per bar in strict notation), `bar_length`,
  `barcheck` (a bar check off the grid; both name the bar where it fails), `bar.placement`, `pickup`, `repeat.kind`,
  `repeat.bounds`, `asm.coverage`, `asm.streams`, `inline` (what stays out: `\cadenzaOn`,
  `\set Timing…`, `\autoChange`, `\partCombine`, `\tag`, contexts or modes inside a stream,
  bar references mixed with music, music in contexts other than staves and voices).
- `unfold`: `\repeat unfold` of bar references is written out. Unless every shown assembly
  references the same labels in the same order, numbered `0`/`1` then by one, all streams
  are relabelled by position (`0` for a pickup, else from `1`): a bar used again becomes a copy
  (`ly.unfolded`, its comments stay at the first use), labels change (`ly.relabelled`,
  `stream.old>new`), a bar of several measures is cut at the original's bar lines
  (`ly.multibar`; a whole-bar rest is split, unless the file compresses empty measures:
  `cross_bar`), bars nothing references go
  (`ly.unused_removed`; their comments stay, see `file`). Refused: `repeat.kind` (percent, segno, an unfold with endings),
  `asm.coverage`, `asm.streams`, `asm.undefined`, `cross_bar` (a note, chord or tuplet across
  a cut, `<< >>` without `\\`; a `<< \\ >>` across a cut becomes one group per bar,
  `ly.voices_split`), `bar_length`, `barcheck`.
- `heads`: commands from staff blocks in `\score`, from the assemblies and from bar starts
  (a `\bar` ending a bar counts for the next bar line) are placed by bar line: `\time`,
  `\partial`, `\bar` in every assembly, `\tempo` and marks in the first stream, `\key` in
  every pitched assembly (all pitched staves must agree; timpani may have none, drums and the
  pedal stream get none), `\clef` per staff at the start, later in its own stream. Each
  assembly is rewritten as `\bar \clef \key \time \tempo \mark \partial` at each bar line and
  `|` after every reference (`ly.heads_moved`, `ly.heads_added`, `ly.barchecks`,
  `ly.bar_barchecks`, `ly.heads_ordered`). A head without `\clef`, `\key` or `\time` gets
  LilyPond's default (`ly.heads_default`). A `\transpose` still in the structure is refused
  (`pitch_function`): moving a `\key` into its music would change pitches. A voice role
  (`\voiceOne` …) in the `\score` music directly before an assembly moves to the assembly's
  start, unless it stands before a `\new Voice` or the assembly sets its own. Repeats
  are first written as strict notation has them: an `\alternative` that ends the repeat body goes
  after it (`ly.alternative_lifted`), `\volta` numbers LilyPond would give anyway go
  (`ly.volta_removed`), a comment between endings goes into the next ending. A score-wide
  command, `\key` or `\clef` copied into a stream that did not write it at a bar line where
  grace notes start that stream's bar or the writer's is refused (`bar.placement`, at the
  bar): LilyPond would draw and play it at the grace notes' time, and a copied `\key` or
  `\clef` would change how they read. LilyPond's defaults written at a bar line where only
  some streams start with grace notes (or not all with the same grace time) are refused
  too. Refused: `repeat.alternative` (an `\alternative` with music
  after it in the body), `repeat.volta` (other `\volta` numbers, or numbers on only some
  endings).
- `ties` (after `heads`, so a bar's successor in its stream is known): LilyPond ties each
  tied head to an equal pitch in the next note or chord of its voice and draws nothing for a
  head without one. A chord tie of which only some heads continue becomes ties on those
  heads (`ly.ties_split`); a tie no head continues goes (`ly.tie_removed`). Grace notes of
  other pitches are passed over (LilyPond keeps the tie for the next event). Respelled
  continuations, `<< >>`, spacers, repeat boundaries and grace notes with a head of a tied
  head's height in the way (LilyPond ties into the grace note) are left for the strict check
  (`music.tie`).
- `staves`: a `\change Staff` that holds over bar lines is written in every bar it acts on, as
  [Staff changes](#staff-changes-change-staff) wants it; one in an assembly moves into its bar.
  Staves of the part without a name, or with the name of its other staff, get one
  (`ly.staff_change`). Files without the command are left alone.

## Detail transforms (`pitch`, `parts`, `spelling`, `slurs`, `voices`, `layout`, `file`, `comments`)

- `pitch`: `\transpose a b music` is written out as LilyPond does it (steps and semitones of
  `b - a` added, spelled; drums untouched), in bars and around bar references, whose bars must
  be used only there (`unfold` gives a bar used again its own copy); `\key` tonics too
  (`ly.transposed`, detail `g>af`). `\transposition p` at a staff's start is written at
  sounding pitch (`ly.sounding`): notes and `\key` tonics move by `p - c'`; an octave down
  gives the clefs the octave mark (`"treble_8"`, `"bass_8"`, a staff without a clef gets
  `"treble_8"`), any other interval keeps the clefs (concert pitch, as LilyPond plays it).
  `\transposition c'` goes. Refused (`transposition`): a result beyond double accidentals,
  quarter tones, music that refers to a variable; a `\transposition` later in the music, an
  octave up or several octaves, alto or tenor clefs, another interval with no written `\key`,
  drum staves, assemblies another staff shows too, a staff that also has a `\transpose`.
- `parts`: `\set Staff.instrumentName / shortInstrumentName / midiInstrument` at the start of
  a staff or of an assembly it shows move into `\with` (`ly.with`). A keyboard's inner staves
  give their instrument and names to the `PianoStaff` when they agree (LilyPond's MIDI reads it
  there). A pitched part without `midiInstrument` gets `"acoustic grand"`, LilyPond's default
  (`ly.midi_default`; LilyPond then writes a program 0 where it wrote no program change; when
  the nearest `instrumentName` (the staff's, the keyboard's or a group's `\with`) is one
  LilyPond's instrument equalizer knows, `"flute"` etc., which it read in its place,
  LilyPond's velocities move, ours do not: `ly.midi_equalizer`; not for a name only a printed
  `\score` merged with a played one had). A name on one inner piano staff that moves to the
  `PianoStaff` is reported (`ly.piano_name`: it now stands at the brace). A `\set`'s comment
  moves into the `\with` with it, after the `\with`'s own leading comments. Inline lyrics under `\lyricsto` become
  `<voice>Words = \lyricmode { … }` (`ly.lyrics`); `\addlyrics` after a staff of one voice
  becomes `\new Lyrics \lyricsto` (`ly.addlyrics`), and a lyric variable that only names
  another is replaced by it (`ly.lyrics_alias`). A name that is not exact General MIDI is
  written as LilyPond plays it: lowercased when only its case differs (`ly.midi_name`;
  LilyPond's instrument equalizer may then move that part's velocities, our player's stay),
  `"acoustic grand"` when LilyPond does not know it (`ly.midi_unknown`), and a drum name on a
  staff of one pitch makes that staff a DrumStaff of that drum (`ly.drum_part`). A DrumStaff's
  `midiInstrument` goes (`ly.drums_midi`; our tools play every drum staff with its kit): one of
  LilyPond's other kits (`"room kit"`, `"jazz kit"`, … in `scm/lily/midi.scm`, exactly so),
  which LilyPond plays on the drum channel, becomes the standard kit (`ly.drums_kit`); a kit
  name in other case (`"Room Kit"`) LilyPond plays on a melodic channel with the kit's
  program (`ly.drums_midi`; on a pitched staff `"Drums"`, program 0, is `"acoustic grand"`,
  `ly.midi_unknown`, another is `inst.gm`). A lyric
  alias whose chain holds a variable assigned twice stays (LilyPond copies the value at the
  alias's assignment). Refused: `inst.gm` (a pitched staff or keyboard that names a drum
  kit: LilyPond plays its notes as drums), `piano.midi`, `piano.name`, `part.conflict`,
  `part.markup`, `staff.kind` (a
  `TabStaff` or an ancient-notation staff: not in strict notation, and LilyPond's tablature
  default is a guitar, which our tools would read as a piano), `set.midpiece` (instrument
  changes are outside strict v1), `lyrics.inline` (also a `Lyrics` context timed by its own durations,
  without `\lyricsto`), `lyrics.addlyrics` (after music of several voices, also a staff whose
  assembly has a `<< \\ >>` bar, or outside a staff).
- `spelling`: grace notes get braces (`ly.grace_braced`); `\mark "text"` becomes
  `\sectionLabel "text"` (`ly.section_label`), and so does a `\mark \markup` of one string or
  bare words with only formatting commands (`ly.mark_markup`, details the dropped commands;
  `\caps` and `\smallCaps` change the letters and are refused, `mark.markup`).
  "cresc.", "dim." and "decresc." written as text become `\cresc`, `\dim`, `\decresc` in place
  (`ly.text_cresc`) when the voice's next dynamic sets a level or starts a hairpin, no hairpin
  is open and the note carries no other dynamic. Refused: `mark.markup` (boxes, circles,
  glyphs, several strings or lines, numbers), `text.cresc` (any other crescendo text).
- `slurs` (after `spelling`): LilyPond engraves one slur and one phrasing slur per Voice at a
  time; a `(` while one is open, a `)` with none open and a `(` never ended are removed
  (`ly.slur_removed`), and `()` on one note becomes `)(` (`ly.slur_order`). Only a post-event
  read once and alone of its kind on its note; in a voice with lyrics (melismas) the first and
  third kind stay for the strict check (`music.spanner`).
- `voices`: LilyPond lets a voice of a `<< \\ >>` stop early, strict notation does not
  (`L1.bar_length`). Such a voice gets spacers up to the end of its group
  (`ly.voices_filled`), also in a drum bar. The notes stay the same; LilyPond's MIDI may keep a
  dynamic of that voice into the next bar, where it forgot it before.
- `layout`: removes `\paper` and `\layout` blocks whose settings only size and space the page
  (`PAGE_VARIABLES`: margins, indents, line width, ragged fill, vertical spacing, page and
  system counts, page numbers), the score's `\midi` when it holds at most `\tempo 4 = n`
  and the music sets a numeric tempo at its first moment (else that tempo is the piece's:
  `layout.block`), direction commands,
  `\mergeDifferently…`, `\shiftOn…`, `\break` and page breaks, placement `\override`s,
  `\set Score.currentBarNumber` (`ly.layout_removed`, direction commands first among the
  details). Where each removed `\stem…`, `\dynamic…` or `\textSpanner…` command acted
  (streams, first bar) is kept for the meaning check. Voice roles stay. Refused:
  `layout.override` (an override that may change more than placement), `layout.block` (any
  other block content: `\context` blocks, engravers or performers removed,
  `midiChannelMapping`, `midiMinimumVolume`, a `\tempo` with text, header or footer markup,
  a top-level `\midi` with content; our checks cannot see what removing it changes). A
  removed block's comments stay where it was. The MIDI channel mapping (`midiChannelMapping`
  in `\midi { \context { \Score } }`, or an initial `\set Score.midiChannelMapping`) goes
  (`ly.midi_channels`): our player and LilyPond's default give every staff its own channel;
  refused (`midi.channels`) with more than 15 channel contexts and a mapping other than
  `'staff`, where LilyPond's default would wrap channels around.
- `file`: `\version "2.26.0"` (`ly.version`; `ly.reordered`, detail `\version`, when a comment
  or `\language` stood before it); one header (`ly.header`): headers merged (of a `\score`'s
  header only `piece` and `opus`, the fields LilyPond prints from there; another field is
  refused, `header.field`, unless the top-level header gives it the same value), a markup of one
  string and formatting commands made a string (`ly.header_markup`, details the field, then the
  dropped commands), `tagline = ##f` (`ly.tagline`), `--title` when there is none (`ly.title`);
  `\score` gets `\layout {}` and `\midi {}` (`ly.blocks`); head comments and header, then bars,
  lyric variables, assemblies, `\score` (`ly.reordered`, also for bars the printer regroups by
  measure; a header that moves into the head or is added goes first there, so the file-head
  comments stay above the music; a definition in the head takes only the comment lines directly
  above it to the tail, and the comment after it on its last line, which goes above it);
  variables, streams and bars the `\score` does not reach are removed (`ly.unused_removed`).
  Their comments stay: a variable's in its place, a bar's on the nearest bar that stays in its
  measure (else the next measure's first bar, else after the last measure;
  `comments::rehome_comments`), named after the removed bar's stream (`% [alt] …`, `% @todo …`
  lines too, as free comments; the lines above a measure's first bar stay the measure's unless a
  bar that stays has a bar header of its own); only a removed bar's `%@` line annotations go
  with it.
- `comments`: `% === BAR n === text` (and `TAKT n`) becomes `% text`, an empty one goes
  (`ly.bar_header`). A range on its first bar keeps its end, `% === BAR 5-8 === Theme` ->
  `% Bars 5-8: Theme` (`Takte` for `TAKT`, the header's dash), in the bars' labels now
  (dropped when they no longer follow each other; the measures of a cut bar variable follow
  its first one). A header of other bars keeps its numbers (`=== BAR 2 === x` on bar 3 ->
  `% Bar 2: x`); `% === PICKUP === text` on bar `0` -> `% text`; a header naming its own bar,
  `% === INTRO 1 (bar 17) === F: I`, -> `% INTRO 1: F: I`. Outside the bars (file head,
  assemblies) a header keeps its numbers, `% Bars 1-2: Intro` / `% Bar 3: x`, in labels now
  read as bars of every stream (dropped when one has no single label now). A relabelling is
  one where some first use got another label; bars used again are copies after them and
  change no number. After one, every `bar N` / `bars N-M` / `bars N and M` of a bar's comment
  (also `Takt`, `Takte`, `T.`, `measure(s)`, `m.`, `mm.`; a list only after a plural) and a
  `(N)` / `(N-M)` naming the bar itself (`=== MODULATION (21) ===`) is written in the labels
  now, each number mapped once, the dash kept (`ly.comment_renumbered`). When one names a bar
  without a label now, or a singular is followed by a list (`bar 17, 3 voices`), none is, so
  a comment never mixes two numberings. A measure's comments, including those inside bar
  braces (in written order), become one block above its first printed bar
  (`ly.comments_moved`). In it, a line that an earlier stream's line says too (the same text,
  a banner by its title) goes and stands for both (`ly.comments_merged`). In a measure of
  several streams each line is named after the streams that had it, `% [stream] …` /
  `% [fl, ob] …` (`ly.comments_tagged`), when several streams keep lines or when its stream's
  banner went above its assembly. Not named: a line every stream of the measure had, one that
  names its streams already, `%@` lines, banners (form labels), rules and empty lines, and the
  first stream's lines in a source written measure by measure. In a source that lists a
  stream's bars in a section of its own (the first stream too when its bars come in a row),
  the banner at the top of its first bar moves above the assembly that shows it
  (`stream_banners`, before `tree`; `ly.stream_banner`). The lines under it before the bar's
  header go with it, up to a line shaped like a banner (the measure's form label,
  `% --- Verse ---`, stays). It moves when another section has a banner of the same shape or
  its title names the stream (its name, its assembly's, its staff's instrument; for a later
  section its first words will do, `BRASS (chorale)`); else it stays the measure's. A head
  banner (the first stream's, a blank line above its first bar) moves only when its first
  words name the stream, or when the other sections' banners have its shape and are titled
  with their streams' names. `%{ %}` becomes `% ` lines (`ly.block_comment`): common
  indentation after the first line goes, inner empty lines stay as `%`; a one-line block that
  ends a bar variable's line becomes its trailing comment. Refused, `comment.place` with the
  comment's line: a block comment with a line that would read as an annotation
  (`%{ @allow … %}`: above, after or inside a bar the source references, in the head, an
  assembly or `\score`; on an unreferenced bar its lines go named to a bar that stays), and
  `%@` after code on its line (malformed; a bar variable's trailing comment stays as
  it was). A line comment, or a one-line block comment, that ends a source line of music in a
  definition (assembly, helper, lyrics, bar variable) or in `\score` (also LilyPond's implicit
  score) moves before that line's first item at its level (in an `\alternative` list too, so
  it stays with its ending), a block as a line comment, so it prints above the music it
  describes (`ly.line_comment`, details the definition or `\score`;
  `\mel.17 | \mel.18 |   % intro` keeps `% intro` above the intro after relabelling). This
  runs first of all transforms, on the model as read: the comment is found by its token (no
  newline before it, music before it). The line's items are what the parser reads from that
  line's text (in drum mode for drum notes, after the chord a `q` or bare duration repeats),
  compared by step and alteration only (the line alone has no `\relative` octave or carried
  duration). A definition whose comments the model does not hold in source order is left as
  it is. A bar used again keeps its comments (above, inside, after it) only at its first use.
  Other comments stay; `%@` is never written.

## Strict check (`strict.rs`)

`strict::check(text, parsed)` gives `errors`, `warnings` and `engravable`; any error refuses the
import with its code. `strict::check_source(text)` adds the guard's codes (for `ariolos score
check --ly`). `strict::order_issues` gives only `file.order` and
`bar.grouping`: the printer fixes both, but the model does not change, so the transform that
relies on it must report the change. Issues carry `at` (`stream.label`, an assembly or variable name,
`\score`, `\header`) and the line. A converted file is final, so the checks that are
warnings on a write and errors at finish (gaps, coverage, references) are errors.

| Code | Error when |
|---|---|
| `L1.duration`, `L1.q`, `L1.syntax`, `L1.absolute` | The parser's findings. `L1.syntax` also covers the forbidden spellings, each with its `what`: unbraced grace notes (`grace:braces`), `\tuplet` spans (`tuplet:span`), a bar check (`barcheck:bar`), a context (`bar:context`) or a mode (`bar:mode`) inside a bar, `\repeat unfold` in a bar, `\mark "text"` (`mark:form`), `\sectionLabel` without a plain string (`label:string`), `\tempo \markup` (`tempo:markup`), bar types other than `\bar "||"` and the end bar line (`bar:string`), `\cr` `\decr` `\endcr` `\enddecr`, markup of another form than the styled text the front reads (`styled_runs`: an empty markup, a style or `\line` with no item after it: `markup:runs`), a markup command (its name), a bare markup word with `#` or `$`, Scheme to LilyPond (`markup:scheme`), "cresc." as text (`text:cresc`), `\section`, `\context`, `\addlyrics`, lyrics in `\score` (`lyrics:inline`), `<< >>` in a bar without `\\` (`poly:separator`). `L1.absolute` also `\transposition`. |
| `L2.verbatim` | A level-2 placeholder that is neither v1 (`\sectionLabel`, grouped `\time`, `\finger "4-5"`) nor refused by name: `\override`, `\set`, `\tweak`, markup values … |
| `L3.text_only` | A text-only bar (also `\cadenzaOn` or `\repeat` inside a bar, which the parser does not type), except a `\drummode` bar with voices that `drum_bar_readable` reads (no group inside a voice). |
| `music.unsupported` | A command word, script, dynamic or post command in none of the closed lists (below); `\bendAfter`; `\set stanza` in music (`stanza:music`); `\longa`, `\maxima`; a `*n/d` factor on a note, chord or rest (`what` the factor); a quarter-tone note, chord member or tonic (`what` the note name); a `\key` with an unknown mode (the parser leaves `\key`, a note and a reference; `key:mode`) or more than seven sharps or flats (`key:accidentals`, counted by `ariolos_engrave::key_fifths`); a `\time` the front does not read (`time:form`: numerator 1 to 256, denominator a power of two up to 128, groups adding up); a scaled tempo unit, tempo 0, a tempo text alone without a word (`tempo:form`), a range with the higher number first or two equal numbers (`tempo:reversed`); a third segno or coda sign (`segno:third`, `coda:third`); `\afterGrace`; a grace group or `<< \\ >>` inside a grace group (`grace:nested`); notes or rests in the pedal stream (`pedal:note`); a string number; fingering digits above 9 (`-10`), `\finger` with an argument other than one to five digits joined by `-` (`finger:form`), a `\finger` before its note (`finger:place`), `\rightHandFinger`. |
| `music.side` | `^` or `_` on a dynamic, a hairpin, `\cresc`, `\dim`, `\decresc`, a slur end, a phrasing slur end, `\arpeggio`, `\sustainOn`, `\sustainOff`, `\glissando`, `\stopTrillSpan`. |
| `music.unattached` | An articulation on a spacer, a fingering on a spacer or `R`, an `\arpeggio` on a rest, spacer or `R` (`arpeggio:rest`), a `\repeatTie` or `\laissezVibrer` on a rest, spacer or `R` (`half-tie:rest`), post-events after a `\tuplet` group that does not end in an event; `\breathe` or `\caesura` with no note, chord or rest of its voice before it in the bar (first in a bar or a `<< \\ >>` voice, after `<< >>`, a spacer, `R` or a grace note, inside grace notes, a second one after one note: `breath:place`). |
| `music.tie`, `music.spanner` | A tie on a rest, spacer or `R`, a tie that reaches no equal pitch, a tie on a grace note or one LilyPond ends on a grace note of its pitch (`tie:grace`), a tie into another spelling of its sound (`tie:spelling`, `fs''2~ gf''2`: LilyPond ties the two, the Ariolos engraver equal spellings only); an ordinary or phrasing slur not opened and closed in order in its voice, a `\sustainOff` with no pedal down on its staff (from our interpretation); a glissando without consecutive single pitched endpoints, or a misplaced, stray or repeated trill endpoint (checked on the engraver's written events before export normalization). |
| `repeat.kind`, `repeat.volta`, `repeat.alternative`, `repeat.bounds` | A repeat other than `\repeat volta` in an assembly (`what` the kind); no count or one outside 2 to 999, `\volta` (`what` `\volta`); `\alternative` without its repeat, endings after an empty body, an empty ending, more endings than the count, a repeat with endings inside an ending of another (`alternative:nested`); a `\bar` at the end of a repeat body or an ending (`what` `\bar`); two repeats sharing a start or closing sign (`repeat:shared`, `shared_repeat_signs`: an inner repeat on the first bar of the outer one's repeated music, or closing where the outer one closes; the playback and the MusicXML export read one sign as one repeat). |
| `repeat.tremolo` | A `\repeat tremolo` the front does not draw: in grace notes; not one or two notes or chords without `:n`; a count outside 1 to 1024; parts dotted, scaled, of different values or longer than an eighth; a total that is no note value from a breve to a 128th with at most three dots. |
| `clef.unknown`, `clef.differs`, `key.differs` | A clef outside `ENGRAVED_CLEFS` (also LilyPond's other names; `what` the name); two streams of one staff with different clefs at one written moment (including the exact grace phase), or different keys at one bar line. |
| `ottava.level`, `ottava.differs` | An `\ottava` outside -2 to 2; different settings at the same written moment in parallel voices of one staff. The last setting in one voice wins. |
| `tempo.differs` | Two tempos at one moment that differ, in any streams or in one: inside a bar at one onset, or one after a bar's last note against the next bar's (`Checker::tempo_marks`, as `front.rs measures` merges them). |
| `staff.context`, `staff.kind`, `staff.change` | A context the front does not draw (`ChordNames`, `FiguredBass`, `Dynamics`, `CueVoice`, `NullVoice`, `RhythmicStaff`, unknown names; a staff or group inside a staff or voice, a voice inside a voice: `context:nested`), raised first and its music not checked further (`what` the context); `TabStaff` and the ancient-notation staves; a `\change Staff` against the rules of [Staff changes](#staff-changes-change-staff): not between two named staves of a piano (`change:staves`), stands in a grace group or tremolo (`change:group`), a `\clef` or `\ottava` (`change:clef`) or an `R` (`change:rest`) on the other staff, a bar that ends there. |
| `drummode`, `drums.voice`, `meaning.notation` | A name or pitch in a drum bar that is not in `ariolos_engrave::drum_names()` (`what` the name or note), a pitched bar on a drum staff (`drums:drum_staff`), a drum bar on a pitched staff (`drums:pitched_staff`); a `\new DrumVoice` or `\new Voice` in a drum staff; a `\clef` other than percussion, a `\key` or an `\ottava` in a drum stream. |
| `lyrics.form`, `lyrics.split` | In a verse a duration (`lyrics:duration`), an elision with an empty or blank text part, including a `~` at either end (`lyrics:tilde`), a `\set stanza` that is no plain string or has no following nonempty syllable (`lyrics:stanza`), any other command (`what` the command or the `\set` property); a `\lyricsto` voice no staff before it holds (`lyrics:voice`), a `\new Lyrics` not after its staff in that staff's `<< >>` or not `\lyricsto "voice" \verse` (`lyrics:place`); a `\lyricsto` voice with a bar of `<< \\ >>` voices (at that bar). |
| `set.midpiece` | `\set` or `\unset` of `instrumentName`, `shortInstrumentName` or `midiInstrument` (`what` the property) and `\instrumentSwitch` in music. |
| `file.version` | The first token is not `\version "2.26.0"`. |
| `file.header`, `header.field` | Not exactly one top-level `\header`; a field of strict notation that is not a plain one-line string; no `tagline = ##f`; `\header` in `\score`. Any other field is `header.field` (at the field), as in the import. |
| `file.score` | Not exactly one `\score`, or something after it; not one music expression before the blocks; a stream shown without a staff; a `\new Voice` outside a staff; a group without a staff (`group:empty`). |
| `file.blocks` | `\paper` or another top-level block; `\layout` or `\midi` missing or not empty. |
| `file.forbidden` | Helper variables, top-level music, markup or commands; `\pageBreak`, `\noBreak`; a variable reference in a bar. |
| `file.order` | Not `\version`, `\language`, `\header`, bars, lyric variables, assemblies, `\score` (comments anywhere). |
| `name.keyword`, `name.shape` | A name LilyPond refuses, also a stream or variable named like an english note, rest, spacer or chord repeat (`s`, `a`, `es`, `r`, `R`, `q`); not ASCII letters; a label not decimal. |
| `comment.place`, `string.newline` | `%{ %}`; a comment inside a bar's braces; a string over two lines. |
| `bar.labels` | Labels not 0 (pickup) or 1, then rising by one. |
| `bar.grouping` | A measure's bar variables not together, or streams in another order than in the first. |
| `bar.placement` | `\key \time \bar \partial \mark \sectionLabel` or a repeat in a bar, `\clef` or `\tempo` at a bar's start or after the last note of the last bar, a nonzero `\ottava` after the last note of the last bar, also inside a voice of `<< \\ >>` (`what` the command; a `\tempo` after a note of its voice of `<< \\ >>` is inside the bar); `\clef \key \time \tempo \bar` in `\score`; `\breathe` or `\caesura` in an assembly (`breath:place`); tempo or marks outside the first stream; `\time`, `\partial` or `\bar` changes not the same in every assembly, `\key` changes not the same in every assembly that writes keys. |
| `asm.shape` | The head not `[\voiceOne…] \clef [\key] \time [\tempo] [\mark \default or \sectionLabel] [\partial]` (`\key` optional for drums, timpani and the pedal stream, which also has no `\clef`); a reference without a bar check after it; music, helpers or anything after the end bar line; not a plain `{ }`; one stream per assembly, one assembly per stream; a repeat without bars. |
| `asm.order`, `asm.undefined`, `asm.unreferenced`, `asm.coverage` | A label twice or not rising, repeats not alike; a reference to no bar, or to no variable in `\score`; a bar, stream or assembly nothing shows; streams covering different measures. |
| `asm.streams`, `score_music` | An assembly shown twice; two streams of a staff without their own `\new Voice`, or more than one stream in a drum staff; two assemblies one after the other in a staff. |
| `pickup` | A `\partial` longer than the head's bar. |
| `poly.count` | `<< \\ >>` with more than four voices, or inside a voice of another (`poly:nested`). |
| `part.with`, `inst.gm` | `\with` other than the three names as plain strings, names or `midiInstrument` on a piano's inner staves, `midiInstrument` on drums or groups; a pitched part without an exact (lowercase) General MIDI `midiInstrument`. |
| `L1.bar_length`, `L1.outside_bars` | A bar not the length of its assembly's `\time` (or `\partial` for the first), or a voice of a `<< \\ >>` shorter than its longest; timed music outside the bars (not inside a context the front does not draw, which is that context's error). |
| `self_check.strict` | The engraver front refuses a text the checks above accept or gives an unexpected warning: a bug in the gate (`tests/coverage.rs` holds every refused construct to its own code). |

Closed lists, bound to the Ariolos engraver's tables by `tests/lists.rs`: `V1_ARTICULATIONS`
(`script_names()`), `V1_DYNAMICS` (`dynamic_names()` without the five LilyPond does not define,
`GLYPH_ONLY_DYNAMICS`), `ENGRAVED_CLEFS` (`clef_names()` without LilyPond's other spellings,
`CLEF_SPELLINGS`), `V1_MODES` (`mode_names()`), `LAYOUT_COMMANDS` (`layout_names()`),
`V1_POST_COMMANDS` (each drawn by the front) and `BAR_COMMANDS` (the command words strict text
writes, all typed by the parser but `\breathe` and `\caesura`, whose place the bar walk
checks, and `\fine`; the bar marks are read where the assembly writes them,
`Checker::bar_marks`); the drum names are `drum_names()`, and the bounds of `\time`
and `\key` are checked against the front's reading. `\glissando` requires consecutive single pitched events of
one voice and branch, including grace events; no drum, rest, spacer, chord or missing target.
`\startTrillSpan` and `\stopTrillSpan` belong after notes or whole chords of the same voice;
individual chord-head marks, stray stops and a second open start are refused (`music.spanner`).
An incoming trill can stop and a new one start on one event, in either written order;
without an incoming trill the stop is stray. An open final trill is accepted and draws to the
end with `layout.unterminated`. Dynamics do not end it. Only its start takes a forced side.
All three commands survive strict import unchanged.
All fifteen canonical clefs of strict notation are accepted, including C1/C2/C5,
F3/F5, G1 and the upward octave clefs; aliases remain import-only (`ly.spelling`).
`clef.octave` remains the contrabass-without-`"bass_8"` warning.
`\ottava` takes levels -2 to 2 in bars and assemblies, shared by the staff and checked at
exact written moments through tuplets, grace notes and parallel voices. It may start a bar. Only an explicit
`\ottava #0` may follow the last note or assembly reference; a new nonzero level there is
`bar.placement` or `asm.shape`. It changes written position, not sounding pitch.
Verse numbers (`\set stanza = "1."`, also `Lyrics.stanza`) and elisions (`che~a`,
quoted or unquoted) are accepted and engravable. A label belongs to the next nonempty
syllable; comments, `_` skips and blank syllables do not consume it, and the last setter
before that syllable wins. Elisions require nonempty text on both sides of every `~`.
Ties and ordinary or phrasing slurs accept forced `^` / `_` sides at their start; neutral `-`
keeps the automatic side. Slur closing marks accept no forced side (`music.side`). The two
slur kinds pair independently in each voice (`music.spanner`); phrasing slurs make no lyric
melisma. `\repeatTie` and `\laissezVibrer` are graphical half ties, on the preceding note,
whole chord, or individual chord head, with automatic or forced side. A real incoming tie
and its repeat half tie remain visible together but share the tied attack in playback; a real
outgoing tie replaces its let-ring half tie on that head. Half ties alone do not merge attacks. Half ties on rests, measure rests or spacers are `music.unattached` with a concrete
placement hint; standalone post-events before a bar's first note remain `L3.text_only`.
Braced `\slashedGrace` is accepted and engravable: a slashed grace group without an
automatic slur. It follows the same placement, nesting and tie rules as other grace groups,
including inside a voice branch, a tuplet or a repeat ending.
Manual beams (`[`/`]`) are accepted on notes or chords of an eighth or shorter, paired within
one bar and voice branch. Tuplet boundaries are transparent; each grace block has independent
brackets, while a main-note beam may pass over it. Nested beams, rests or longer notes inside,
multiple beam instructions on an event and `\noBeam` inside a beam are `music.beam`, with a
specific fix. Write beam instructions after a whole chord's duration, not on a chord member.
Beams cannot cross a simultaneous group or a tremolo repeat. `\noBeam` excludes
its event from beams; outside a manual beam it is harmless on rests and longer notes.
`\autoBeamOff` and `\autoBeamOn` persist across bars of their voice and are preserved by the
importer. Write them in the assembly or directly in a bar,
not inside tuplets, grace blocks or voice branches (`bar.placement`). Brackets still beam
while automatic beaming is off; such a beam also holds the first syllable over later notes
when automatic beaming was off at its opening.
Lyric `\set ignoreMelismata = ##t` gives each sung note its own syllable; `= ##f` or
`\unset ignoreMelismata` restores melismas. `Lyrics.ignoreMelismata` is also accepted; every
other value is `lyrics.form`. Pitched rests (`a'4\rest`) are accepted and keep their written
height, including a helper line for whole or half rests that need one.
Markup with a command other than `\italic`, `\bold`, `\line` is `L1.syntax` with that
command as `what`. Accepted because they are drawn right (pictures
checked in both fonts, fixtures in `crates/ariolos-engrave/tests/fixtures/m8/`): `\breve` on notes,
chords and rests; `GrandStaff` and groups inside groups; `\decresc`; fingering digits 0 to 9 and
every `\finger` of one to five digits on a note, chord or rest; a text or markup without a side
(it stands above). Also accepted: a tempo text alone (`\tempo "Andante"`), a tempo range
(`\tempo 4 = 60-70`, also with a text), `\breathe` and `\caesura` after a note, chord or rest of
their voice in the bar; the scripts `\open \halfopen \varcoda \prallprall`, the ornaments
`\prallup \pralldown \upprall \downprall \upmordent \downmordent \lineprall \prallmordent
\haydnturn \slashturn` and the fermatas `\veryshortfermata \henzeshortfermata
\henzelongfermata`; the dynamics `\sp \spp \sff`; styled text, read as the front reads it
(`styled_runs`): a string or word, a braced group or `\line { … }`, `\italic` or `\bold` before
an item (`\markup { \bold "Solo" \italic "dolce" }`). Also accepted: the bar marks `\textMark`,
`\textEndMark`, `\jump`, `\fine`, `\segnoMark`, `\codaMark` in the first stream's assembly
(`Checker::bar_marks`, as `front.rs bar_marks` reads them): a start mark (`\textMark`,
`\segnoMark`) before a bar reference, an end mark after one, else `bar.placement` (`mark:bar`
inside a bar, `mark:edge` before the first or after the last reference); a text that is a
string with a word in it or a styled text, else `mark.markup` (`mark:text` or the markup
command); `\default`, 1 or 2 for a sign and at most two of each, counted as the front counts
them, else `music.unsupported` (`segno:third`, `coda:third`); one `\jump`, `\fine`,
`\segnoMark` and `\codaMark` at a bar line, and another assembly writing none there or the
same ones in the same order (the marks before and after a reference compared apart), else
`mark.differs` with the mark's word; `\fine` with a `\bar "||"` at its bar line is
`mark.differs` with `fine:bar` (`\fine` draws the final bar line, an explicit `\bar` would win
in the MusicXML). `\mark \default` with `\sectionLabel` at one bar line is `mark.differs` with
`mark:one` (`heads.rs`). Repeats: a lone ending (it closes with the
repeat sign), a count of 3 to 999 without endings (printed over the closing sign, "3×"), and a
repeat with endings in the repeated music of another repeat with endings (its endings a row
below the outer ones); one inside an ending of a repeat with endings, at any depth, is
`repeat.alternative` with `alternative:nested` (`Checker::repeat_shapes`: the brackets would
overlap, and a bar line of the MusicXML export holds one ending). A tie on a grace note, also
to its main note, and a tie into a grace note of its pitch (LilyPond ends it there, the
Ariolos engraver would carry it to the main note) are `music.tie` with `tie:grace`.

A direct write with a local layout command (`\stemUp`, `\break`, `\tiny`,
`\oneVoice` and the rest of `LAYOUT_COMMANDS`) fails with `layout.lilypond`.
Page breaks and `\noBreak` are `file.forbidden`. Import removes supported layout
controls and reports `ly.layout_removed`. The meaning check still rejects a
conversion that changes musical content. Keep voice roles at assembly heads.

Warnings include `lyrics.count` (the verse differs in length from its voice),
`bar.rest`, `label.missing`, `label.group` and `clef.octave`. A warning alone leaves
`engravable` true. The strict check does not cover `%@` annotations, ranges,
`piano.*`, `inst.identity` or `music.hairpin`.

### Staff changes (`\change Staff`)

A stream of a piano part may print some of its notes on the other staff of the part:

```lilypond
upper.1 = { c''8 g'8 \change Staff = "lower" e8 c8 \change Staff = "upper" c''2 }
lower.1 = { s2 c2 }
…
\new PianoStaff \with { midiInstrument = "acoustic grand" } <<
  \new Staff = "upper" \upper
  \new Staff = "lower" \lower
>>
```

The stream stays one voice. Beams, slurs, phrasing slurs, tuplets, hairpins and glissandi run
across the staves.

- **Where.** In the bars of a pitched stream in a `PianoStaff` or `GrandStaff` of exactly two
  staves, both `\new Staff = "name"` with different names. The target is one of these two names.
  (LilyPond takes the nearest staff of the name, so two pianos may use the same names. It only
  warns about an unknown name and leaves the notes where they were.) Not in a pedal stream or in
  a stream with lyrics.
- **Bars read on their own.** Every bar starts on the stream's own staff. In LilyPond a change
  lasts across the bar line, so a bar that ends on the other staff closes with the change back,
  as its last item, and the next bar opens with a change of its own if it goes on there. A slur
  or tie over that bar line is not disturbed. It also keeps a `\clef`, `\key` or `\ottava` in the
  assembly on the stream's own staff.
- **Position.** Between two events, before the first or after the last, also inside a
  `\tuplet`. Not inside a grace group or a `\repeat tremolo`. A chord stands on one staff: the
  notes of the other staff go in that staff's stream.
- **Voices.** Each voice of `<< \\ >>` starts on the staff the bar is on at the group, and a
  change in it lasts to the end of that voice. After the group the stream is where it was
  before it. No change back is written in the voice.
- **On the other staff** a stream writes no `\clef` and no `\ottava` (they would act on the
  staff of the other stream, which writes its own) and no `R`. A rest `r` stands on the staff
  the stream is on.
- **What does not cross.** A tie (`tie:staff`) and a trill line (`trill:staff`) stay on one
  staff: LilyPond prints them detached from their notes. The pedal belongs to the staff, so
  `\sustainOff` on the other staff releases nothing (`pedal:close`).
- **The other staff's stream** writes its own rests. If it is silent while the visitor plays, it
  may use spacers without the warning `bar.rest`.
- **Not a mistake:** a change to the staff the stream is already on. It does nothing.

LilyPond 2.26 logs `programming error: My pure_y_common …` where a hairpin that starts on the
other staff ends at a dynamic back on the first one. The page is right.

The rest of the product follows the same rules (`tests/cross_staff.rs` here and in
`ariolos-import`, `tests/features.rs` in `ariolos-mscz`):

- MusicXML export writes the voice once, each note with its `<staff>`; MuseScore gets the notes
  as cross-staff notes. An octave line over a visiting note stops the MuseScore export.
- MusicXML import makes one stream of a voice that plays on both staves of a bar and never on
  both at once (`ariolos-import/src/builder/staves.rs`). Two voices that only share a number
  stay two streams, and a part with lyrics keeps one stream a staff.
- A MIDI file does not say on which staff a note is printed, so MIDI import writes no change.
- Playback: a note on the other staff keeps the dynamics, sound and channel of its own voice, as
  in LilyPond.

## Meaning check (`meaning.rs`, `smf.rs`)

`meaning::check(doc, text)` runs on every import that changed the text, against the text the
import read (after `guard::rewrite` and `expand_references`); `meaning::compare` compares any
two texts. Both sides are read only by the engine.

- Notation, on `interpret_source`: the measure grid; time signatures, partials, bar lines,
  repeats, endings, `\volta` music, cadenzas, beaming rules (sets over time); parts (name,
  short name, GM program with none as 1, drum, staves, instrument changes) and groups; per
  staff (part index, staff number) clefs, keys and transpositions (an unwritten clef, key or
  meter at the start counts as LilyPond's treble, C major, 4/4, which `heads` writes out); per
  staff the events as a
  multiset (onset, grace and its place in the grace run, kind, lengths, tuplets and where
  their bracket starts, heads with pitch, accidental mark, resolved ties, fingering; marks,
  slur ends, lyrics, stem, beams, tremolo; voice ids ignored; whole-bar rests cut per bar),
  per staff the directions (time, kind, placement), and tempo and rehearsal marks once for
  the score.
- Sound: `render_source_with` with `Options::reference()` and the defaults; `smf::compare`
  per track: notes (on: tick, key, velocity, channel; off: tick, key, channel), programs,
  controllers, bends, tempo, meter, key (C major at tick 0 counts as none), track ends; text
  meta ignored; same-tick runs of
  note-ons or note-offs compare sorted, their order against everything else (CC64) as
  written. Then the bar maps.
- Allowed only with their report entry, each scoped to what the entry names:
  - `\mark "t"` / `\sectionLabel "t"` at one time (`ly.section_label`); with `ly.mark_markup`
    a bold rehearsal mark of a label that lost its `\bold`, one per label;
  - where `layout` removed a direction command (`Report::removed_directions`): stems after a
    `\stem…`, the placement of directions after a `\dynamic…` or `\textSpanner…`, only in the
    staves that show the command's streams and from the bar where it acted (the other
    direction commands do not change our interpretation); bar numbers (a `currentBarNumber`
    detail; our tools ignore it);
  - per "cresc." text written as `\cresc` (`ly.text_cresc`, `Report::cresc_texts`), in the
    staves of its stream: one dash start where both sides show the word, one dash end at the
    next ending, an upright word printed in italic; the sound is compared as it is;
  - the staves written at sounding pitch (`ly.sounding`): the original's are read at sounding
    pitch (and with octave clefs for an octave transposition);
  - the bars whose slurs `slurs` rewrote (`ly.slur_removed`, `ly.slur_order`), in the staves
    of their stream: slurs are compared as LilyPond engraves them; in the expressive sound,
    the note lengths of those staves' tracks from the first such bar on (our player reads a
    `(` LilyPond ignores as legato to the end);
  - the drum parts whose `midiInstrument` went (`ly.drums_midi`): their program;
  - a pitched staff written as drums (`ly.drum_part`): its part's drum flag, program, clefs,
    keys and the recorded pitch as the recorded drum; in the sound its track may play the
    drum's key on the drum channel with the same timing and velocities.
- Refusals: `meaning.notation`, `meaning.sound` at the first difference, `at` =
  `stream.label:bN` (beat as `%@allow` counts it) or `mL:bN`, `line` in the original;
  `unverifiable` when a side does not read or render.

## Tests

- `tests/identity.rs`: the strict engraver fixtures import to themselves (9 of the 198 are not
  strict v1).
- `tests/refuse.rs`: guard and read refusals, failure codes, deutsch and `\relative` readings.
- `tests/structure.rs`: `fixtures/{tree,unfold,heads}/<case>/` in, out and report after the
  structure stage and through the whole import, `fixtures/<transform>/refuse/<code>.ly`, and the
  engraver fixtures unchanged by the stage (`LYIMPORT_BLESS=1` rewrites the outputs;
  `LYIMPORT_FILE=<path>` with `--ignored structure_stage_of_a_file` prints the stage for a file).
- `tests/checks.rs`: broken pairs from `fixtures/checks/base.ly` (pitch, dynamic, voices, tempo,
  tie, slur, lyric, instrument, staves, `\midi` tempo) are refused at their place; the allowed
  differences, a removed direction command excusing only its staff and bars (swapped voices
  elsewhere are still found); every engraver fixture against itself and its own reprint; strict
  on the fixtures and on one case per code.
- `tests/details.rs`: `fixtures/{pitch,parts,spelling,slurs,layout,file,comments}/<case>/`
  import to `out.ly` with `report.json`, and `out.ly` imports to itself;
  `fixtures/<transform>/refuse/<code>.ly`; every comment line is kept; with `lilypond` on the
  path, LilyPond's notes of every `in.ly` and `out.ly` agree and the slur fixtures engrave
  alike (skipped without it). Development aids: `LYIMPORT_FILE=<path>` with `--ignored
  transforms_of_a_file` (the model after all transforms) or `--ignored sound_of_a_file` (the
  first MIDI difference).
- `tests/read.rs`: `fixtures/read/` (`read-<case>`: references written out, then read), and
  with `lilypond` the same pages and notes for the read and heads fixtures.
- `tests/corpus.rs`: `fixtures/{guard,scores,ties,strict}/` through the whole import, the
  rewrite keeping lines and comments, LilyPond agreeing as each case's `lilypond` file says;
  `LYIMPORT_LIST=<file>` with `--ignored corpus_outcomes` prints one JSON line per file.
- `tests/regressions.rs`: cases that need more than a fixture (repeated runs, a bounded run
  time, a part of the output); refusal fixtures are `<code>[--case].ly` in every group.
- `tests/codes.rs`: the code lists against the six locales; every code's hint, and every
  message with a fixed token or a `FIX_KEYS` key as `what`, is one or two sentences that say
  what to write, and no hint or fix names "later" or a PDF.
- `tests/explain.rs`: typical mistakes, each with its line, its place and the words that name the
  fix; no message quotes a title, whatever character of the file is missing.
- `tests/cross_staff.rs`: `\change Staff`: accepted and refused forms, their messages, the
  import of changes that hold over bar lines, stand in assemblies or name staves twice, the way
  to MusicXML and back, and the sound of a visiting note.
- `tests/lists.rs`: the closed lists against the Ariolos engraver's exported tables, and
  `fixtures/lists/bar-commands.ly`, which writes every bar command, through the gate and the
  engraver; the gate's bounds of `\time` and `\key` and its drum names against the front.
- `tests/coverage.rs`: `fixtures/coverage/*.ly`, one refused construct each, with line 1
  `% expect: <code>` and line 2 `% what: <token>` where the refusal names one (both blanked
  before the check); each gives exactly its code and `what`, a message, and no
  `self_check.strict`. The accepted side is every engraver fixture
  (`crates/ariolos-engrave/tests/fixtures/m*/`) except the eleven inputs with fixed refusal
  codes in `REFUSED_ENGRAVER_FIXTURES`. Each accepted input must produce pages with both
  Emmentaler and Bravura and only `ALLOWED` warnings.
- `tests/musicxml.rs`: the MusicXML and MIDI importers' output (every file of
  `tests/fixtures/musicxml/`, two small MIDI files, one small MusicXML file per construct it
  reads, every catalogue instrument and GM drum key) passes the LilyPond import with only the
  layout rewrites its bar-wise layout needs, then the strict gate with no error. The names from
  `ariolos_import::written` are checked against the engraver's tables.
- `LYIMPORT_BLESS=1` (with `LYIMPORT_CASE=<area>/<case>` for one case) rewrites the expected
  outputs; review the diff.
- `crates/ariolos-cli/tests/score_import_ly.rs`: the command line contract.

```
cargo test -p ariolos-lyimport
cargo test -p ariolos-cli --test score_import_ly
```
