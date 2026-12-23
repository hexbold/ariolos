\version "2.26.0"
\language "english"

\header {
  title = "Clarinet"
  tagline = ##f
}

cl.1 = { c''4 d''4 e''2 }

clarinet = { \clef treble \key c \major \time 4/4 \cl.1 | \bar "|." }

\score {
  \new Staff \with { instrumentName = "Clarinet" midiInstrument = "clarinet" } { \transposition bf \clarinet }
  \layout {}
  \midi {}
}
