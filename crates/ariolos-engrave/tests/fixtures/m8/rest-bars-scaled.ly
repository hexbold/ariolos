\version "2.26.0"
\language "english"

\header { title = "Rscaled" tagline = ##f }

mel.1 = { c''4 c''4 c''4 c''4 c''4 }
mel.2 = { R1*5/4 }

mel = {
  \clef treble \key c \major \time 5/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
