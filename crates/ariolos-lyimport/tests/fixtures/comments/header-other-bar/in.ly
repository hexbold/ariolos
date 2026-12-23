\version "2.26.0"
\language "english"
\header { title = "T" tagline = ##f }

% === BAR 1 === C: I
mel.1 = { c''1 }
% === BAR 2 === (bar 2 was cut: it repeated bar 1)
% === BAR 3 === G: V
mel.3 = { d''1 }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.3 | }

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
