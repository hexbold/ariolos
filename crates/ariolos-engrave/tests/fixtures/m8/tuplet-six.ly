\version "2.26.0"
\language "english"
\header { title = "Long tuplets" tagline = ##f }

mel.1 = { \tuplet 6/4 { c''8 d''8 e''8 f''8 g''8 a''8 } c''2 }
mel.2 = { \tuplet 9/8 { c'8 d'8 e'8 f'8 g'8 a'8 b'8 c''8 d''8 } }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \bar "|." }
\score { \new Staff \with { midiInstrument = "violin" } \melody \layout {} \midi {} }
