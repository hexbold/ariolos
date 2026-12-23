% expect: ottava.differs
\version "2.26.0"
\language "english"
\header { tagline = ##f }
up.1 = { c'''1 \ottava #1 }
low.1 = { c''1 }
up.2 = { d'''1 }
low.2 = { \ottava #-1 d''1 }
upper = { \clef treble \key c \major \time 4/4  \up.1 | \up.2 | }
lower = { \clef treble \key c \major \time 4/4  \low.1 | \low.2 | }
\score { \new Staff \with { midiInstrument = "violin" } << \new Voice \upper \new Voice \lower >> \layout {} \midi {} }
