\version "2.26.0"
\language "english"

\header { title = "Bar Check Off the Grid" tagline = ##f }

melody = { \clef treble \time 4/4 c''2 | d''2 e''1 | }

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
