\version "2.24.0"
\language "english"

\header {
  title = "Octave Entry Around Contexts"
  tagline = ##f
}

\score {
  <<
    \new Staff \new Voice = "upper" { e'4 f'4 g'4 a'4 | b'4 c''4 d''2 }
    \new Staff \repeat volta 2 { c4 d4 e4 f4 | g4 a4 b2 }
  >>
  \layout {}
  \midi {}
}
