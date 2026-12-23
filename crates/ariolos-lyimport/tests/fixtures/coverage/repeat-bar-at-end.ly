% expect: repeat.bounds
% what: \bar
\version "2.26.0"
\language "english"

\header { title = "repeat-bar-at-end" tagline = ##f }

% A bar line at the end of a repeat body.

mel.1 = { c''1 }
mel.2 = { d''1 }
mel.3 = { e''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \repeat volta 2 { \mel.1 | \mel.2 | \bar "||" } \mel.3 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
