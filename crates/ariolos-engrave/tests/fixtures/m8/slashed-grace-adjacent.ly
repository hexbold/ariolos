\version "2.26.0"
\language "english"
\header { title = "Adjacent grace commands" tagline = ##f }

mel.1 = { \acciaccatura { d''8 } \slashedGrace { e''8 } c''1 }
mel.2 = { \slashedGrace { d''8 } \acciaccatura { e''8 } c''1 }
mel.3 = { \acciaccatura { d''16 e''16 } \acciaccatura { f''16 g''16 } c''1 }
mel.4 = { \appoggiatura { d''8 } \slashedGrace { e''8 } c''1 }
mel.5 = { \acciaccatura { d''16 e''16 } c''1 }
mel.6 = { \grace { d''8 } \slashedGrace { e''8 } c''1 }
mel.7 = { \slashedGrace { d''8 } \slashedGrace { e''8 } c''1 }
mel.8 = { \grace { d''16 e''16 } \slashedGrace { f''16 g''16 } c''1 }
mel.9 = { \appoggiatura { d''16 e''16 } \slashedGrace { f''16 g''16 } c''1 }
mel.10 = { \slashedGrace { d''16 e''16 } \slashedGrace { f''16 g''16 } c''1 }
mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 |
  \mel.6 | \mel.7 | \mel.8 | \mel.9 | \mel.10 | \bar "|."
}
\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
