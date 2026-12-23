\version "2.26.0"
\language "english"
\header { title = "T" tagline = ##f }

mel.1 = { c''2 %{ first line
@todo second line %} d''2 }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | }

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
