\version "2.26.0"
\language "english"
\header { title = "Breathe" tagline = ##f }
music = {
  c''1 \breathe |
  d''2 e''2 \caesura
  f''1 |
  g''1 \grace a''8 |
  b''1
}
\score {
  \new Staff \music
  \layout { }
  \midi { }
}
