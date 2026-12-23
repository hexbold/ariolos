\version "2.26.0"
\language "english"

\header {
  title = "Breathe"
  tagline = ##f
}

music.1 = { c''1 \breathe }

music.2 = { d''2 e''2 \caesura }

music.3 = { f''1 }

music.4 = { g''1 }

music.5 = { \grace { a''8 } b''1 }

music = { \clef treble \key c \major \time 4/4 \music.1 | \music.2 | \music.3 | \music.4 | \music.5 | }

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \music
  \layout {}
  \midi {}
}
