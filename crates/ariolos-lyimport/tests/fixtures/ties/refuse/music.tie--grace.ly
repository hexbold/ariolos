\version "2.26.0"
\language "english"

\header {
  title = "Tie Grace"
  tagline = ##f
}

fl.1 = { c'2~ \grace c'8 d'2 }
fl.2 = { <c' e'>2~ \grace e'8 <c' g'>2 }
fl.3 = { c'1 }

flute = { \clef treble \key c \major \time 4/4 \fl.1 | \fl.2 | \fl.3 | \bar "|." }

\score {
  \new Staff \with { midiInstrument = "flute" } \flute
  \layout {}
  \midi {}
}
