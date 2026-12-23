\version "2.26.0"
% German note names: b is B flat, h is B.
\include "deutsch.ly"

\header {
  title = "German Names"
  tagline = ##f
}

mel.1 = { fis'4 b'4 h'4 es''4 }
mel.2 = { c''1 }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \bar "|." }

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
