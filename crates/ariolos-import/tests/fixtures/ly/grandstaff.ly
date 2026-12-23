\version "2.24.0"
\language "english"
\score {
  \new PianoStaff <<
    \new Staff { \clef treble \key f \major \time 3/4 a'4 c''4 f''4 | e''2. | }
    \new Staff { \clef bass \key f \major \time 3/4 f2. | c2 c4 | }
  >>
  \layout { }
  \midi { }
}
