\version "2.26.0"
\language "english"
\header { title = "T" tagline = ##f }
\score {
  <<
    \new Staff { c''1 | d''1 | }
    \new Staff { \clef bass \grace b,8 c1 | c1 | }
  >>
  \layout { } \midi { }
}
