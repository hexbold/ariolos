\version "2.26.0"
\language "english"

\header { title = "jump wide one bar" tagline = ##f }

% Two end texts wider than the only bar of the piece: the bar gives them room, each ends at
% the final bar line.

mel.1 = { c''8 d''8 e''8 f''8 g''8 f''8 e''8 d''8 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \jump "D.S. al Coda e poi la Coda" \textEndMark "to the Coda, then the Trio" \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
