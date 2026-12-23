\version "2.24.0"
\language "english"
\header { title = "T" tagline = ##f }

melody = \relative c'' {
  \clef treble \key c \major \time 4/4
  c4 d e f | % rising line
  g1 | % held
  a4 g f e | % falling
  d1 |
}

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
