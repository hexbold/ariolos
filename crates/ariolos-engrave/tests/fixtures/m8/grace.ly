\version "2.26.0"
\language "english"

\header { title = "grace" tagline = ##f }

mel.1 = { \grace { c''16 } d''4 \acciaccatura { d''8 } c''4 \appoggiatura { d''8 } c''4 \grace { c''16 d''16 } e''4 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
