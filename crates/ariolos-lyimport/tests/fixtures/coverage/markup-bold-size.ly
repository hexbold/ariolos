% expect: L1.syntax
% what: \large
\version "2.26.0"
\language "english"

\header { title = "markup-bold-size" tagline = ##f }

% A size word behind \bold.

mel.1 = { c''1^\markup { \bold \large "poco" } }
mel.2 = { c''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
