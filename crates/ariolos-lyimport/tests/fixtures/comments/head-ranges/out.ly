\version "2.26.0"
\language "english"

\header {
  title = "T"
  tagline = ##f
}

% COMPOSITION NOTES
% Form plan:
% Bars 1-2: Intro (strings alone)
% Bars 3-4: Theme (flute enters)

mel.1 = { c''1 }

mel.2 = { d''1 }

mel.3 = { e''1 }

mel.4 = { f''1 }

melody = {
  % Bars 1-2: Intro
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 |
  % Bar 3
  \mel.3 | \mel.4 |
}

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
