\version "2.24.0"
\language "english"
\score {
  <<
    \new Staff \with { instrumentName = "Violin" midiInstrument = "violin" } { \time 4/4 \grace c'8 d'4 e'4 f'4 g'4 | }
    \new Staff \with { instrumentName = "Cello" midiInstrument = "cello" } { \clef bass \time 4/4 c1 | }
  >>
  \layout { }
  \midi { }
}
