\version "2.24.0"
\language "english"

\header {
  title = "References in Octave Entry"
  tagline = ##f
}

% no pitches: read the same anywhere
global = { \key g \major \time 3/4 }

dolce = \markup { \italic "dolce" }

cue = { <>4^"cue" }

% octave entries of their own: their pitches stay, and so does the outer reference pitch
high = { c'''4 b''4 }

low = { g4 a4 }

mel = {
  \global g'4 a'4 b'4 | \cue \high a'4 | \low b'4 |
  { c4 d4 e4 }
  |
  { f'4 }
  g'4 a'4 | b'2._\dolce | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "flute" } \mel
  \layout {}
  \midi {}
}
