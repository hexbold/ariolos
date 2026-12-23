\version "2.26.0"
\language "english"

\header {
  title = "T"
  tagline = ##f
}

% 1. first the upbeat figure
% 2. then the two voices split
% 3. and they meet again
mel.1 = { c''4 << { d''4 } \\ { b'4 } >> e''4 f''4 }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | }

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
