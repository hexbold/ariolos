\version "2.26.0"
\language "english"
\header { title = "T" tagline = ##f }
\score {
  \new Staff <<
    \new Voice = "up" { \voiceOne c''1 | \key g \major g''1 | g''1 | }
    \new Voice = "dn" { \voiceTwo e'1 | \grace f'8 e'1 | d'1 | }
  >>
  \layout { } \midi { }
}
