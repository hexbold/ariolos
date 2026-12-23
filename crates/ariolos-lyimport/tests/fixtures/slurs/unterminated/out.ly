\version "2.26.0"
\language "english"

\header {
  title = "Unterminated Slur"
  tagline = ##f
}

vc.1 = { c4( d4 e4 f4) }

vc.2 = { g4 a4 b4 c'4 }

vc.3 = { c'1 }

cello = { \clef bass \key c \major \time 4/4 \vc.1 | \vc.2 | \vc.3 | \bar "|." }

\score {
  \new Staff \with { midiInstrument = "cello" } \cello
  \layout {}
  \midi {}
}
