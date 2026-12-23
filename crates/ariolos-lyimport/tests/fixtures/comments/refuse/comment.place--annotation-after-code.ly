\version "2.24.0"
\language "english"
\header { title = "T" tagline = ##f }
upper = {
  \clef treble \key c \major \time 4/4
  <c' e'' g''>1 | %@allow piano.span
  d''1 |
}
lower = { \clef bass \key c \major \time 4/4 c1 | g,1 | }
\score {
  \new PianoStaff \with { midiInstrument = "acoustic grand" } <<
    \new Staff \upper
    \new Staff \lower
  >>
  \layout { }
  \midi { }
}
