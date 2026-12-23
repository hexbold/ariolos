% expect: bar.placement
% what: breath:place
\version "2.26.0"
\language "english"

\header { title = "breathe-assembly" tagline = ##f }

% A breath mark in the assembly, between two bar references.

mel.1 = { c''1 }
mel.2 = { d''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \breathe \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "flute" } \mel
  \layout {}
  \midi {}
}
