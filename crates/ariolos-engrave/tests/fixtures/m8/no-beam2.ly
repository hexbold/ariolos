\version "2.26.0"
\language "english"
\header { title = "Excluded eighth and sixteenth" tagline = ##f }
mel.1 = { c''16 d''16\noBeam e''16 f''16 g''8 a''8\noBeam b''8 c'''8 d''4 }
mel = { \clef treble \key c \major \time 4/4 \mel.1 | }
\score { \new Staff \with { midiInstrument = "violin" } \mel \layout {} \midi {} }
