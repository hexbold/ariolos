\version "2.26.0"
\language "english"

\header { title = "Cadenza" tagline = ##f }

melody = { \clef treble \time 4/4 c''1 | \cadenzaOn c''8 d''8 e''8 \cadenzaOff | d''1 | }

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
