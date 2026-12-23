\version "2.26.0"
\language "english"

\header {
  title = "One Line"
  tagline = ##f
}

staffA.1 = { c'4 d'4 e'4 f'4 }

staffA.2 = { g'1 }

staffA = { \clef treble \key c \major \time 4/4 \staffA.1 | \staffA.2 | \bar "|." }

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \staffA
  \layout {}
  \midi {}
}
