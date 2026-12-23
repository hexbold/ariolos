\version "2.24.0"
\language "english"

\header {
  title = "Bars in Octave Entry"
  tagline = ##f
}

global = { \key g \major \time 4/4 }

% LilyPond reads these bars where the assembly uses them: g a b c' d' after c'
mel.1 = { g4 a4 b4 c4 }

mel.2 = { d1 }

mel = { \global { g4 a4 b4 c'4 } | { d'1 } | \bar "|." }

\score {
  \new Staff \with { midiInstrument = "flute" } \mel
  \layout {}
  \midi {}
}
