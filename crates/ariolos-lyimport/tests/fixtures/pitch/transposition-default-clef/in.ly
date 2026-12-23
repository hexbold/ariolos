\version "2.26.0"
\language "english"

\header {
  title = "Guitar"
  tagline = ##f
}

gtr.1 = { e'4 g'4 b'4 e''4 }

gtr.2 = { <e' g' b'>1 }

guitar = { \time 4/4 \gtr.1 | \gtr.2 | \bar "|." }

\score {
  \new Staff \with { instrumentName = "Guitar" midiInstrument = "acoustic guitar (nylon)" } { \transposition c \guitar }
  \layout {}
  \midi {}
}
