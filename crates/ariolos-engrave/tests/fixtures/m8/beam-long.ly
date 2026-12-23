\version "2.26.0"
\language "english"
\header { title = "One written sixteenth beam" tagline = ##f }
mel.1 = { c''16[ d''16 e''16 f''16 g''16 a''16 b''16 c'''16] r2 }
mel = { \clef treble \key c \major \time 4/4 \mel.1 | }
\score { \new Staff \with { midiInstrument = "violin" } \mel \layout {} \midi {} }
