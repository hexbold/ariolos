% expect: bar.placement
% what: \clef
\version "2.26.0"
\language "english"

\header { title = "clef-after-last-note" tagline = ##f }

% A clef after the last note of the piece.

mel.1 = { c''1 }
mel.2 = { c''1 \clef bass }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
