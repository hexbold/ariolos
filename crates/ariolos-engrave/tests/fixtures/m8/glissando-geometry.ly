\version "2.26.0"
\language "english"
\header { title = "Glissando direction and endpoints" tagline = ##f }
mel.1 = { c'4.\glissando fs'8 g'2\glissando }
mel.2 = { e''4\glissando b'4 c''4\glissando c''4 }
mel.3 = { d''1\glissando }
mel.4 = { f'1 }
mel = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \mel.3 | \mel.4 | \bar "|." }
\score { \new Staff \with { midiInstrument = "violin" } \mel \layout {} \midi {} }
