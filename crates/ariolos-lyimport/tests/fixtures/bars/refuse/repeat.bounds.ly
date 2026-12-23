\version "2.26.0"
\language "english"

\header { title = "Repeat Inside a Bar" tagline = ##f }

melody = { \clef treble \time 4/4 c''2 \repeat volta 2 { d''2 e''2 } f''2 | }

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
