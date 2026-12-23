\version "2.26.0"
\language "english"
\header { title = "T" tagline = ##f }
\score {
  \new Staff {
    c'1 |
    \repeat volta 2 {
      d'1 |
      \alternative { { e'1 | } { f'1 | } }
    }
    g'1 |
  }
  \layout { } \midi { }
}
