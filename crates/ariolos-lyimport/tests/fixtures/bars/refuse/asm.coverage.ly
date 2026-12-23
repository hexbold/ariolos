\version "2.26.0"
\language "english"

\header { title = "Different Lengths" tagline = ##f }

upper = { \clef treble \time 4/4 c''1 | d''1 | }
lower = { \clef bass \time 4/4 c1 | }

\score {
  \new PianoStaff \with { midiInstrument = "acoustic grand" } <<
    \new Staff \upper
    \new Staff \lower
  >>
  \layout {}
  \midi {}
}
