\version "2.26.0"
\language "english"

\header { title = "tupn" tagline = ##f }

mel.1 = { \tuplet 3/2 { c''4 \tuplet 3/2 { d''8 e''8 f''8 } g''4 } c''2 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
