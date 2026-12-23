\version "2.24.0"
\language "english"

\header {
  title = "Copies in Octave Entry"
  tagline = ##f
}

% read where it is used: c' e' after the d below, c e at the end
motif = {
  c4
  % a note
  e4
}

% holds the motif: g c' e' in the first bar
phrase = { g4 \motif }

% an octave entry of its own: kept, and the outer pitch stays
high = { c''4 e''4 }

mel = {
  \time 3/4
  { g4 { c'4 e'4 } }
  | d'4
  { c'4 e'4 }
  | \high d'4 |
  { { c'4 e'4 } d'4 }
  |
  { \motif }
  d'4 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "flute" } \mel
  \layout {}
  \midi {}
}
