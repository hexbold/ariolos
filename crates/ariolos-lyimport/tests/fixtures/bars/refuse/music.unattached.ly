\version "2.26.0"
\language "english"

\header { title = "Trailing Fermata" tagline = ##f }

melody = {
  \clef treble \key c \major \time 4/4
  c''4 b'4 a'4 g'4 |
  a'2 a'2 |
  c''1 |
  \fermata
  \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "oboe" } \melody
  \layout {}
  \midi {}
}
