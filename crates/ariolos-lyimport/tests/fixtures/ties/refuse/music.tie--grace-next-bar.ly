\version "2.26.0"
\language "english"

\header {
  title = "Case"
  tagline = ##f
}

fl.1 = { e'2 g'2~ }
fl.2 = { \acciaccatura g'8 a'1 }

flute = { \clef treble \key c \major \time 4/4 \fl.1 | \fl.2 | \bar "|." }

\score {
  \new Staff \with { midiInstrument = "flute" } \flute
  \layout {}
  \midi {}
}
