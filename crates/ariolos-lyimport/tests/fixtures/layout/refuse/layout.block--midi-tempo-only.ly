\version "2.24.0"
\language "english"
\score {
  \new Staff \with { midiInstrument = "flute" } {
    \time 4/4
    c''4\p d'' e'' f'' | g''1\ff | c''2\sustainOn d''\sustainOff |
  }
  \layout { }
  \midi { \tempo 4 = 90 }
}
