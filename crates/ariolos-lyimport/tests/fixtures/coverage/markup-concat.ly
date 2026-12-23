% expect: L1.syntax
% what: \concat
\version "2.26.0"
\language "english"

\header { title = "markup-concat" tagline = ##f }

% Joined strings in markup.

mel.1 = { c''1^\markup { \concat { "a" "b" } } }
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
