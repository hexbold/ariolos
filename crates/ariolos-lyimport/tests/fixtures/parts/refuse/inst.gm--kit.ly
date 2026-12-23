\version "2.26.0"
\language "english"

\header {
  title = "Kit On Staff"
  tagline = ##f
}

pn.1 = { c'4 d'4 e'4 f'4 }
pn.2 = { g'1 }

piano = { \clef treble \key c \major \time 4/4 \pn.1 | \pn.2 | \bar "|." }

\score {
  \new Staff \with { midiInstrument = "drums" } \piano
  \layout {}
  \midi {}
}
