\version "2.26.0"
\language "english"

\header {
  title = "Printed Name"
  tagline = ##f
}

music.1 = { c''4\p d''4 e''4 f''4 }

music.2 = { g''1 }

music = { \clef treble \key c \major \time 4/4 \music.1 | \music.2 | }

\score {
  \new Staff \with { instrumentName = "flute" midiInstrument = "acoustic grand" } \music
  \layout {}
  \midi {}
}
