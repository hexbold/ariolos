\version "2.26.0"
\language "english"
\header { title = "Compress" tagline = ##f }
music = {
  \compressEmptyMeasures
  R1*4 |
  c'1 |
}
\score {
  \new Staff \music
  \layout { }
  \midi { }
}
