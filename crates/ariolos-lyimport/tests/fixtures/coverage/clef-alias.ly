% expect: clef.unknown
% what: violin
\version "2.26.0"
\language "english"

\header { title = "clef-alias" tagline = ##f }

% LilyPond's other name of the treble clef.

mel.1 = { c''1 }
mel.2 = { d''1 }

mel = {
  \clef violin \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
