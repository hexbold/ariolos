\version "2.26.0"
\language "english"

\header {
  title = "Repeat Unfold"
  tagline = ##f
}

mel.1 = { c''4 e''4 g''2 }

mel.2 = { c''4 e''4 g''2 }

mel.3 = { g''1 }

mel = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \mel.3 | \bar "|." }

\score {
  \new Staff \with { midiInstrument = "flute" } \mel
  \layout {}
  \midi {}
}
