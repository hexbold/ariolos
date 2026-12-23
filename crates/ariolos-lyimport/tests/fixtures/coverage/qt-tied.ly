% expect: music.unsupported
% what: ctqs
\version "2.26.0"
\language "english"

\header { title = "qt-tied" tagline = ##f }

% A quarter-tone note tied over the bar line.

mel.1 = { c''2 ctqs''2~ }
mel.2 = { ctqs''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
