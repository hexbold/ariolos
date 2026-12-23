% expect: repeat.kind
% what: unfold
\version "2.26.0"
\language "english"

\header { title = "repeat-unfold-asm" tagline = ##f }

% An unfolded repeat in an assembly.

mel.1 = { c''1 }
mel.2 = { d''1 }
mel.3 = { e''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \repeat unfold 2 { \mel.1 | } \mel.2 | \mel.3 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
