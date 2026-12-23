\version "2.26.0"
\language "english"

\header {
  title = "Clarinet"
  tagline = ##f
}

cl.1 = { bf'4 c''4 d''2 }

clarinet = { \clef treble \key bf \major \time 4/4 \cl.1 | \bar "|." }

\score {
  \new Staff \with { instrumentName = "Clarinet" midiInstrument = "clarinet" } \clarinet
  \layout {}
  \midi {}
}
