\version "2.26.0"
\language "english"
\header { title = "T" tagline = ##f }

mel.1 = {
  c''4 % 1. first the upbeat figure
  << { d''4 % 2. then the two voices split
     } \\ { b'4 } >>
  e''4 % 3. and they meet again
  f''4
}

melody = { \clef treble \key c \major \time 4/4 \mel.1 | }

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
