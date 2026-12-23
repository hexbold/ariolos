\version "2.24.0"
\language "english"
% A hairpin over several notes, then a diminuendo back without a target.
\score {
  \new Staff \with { midiInstrument = "oboe" } {
    \tempo 4 = 90 c''4\p\< d'' e'' f'' | g''2\f a''4\> g'' | f''1\! |
  }
  \layout { }
  \midi { }
}
