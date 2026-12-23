\version "2.26.0"
\language "english"
\header { title = "Compress barvar" tagline = ##f }
music.1 = { R1*4 }
music.2 = { c'1 }
music = { \compressEmptyMeasures \clef treble \key c \major \time 4/4 \music.1 | \music.2 | }
\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \music
  \layout { }
  \midi { }
}
