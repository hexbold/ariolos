\version "2.26.0"
\language "english"
\header { tagline = ##f }
mel.1 = { c''1\startTrillSpan }
mel.2 = { d''1 }
mel.3 = { e''1\stopTrillSpan }
mel = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \mel.3 | }
\score { \new Staff \with { midiInstrument = "violin" } \mel \layout {} \midi {} }
