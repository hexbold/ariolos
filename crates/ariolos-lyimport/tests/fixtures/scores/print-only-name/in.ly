\version "2.26.0"
\language "english"
\header { title = "Printed Name" tagline = ##f }
music = { \time 4/4 c''4\p d''4 e''4 f''4 | g''1 | }
\score {
  \new Staff \with { instrumentName = "flute" } \music
  \layout { }
}
\score {
  \new Staff \music
  \midi { }
}
