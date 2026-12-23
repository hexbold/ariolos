\version "2.24.0"
\language "english"
% Fermatas on a rest and on a full-bar rest.
\score {
  \new Staff \with { midiInstrument = "clarinet" } {
    \tempo 4 = 60 c''2 r2\fermata | R1\fermata | c''1 |
  }
  \layout { }
  \midi { }
}
