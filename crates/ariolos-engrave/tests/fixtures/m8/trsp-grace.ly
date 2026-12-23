\version "2.26.0"
\language "english"
\header { tagline = ##f }
mel.1 = { \grace { c''16\startTrillSpan } \grace { d''16 } e''1\stopTrillSpan }
mel = { \clef treble \key c \major \time 4/4 \mel.1 | }
\score { \new Staff \with { midiInstrument = "violin" } \mel \layout {} \midi {} }
