\version "2.26.0"
\language "english"

\header { title = "Dynamics in Parallel" tagline = ##f }

dynamicsPart = { s1\p s1\f }
melody = { \clef treble \time 4/4 c''1 | d''1 | }

\score {
  \new Staff \with { midiInstrument = "flute" } << \dynamicsPart \melody >>
  \layout {}
  \midi {}
}
