% expect: staff.context
% what: ChordNames
\version "2.26.0"
\language "english"

\header { title = "context-chordnames" tagline = ##f }

% Chord symbols as a context.

mel.1 = { c''1 }
mel.2 = { d''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  <<
    \new ChordNames { \chordmode { c1 g1 } }
    \new Staff \with { midiInstrument = "violin" } \mel
  >>
  \layout {}
  \midi {}
}
