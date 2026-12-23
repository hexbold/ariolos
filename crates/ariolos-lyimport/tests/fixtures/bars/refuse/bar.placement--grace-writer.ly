\version "2.26.0"
\language "english"
\header { title = "Time before grace" tagline = ##f }
\score {
  <<
    \new Staff { c'1 | \time 3/4 \grace b8 c'2. | \tempo 4 = 80 \grace d'8 e'2. | }
    \new Staff { \clef bass c1 | c2. | c2. | }
  >>
  \layout { }
  \midi { }
}
