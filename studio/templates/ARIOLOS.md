# Ariolos project guide

This folder holds one piece of music. Its score is `score.ly`, a text file in Strict LilyPond, a defined subset of LilyPond 2.26. This guide covers what you need to read, write and check it. `ariolos docs --notation` prints every accepted construct, and `ariolos docs --edit` describes single edits by command.

## How to work

1. Read `score.ly`. `ariolos inspect . --json` lists the parts, their streams and the bar labels.
2. Edit the text. For a passage, change only its bar variables and leave everything else as it is.
3. Run `ariolos check score.ly --json`. Fix every error and check again until `valid` is `true`. Read the warnings.
4. Look at the bars before and after the change: ties, slurs, hairpins and other spans must still close.
5. Report what you changed. If the `ariolos` command is missing, say that the check was skipped.

If Ariolos Studio has the project open, it shows each saved change. When a save is invalid, it keeps the last valid score on screen.

## Project files

| Location | Purpose |
| --- | --- |
| `score.ly` | The score, UTF-8, up to 4 MiB. Keep its name. |
| `Project.ariolos` | Opens the project in Studio. Holds no music. |
| `ARIOLOS.md`, `AGENTS.md` | This guide and the short rules for agents |
| `exports/` | Exported files |
| `performances/` | Saved recordings |
| `.ariolos/history/` | Earlier versions of the score |

## A complete score

```lilypond
\version "2.26.0"
\language "english"

\header { title = "Example" composer = "Name" tagline = ##f }

mel.1 = { c''4 d''4 e''4 f''4 }
mel.2 = { g''2 r2 }

melody = {
  \clef treble \key c \major \time 4/4 \tempo "Andante" 4 = 80
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with {
    instrumentName = "Flute"
    shortInstrumentName = "Fl."
    midiInstrument = "flute"
  } \melody
  \layout {}
  \midi {}
}
```

The order is fixed: version and language as shown, one header with `tagline = ##f`, the bar variables, lyrics if there are any, one assembly per stream, one `\score` with empty `\layout {}` and `\midi {}`.

- A **stream** is the music of one staff. Its name is made of ASCII letters, here `mel`. LilyPond words such as `drums` or `tempo` and note names such as `a` are taken; `drumPart` works.
- A **bar variable** such as `mel.2` holds one bar of one stream on one line.
- An **assembly** such as `melody` lists the bars in order, with a bar check `|` after each reference.

Not accepted: `\relative`, `\transpose`, `\include`, Scheme code, helper variables, `\override`, `\paper` and `\break`. Ariolos decides the layout.

## Bars

- Number bars from 1 without gaps. Write all streams of bar 3 together, in the same order as in every other bar.
- Every bar fills its meter exactly, in every voice.
- To add or remove bars, change the definitions and the references in every stream.
- Clef, key and meter open each pitched assembly. The opening tempo is written once, in the first stream.
- Write a later change of clef, key or meter before the bar reference: `\key g \major \time 3/4 \mel.5 |`. Meter changes go into every assembly, key changes into every one except drums. A clef can also change inside a bar.
- A tempo change goes before the bar reference in the first stream only.
- A pickup is bar 0. Write `\partial 4` at the end of every assembly head and give each stream a `mel.0` of that length.
- End each assembly with `\bar "|."`. `\bar "||"` is a double bar line. Write either one in every assembly.

This piano example has two streams. To change only the right hand in bar 2, edit `upper.2`.

```lilypond
\version "2.26.0"
\language "english"

\header { title = "High bells" tagline = ##f }

upper.1 = { \ottava #1 c'''4\p\glissando g'''4 e'''4 d'''4 \ottava #0 }
lower.1 = { c4\sustainOn <e g>4 c4 <e g>4\sustainOff }

upper.2 = { c''2\startTrillSpan b'4\stopTrillSpan c''4 }
lower.2 = { f4 <a c'>4 g4 <c e g>4 }

upper = {
  \clef treble \key c \major \time 4/4 \tempo 4 = 84
  \upper.1 | \upper.2 | \bar "|."
}
lower = {
  \clef bass \key c \major \time 4/4
  \lower.1 | \lower.2 | \bar "|."
}

\score {
  \new PianoStaff \with { instrumentName = "Piano" midiInstrument = "acoustic grand" } <<
    \new Staff \upper
    \new Staff \lower
  >>
  \layout {}
  \midi {}
}
```

## Notes

| Element | How to write it |
| --- | --- |
| Pitch | `c'` is middle C, `c` the octave below, `c''` the octave above. Every pitch is absolute and sounds as written, also for transposing instruments. |
| Accidentals | English names: `fs'` F sharp, `bf` B flat, `css'` double sharp, `dff'` double flat. Write them on every note, whatever the key. `!` after the octave forces the sign, `?` puts it in parentheses: `cs'!4`. |
| Duration | Every note, chord and rest has its own: `c'4 d'8 e'8 f'2`. Dots lengthen: `c'4.` |
| Chord | `<c' e' g'>4`, always written out |
| Rest | `r4`. A silent bar is one full rest: `R1` in 4/4, `R2.` in 3/4, `R1*5/4` in 5/4. `s4` is an invisible rest. |
| Tie | `fs'2~ fs'2`. In a chord, `<c'~ e'>2 <c' f'>2` ties only C. `d'2\laissezVibrer` lets a note ring. |
| Tuplet | `\tuplet 3/2 { c'8 d'8 e'8 }` fills one quarter. |
| Grace notes | `\acciaccatura { d''8 } c''4`. Also `\appoggiatura`, `\grace` and `\slashedGrace`. Always with braces. They take no time in the bar. |
| Voices | `mel.1 = { << { e''2 d''2 } \\ { c''4 b'4 a'2 } >> }`. Two to four voices, each as long as the bar. Fill gaps with `s`. |

## Marks

Marks follow the note they belong to. Close every span in the voice where it began.

| Element | How to write it |
| --- | --- |
| Dynamics | `c'4\p d'4\< e'4 f'4\mf`. End a hairpin with a dynamic or `\!`. For the words, write `\cresc` or `\dim` and end with a dynamic. |
| Slurs | `c'4( d'4 e'2)`. Phrasing slur: `c'4\( d'4 e'2\)`. |
| Articulations | `-.` staccato, `->` accent, `--` tenuto, `-^` marcato, `-!` staccatissimo, `-_` portato, `\fermata`. Several can share a note: `c'4-.->`. |
| Ornaments | `\trill`, `\mordent`, `\prall`, `\turn`. A trill line runs from `\startTrillSpan` to `\stopTrillSpan` on a later note. |
| Playing | `\upbow`, `\downbow`, `\flageolet`, `\snappizzicato`, `\open`, `-+` for stopped |
| Tremolo | `c'4:32` repeats one note. `\repeat tremolo 4 { c'16 e'16 }` alternates two for a half note. |
| Arpeggio, glissando | `<c' e' g'>2\arpeggio`. `c'4\glissando g'4` joins two single notes in a row. |
| Pedal | `\sustainOn` presses, `\sustainOff` releases. `\sustainOff\sustainOn` on one note changes the pedal. |
| Breath | `c'2 \breathe d'2`, `c'2 \caesura d'2` |
| Fingering | `c'4-1`, or on each chord tone: `<c'-1 e'-3 g'-5>2` |
| Text | `c'4^"dolce"` above, `c'4_"pizz."` below. “rit.” and “rall.” slow the playback, “accel.” speeds it up. |
| Chord symbol | `c'4^\markup { \bold "Cmaj7/E" }`, with `#` and `b` for sharp and flat |
| Beams | Automatic. `c'8[ d'8 e'8]` groups by hand, `f'8\noBeam` separates. |
| Octave line | `\ottava #1` prints the notes an octave lower under 8va, `#-1` is 8vb. End with `\ottava #0`. Keep writing the sounding pitch. |

Clefs are `treble`, `bass`, `alto`, `tenor`, `soprano` and others. Octave clefs need quotes: `\clef "treble_8"` for guitar and tenor voice, `\clef "bass_8"` for double bass.

## Form

Write the same repeats around the same bars in every assembly. Playback follows them.

```text
\repeat volta 2 { \mel.1 | \mel.2 | }
\alternative { { \mel.3 | } { \mel.4 | } }
```

These marks go into the first assembly, before a bar reference: `\mark \default` prints the next rehearsal letter, `\sectionLabel "Chorus"` names a section. Bars that are repeated in another way are written out.

## Parts

- One player or section is one `\new Staff`. For several parts, put them in `<< ... >>`. Give each its own stream, `instrumentName` and `shortInstrumentName`. `\new StaffGroup << ... >>` adds a bracket.
- Piano, harp and other keyboards use `\new PianoStaff` with two staves. Name and sound belong to the `PianoStaff`.
- `midiInstrument` takes a General MIDI name in lowercase, for example `acoustic grand`, `church organ`, `acoustic guitar (nylon)`, `acoustic bass`, `violin`, `viola`, `cello`, `contrabass`, `orchestral harp`, `timpani`, `string ensemble 1`, `choir aahs`, `trumpet`, `trombone`, `tuba`, `french horn`, `soprano sax`, `alto sax`, `tenor sax`, `oboe`, `english horn`, `bassoon`, `clarinet`, `piccolo`, `flute`, `glockenspiel` or `vibraphone`.
- Drums use `\new DrumStaff` without `midiInstrument`. Bars look like `dr.1 = \drummode { <bd hh>8 hh8 <sn hh>8 hho8 bd4 cymc4 }`. A pickup rest is `\drummode { r4 }`. The assembly starts with the meter and has no clef or key. Common names are `bd` bass drum, `sn` snare, `hh` closed and `hho` open hi-hat, `tomh`, `tomml` and `toml` toms, `cymc` crash and `cymr` ride cymbal.

For lyrics, write one verse variable between the bars and the assemblies, name the voice and attach the verse directly after its staff:

```text
verse = \lyricmode { Morn -- ing has come __ _ to -- day }

\new Staff \with { midiInstrument = "choir aahs" } << \new Voice = "tune" \melody >>
\new Lyrics \lyricsto "tune" \verse
```

Each syllable takes the next sung note. `--` joins syllables of a word, `__` extends a syllable, `_` leaves a note without one. Rests, grace notes, tied notes and the later notes under a slur take no syllable. With repeat endings, count the sung notes in the order they are written.

## Comments

`%` starts a comment. Put comments outside the braces of a bar. Keep existing comments, and keep lines that start with `%@`: programs read them.

## Check results

| Code | What to do |
| --- | --- |
| `L1.bar_length` | Count each voice against the meter or pickup. Apply tuplet ratios and leave out grace notes. |
| `L1.duration` | Give every note, chord and rest its own duration. |
| `music.spanner` | Close slurs, trill lines, pedals and glissandi in the same voice. |
| `clef.differs`, `ottava.differs`, `tempo.differs` | Make simultaneous settings agree. |
| `lyrics.count` | Match the syllables to the sung notes. |
| `name.keyword` | Rename the variable, its name is a LilyPond word. Fix this one first, other errors often follow from it. |
| `inst.gm` | Use an exact General MIDI name in lowercase. |

The answer names the line, the bar variable and the fix of each error. Correct the first errors, then check again: others often follow from them.

## Commands

Run these in the project folder. The dot stands for this project. Add `--json` for output that is easy to parse.

```bash
ariolos check score.ly          # check the score
ariolos inspect .               # parts, streams, number of bars
ariolos export . --pdf          # or --svg --midi --musicxml --mscz --wav --mp3, one per call
ariolos export . --pdf --part ID    # one part, IDs from: ariolos ensemble . --json
ariolos history .               # earlier versions
ariolos restore . ID            # copy an earlier version into a new .ly file
ariolos --help                  # everything else
```

Exports go to `exports/` and never overwrite a file. Exit codes: 0 success, 1 invalid score, 2 wrong usage, 3 failed operation.

For one small change you can also use `ariolos edit`. It changes a single event, checks the result and saves only a valid score. Read the address and the file hash first:

```bash
ariolos events . --json
ariolos edit . HASH '{"action":"pitch","stream":"mel","bar":"1","index":0,"pitch":"d\u0027\u0027"}' --json
```

With `-` in place of the JSON, the command reads it from standard input, which Windows PowerShell needs. `ariolos docs --edit` lists all actions. For new music or longer passages, edit the text.
