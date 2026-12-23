\version "2.24.0"
\language "english"
% fp on a held note; a crescendo cut off by subito p.
\score {
  \new Staff \with { midiInstrument = "cello" } {
    \clef bass \tempo 4 = 60 c1\fp | c4\p\< d e f | g4\p^\markup { \italic "subito" } a b c' |
  }
  \layout { }
  \midi { }
}
