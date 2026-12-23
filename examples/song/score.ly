\version "2.26.0"
\language "english"

\header {
  title = "Morning Song"
  composer = "Ariolos example"
  tagline = ##f
}

melody.1 = { fs'4^\markup { \bold "D" } fs'4 a'4 a'4 }
upper.1 = { a8\p d'8 fs'8 d'8 a8 d'8 fs'8 d'8 }
lower.1 = { d2 fs2 }

melody.2 = { b'4^\markup { \bold "Bm" } a'4 fs'2 }
upper.2 = { b8 fs'8 d'8 fs'8 b8 fs'8 d'8 fs'8 }
lower.2 = { b,2 a,2 }

melody.3 = { g'4.^\markup { \bold "G" } g'8 b'4 b'4 }
upper.3 = { b8 d'8 g'8 d'8 b8 d'8 g'8 d'8 }
lower.3 = { g,1 }

melody.4 = { a'4^\markup { \bold "A7" } g'4 fs'4( e'4) }
upper.4 = { a8 cs'8 g'8 cs'8 a8 cs'8 g'8 cs'8 }
lower.4 = { a,2 e2 }

melody.5 = { fs'4^\markup { \bold "D" } a'4 d''4 d''4 }
upper.5 = { a8\< d'8 fs'8 d'8 d'8 fs'8 a'8 fs'8 }
lower.5 = { d1 }

melody.6 = { cs''4^\markup { \bold "F#m" } b'4 a'2 }
upper.6 = { cs'8 fs'8 a'8 fs'8 cs'8 fs'8 a'8 fs'8 }
lower.6 = { fs,1 }

melody.7 = { b'4^\markup { \bold "G" } b'4 a'4 g'4 }
upper.7 = { b8\mf d'8 g'8 d'8 b8 d'8 g'8 d'8 }
lower.7 = { g,2 d2 }

melody.8 = { e'4^\markup { \bold "A7" } g'4 a'2 }
upper.8 = { g8 cs'8 e'8 cs'8 g8 cs'8 e'8 cs'8 }
lower.8 = { a,1 }

melody.9 = { d''4.^\markup { \bold "Bm" } cs''8 b'4 d''4 }
upper.9 = { d'8 fs8 b8 fs8 d'8 fs8 b8 fs8 }
lower.9 = { b,2 a,2 }

melody.10 = { a'4^\markup { \bold "D/F#" } fs'4 a'2 }
upper.10 = { a8 d'8 a'8 d'8 a8 d'8 a'8 d'8 }
lower.10 = { fs,1 }

melody.11 = { g'4^\markup { \bold "Em7" } b'4 a'8^\markup { \bold "A7" } g'8 fs'8 e'8 }
upper.11 = { b8\> d'8 g'8 d'8 g8 cs'8 e'8 cs'8 }
lower.11 = { e,2 a,2 }

melody.12 = { d'1^\markup { \bold "D" }\fermata }
upper.12 = { fs8\p a8 d'8 a8 <fs a d'>2\fermata }
lower.12 = { d1\fermata }

verseOne = \lyricmode { Morn -- ing comes on qui -- et feet, light a -- long the win -- dow sill, __ bread is warm, the tea is sweet, and the street is sleep -- ing still. O -- pen up the door with me: all the day is ours to fill. }

melody = {
  \clef treble \key d \major \time 4/4 \tempo "Moderato" 4 = 88
  \melody.1 | \melody.2 | \melody.3 | \melody.4 | \melody.5 | \melody.6 |
  \melody.7 | \melody.8 | \melody.9 | \melody.10 | \melody.11 | \melody.12 | \bar "|."
}

upper = {
  \clef treble \key d \major \time 4/4
  \upper.1 | \upper.2 | \upper.3 | \upper.4 | \upper.5 | \upper.6 |
  \upper.7 | \upper.8 | \upper.9 | \upper.10 | \upper.11 | \upper.12 | \bar "|."
}

lower = {
  \clef bass \key d \major \time 4/4
  \lower.1 | \lower.2 | \lower.3 | \lower.4 | \lower.5 | \lower.6 |
  \lower.7 | \lower.8 | \lower.9 | \lower.10 | \lower.11 | \lower.12 | \bar "|."
}

\score {
  <<
    \new Staff \with { instrumentName = "Voice" shortInstrumentName = "V." midiInstrument = "choir aahs" } \new Voice = "singer" \melody
    \new Lyrics \lyricsto "singer" \verseOne
    \new PianoStaff \with { instrumentName = "Piano" shortInstrumentName = "Pno." midiInstrument = "acoustic grand" } <<
      \new Staff \upper
      \new Staff \lower
    >>
  >>
  \layout {}
  \midi {}
}
