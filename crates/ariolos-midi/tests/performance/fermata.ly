\version "2.24.0"
\language "english"
% A fermata in the middle and at the end.
\score {
  \new Staff \with { midiInstrument = "trumpet" } {
    \tempo 4 = 60 c''4 d'' e''2\fermata | f''4 e'' d''2 | c''1\fermata |
  }
  \layout { }
  \midi { }
}
