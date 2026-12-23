% expect: ottava.level
\version "2.26.0"
\language "english"
\header { tagline = ##f }
mel.1 = { c'''1 }
mel = { \clef treble \key c \major \time 4/4 \ottava #-3 \mel.1 |  }
\score { \new Staff \with { midiInstrument = "violin" } \mel \layout {} \midi {} }
