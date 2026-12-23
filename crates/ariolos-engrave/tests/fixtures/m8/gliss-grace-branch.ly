\version "2.26.0"
\language "english"
\header { tagline = ##f }
mel.1 = { \grace { d'16\glissando e'16\glissando } fs'4 g'4\glissando \grace { a'16 } b'2 }
mel.2 = { << { c''2\glissando d''2 } \\ { f'2\glissando e'2 } >> }
mel = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | }
\score { \new Staff \with { midiInstrument = "violin" } \mel \layout {} \midi {} }
