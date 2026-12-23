\version "2.26.0"
\language "english"
\header { tagline = ##f }
mel.1 = { \ottava #1 c'''4 \ottava #1 d'''4 e'''4 f'''4 }
mel.2 = { \ottava #1 c'''2 d'''2 \ottava #0 }
mel = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | }
\score { \new Staff \with { midiInstrument = "violin" } \mel \layout {} \midi {} }
