\version "2.26.0"
\language "english"

\header { title = "Percent Repeat" tagline = ##f }

melody = { \clef treble \time 4/4 \repeat percent 2 { c''1 } }

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
