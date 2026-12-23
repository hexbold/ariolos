\version "2.26.0"
\language "english"
\header { title = "Independent written beams" tagline = ##f }
mel.1 = { << { c''8[ d''8 e''8 f''8] g''8 a''8 b''8 c'''8 } \\ { c'8 d'8[ e'8 f'8 g'8 a'8] b'8 c''8 } >> }
mel = { \clef treble \key c \major \time 4/4 \mel.1 | }
\score { \new Staff \with { midiInstrument = "violin" } \mel \layout {} \midi {} }
