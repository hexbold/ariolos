\version "2.24.0"
\language "english"
\score {
  \new Staff <<
    \new Voice = "tune" { \time 4/4 e'4( f'4) g'2 | a'4 g'4( f'4) e'4 | }
    \new Lyrics \lyricsto "tune" { la -- bel now and then }
  >>
  \layout { }
  \midi { }
}
