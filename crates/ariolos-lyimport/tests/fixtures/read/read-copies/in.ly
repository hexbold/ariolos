\version "2.24.0"
\language "english"

\header { title = "Copies in Octave Entry" tagline = ##f }

% read where it is used: c' e' after the d below, c e at the end
motif = { c4 % a note
  e4 }
% holds the motif: g c' e' in the first bar
phrase = { g4 \motif }
% an octave entry of its own: kept, and the outer pitch stays
high = \relative c'' { c4 e4 }

mel = \relative c' {
  \time 3/4
  \phrase | d4 \motif | \high d4 |
  \fixed c' { \motif d4 } |
  \absolute { \motif } d4 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "flute" } \mel
  \layout {}
  \midi {}
}
