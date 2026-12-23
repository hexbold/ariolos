\version "2.24.0"
\include "english.ly" % note names

\header {
  title = "English Names"
  tagline = ##f
}

mel.1 = { fs'4 bf'4 cs''4 ef''4 }
mel.2 = { b'1 }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \bar "|." }

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
