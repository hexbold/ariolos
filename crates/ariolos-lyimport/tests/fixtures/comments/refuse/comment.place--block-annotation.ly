\version "2.26.0"
\language "english"
\header { title = "T" tagline = ##f }

upper.1 = { <c' e'' g''>2 %{ @allow piano.span %} d''2 }
lower.1 = { c1 }

upperPart = { \clef treble \key c \major \time 4/4 \upper.1 | }
lowerPart = { \clef bass \key c \major \time 4/4 \lower.1 | }

\score {
  \new PianoStaff \with { midiInstrument = "acoustic grand" } <<
    \new Staff \upperPart
    \new Staff \lowerPart
  >>
  \layout {}
  \midi {}
}
