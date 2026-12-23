\version "2.26.0"
\language "english"
\header { tagline = ##f }
up.1 = { \ottava #1 c'''2 d'''2 \ottava #0 }
down.1 = { \ottava #-1 c,2 d,2 \ottava #0 }
up = { \clef treble \key c \major \time 4/4 \up.1 | }
down = { \clef bass \key c \major \time 4/4 \down.1 | }
\score { \new PianoStaff \with { midiInstrument = "acoustic grand" } << \new Staff \up \new Staff \down >> \layout {} \midi {} }
