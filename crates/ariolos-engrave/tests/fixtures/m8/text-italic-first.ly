\version "2.26.0"
\language "english"
\header { title = "Italic first" tagline = ##f }
% A style takes the next item only: the first word italic, the rest upright, as LilyPond sets them.
mel.1 = { c''1^\markup { \italic "a" "b" } }
mel.2 = { d''1_\markup { \italic poco a poco } }
mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}
\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
