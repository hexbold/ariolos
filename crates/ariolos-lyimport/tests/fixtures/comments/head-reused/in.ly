\version "2.24.0"
\language "english"
\header { title = "T" tagline = ##f }

% Form plan:
% === BAR 1-2 === Theme
% === BAR 3 === Theme again (bar 1 repeated)

% === BAR 1 === C: I
mel.1 = { c''1 }
% === BAR 2 === G: V
mel.2 = { d''1 }

melody = {
  \clef treble \key c \major \time 4/4
  % === BAR 1-2 === Theme
  \mel.1 | \mel.2 |
  % === BAR 3 === again
  \mel.1 |
}

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
