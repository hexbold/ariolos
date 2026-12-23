\version "2.26.0"
\language "english"
\header { title = "T" tagline = ##f }
\score {
  \new Staff <<
    \new Voice = "up" { \voiceOne \clef bass c'1 | d'1 | }
    \new Voice = "dn" { \voiceTwo \grace d8 e1 | d1 | }
  >>
  \layout { } \midi { }
}
