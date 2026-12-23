\version "2.24.0"
\language "english"
\score {
  \new Staff {
    \time 2/4
    \repeat volta 2 { e'4 g'4 | } \alternative { { a'2 | } { c''2 | } }
  }
  \layout { }
  \midi { }
}
