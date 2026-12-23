\version "2.24.0"
\language "english"
\score {
  <<
    \new Staff \with { midiInstrument = "flute" } { \time 4/4 c''4 d'' e'' f'' | g''1 | }
    \new Lyrics \lyricmode { a4 b c d e1 }
  >>
  \layout { }
  \midi { }
}
