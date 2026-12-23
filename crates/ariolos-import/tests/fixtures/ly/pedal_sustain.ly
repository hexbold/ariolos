\version "2.24.0"
\language "english"
\score {
  \new PianoStaff <<
    \new Staff { \time 4/4 e''2 d''2 | c''1 | }
    \new Staff { \clef bass \time 4/4 c4\sustainOn g4 e4 g4\sustainOff | c1 | }
  >>
  \layout { }
  \midi { }
}
