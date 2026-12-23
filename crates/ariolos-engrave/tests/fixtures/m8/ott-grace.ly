\version "2.26.0"
\language "english"
\header { tagline = ##f }
mel.1 = { \ottava #1 \grace { c'''16 } c'''1 \ottava #0 }
mel.2 = { \grace { c'''16 } \ottava #1 c'''1 \ottava #0 }
mel.3 = { \grace { c'''16 } \ottava #1 \grace { d'''16 } c'''1 \ottava #0 }
mel = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \mel.3 | }
\score { \new Staff \with { midiInstrument = "violin" } \mel \layout {} \midi {} }
