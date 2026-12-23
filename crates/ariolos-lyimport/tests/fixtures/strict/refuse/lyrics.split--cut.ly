\version "2.26.0"
\language "english"
\header { title = "T" tagline = ##f }
\score {
  <<
    \new Staff \new Voice = "v" { c''4 d''8( e'' f''2) | << { g''4( a'' b'' c''') } \\ { e''1 } >> | d''1 | }
    \new Lyrics \lyricsto "v" { one two three four five }
  >>
  \layout { } \midi { }
}
