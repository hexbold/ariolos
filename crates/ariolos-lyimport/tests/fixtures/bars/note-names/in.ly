\version "2.26.0"
\language "english"
\header { title = "SATB" tagline = ##f }
\score {
  \new ChoirStaff <<
    \new Staff \with { instrumentName = "S" } { \time 2/4 d''4 e'' | fs''2 | }
    \new Staff \with { instrumentName = "A" } { b'4 cs'' | d''2 | }
    \new Staff \with { instrumentName = "T" } { \clef "treble_8" g4 g | a2 | }
    \new Staff \with { instrumentName = "B" } { \clef bass g,4 a, | d2 | }
  >>
  \layout { }
  \midi { }
}
