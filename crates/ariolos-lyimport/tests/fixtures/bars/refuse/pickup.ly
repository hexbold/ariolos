\version "2.26.0"
\language "english"

\header { title = "Late Pickup" tagline = ##f }

melody = { \clef treble \time 4/4 c''1 | \partial 4 d''4 | e''1 | }

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
