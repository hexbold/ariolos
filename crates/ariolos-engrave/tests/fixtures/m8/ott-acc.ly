\version "2.26.0"
\language "english"
\header { tagline = ##f }
mel.1 = { \ottava #1 fs'''4 \ottava #0 fs'''4 \ottava #1 fs'''4 fs'''4 }
mel = { \clef treble \key c \major \time 4/4 \mel.1 | }
\score { \new Staff \with { midiInstrument = "violin" } \mel \layout {} \midi {} }
