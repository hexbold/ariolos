\version "2.24.0"
\language "english"

\header { title = "References in Octave Entry" tagline = ##f }

% no pitches: read the same anywhere
global = { \key g \major \time 3/4 }
dolce = \markup { \italic "dolce" }
cue = { <>^"cue" }
% octave entries of their own: their pitches stay, and so does the outer reference pitch
high = \relative c''' { c4 b4 }
low = \fixed c { g4 a4 }

mel = \relative c' {
  \global
  g'4 a4 b4 | \cue \high a4 | \low b4 |
  \relative c { c4 d4 e4 } | \absolute { f'4 } g4 a4 | b2._\dolce | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "flute" } \mel
  \layout {}
  \midi {}
}
