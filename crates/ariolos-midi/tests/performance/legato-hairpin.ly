\version "2.24.0"
\language "english"
% A crescendo over a slurred line, then a steady slurred bar.
\score {
  \new Staff \with { midiInstrument = "violin" } {
    \tempo 4 = 60 c''8\p\<( d'' e'' f'' g'' a'' b'' c''') | d'''2\f( c'''8 b'' a'' g'') |
  }
  \layout { }
  \midi { }
}
