\version "2.26.0"
\language "english"

\header {
  title = "Quiet Dynamics"
  tagline = ##f
}

mel.1 = { c'4\p d'4 e'4 f'4 }

mel.2 = { g'1\f }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \bar "|." }

\score {
  \new Staff \with { instrumentName = "Cello" midiInstrument = "cello" } \melody
  \layout {}
  \midi { \context { \Voice \remove "Dynamic_performer" } }
}
