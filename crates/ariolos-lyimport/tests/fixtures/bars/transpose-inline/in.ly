\version "2.26.0"
\language "english"

\header { title = "Up a Step" tagline = ##f }

theme = { c''4 d''4 e''4 f''4 | g''1 }

\score {
  \new Staff \with { midiInstrument = "trumpet" } {
    \clef treble \key d \major \time 4/4
    \transpose c d { \theme } | \bar "|."
  }
  \layout {}
  \midi {}
}
