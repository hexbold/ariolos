% expect: clef.unknown
% what: treble^15
\version "2.26.0"
\language "english"

\header { title = "clef-unknown" tagline = ##f }

% A clef the Ariolos engraver does not draw.

mel.1 = { c''1 }
mel.2 = { d''1 }

mel = {
  \clef "treble^15" \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
