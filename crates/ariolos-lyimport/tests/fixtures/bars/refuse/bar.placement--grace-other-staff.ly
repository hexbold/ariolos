\version "2.26.0"
\language "english"
\header { title = "Grace other staff" tagline = ##f }
\score {
  <<
    \new Staff { c'1 | \grace b8 c'2. | \grace d'8 e'2. | }
    \new Staff { \clef bass c1 | \time 3/4 c2. | c2. | }
  >>
  \layout { }
  \midi { }
}
