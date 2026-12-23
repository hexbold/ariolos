\version "2.24.0"
\language "english"
\header { title = "T" tagline = ##f }

mel.1 = { c''1 }
mel.2 = { d''1 }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | %{ @allow piano.span %} \mel.2 | }

\score {
  \new Staff \with { midiInstrument = "flute" } \melody %{ @todo check %}
  \layout {}
  \midi {}
}
