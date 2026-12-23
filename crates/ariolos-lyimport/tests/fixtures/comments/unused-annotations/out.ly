\version "2.26.0"
\language "english"

\header {
  title = "T"
  tagline = ##f
}

% [alt] @todo this take sounds better, use it instead
% [alt] @todo: or this one
% [alt] @ alto line, not used
mel.1 = { c''1 }

% [alt] @allow is not needed here
% [alt] @ second take
mel.2 = { d''1 }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | }

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
