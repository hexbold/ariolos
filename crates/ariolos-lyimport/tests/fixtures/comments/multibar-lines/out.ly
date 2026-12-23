\version "2.26.0"
\language "english"

\header {
  title = "T"
  tagline = ##f
}

% Bars 1-2: Theme over two bars
% first half of the theme
mel.1 = { c''1 }

% second half of the theme
mel.2 = { d''1 }

% answer
mel.3 = { e''1 }

mel.4 = { c''1 }

mel.5 = { d''1 }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | }

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
