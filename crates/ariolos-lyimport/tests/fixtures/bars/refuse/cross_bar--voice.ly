\version "2.26.0"
\language "english"

\header { title = "Voice Ends Early" tagline = ##f }

melody = { \clef treble \time 4/4 << { c''1 d''1 } \\ { e'1 } >> | }

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
