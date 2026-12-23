\version "2.26.0"
\language "english"

\header { title = "Percent Repeat" tagline = ##f }

mel.1 = { c''4 e''4 g''2 }

mel = {
  \clef treble \key c \major \time 4/4
  \repeat percent 2 { \mel.1 | } \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "flute" } \mel
  \layout {}
  \midi {}
}
