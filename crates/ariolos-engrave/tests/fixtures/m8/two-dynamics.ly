\version "2.26.0"
\language "english"
\header { title = "Two dynamics" tagline = ##f }
% Two dynamics on one note: both drawn, in source order, in one row.
mel.1 = { c''2\f\p c''2 }
mel.2 = { c''2\sf\p c''2\p\f }
mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}
\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
