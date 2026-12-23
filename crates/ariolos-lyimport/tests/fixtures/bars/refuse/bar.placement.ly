\version "2.26.0"
\language "english"

\header { title = "Key Inside a Bar" tagline = ##f }

melody = { \clef treble \time 4/4 c''2 \key g \major d''2 | }

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
