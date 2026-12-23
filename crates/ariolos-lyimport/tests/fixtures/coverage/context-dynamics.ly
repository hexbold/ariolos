% expect: staff.context
% what: Dynamics
\version "2.26.0"
\language "english"

\header { title = "context-dynamics" tagline = ##f }

% Dynamics as a context.

mel.1 = { c''1 }
mel.2 = { d''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  <<
    \new Staff \with { midiInstrument = "violin" } \mel
    \new Dynamics { s1\p s1\f }
  >>
  \layout {}
  \midi {}
}
