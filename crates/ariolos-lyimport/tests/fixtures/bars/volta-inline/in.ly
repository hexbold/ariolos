\version "2.26.0"
\language "english"
\header { title = "Volta three" tagline = ##f }
music = {
  \repeat volta 3 { c'1 | d'1 | }
  \alternative {
    \volta 1,2 { e'1 | }
    \volta 3 { f'1 | }
  }
  a'1 |
}
\score {
  \new Staff \music
  \layout { }
  \midi { }
}
