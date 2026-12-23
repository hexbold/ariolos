\version "2.26.0"
\language "english"
\header { title = "T" tagline = ##f }

% === BAR 1-2 === Theme over two bars
mel.1 = { c''1 | % first half of the theme
  d''1 % second half of the theme
}
% === BAR 3 === answer
mel.3 = { e''1 }

melody = { \clef treble \key c \major \time 4/4 \mel.1 \mel.3 | \mel.1 }

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
