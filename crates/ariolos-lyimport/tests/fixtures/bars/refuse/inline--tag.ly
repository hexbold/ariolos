\version "2.26.0"
\language "english"

\header { title = "Tagged Music" tagline = ##f }

melody = { \clef treble \time 4/4 c''1 | \tag part { d''1 } | }

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
