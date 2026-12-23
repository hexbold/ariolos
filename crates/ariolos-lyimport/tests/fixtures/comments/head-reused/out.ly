\version "2.26.0"
\language "english"

\header {
  title = "T"
  tagline = ##f
}

% Form plan:
% Bars 1-2: Theme
% Bar 3: Theme again (bar 1 repeated)

% C: I
mel.1 = { c''1 }

% G: V
mel.2 = { d''1 }

mel.3 = { c''1 }

melody = {
  % Bars 1-2: Theme
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 |
  % Bar 3: again
  \mel.3 |
}

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
