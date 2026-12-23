\version "2.26.0"
\language "english"

\header {
  title = "Paper comments"
  tagline = ##f
}

% The page settings go; their comments stay where the block was.
% page comment
% trailing
% last

mel.1 = { c'4 d'4 e'4 f'4 }

mel = { \clef treble \key c \major \time 4/4 \mel.1 | }

\score {
  \new Staff \with { midiInstrument = "flute" } \mel
  \layout {
    % in the score's layout
  }
  \midi {}
}

% a top-level layout block of page settings
