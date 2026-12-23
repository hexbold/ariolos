\version "2.26.0"
\language "english"
\header { title = "Written beam across a tuplet" tagline = ##f }
mel.1 = { c''8[ \tuplet 3/2 { d''8 e''8 f''8 } g''8] c''2 }
mel = { \clef treble \key c \major \time 4/4 \mel.1 | }
\score { \new Staff \with { midiInstrument = "violin" } \mel \layout {} \midi {} }
