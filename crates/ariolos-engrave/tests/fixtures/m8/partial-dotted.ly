\version "2.26.0"
\language "english"

\header { title = "partiald" tagline = ##f }

mel.0 = { c''4. }
mel.1 = { c''1 }

mel = {
  \clef treble \key c \major \time 4/4 \partial 4.
  \mel.0 | \mel.1 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
