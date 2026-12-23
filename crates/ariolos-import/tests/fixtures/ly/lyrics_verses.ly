\version "2.24.0"
\language "english"
\score {
  \new Staff <<
    \new Voice = "tune" { \time 3/4 g'4 a'4 b'4 | c''2. | }
    \new Lyrics \lyricsto "tune" { red green blue grey }
    \new Lyrics \lyricsto "tune" { north south east west }
  >>
  \layout { }
  \midi { }
}
