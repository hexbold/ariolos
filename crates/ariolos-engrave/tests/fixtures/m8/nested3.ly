\version "2.26.0"
\language "english"
\header { title = "Three tuplet levels" tagline = ##f }

mel.1 = { \tuplet 3/2 { \tuplet 3/2 { \tuplet 3/2 { c''8 d''8 e''8 } f''4 g''4 } a''2 b''2 } }
mel.2 = { \tuplet 3/2 { \tuplet 3/2 { \tuplet 2/3 { c'8[ d'8 e'8 f'8 g'8 a'8] } } } c'2 }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \bar "|." }
\score { \new Staff \with { midiInstrument = "violin" } \melody \layout {} \midi {} }
