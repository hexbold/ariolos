\version "2.24.0"
\language "english"
% A timpani roll under a crescendo, and a trill under a diminuendo.
\score {
  \new Staff \with { midiInstrument = "timpani" } {
    \clef bass \tempo 4 = 60 a,1:32\p\< | a,4\f r2. | c'1\trill\> | c'4\p r2. |
  }
  \layout { }
  \midi { }
}
