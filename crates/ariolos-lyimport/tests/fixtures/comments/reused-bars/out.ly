\version "2.26.0"
\language "english"

\header {
  title = "T"
  tagline = ##f
}

% above bar 1
% the c is the root
mel.1 = { c''2 e''2 }

mel.2 = { d''1 }

mel.3 = { c''2 e''2 }

mel.4 = { d''1 }

mel.5 = { c''2 e''2 }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | }

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
