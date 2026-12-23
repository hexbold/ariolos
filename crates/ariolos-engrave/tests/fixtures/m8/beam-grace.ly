\version "2.26.0"
\language "english"
\header { title = "Independent grace and main beams" tagline = ##f }
mel.1 = { \autoBeamOff c''8[ \grace { d''16[ e''16] f''16\noBeam g''16[ a''16] } d''8] e''4 \slashedGrace { f''16 g''16 } f''2 }
mel = { \clef treble \key c \major \time 4/4 \mel.1 | }
\score { \new Staff \with { midiInstrument = "violin" } \mel \layout {} \midi {} }
