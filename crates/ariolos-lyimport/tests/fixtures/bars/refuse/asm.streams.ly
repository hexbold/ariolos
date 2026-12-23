\version "2.26.0"
\language "english"

\header { title = "Shown Twice" tagline = ##f }

melody = { \clef treble \time 4/4 c''1 | }

\score {
  <<
    \new Staff \with { midiInstrument = "flute" } \melody
    \new Staff \with { midiInstrument = "oboe" } \melody
  >>
  \layout {}
  \midi {}
}
