\version "2.26.0"
\language "english"
\header { title = "T" tagline = ##f }
\score {
  <<
    \new Staff { c'1 | \tuplet 3/2 { \grace b8 c'4 d' e' } c'4 | d'2. | }
    \new Staff { \clef bass c1 | \time 3/4 c2. | c2. | }
  >>
  \layout { } \midi { }
}
