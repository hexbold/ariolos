\version "2.26.0"
\language "english"
\header { tagline = ##f }
mel.1 = { << { \ottava #1 c'''2 d'''2 \ottava #0 } \\ { \ottava #1 e''2 f''2 \ottava #0 } >> }
mel = { \clef treble \key c \major \time 4/4 \mel.1 | }
\score { \new Staff \with { midiInstrument = "violin" } \mel \layout {} \midi {} }
