# Strict LilyPond reference

This is the reference for Strict LilyPond, the score format of Ariolos.

## What Strict LilyPond is

Strict LilyPond is a defined subset of the input language of GNU LilyPond 2.26 with fixed conventions:

- Pitches are absolute and use English note names. There is no relative mode.
- Every staff holds sounding pitch, including the staves of transposing instruments.
- Every note, rest and chord carries its own duration.
- The music is cut into bars. Each bar of each staff line is one variable.
- Changes at a bar line (key, time signature, repeats, bar lines) are written once per staff line, outside the bars.
- A file holds one `\score`, no Scheme code, no includes and no layout commands.

The format is restricted so that the engine can read every bar of an accepted file note by note. An edit is an operation addressed by stream, bar and event. The engine engraves the score and exports MIDI, MusicXML and MuseScore files. The checker (`ariolos check`) rejects a construct outside the subset with a diagnostic that says what to write instead.

A valid Strict LilyPond file is also valid input for GNU LilyPond 2.26. The reverse does not hold, because most LilyPond files use constructs outside the subset. `ariolos import` converts a general LilyPond file into a new project where it can and lists the changes it made.

Ariolos reads LilyPond with a parser written in Rust and does not contain or run GNU LilyPond.

## File layout

### Terms

- A stream is one line of music on a staff: one instrument, one hand of a piano, or one of several voices that share a staff. A stream has a prefix of ASCII letters, such as `upper` or `violin`.
- A bar variable holds one bar of one stream: `upper.3 = { ... }`. The number after the dot is the bar label.
- A measure is the set of bar variables with the same label.
- An assembly is one variable per stream that lists the stream's bars in order, with the clef, key, time signature and everything else that happens at bar lines.
- A part is the staff, or the keyboard staves, of one instrument in `\score`.

### A complete example

This file passes `ariolos check`.

```lilypond
\version "2.26.0"
\language "english"

\header {
  title = "Scale study"
  tagline = ##f
}

% Bars 1 and 2 rise, bars 3 and 4 fall.
upper.1 = { c'4\mf( d'4 e'4 f'4) }
lower.1 = { <c e g>1 }

upper.2 = { g'4( a'4 b'4 c''4) }
lower.2 = { <b, d g>1 }

upper.3 = { a'4( g'4 f'4 e'4) }
lower.3 = { <c f a>1 }

upper.4 = { d'2\> c'2\! }
lower.4 = { <b, d g>2 <c e g>2 }

upper = {
  \clef treble \key c \major \time 4/4 \tempo "Andante" 4 = 76
  \upper.1 | \upper.2 | \upper.3 | \upper.4 | \bar "|."
}
lower = {
  \clef bass \key c \major \time 4/4
  \lower.1 | \lower.2 | \lower.3 | \lower.4 | \bar "|."
}

\score {
  \new PianoStaff \with { midiInstrument = "acoustic grand" } <<
    \new Staff \upper
    \new Staff \lower
  >>
  \layout {}
  \midi {}
}
```

The parts of the file come in this order: `\version`, `\language`, `\header`, bar variables, lyric variables, assemblies, `\score`. The file is UTF-8 text of at most 4 MiB.

The shorter examples below show bar variables only. They belong in a file like this one and assume 4/4, a treble clef and C major unless an assembly is shown.

### Version and language

The file begins with `\version "2.26.0"`, with exactly this number. A comment before it is rejected. `\language "english"` follows. A file without the language line, or with another language, is refused before any other check runs.

### Header

There is one `\header` block at the top level. It must contain `tagline = ##f`. The other fields are optional and take plain one-line strings: `title`, `subtitle`, `subsubtitle`, `composer`, `arranger`, `poet`, `opus`, `piece`, `meter`, `dedication` and `copyright`. Markup in a header field and any other field name are rejected.

### Bar variables

A bar variable is written `prefix.label = { ... }`, or `prefix.label = \drummode { ... }` for a drum bar.

- The prefix is the stream's name and uses ASCII letters only.
- The label is the bar number: 1, 2, 3 and so on, rising by one. Label 0 is reserved for a pickup bar.
- A bar variable holds exactly one bar. Its durations add up to the time signature in force, or to the pickup length for bar 0.
- The bar variables of one measure are written together, and the streams appear in the same order in every measure.
- Every stream has a bar variable for every measure.

A bar variable is normally written on one line. Bars contain notes and the marks attached to them. A bar check `|`, a reference to another variable, a key or a time signature inside a bar is rejected.

### Assemblies

An assembly is written `name = { ... }`. The name uses ASCII letters and may equal the stream's prefix. It begins with a head in this order:

```text
[\voiceOne ... \voiceFour]  \clef  [\key]  \time  [\tempo]  [\mark \default | \sectionLabel "..."]  [\partial]
```

`\time` is required in every assembly. `\clef` and `\key` are required for pitched streams. A drum stream writes no key and needs no clef (see [Percussion](#percussion)). A pedal stream writes neither (see [Pedal](#pedal)). The items in brackets are optional. The sections below say where each one goes.

After the head come the bar references, each followed by a bar check: `\upper.1 | \upper.2 |`. Every bar of the stream is referenced once, in rising order. `\bar "|."` after the last reference prints the final bar line.

A change that takes effect at a bar line is written in the assembly before the reference of the bar it applies to:

```lilypond
mel.1 = { c'4 d'4 e'4 f'4 }
mel.2 = { g'2. }
mel.3 = { fs'2. }

melody = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \bar "||" \key g \major \time 3/4 \mel.2 | \mel.3 | \bar "|."
}
```

`\time`, `\bar` and repeats must be the same in every assembly, at the same bar references. A `\key` change is written before the same bar reference in every assembly of a pitched stream. A clef change belongs to the assembly of its own stream. `\tempo`, rehearsal marks and the bar marks are written in the assembly of the first stream. The first stream is the one whose bar variable is written first in each measure.

### The score block

`\score` is the last item of the file and occurs once. It holds one music expression and the two blocks `\layout {}` and `\midi {}`, both empty. The music expression is a single part, or several parts and groups inside `<< >>` (see [Parts and staves](#parts-and-staves)).

### Comments

Comments start with `%` and run to the end of the line. A comment can be a line of its own or follow code, at the top level, in an assembly or in `\score`. A comment inside the braces of a bar variable is rejected, and so is a block comment `%{ ... %}`. The checker does not read the content of comments. Lines that begin with `%@` are technical comments (see [Instrument annotation](#instrument-annotation)).

### Names

Stream prefixes, assembly names and lyric variable names consist of ASCII letters: `upper`, `violinOne`, `verseTwo`. Digits and underscores are not allowed. A name may not be a word the language reserves, such as `drums`, `lyrics`, `tempo` or `score`, and it may not read as a note or rest, such as `a`, `bf`, `r` or `s`. Use `drumsPart` or `bassLine` instead.

The file contains bar variables, lyric variables and assemblies. Any other variable, such as a `global` helper that holds key and time signature, is rejected.

## Notes and rests

### Pitches and octaves

Note names are `c d e f g a b`. A name without a mark is in the octave below middle C. Each `'` raises the pitch by an octave and each `,` lowers it by one. `c'` is middle C.

```lilypond
mel.1 = { c,4 c4 c'4 c''4 }
mel.2 = { g,4 g4 g'4 g''4 }
```

Every pitch is written in full. The octave never depends on the previous note.

### Accidentals

A suffix on the note name gives the accidental: `s` for sharp, `f` for flat, `ss` for double sharp and `ff` for double flat. The accidental is part of the pitch and is written every time, even when it is in the key signature.

```lilypond
mel.1 = { fs'4 bf'4 css''4 dff''4 }
mel.2 = { cs''!4 df''?4 c''2 }
```

`!` after the octave marks forces the accidental to be printed. `?` prints it in parentheses as a reminder. Otherwise the engraver decides which accidentals are printed.

Quarter tones (`cqs`, `cqf`) and the long forms (`csharp`, `cflat`) are rejected.

### Durations and dots

The duration follows the pitch as a number: `1` whole, `2` half, `4` quarter, `8`, `16`, `32`, `64` and `128`. `\breve` is a double whole note. Dots after the number lengthen the value: `4.` is a dotted quarter, `4..` a double-dotted quarter.

```lilypond
mel.1 = { c'2 d'4 e'8 f'16 g'32 a'64 b'128 c''128 }
mel.2 = { c''4. b'8 a'4.. g'16 }
```

Every note, rest, chord and spacer has its own duration. `c'4 d'` is rejected. Write `c'4 d'4`.

`\longa` and `\maxima` are rejected. Write tied breves. A multiplier such as `c'4*2` is rejected on notes, chords and `r` rests. It is allowed on full-bar rests and spacers.

### Rests

`r` is a rest with a duration. `R` is a full-bar rest and takes the length of the whole bar: `R1` in 4/4, `R2.` in 3/4 and 6/8, `R\breve` in 4/2. Where no single value fits, a multiplier gives the bar length: `R1*5/4` in 5/4, `R1*7/8` in 7/8.

```lilypond
mel.1 = { r4 c'4 r8 d'8 r4 }
mel.2 = { R1 }
```

A bar with nothing to play is written as one `R`. A silent bar made of `r` rests or spacers is accepted with the warning `bar.rest`. The warning is not given in a stream that shares its staff with another stream or in a pedal stream. A silent pickup bar is written with `r`, for example `r4`.

`s` is a spacer: it takes time and prints nothing. It fills a voice that enters late or stops early, and it carries the events of a pedal stream.

A rest at a chosen height is written as a pitch with `\rest`. The pitch gives the staff position.

```lilypond
mel.1 = { a'4\rest c''4 d''2 }
```

### Chords

A chord lists its pitches in angle brackets and has one duration after the closing bracket.

```lilypond
mel.1 = { <c' e' g'>2 <b d' g'>2 }
mel.2 = { <c' e' g' c''>1 }
```

Each chord is written in full. The repetition shorthand `q` is rejected.

Inside the brackets a note can carry a tie, a fingering and a short-form articulation: `<c''-1-.~ e''>2`. Each is described in its section below.

### Ties

`~` after the duration ties a note to the next note of the same pitch in the same voice. After a chord it ties every note of the chord. Inside the brackets it ties one note only. A tie may cross a bar line.

```lilypond
mel.1 = { c'2~ c'4 <e' g'>4~ }
mel.2 = { <e' g'>2 <c'~ e'>4 <c' f'>4 }
```

Both notes must be spelled the same: `fs'2~ fs'2`, never `fs'2~ gf'2`. A tie on a rest, a tie that reaches no equal pitch and a tie from or into a grace note are rejected. `^~` and `_~` put the tie above or below.

`\laissezVibrer` after a note or chord draws a short tie to the right that connects to no second note. `\repeatTie` draws one that arrives from the left.

```lilypond
mel.1 = { <c' e' g'>2\laissezVibrer r2 }
```

### Tuplets

`\tuplet 3/2 { ... }` plays three notes in the time of two. Other ratios are written the same way, and tuplets can be nested.

```lilypond
mel.1 = { \tuplet 3/2 { c'8 d'8 e'8 } f'4 \tuplet 3/2 { g'4 a'4 b'4 } }
mel.2 = { \tuplet 5/4 { c''16 b'16 a'16 g'16 f'16 } e'4 d'2 }
```

Each bracketed group is one `\tuplet`. Six triplet eighths are two groups. `\times` and the form with a span argument, `\tuplet 3/2 4 { ... }`, are rejected.

### Grace notes

Grace notes are written in braces after one of four commands. They take no time from the bar.

| Command | Result |
| --- | --- |
| `\grace { ... }` | Small notes, no slur |
| `\acciaccatura { ... }` | Small notes with a slashed stem and a slur to the main note |
| `\appoggiatura { ... }` | Small notes with a slur to the main note |
| `\slashedGrace { ... }` | Small notes with a slashed stem, no slur |

```lilypond
mel.1 = { \acciaccatura { d''8 } c''4 \grace { a'16 b'16 } c''4 \appoggiatura { e''8 } d''2 }
```

The braces are required, even around a single note. A grace group holds notes and chords. Another grace group or simultaneous voices inside it are rejected, and so is a tie on a grace note. `\afterGrace` is rejected. Write `\grace { ... }` before the next note.

### Voices in one bar

Two to four voices in a bar are written as a simultaneous group. `\\` separates the voices, which are listed from the top voice down.

```lilypond
mel.1 = { << { e''2 d''2 } \\ { c''4 b'4 a'2 } >> }
mel.2 = { c''2 << { e''2 } \\ { g'4 c''4 } >> }
```

Fill a voice that does not play for the whole group with rests or spacers: `<< { e''2 d''2 } \\ { c''4 b'4 s2 } >>`. The checker reports a voice that ends before the longest one of its group as `L1.bar_length`. A group may cover the whole bar or part of it. Groups cannot be nested, and a group without `\\` is rejected. For notes struck together in one rhythm, write a chord.

A stream that carries lyrics cannot use voice groups. Give the second voice a stream of its own (see [Two streams on one staff](#two-streams-on-one-staff)).

## Staff notation

### Clefs

`\clef` is part of the assembly head. The accepted names are:

| Name | Clef |
| --- | --- |
| `treble`, `bass` | G clef on the second line, F clef on the fourth line |
| `alto`, `tenor` | C clef on the third line, C clef on the fourth line |
| `soprano`, `mezzosoprano`, `baritone` | C clef on the first, second and fifth line |
| `varbaritone`, `subbass` | F clef on the third and fifth line |
| `french` | G clef on the first line |
| `"treble_8"`, `"bass_8"` | Clef with an 8 below, for parts that sound an octave lower than written |
| `"treble^8"`, `"bass^8"` | Clef with an 8 above, for parts that sound an octave higher than written |
| `percussion` | Percussion clef |

Names with `_` or `^` are quoted. Other spellings, such as `violin` or `G`, are rejected.

A clef change at a bar line is written in the stream's own assembly before the bar reference. A change inside a bar goes between two events, never before the first one or after the last.

```lilypond
mel.1 = { c4 e4 g4 c'4 }
mel.2 = { e'4 g'4 \clef bass c4 g,4 }

melody = {
  \clef bass \key c \major \time 4/4
  \mel.1 | \clef treble \mel.2 | \bar "|."
}
```

An octave clef changes where the notes are printed. The pitches in the file stay the sounding pitches. A part whose `midiInstrument` is `contrabass` is expected to use `"bass_8"`. With another clef the checker gives the warning `clef.octave`.

### Keys

`\key` takes a tonic and a mode: `\key d \major`, `\key bf \minor`. The modes are `\major`, `\minor`, `\ionian`, `\dorian`, `\phrygian`, `\lydian`, `\mixolydian`, `\aeolian` and `\locrian`. The signature may have at most seven sharps or flats, so `\key gs \major` is rejected and `\key af \major` is written instead.

The head of every pitched assembly has a `\key`. A key change is written before the same bar reference in every pitched assembly. `\key` inside a bar is rejected. Drum streams have no key, and the staff of a `timpani` part may leave it out.

The key signature does not change the meaning of note names. `f'` is always F natural, and the F sharp of D major is written `fs'`.

```lilypond
mel.1 = { d'4 e'4 fs'4 g'4 }
mel.2 = { a'4 b'4 cs''4 d''4 }

melody = {
  \clef treble \key d \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}
```

### Time signatures

The head of every assembly has a `\time`, for example `\time 3/4`. The numerator is a number from 1 to 256. The denominator is a power of two up to 128. A beat grouping can be given before the fraction: `\time 2,2,3 7/8`. The groups must add up to the numerator.

```lilypond
mel.1 = { c'4 d'4 e'4. }
mel.2 = { f'4 e'4 d'4. }

melody = {
  \clef treble \key c \major \time 2,2,3 7/8
  \mel.1 | \mel.2 | \bar "|."
}
```

A change of time signature is written before the same bar reference in every assembly. The checker measures every bar against the signature in force and reports `L1.bar_length` when a bar is too short or too long. Grace notes do not count, and tuplets count with their ratio. Unmeasured music (`\cadenzaOn`) is rejected.

### Pickup bars

A piece that starts with an incomplete bar has a bar 0. `\partial` with the pickup length is the last item of the head in every assembly, and each stream has a bar variable with label 0 of that length.

```lilypond
mel.0 = { g'4 }
mel.1 = { c''2 b'4 a'4 }
mel.2 = { g'1 }

melody = {
  \clef treble \key c \major \time 4/4 \partial 4
  \mel.0 | \mel.1 | \mel.2 | \bar "|."
}
```

The pickup is no longer than a full bar. The last bar of the piece is still a full bar. A shortened final bar that balances the pickup is reported as `L1.bar_length`.

### Tempo

`\tempo` has four forms:

| Form | Meaning |
| --- | --- |
| `\tempo 4 = 72` | 72 quarter notes per minute |
| `\tempo "Andante" 4 = 72` | The same with a printed text |
| `\tempo "Andante"` | Text only. Playback keeps the tempo it had, unless the text is a tempo word such as "rit." (see [Text and markup](#text-and-markup)) |
| `\tempo 4 = 60-70` | A printed range, lower number first. Playback uses the middle of the range |

The note value can be dotted, as in `\tempo 4. = 60`. The text is a plain string. A `\tempo` with markup, with the number 0 or with a range written from high to low is rejected.

The opening tempo is written in the head of the first stream's assembly. A tempo change at a bar line goes in that assembly before the bar reference. A change inside a bar is written in the bar, after its first event.

```lilypond
mel.1 = { c'4 d'4 e'4 f'4 }
mel.2 = { g'2 \tempo "Meno mosso" 4 = 60 a'2 }

melody = {
  \clef treble \key c \major \time 4/4 \tempo "Allegro" 4 = 120
  \mel.1 | \mel.2 | \bar "|."
}
```

Other assemblies do not repeat the tempo. Two different tempos at the same moment are reported as `tempo.differs`. A score without `\tempo` plays at 60 quarter notes per minute.

### Bar lines

The bar check `|` after each reference ends a bar with a single line. Two other bar lines can be written with `\bar` after a reference: `\bar "||"` for a double bar line and `\bar "|."` for the final one. They must appear in every assembly at the same place. Other strings are rejected. Repeat signs come from `\repeat volta`. The example under [Assemblies](#assemblies) uses both bar lines.

### Repeats

A repeat is written in the assemblies around the bar references it covers. The number is the count of passes, from 2 to 999.

```lilypond
mel.1 = { c'4 d'4 e'4 f'4 }
mel.2 = { g'4 a'4 b'4 c''4 }
mel.3 = { c''1 }

melody = {
  \clef treble \key c \major \time 4/4
  \repeat volta 2 { \mel.1 | \mel.2 | }
  \mel.3 | \bar "|."
}
```

Endings follow in `\alternative`, one pair of braces per ending.

```lilypond
mel.1 = { c'4 d'4 e'4 f'4 }
mel.2 = { g'4 a'4 b'4 c''4 }
mel.3 = { d''2 g'2 }
mel.4 = { c''1 }

melody = {
  \clef treble \key c \major \time 4/4
  \repeat volta 2 { \mel.1 | \mel.2 | }
  \alternative { { \mel.3 | } { \mel.4 | } }
  \bar "|."
}
```

The MIDI export plays bars 1, 2, 3, 1, 2, 4.

- Every assembly writes the same repeats around the same bars.
- Each bar is still referenced once. The repeat adds no bar variables.
- There are at most as many endings as passes. With more passes than endings, the first ending is used for the extra passes.
- A repeat body and an ending hold bar references and do not end with `\bar`.
- A repeat can contain another repeat. The two may not start on the same bar or close at the same bar line. A repeat with endings cannot be written inside an ending of another repeat.

Other kinds of repeat (`\repeat unfold`, `\repeat percent`, `\repeat segno`) are rejected. Write the bars out. `\repeat tremolo` is a tremolo (see [Tremolo](#tremolo)).

### Rehearsal marks and bar marks

These marks are written in the assembly of the first stream.

| Mark | Place | Prints |
| --- | --- | --- |
| `\mark \default` | Head, or before a bar reference | The next rehearsal letter in a box |
| `\sectionLabel "Chorus"` | Head, or before a bar reference | A section name |
| `\textMark "Trio"` | Before a bar reference | Text above the start of the bar |
| `\segnoMark \default` | Before a bar reference | A segno sign above the start of the bar |
| `\textEndMark "to Coda"` | After a bar reference | Text above the end of the bar |
| `\codaMark \default` | After a bar reference | A coda sign above the end of the bar |
| `\jump "D.S. al Coda"` | After a bar reference | A jump instruction below the end of the bar |
| `\fine` | After a bar reference | A final bar line, and the word Fine below the end of the bar unless it is the last bar |

```lilypond
mel.1 = { c'4 d'4 e'4 f'4 }
mel.2 = { g'4 a'4 b'4 c''4 }
mel.3 = { c''2 g'2 }
mel.4 = { c'1 }

melody = {
  \clef treble \key c \major \time 4/4 \mark \default
  \mel.1 | \segnoMark \default \mel.2 | \textEndMark "To Coda"
  \mel.3 | \jump "D.S. al Coda" \bar "||" \codaMark \default
  \mel.4 | \bar "|."
}
```

Marks of both kinds can be written between the same two bar references. A mark that ends a bar cannot come before the first reference, and a mark that starts a bar cannot come after the last one.

The text of `\textMark`, `\textEndMark` and `\jump` is a string or a styled text as described under [Text and markup](#text-and-markup). `\sectionLabel` takes a plain string. `\mark "A"` and `\mark \markup` are rejected. A bar line takes either `\mark \default` or `\sectionLabel`. `\segnoMark` and `\codaMark` take `\default` or the number 1 or 2, and a piece has at most two signs of each kind.

Playback does not follow `\jump`, `\fine` or the segno and coda signs. Use `\repeat volta` for a repetition that should be played.

### Ottava

`\ottava #1` starts an octave bracket and `\ottava #0` ends it. The levels are `#1` (8va), `#2` (15ma), `#-1` (8vb) and `#-2` (15mb).

```lilypond
mel.1 = { \ottava #1 c'''4 d'''4 e'''4 f'''4 }
mel.2 = { g'''2 \ottava #0 c''2 }
```

The pitches in the file stay the sounding pitches. The bracket only changes where the notes are printed. `\ottava` is written inside a bar at the point where it takes effect, which can be before the first note, or in the assembly before a bar reference. All voices of a staff share the setting. A drum staff takes no `\ottava`.

## Marks on notes

Marks follow the note, chord or rest they belong to, after the duration. Several marks can follow one event: `c'4-.\p(`.

### Dynamics and hairpins

The dynamics are `\ppppp`, `\pppp`, `\ppp`, `\pp`, `\p`, `\mp`, `\mf`, `\f`, `\ff`, `\fff`, `\ffff`, `\fffff`, `\fp`, `\sf`, `\sff`, `\sfz`, `\sfp`, `\sp`, `\spp`, `\fz`, `\rfz` and `\n`.

`\<` starts a crescendo hairpin and `\>` a decrescendo hairpin. A hairpin ends at `\!` or at the next dynamic. `\cresc`, `\decresc` and `\dim` print the word with a dashed line instead of a hairpin and end the same way.

```lilypond
mel.1 = { c'4\p\< d'4 e'4 f'4\f }
mel.2 = { g'4\> f'4 e'4 d'4\! }
mel.3 = { c'4\pp d'4\cresc e'4 f'4\mf }
```

Dynamics can follow notes, rests and spacers. They take no `^` or `_`. The aliases `\cr` and `\decr` are rejected, and so is "cresc." or "dim." written as text.

### Articulations and ornaments

Seven articulations have a short form:

| Short form | Articulation |
| --- | --- |
| `-.` | Staccato |
| `->` | Accent |
| `--` | Tenuto |
| `-^` | Marcato |
| `-!` | Staccatissimo |
| `-_` | Portato |
| `-+` | Stopped |

These seven are written in the short form only. `\staccato` and the other long names are rejected.

The other signs are written by name:

| Group | Names |
| --- | --- |
| Fermatas | `\fermata`, `\shortfermata`, `\longfermata`, `\veryshortfermata`, `\verylongfermata`, `\henzeshortfermata`, `\henzelongfermata` |
| Trill and turns | `\trill`, `\turn`, `\reverseturn`, `\haydnturn`, `\slashturn` |
| Mordents and pralls | `\mordent`, `\prall`, `\prallprall`, `\prallmordent`, `\upprall`, `\downprall`, `\upmordent`, `\downmordent`, `\prallup`, `\pralldown`, `\lineprall` |
| Playing techniques | `\upbow`, `\downbow`, `\flageolet`, `\open`, `\halfopen`, `\snappizzicato`, `\thumb` |
| Other | `\espressivo`, `\segno`, `\coda`, `\varcoda` |

```lilypond
mel.1 = { c'4-. d'4-> e'4-- f'4-^ }
mel.2 = { g'4\trill a'4\mordent b'4\upbow c''4\fermata }
mel.3 = { c''4-.-> b'4^. a'4_> r4\fermata }
```

`^` or `_` in place of `-` puts a short-form sign above or below the note. A named sign takes the side before its backslash: `c''4^\fermata`. A fermata can also follow a rest or a full-bar rest: `R1\fermata`.

Other sign names are rejected. `\harmonic` is one of them. Write `\flageolet`.

Inside a chord a short-form sign can also follow a single note, in a grace group as well, next to that note's fingering and tie. On the last note an accent needs a space before the closing bracket, `<c'' e''-> >2`, because `->>` reads as `>>`.

```lilypond
mel.1 = { <c''-. e''>4 <c''-> e''>4 \grace { <c''-. e''>8 } d''2 }
```

### Slurs and phrasing slurs

`(` after a note starts a slur and `)` after a later note ends it. `\(` and `\)` do the same for a phrasing slur, which can span ordinary slurs.

```lilypond
mel.1 = { c'4( d'4 e'4 f'4) }
mel.2 = { g'4\( a'4( b'4) c''4\) }
```

A slur may cross bar lines. It opens and closes in the same voice, and every slur that opens must close. `^(` and `_(` put the slur above or below. The side is given at the start only.

### Beams

The engraver beams notes by the time signature. `[` after the first note and `]` after the last one set a beam by hand. `\noBeam` after a note keeps it out of any beam.

```lilypond
mel.1 = { c'8[ d'8 e'8 f'8] g'8\noBeam a'8 b'8[ c''8] }
```

A manual beam stays within one bar and one voice and covers notes or chords of an eighth or shorter. Rests and longer notes inside the brackets are rejected. `\autoBeamOff` turns automatic beaming off for the stream until `\autoBeamOn`. Both are written directly in a bar or in the assembly.

### Fingering

A digit from 0 to 9 after `-` is a fingering. Inside a chord each note can have its own digit. After the chord the digit belongs to the whole chord.

```lilypond
mel.1 = { c'4-1 d'4-2 e'4-3 f'4-1 }
mel.2 = { <c'-1 e'-3 g'-5>2 <b d' g'>2-1 }
```

`^` or `_` in place of `-` puts the digit above or below. A finger change on one note is written `\finger "4-5"`.

```lilypond
mel.1 = { c''2\finger "4-5" d''2 }
```

String numbers (`\1`) are rejected. Write the string as text.

### Text and markup

A quoted string after `^` prints text above the note, after `_` below it. `-` is accepted as well and uses the default side.

```lilypond
mel.1 = { c'4^"pizz." d'4 e'4_"dolce" f'4 }
```

Styled text uses `\markup`. Three markup commands are accepted: `\italic` and `\bold`, which style the item that follows, and `\line { ... }`, which groups items. An item is a quoted string, a bare word or a group in braces.

```lilypond
mel.1 = { c'4_\markup { \italic "espressivo" } d'4 e'4 f'4 }
mel.2 = { g'4^\markup { \bold "Solo" \italic "ad lib." } f'4 e'4 d'4 }
```

Every other markup command is rejected, for example sizes such as `\small`, `\column`, `\concat`, `\musicglyph` and the commands that load files or links. A bare word that contains `#` or `$` is rejected. Write it inside a quoted string.

Text can follow notes, chords and rests. Tempo words written as text change playback. `"rit."`, `"rall."` and `"ritardando"` slow the tempo down from that note on. `"accel."` and `"stringendo"` speed it up. `"a tempo"` returns to the tempo before the change.

### Chord symbols

There is no separate chord-symbol line. `\new ChordNames` and `\chordmode` are rejected. A chord symbol is bold text above the note, chord or rest where the harmony starts:

```lilypond
mel.1 = { c'4^\markup { \bold "C" } e'4 g'4 e'4 }
mel.2 = { b4^\markup { \bold "G7/B" } d'4 f'4 d'4 }
```

Ariolos Studio reads text in exactly this form, `^\markup { \bold "..." }`, as a chord symbol when the string is a chord name such as `Cmaj7/E` or `Dm7`. Sharps and flats in the name are written `#` and `b`.

### Pedal

`\sustainOn` presses the sustain pedal at an event and `\sustainOff` releases it at an event. Both on one event, in the order `\sustainOff\sustainOn`, change the pedal.

```lilypond
mel.1 = { c'4\sustainOn e'4 g'4 e'4\sustainOff\sustainOn }
mel.2 = { d'4 f'4 a'4 r4\sustainOff }
```

`\sustainOff` without a pedal down is rejected. `\unaCorda`, `\treCorde`, `\sostenutoOn` and `\sostenutoOff` are rejected. Write them as text below the staff.

When the pedal changes between the notes of the hands, it can have a stream of its own that holds only spacers. That stream is shown in a voice named `pedalControl` beside the notes of a staff, normally the lower staff of the piano. The voice name marks the stream as a pedal stream. Its assembly has a time signature and no clef or key.

```lilypond
upper.1 = { c''4 e''4 g''4 e''4 }
lower.1 = { c2 g2 }
pedal.1 = { s2\sustainOn s2\sustainOff\sustainOn }

upper.2 = { c''1 }
lower.2 = { c1 }
pedal.2 = { s2. s4\sustainOff }

upper = {
  \clef treble \key c \major \time 4/4
  \upper.1 | \upper.2 | \bar "|."
}
lower = {
  \clef bass \key c \major \time 4/4
  \lower.1 | \lower.2 | \bar "|."
}
pianoPedal = {
  \time 4/4
  \pedal.1 | \pedal.2 | \bar "|."
}

\score {
  \new PianoStaff \with { midiInstrument = "acoustic grand" } <<
    \new Staff \upper
    \new Staff <<
      \new Voice = "leftHand" \lower
      \new Voice = "pedalControl" \pianoPedal
    >>
  >>
  \layout {}
  \midi {}
}
```

### Trill lines, glissando and arpeggio

`\startTrillSpan` on a note or chord starts a trill with a wavy line, and `\stopTrillSpan` on a later note of the same voice ends it. `\glissando` draws a line from a single note to the next single note of the voice. `\arpeggio` on a chord draws the arpeggio sign.

```lilypond
mel.1 = { c''2\startTrillSpan b'4\stopTrillSpan c''4 }
mel.2 = { c'4\glissando c''4 <c' e' g' c''>2\arpeggio }
```

A glissando needs single notes at both ends. A chord of several notes, a rest or a spacer as the next event is rejected.

### Tremolo

`:` and a number after the duration repeats the note in that value: `c'4:16` is a quarter played as sixteenths. A tremolo between two notes or chords is written with `\repeat tremolo`. The count times the written notes gives the length.

```lilypond
mel.1 = { c'4:16 d'4:32 \repeat tremolo 4 { c'16 e'16 } }
```

`\repeat tremolo` takes one or two undotted notes or chords of the same value, an eighth or shorter, that add up to one note value. Here four pairs of sixteenths fill a half note. A tremolo on a rest and a `\repeat tremolo` in a grace group are rejected.

### Breath marks

`\breathe` and `\caesura` are written in the bar directly after the note, chord or rest they follow.

```lilypond
mel.1 = { c''2 \breathe d''4 \caesura e''4 }
```

They cannot come first in a bar or after a spacer, a full-bar rest or a grace note, and one event takes one of them.

## Lyrics

A verse is a variable with `\lyricmode`. It is defined after the bar variables and before the assemblies. In `\score` the staff names its voice with `\new Voice = "name"`, and a `\new Lyrics \lyricsto "name"` line directly after the staff attaches the verse to that voice.

```lilypond
mel.1 = { c'4 d'4 e'4 f'4 }
mel.2 = { g'2( a'2) }
mel.3 = { g'2 c'2 }

verseOne = \lyricmode { \set stanza = "1." Up the hill they go __ a -- gain }
verseTwo = \lyricmode { \set stanza = "2." Down the hill they come __ a -- gain }

melody = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \bar "|."
}

\score {
  <<
    \new Staff \with { midiInstrument = "choir aahs" } <<
      \new Voice = "tune" \melody
    >>
    \new Lyrics \lyricsto "tune" \verseOne
    \new Lyrics \lyricsto "tune" \verseTwo
  >>
  \layout {}
  \midi {}
}
```

A verse contains:

| Item | Meaning |
| --- | --- |
| `word` | One syllable for the next sung note |
| `--` | A hyphen between two syllables of a word |
| `__` | An extender line after a syllable that is held over several notes |
| `_` | A note without a syllable |
| `"two words"` | A quoted syllable, for text with spaces or special characters |
| `che~a` | Two words on one note, joined with an elision sign |
| `\set stanza = "1."` | A verse number before the next syllable |
| `\set ignoreMelismata = ##t` | From here on every note takes a syllable, including notes under a slur. `##f` or `\unset ignoreMelismata` ends it |

Syllables take no durations. Each syllable goes to the next sung note of the voice. A note that is tied from the previous one, a note under a slur after its first note, a rest and a grace note take no syllable. In the example the slurred half notes of bar 2 carry the one syllable "go". When the number of syllables does not match the sung notes, the checker gives the warning `lyrics.count`.

Several verses are written as several `\new Lyrics` lines and are printed from top to bottom. `\addlyrics`, syllables written directly in `\score` and any other command inside a verse are rejected.

## Parts and staves

### Staves and instrument names

A part is `\new Staff`, an optional `\with` block and the assembly.

```lilypond
vn.1 = { c''4 d''4 e''4 f''4 }
vc.1 = { c2 g2 }

violin = { \clef treble \key c \major \time 4/4 \vn.1 | \bar "|." }
cello = { \clef bass \key c \major \time 4/4 \vc.1 | \bar "|." }

\score {
  <<
    \new Staff \with { instrumentName = "Violin" shortInstrumentName = "Vln." midiInstrument = "violin" } \violin
    \new Staff \with { instrumentName = "Cello" shortInstrumentName = "Vc." midiInstrument = "cello" } \cello
  >>
  \layout {}
  \midi {}
}
```

`\with` accepts three properties, all plain strings:

- `instrumentName` is printed before the first system.
- `shortInstrumentName` is printed before the later systems.
- `midiInstrument` selects the playback sound. It is required for every pitched part.

In a score with two or more parts, a part without both names gives the warning `label.missing`. Contexts are always created with `\new`. `\context` is rejected. A stream is shown by exactly one staff, and every stream must be shown.

The instrument and its names are set once. `\set Staff.instrumentName` or `\set Staff.midiInstrument` inside the music is rejected. A second instrument is a second part.

### General MIDI instrument names

`midiInstrument` takes one of the 128 General MIDI names below, in lowercase and spelled exactly as shown.

| Programs | Names |
| --- | --- |
| 1-8 | `acoustic grand`, `bright acoustic`, `electric grand`, `honky-tonk`, `electric piano 1`, `electric piano 2`, `harpsichord`, `clav` |
| 9-16 | `celesta`, `glockenspiel`, `music box`, `vibraphone`, `marimba`, `xylophone`, `tubular bells`, `dulcimer` |
| 17-24 | `drawbar organ`, `percussive organ`, `rock organ`, `church organ`, `reed organ`, `accordion`, `harmonica`, `concertina` |
| 25-32 | `acoustic guitar (nylon)`, `acoustic guitar (steel)`, `electric guitar (jazz)`, `electric guitar (clean)`, `electric guitar (muted)`, `overdriven guitar`, `distorted guitar`, `guitar harmonics` |
| 33-40 | `acoustic bass`, `electric bass (finger)`, `electric bass (pick)`, `fretless bass`, `slap bass 1`, `slap bass 2`, `synth bass 1`, `synth bass 2` |
| 41-48 | `violin`, `viola`, `cello`, `contrabass`, `tremolo strings`, `pizzicato strings`, `orchestral harp`, `timpani` |
| 49-56 | `string ensemble 1`, `string ensemble 2`, `synthstrings 1`, `synthstrings 2`, `choir aahs`, `voice oohs`, `synth voice`, `orchestra hit` |
| 57-64 | `trumpet`, `trombone`, `tuba`, `muted trumpet`, `french horn`, `brass section`, `synthbrass 1`, `synthbrass 2` |
| 65-72 | `soprano sax`, `alto sax`, `tenor sax`, `baritone sax`, `oboe`, `english horn`, `bassoon`, `clarinet` |
| 73-80 | `piccolo`, `flute`, `recorder`, `pan flute`, `blown bottle`, `shakuhachi`, `whistle`, `ocarina` |
| 81-88 | `lead 1 (square)`, `lead 2 (sawtooth)`, `lead 3 (calliope)`, `lead 4 (chiff)`, `lead 5 (charang)`, `lead 6 (voice)`, `lead 7 (fifths)`, `lead 8 (bass+lead)` |
| 89-96 | `pad 1 (new age)`, `pad 2 (warm)`, `pad 3 (polysynth)`, `pad 4 (choir)`, `pad 5 (bowed)`, `pad 6 (metallic)`, `pad 7 (halo)`, `pad 8 (sweep)` |
| 97-104 | `fx 1 (rain)`, `fx 2 (soundtrack)`, `fx 3 (crystal)`, `fx 4 (atmosphere)`, `fx 5 (brightness)`, `fx 6 (goblins)`, `fx 7 (echoes)`, `fx 8 (sci-fi)` |
| 105-112 | `sitar`, `banjo`, `shamisen`, `koto`, `kalimba`, `bagpipe`, `fiddle`, `shanai` |
| 113-120 | `tinkle bell`, `agogo`, `steel drums`, `woodblock`, `taiko drum`, `melodic tom`, `synth drum`, `reverse cymbal` |
| 121-128 | `guitar fret noise`, `breath noise`, `seashore`, `bird tweet`, `telephone ring`, `helicopter`, `applause`, `gunshot` |

Any other value, including a correct name with a capital letter, is rejected with `inst.gm`.

### Keyboard staves

A piano or harp is a `\new PianoStaff` or `\new GrandStaff` with its staves inside, normally two. The names and `midiInstrument` belong to the outer context. The inner staves take no `\with`. The complete example at the top of this document shows the form.

### Notes on the other staff

A hand can play notes on the other staff of its piano. `\change Staff = "name"` moves the stream there, and a second `\change Staff` brings it back. Beams, slurs, tuplets, hairpins and glissandi run across the two staves.

```lilypond
upper.1 = { c''8 g'8 \change Staff = "lower" e8 c8 \change Staff = "upper" c''2 }
lower.1 = { s2 c2 }

upper = { \clef treble \key c \major \time 4/4 \upper.1 | \bar "|." }
lower = { \clef bass \key c \major \time 4/4 \lower.1 | \bar "|." }

\score {
  \new PianoStaff \with { midiInstrument = "acoustic grand" } <<
    \new Staff = "upper" \upper
    \new Staff = "lower" \lower
  >>
  \layout {}
  \midi {}
}
```

- The `PianoStaff` or `GrandStaff` has exactly two staves, and both have a name.
- Every bar starts and ends on the stream's own staff. If the music goes on over there, the next bar begins with its own `\change Staff`.
- A change stands between two notes or rests, also inside a `\tuplet`. It does not stand inside a grace group or a `\repeat tremolo`. All notes of a chord are on one staff.
- Each voice of `<< { } \\ { } >>` starts on the stream's staff, and its change ends with the voice.
- On the other staff the stream writes no `\clef`, `\ottava` or `R`. A tie and a trill line stay on one staff. A `\sustainOff` stands on the same staff as its `\sustainOn`.
- A pedal stream and a stream with lyrics do not change staff.

The clef and the accidentals of the staff that shows the note apply. Dynamics stay with the hand that plays.

### Staff groups

`\new StaffGroup << ... >>` and `\new ChoirStaff << ... >>` join staves with a bracket. Groups can hold other groups and keyboard staves. A group has no `midiInstrument`. A group with a name is accepted with the warning `label.group`. Name the staves instead.

```lilypond
fl.1 = { e''1 }
cl.1 = { c''1 }
vn.1 = { g'1 }
vc.1 = { c1 }

flute = { \clef treble \key c \major \time 4/4 \fl.1 | \bar "|." }
clarinet = { \clef treble \key c \major \time 4/4 \cl.1 | \bar "|." }
violins = { \clef treble \key c \major \time 4/4 \vn.1 | \bar "|." }
cellos = { \clef bass \key c \major \time 4/4 \vc.1 | \bar "|." }

\score {
  <<
    \new StaffGroup <<
      \new Staff \with { instrumentName = "Flute" shortInstrumentName = "Fl." midiInstrument = "flute" } \flute
      \new Staff \with { instrumentName = "Clarinet" shortInstrumentName = "Cl." midiInstrument = "clarinet" } \clarinet
    >>
    \new StaffGroup <<
      \new Staff \with { instrumentName = "Violins" shortInstrumentName = "Vln." midiInstrument = "violin" } \violins
      \new Staff \with { instrumentName = "Cellos" shortInstrumentName = "Vc." midiInstrument = "cello" } \cellos
    >>
  >>
  \layout {}
  \midi {}
}
```

The accepted contexts are `Staff`, `DrumStaff`, `PianoStaff`, `GrandStaff`, `StaffGroup`, `ChoirStaff`, `Voice` and `Lyrics`. Tablature, rhythmic staves, a separate `Dynamics` line and a staff inside a staff are rejected.

### Two streams on one staff

Two to four streams can share a staff, for example soprano and alto. Each stream gets its own `\new Voice` inside the staff. A voice role, `\voiceOne` to `\voiceFour`, as the first item of each assembly head sets the stem direction: odd roles stem up, even roles stem down.

```lilypond
sop.1 = { e''2 d''2 }
alt.1 = { c''4 b'4 a'2 }

sop.2 = { c''1 }
alt.2 = { s1 }

soprano = {
  \voiceOne \clef treble \key c \major \time 4/4
  \sop.1 | \sop.2 | \bar "|."
}
alto = {
  \voiceTwo \clef treble \key c \major \time 4/4
  \alt.1 | \alt.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "choir aahs" } <<
    \new Voice = "soprano" \soprano
    \new Voice = "alto" \alto
  >>
  \layout {}
  \midi {}
}
```

Either every stream of the staff has a role and the roles differ, or none has one. Without roles the voices take their roles from their order in the staff. The streams of one staff write the same clef and key. A silent bar in such a stream is `R` or a spacer of the bar length. With the spacer the stream prints nothing in that bar.

### Percussion

Unpitched percussion uses `\new DrumStaff`. Its bars are written with `\drummode` and hold drum names in place of pitches. The assembly head has a time signature and no key. It needs no clef, and the only clef it accepts is `percussion`. The staff takes no `midiInstrument`.

```lilypond
dr.1 = \drummode { bd4 sn4 bd4 sn4 }
dr.2 = \drummode { <bd hh>8 hh8 <sn hh>8 hho8 bd4 cymc4 }
dr.3 = \drummode { << { hh8 hh8 hh8 hh8 hh8 hh8 hh8 hh8 } \\ { bd4 sn4 bd4 sn4 } >> }
dr.4 = \drummode { R1 }

drumsPart = {
  \time 4/4
  \dr.1 | \dr.2 | \dr.3 | \dr.4 | \bar "|."
}

\score {
  \new DrumStaff \drumsPart
  \layout {}
  \midi {}
}
```

Durations, rests, chords, tuplets, voices, dynamics and articulations work as on a pitched staff. A drum staff shows one stream. Two rhythmic layers are written as voices inside the bars, as in bar 3. `\new DrumVoice` and `\new Voice` in a drum staff are rejected.

Each drum has a short and a long name. Both are accepted.

| Group | Short and long names |
| --- | --- |
| Bass drums | `bd` `bassdrum`, `bda` `acousticbassdrum` |
| Snares | `sn` `snare`, `sna` `acousticsnare`, `sne` `electricsnare`, `ss` `sidestick`, `ssh` `hisidestick`, `ssl` `losidestick`, `hc` `handclap` |
| Hi-hats | `hh` `hihat`, `hhc` `closedhihat`, `hho` `openhihat`, `hhho` `halfopenhihat`, `hhp` `pedalhihat`, `hhs` `splashhihat` |
| Toms | `tomh` `hightom`, `tommh` `himidtom`, `tomml` `lowmidtom`, `toml` `lowtom`, `tomfh` `highfloortom`, `tomfl` `lowfloortom` |
| Cymbals | `cymc` `crashcymbal`, `cymca` `crashcymbala`, `cymcb` `crashcymbalb`, `cymr` `ridecymbal`, `cymra` `ridecymbala`, `cymrb` `ridecymbalb`, `cymch` `chinesecymbal`, `cyms` `splashcymbal`, `rb` `ridebell` |
| Bongos and congas | `boh` `hibongo`, `boho` `openhibongo`, `bohm` `mutehibongo`, `bol` `lobongo`, `bolo` `openlobongo`, `bolm` `mutelobongo`, `cgh` `hiconga`, `cgho` `openhiconga`, `cghm` `mutehiconga`, `cgl` `loconga`, `cglo` `openloconga`, `cglm` `muteloconga` |
| Timbales and agogos | `timh` `hitimbale`, `timl` `lotimbale`, `agh` `hiagogo`, `agl` `loagogo` |
| Shakers and scrapers | `cab` `cabasa`, `mar` `maracas`, `tamb` `tambourine`, `gui` `guiro`, `guis` `shortguiro`, `guil` `longguiro`, `vibs` `vibraslap` |
| Wood and metal | `cl` `claves`, `wbh` `hiwoodblock`, `wbl` `lowoodblock`, `cb` `cowbell`, `tri` `triangle`, `trio` `opentriangle`, `trim` `mutetriangle` |
| Other | `cuim` `mutecuica`, `cuio` `opencuica`, `whs` `shortwhistle`, `whl` `longwhistle` |

Pitched percussion such as timpani, glockenspiel or marimba is an ordinary `\new Staff` with pitches and a `midiInstrument`.

### Transposing instruments

The file holds sounding pitch for every instrument. A B-flat clarinet that should sound middle C is written `c'`. `\transposition` and `\transpose` are rejected.

Written pitch is produced when a part is exported as PDF or SVG. `--part` selects the part and `--written` gives its transposition: `bb`, `a`, `eb`, `f`, `bb8`, `8va` or `8vb`. In a project made from the `orchestra` template, this command writes the first clarinet part for a B-flat clarinet:

```bash
ariolos export . --pdf --part clarinetOne --written bb
```

`ariolos ensemble .` lists the part ids. The [CLI reference](cli.md) describes the export options. Studio can also display a single part at written pitch while the file stays at sounding pitch.

### Instrument annotation

General MIDI has one clarinet and one trombone. A technical comment can name the instrument more exactly. It is written in `\score` on its own line, directly above the `\new` of its part, and has the form `%@instrument` followed by a sound id of lowercase words joined by dots.

```lilypond
bcl.1 = { c2 g,2 }

bassClarinet = { \clef bass \key c \major \time 4/4 \bcl.1 | \bar "|." }

\score {
  %@instrument wind.reed.clarinet.bass
  \new Staff \with { midiInstrument = "clarinet" } \bassClarinet
  \layout {}
  \midi {}
}
```

The ids follow the instrument sound names of MusicXML. The MusicXML export writes the id as the sound of the part, and the MuseScore export uses it to choose the instrument. Here the MuseScore file gets a bass clarinet. Without the line it gets a clarinet. Pitches, names and the MIDI program are not affected.

The checker treats every `%@` line as a comment and does not validate it. `%@instrument` is the only kind the exports read. A misspelled line has no effect and gives no diagnostic.

## Page and layout settings

The file contains no page or layout settings. `\layout {}` and `\midi {}` are required and stay empty, and a `\paper` block is rejected. The engraver chooses line breaks, page breaks, spacing, stem directions and the placement of marks.

The following are rejected everywhere:

- `\override`, `\revert`, `\set`, `\once`, `\tweak`, `\omit` and `\hide`. The two `\set` forms for lyrics are the exception (see [Lyrics](#lyrics)).
- Break commands: `\break`, `\noBreak`, `\pageBreak`, `\noPageBreak`.
- Direction commands such as `\stemUp`, `\slurDown`, `\tieUp`, `\dynamicUp` and `\tupletDown`. The side of a single slur, tie, articulation, fingering or text is set with `^` or `_`.
- Voice layout commands such as `\oneVoice`, `\shiftOn` and `\mergeDifferentlyDottedOn`.
- Size commands such as `\small` and `\huge`.
- Scheme code (`#( ... )`, `$( ... )`). The only `#` values are `##f` in the tagline, `##t` and `##f` in the lyric setting, and the level of `\ottava`.

The music font and the extraction of single parts are options of the export command (see the [CLI reference](cli.md)).

## What is rejected

### How diagnostics are reported

`ariolos check` prints one line per error with the line number, the place, the code and a message that says what to write instead. With the duration of `lower.1` in the [complete example](#a-complete-example) changed to a half note, it prints:

```text
L11 · lower.1 · L1.bar_length · The bar is a half note too short: it lasts 2/4 and its \time is 4/4. Write the missing notes or rests until the durations add up to exactly one bar.
```

The place is a bar (`lower.1`), an assembly, a variable or `\score`. A warning line starts with the word `Warning`, followed by the code, the place and the message. Errors make the file invalid and the command exits with status 1. Warnings do not.

With `--json` the result has the arrays `errors` and `warnings`. Each diagnostic is an object with `line`, `at`, `code`, `what` and `message`. `what` holds the rejected word, for example `\stemUp`, or a key for a rejected form, for example `tuplet:span`. It is `null` for many diagnostics.

A file with a basic defect is refused before the other checks run, with the line where the checker can tell it and only this one error: `unsupported:no_language`, `unsupported:language`, `unsupported:duplicate_bar` (a bar variable defined twice), `unsupported:unterminated` (a brace or string that never closes) and `unsupported:unrepresentable` (a value the format cannot hold, such as the duration `256`).

### File structure

| Code | Cause |
| --- | --- |
| `file.version` | The file does not begin with `\version "2.26.0"` |
| `file.order` | The parts of the file are not in the required order |
| `file.header` | No `\header`, more than one, a missing `tagline = ##f`, a field that is not a plain string, or a `\header` inside `\score` |
| `header.field` | A header field outside the accepted list |
| `file.forbidden` | A helper variable, top-level music or markup, `\noBreak`, `\pageBreak` or `\noPageBreak`, a name with a digit or a non-ASCII letter, or a stream prefix with an underscore |
| `file.blocks` | A `\paper` block, content in `\layout` or `\midi`, or one of the two missing |
| `file.score` | `\score` is missing or not last, its content is not one music expression followed by the two blocks, a `\new Voice` is outside a staff, or a group is empty |
| `include`, `book`, `scores` | `\include`, `\book` or `\bookpart`, and a second `\score` |
| `scheme`, `directive` | Scheme code, and markup commands that load files or links |
| `comment.place` | A comment inside a bar variable, or a block comment |
| `string.newline` | A string that spans lines |
| `name.keyword` | A name that is a reserved word or reads as a note |
| `name.shape` | A bar label that is not a plain number, such as `upper.x` or `upper.01`, or an assembly name with an underscore |

### Bars and assemblies

| Code | Cause |
| --- | --- |
| `L1.bar_length` | A bar is shorter or longer than its time signature or pickup, or one voice of a group is shorter than the others |
| `L1.outside_bars` | Notes in an assembly or in `\score` |
| `bar.labels` | Bar labels do not rise by one from 1, or from 0 with a pickup |
| `bar.grouping` | The bar variables of a measure are not together, or the stream order changes |
| `bar.placement` | An item in the wrong place: `\key`, `\time` or a bar mark inside a bar, a clef or tempo before the first note of a bar, a tempo or rehearsal mark outside the first stream's assembly, a `\key` change, `\time` or `\bar` that is missing in another assembly, a bar mark at the wrong end of the piece |
| `asm.shape` | An assembly head out of order or incomplete, a reference without `\|`, a clef or rehearsal mark after the last bar reference, a pedal stream in a voice with another name, or conflicting voice roles |
| `asm.order` | A bar referenced twice or out of order, or repeats that differ between assemblies |
| `asm.coverage` | An assembly does not reference every measure, or a stream lacks a bar |
| `asm.undefined` | A reference to a bar or variable that does not exist |
| `asm.unreferenced` | A bar, stream or assembly that is never shown |
| `asm.streams`, `score_music` | A stream shown twice, or two streams in one staff without their own voices |
| `pickup` | `\partial` longer than a bar |
| `repeat.kind` | A repeat other than `\repeat volta` in an assembly |
| `repeat.volta` | A pass count outside 2 to 999 |
| `repeat.alternative` | `\alternative` without a repeat, an empty ending, more endings than passes, or a repeat with endings inside an ending |
| `repeat.bounds` | A `\bar` at the end of a repeat body or ending, or two repeats that share a sign |
| `mark.differs` | A bar mark in another assembly that the first stream's assembly does not have at that bar line, two `\segnoMark`, `\codaMark`, `\jump` or `\fine` at one bar line, or `\mark \default` and `\sectionLabel` at the same bar line |
| `mark.markup` | A bar mark with no text or with a markup command that is not accepted |
| `clef.unknown` | A clef name outside the accepted list |
| `clef.differs`, `key.differs`, `ottava.differs` | Two streams of one staff give different values at the same moment |
| `tempo.differs` | Two different tempos at the same moment |
| `ottava.level` | An ottava level other than -2 to 2 |

### Music

| Code | Cause |
| --- | --- |
| `L1.duration` | A note, rest, chord or spacer without a duration |
| `L1.q` | The chord repetition `q` |
| `L1.absolute` | `\relative` around an assembly, or `\transposition` |
| `L1.syntax` | A second spelling of something that has one accepted form: long note names, `\times`, unbraced grace notes, `\staccato`, `\skip`, `\cr`, `\mark "A"`, `\section`, a bar check inside a bar, a bar line string other than `"\|\|"` and `"\|."`, a markup command that is not accepted |
| `L2.verbatim` | `\override`, `\set`, `\tweak`, `\once`, `\omit` or a similar setting |
| `L3.text_only` | A bar that cannot be read note by note. Typical causes are a music function inside the bar (`\relative`, `\transpose`, `\repeat percent`), note names of another language, a drum name in a pitched bar, a mark that follows no note, or an unknown word |
| `music.unsupported` | A construct outside the notation: quarter tones, `\longa`, a multiplier on a note, `\afterGrace`, an articulation outside the accepted list, the una corda and sostenuto pedal commands, string numbers, a fingering above 9, a third segno or coda sign, a key with more than seven accidentals, an unknown mode, an unreadable `\time` or `\tempo` |
| `music.tie` | A tie on a rest, to no equal pitch, to another spelling, or from or into a grace note |
| `music.spanner` | An unmatched slur, a `\stopTrillSpan` without a start, a glissando without two single notes, a `\sustainOff` without a pedal down |
| `music.side` | `^` or `_` on a mark that takes no side: a dynamic, a hairpin, the end of a slur |
| `music.unattached` | A mark on an event that cannot carry it: an articulation on a spacer, a fingering on a full-bar rest, an arpeggio on a rest, a breath mark first in a bar |
| `music.beam` | A manual beam that is not closed in its bar, that holds a rest or a long note, or that conflicts with `\noBeam` |
| `poly.count` | More than four voices in a group, or a group inside a group |
| `repeat.tremolo` | A `\repeat tremolo` with dotted or unequal notes, or with a total that is no note value |
| `layout.lilypond` | `\break`, or a direction, size or voice layout command |

### Parts and lyrics

| Code | Cause |
| --- | --- |
| `staff.context` | A context that is not accepted, such as `ChordNames`, `RhythmicStaff` or `Dynamics`, or a staff inside a staff |
| `staff.kind` | A tablature or early-music staff |
| `staff.change` | A `\change Staff` outside a keyboard part of two named staves, to an unknown staff, or in a place where it is not accepted, or a bar that ends on the other staff |
| `part.with` | A `\with` property other than the three accepted ones, a value that is not a plain string, or `\with` on an inner keyboard staff |
| `inst.gm` | A pitched part without `midiInstrument`, or with a value that is not an exact General MIDI name |
| `set.midpiece` | An instrument name or sound set inside the music |
| `drummode` | A pitch or an unknown name in a drum bar, a drum bar on a pitched staff, or a pitched bar on a drum staff |
| `drums.voice` | `\new Voice` or `\new DrumVoice` in a drum staff |
| `meaning.notation` | A key, an `\ottava` or a clef other than `percussion` on a drum staff |
| `lyrics.form` | A duration on a syllable, another command in a verse, or a `\lyricsto` that names no voice of a staff before it |
| `lyrics.split` | A voice with lyrics that splits into voices in a bar |

### Warnings

| Code | Cause |
| --- | --- |
| `bar.rest` | A silent bar that is not one `R` of the bar length |
| `label.missing` | A part without both names in a score of two or more parts |
| `label.group` | A named staff group |
| `clef.octave` | A contrabass part without `\clef "bass_8"` |
| `lyrics.count` | A verse with more or fewer syllables than its voice has sung notes |

### Common rewrites

| Not accepted | Write |
| --- | --- |
| `\relative c' { c4 d e f }` | `c'4 d'4 e'4 f'4` |
| `c'4 d'` | `c'4 d'4` |
| `<c' e'>4 q4` | `<c' e'>4 <c' e'>4` |
| `\times 2/3 { ... }` | `\tuplet 3/2 { ... }` |
| `\tuplet 3/2 4 { ... }` with six notes | Two `\tuplet 3/2 { ... }` groups |
| `\acciaccatura d''8 c''4` | `\acciaccatura { d''8 } c''4` |
| `c'4\staccato` | `c'4-.` |
| `\skip 4` | `s4` |
| `c'4*2` | `c'2`, or tied notes |
| `fs'2~ gf'2` | `fs'2~ fs'2` |
| `c'4\cr ... \endcr` | `c'4\< ... \!` |
| `c'4^"cresc."` | `c'4\cresc` |
| `c''4\harmonic` | `c''4\flageolet` |
| `c'4\unaCorda` | `c'4_"una corda"` |
| `\mark "A"` | `\mark \default` or `\sectionLabel "A"` |
| `\section` | `\bar "\|\|"` after the bar reference |
| `\bar ":\|."` | `\repeat volta 2 { ... }` |
| `\repeat unfold 2 { ... }` | The bars written out, each with its own bar variable |
| `\key` or `\time` inside a bar | The same command in every assembly before the bar reference |
| `global = { \key c \major \time 4/4 }` | Clef, key and time signature in each assembly head |
| `\addlyrics { ... }` | A `\lyricmode` variable and `\new Lyrics \lyricsto` |
| `\new ChordNames \chordmode { ... }` | `^\markup { \bold "C" }` on the notes |
| `\transposition bf` | Notes at sounding pitch |
| `\stemUp`, `\break`, `\override ...` | Nothing. The engraver decides |
| `\paper { ... }` or settings in `\layout` | Nothing. The blocks stay empty |
| `%{ ... %}` | `%` lines |
| `title = \markup { ... }` | `title = "..."` |
| `midiInstrument = "Violin"` | `midiInstrument = "violin"` |

## Checking a score

Run these commands in a project folder:

```bash
ariolos check score.ly
ariolos check . --json
ariolos inspect . --json
```

`check` validates a file or a project folder and prints the diagnostics described above. `inspect` with `--json` lists the parts, their streams and the bar labels. The [CLI reference](cli.md) describes both commands and the export options, and how to put `ariolos` on the `PATH`.
