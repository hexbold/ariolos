\version "2.26.0"
\language "english"

\header { title = "tup" tagline = ##f }

mel.1 = { \tuplet 3/2 { c''8 d''8 e''8 } \tuplet 3/2 { f''8 g''8 a''8 } \tuplet 5/4 { c''16 d''16 e''16 f''16 g''16 } c''4 }
mel.2 = { \tuplet 3/2 { c''4 d''4 e''4 } \tuplet 2/3 { c''8 d''8 } r8 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
