\version "2.26.0"
\language "english"

\header {
  title = "T"
  tagline = ##f
}

% C: I
mel.1 = { c''1 }

% Bar 2: (bar 2 was cut: it repeated bar 1)
% G: V
mel.2 = { d''1 }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | }

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
