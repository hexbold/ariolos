\version "2.26.0"
\language "english"

\header {
  title = "Head Ties"
  tagline = ##f
}

vc.1 = { <c e g~>2 <d f g>2 }

vc.2 = { <c, c_~>1 }

vc.3 = { c1 }

cello = { \clef bass \key c \major \time 4/4 \vc.1 | \vc.2 | \vc.3 | \bar "|." }

\score {
  \new Staff \with { midiInstrument = "cello" } \cello
  \layout {}
  \midi {}
}
