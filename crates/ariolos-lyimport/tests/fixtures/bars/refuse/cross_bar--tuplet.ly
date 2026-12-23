\version "2.26.0"
\language "english"

\header { title = "Triplet Across the Bar Line" tagline = ##f }

melody = { \clef treble \time 2/4 c''4 \tuplet 3/2 { d''4 e''4 f''4 } g''4 | }

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
