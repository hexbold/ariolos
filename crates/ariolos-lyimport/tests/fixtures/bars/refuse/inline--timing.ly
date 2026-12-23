\version "2.26.0"
\language "english"

\header { title = "Timing by Hand" tagline = ##f }

melody = { \clef treble \time 4/4 c''1 | \unset Timing.measureLength d''1 | }

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
