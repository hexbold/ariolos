\version "2.26.0"
\language "english"

\header {
  title = "T"
  tagline = ##f
}

% C: I
% [alt] alternative take, not used
% [alt] (kept for later)
% [alt] inner note of the alt take
mel.1 = { c''1 }

%@allow piano.span
mel.2 = { d''1 }

% [mel] sketch only
% an unused helper with notes
% inner sketch comment
melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | }

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
