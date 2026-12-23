\version "2.26.0"
\language "english"

\header { title = "Command After an Ending" tagline = ##f }

melody = { \clef treble \time 4/4 \repeat volta 2 { c''1 \clef bass } \alternative { { d1 } { e1 } } f1 | }

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
