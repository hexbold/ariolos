\version "2.26.0"
\language "english"

\header { title = "Bar References and Notes" tagline = ##f }

mel.1 = { c''1 }

melody = { \clef treble \time 4/4 \mel.1 | d''1 | }

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
