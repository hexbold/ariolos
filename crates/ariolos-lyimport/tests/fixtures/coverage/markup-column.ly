% expect: L1.syntax
% what: \column
\version "2.26.0"
\language "english"

\header { title = "markup-column" tagline = ##f }

% Two lines in one markup.

mel.1 = { c''1^\markup { \column { "a" "b" } } }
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
