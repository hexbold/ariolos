\version "2.24.0"
\language "english"

\header { title = "Octave Entry Around Contexts" tagline = ##f }

\score {
  <<
    \new Staff \relative c' \new Voice = "upper" { e4 f g a | b c d2 }
    \new Staff \relative c \repeat volta 2 { c4 d e f | g a b2 }
  >>
  \layout {}
  \midi {}
}
