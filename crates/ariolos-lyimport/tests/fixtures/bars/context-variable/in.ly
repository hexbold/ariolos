\version "2.26.0"
\language "english"
\header { title = "Context Variable" tagline = ##f }
upper.1 = { c''1 }
lower.1 = { c1 }
upper = { \clef treble \key c \major \time 4/4 \upper.1 | }
lower = { \clef bass \key c \major \time 4/4 \lower.1 | }
% the piano, staves and all
pianoPart = \new PianoStaff \with { midiInstrument = "acoustic grand" } << \new Staff \upper \new Staff \lower >>
\score {
  \pianoPart
  \layout {}
  \midi {}
}
