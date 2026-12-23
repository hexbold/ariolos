\version "2.26.0"
\language "english"
\header { tagline = ##f }
mel.1 = { << { c''2\startTrillSpan d''2\stopTrillSpan } \\ { c'4_\startTrillSpan d'4 e'4 f'4\stopTrillSpan } >> }
mel = { \clef treble \key c \major \time 4/4 \mel.1 | }
\score { \new Staff \with { midiInstrument = "violin" } \mel \layout {} \midi {} }
