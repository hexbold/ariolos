\version "2.26.0"
\language "english"
\header { title = "T" tagline = ##f }
\score {
  \new Staff {
    c'1 |
    \repeat volta 3 {
      d'1 |
      \alternative { \volta 1,2 { e'1 | } \volta 3 { f'1 | } }
    }
    g'1 |
  }
  \layout { } \midi { }
}
