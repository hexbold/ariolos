\version "2.26.0"
\language "english"

\header { title = "Short Last Bar" tagline = ##f }

melody = { \clef treble \time 4/4 c''1 | d''2 }

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
