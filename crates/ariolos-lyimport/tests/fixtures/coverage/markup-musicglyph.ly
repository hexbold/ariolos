% expect: L1.syntax
% what: \musicglyph
\version "2.26.0"
\language "english"

\header { title = "markup-musicglyph" tagline = ##f }

% A glyph by name in markup.

mel.1 = { c''1^\markup { \musicglyph "scripts.segno" } }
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
