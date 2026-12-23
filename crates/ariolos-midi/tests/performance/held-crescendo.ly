\version "2.24.0"
\language "english"
% A crescendo on one held note: p to f over two bars.
\score {
  \new Staff \with { midiInstrument = "violin" } { \tempo 4 = 60 c''1\p\<~ | c''1 | r1\f }
  \layout { }
  \midi { }
}
