% expect: repeat.kind
% what: segno
\version "2.26.0"
\language "english"

\header { title = "repeat-segno-asm" tagline = ##f }

% A segno repeat in an assembly.

mel.1 = { c''1 }
mel.2 = { d''1 }
mel.3 = { e''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \repeat segno 2 { \mel.1 | } \mel.2 | \mel.3 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
