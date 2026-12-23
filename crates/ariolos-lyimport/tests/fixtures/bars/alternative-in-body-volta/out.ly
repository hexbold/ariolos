\version "2.26.0"
\language "english"

\header {
  title = "T"
  tagline = ##f
}

staffA.1 = { c'1 }

staffA.2 = { d'1 }

staffA.3 = { e'1 }

staffA.4 = { f'1 }

staffA.5 = { g'1 }

staffA = {
  \clef treble \key c \major \time 4/4
  \staffA.1 |
  \repeat volta 3 { \staffA.2 | } \alternative { { \staffA.3 | } { \staffA.4 | } }
  \staffA.5 |
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \staffA
  \layout {}
  \midi {}
}
