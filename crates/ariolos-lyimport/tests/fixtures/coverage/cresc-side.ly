% expect: music.side
% what: \cresc
\version "2.26.0"
\language "english"

\header { title = "cresc-side" tagline = ##f }

% A spelled crescendo with a forced side.

mel.1 = { c''2_\cresc d''2\f }
mel.2 = { c''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
