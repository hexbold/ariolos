\version "2.24.0"
\language "english"
\score {
  \new Staff \with { midiInstrument = "flute" } {
    \time 4/4
    c'1 | \reduceChords { <c' e' g'>2 <d' f' a'>2 } | <c' e'>1 |
  }
  \layout { }
  \midi { }
}
