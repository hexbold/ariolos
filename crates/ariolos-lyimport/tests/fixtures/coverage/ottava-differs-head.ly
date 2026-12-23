% expect: ottava.differs
\version "2.26.0"
\language "english"
\header { tagline = ##f }
up.1 = { c'''1 }
low.1 = { c''1 }
upper = { \clef treble \key c \major \time 4/4 \ottava #1 \up.1 | }
lower = { \clef treble \key c \major \time 4/4 \ottava #-1 \low.1 | }
\score { \new Staff \with { midiInstrument = "violin" } << \new Voice \upper \new Voice \lower >> \layout {} \midi {} }
