\version "2.24.0"
\language "english"
\header { title = "T" tagline = ##f }

mel.1 = { c''1 } %{ @allow piano.span %}
mel.2 = { d''1 }
mel.3 = { e''1 }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \mel.3 | }

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
