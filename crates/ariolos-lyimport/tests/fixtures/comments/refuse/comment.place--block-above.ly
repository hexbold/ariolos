\version "2.24.0"
\language "english"
\header { title = "T" tagline = ##f }

%{ @allow piano.span %}
upper.1 = { <c' e'' g''>1 }
lower.1 = { c1 }
upper.2 = { d''1 }
lower.2 = { g,1 }

upperPart = { \clef treble \key c \major \time 4/4 \upper.1 | \upper.2 | }
lowerPart = { \clef bass \key c \major \time 4/4 \lower.1 | \lower.2 | }

\score {
  \new PianoStaff \with { midiInstrument = "acoustic grand" } <<
    \new Staff \upperPart
    \new Staff \lowerPart
  >>
  \layout {}
  \midi {}
}
