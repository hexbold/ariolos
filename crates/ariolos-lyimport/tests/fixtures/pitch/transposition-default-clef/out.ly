\version "2.26.0"
\language "english"

\header {
  title = "Guitar"
  tagline = ##f
}

gtr.1 = { e4 g4 b4 e'4 }

gtr.2 = { <e g b>1 }

guitar = { \clef "treble_8" \key c \major \time 4/4 \gtr.1 | \gtr.2 | \bar "|." }

\score {
  \new Staff \with { instrumentName = "Guitar" midiInstrument = "acoustic guitar (nylon)" } \guitar
  \layout {}
  \midi {}
}
