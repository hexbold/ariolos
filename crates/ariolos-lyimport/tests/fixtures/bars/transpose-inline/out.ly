\version "2.26.0"
\language "english"

\header {
  title = "Up a Step"
  tagline = ##f
}

staffA.1 = { d''4 e''4 fs''4 g''4 }

staffA.2 = { a''1 }

staffA = { \clef treble \key d \major \time 4/4 \staffA.1 | \staffA.2 | \bar "|." }

\score {
  \new Staff \with { midiInstrument = "trumpet" } \staffA
  \layout {}
  \midi {}
}
