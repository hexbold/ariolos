\version "2.26.0"
\language "english"

\header { title = "Note Across the Bar Line" tagline = ##f }

melody = { \clef treble \time 4/4 c''2 d''1 e''2 | }

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
