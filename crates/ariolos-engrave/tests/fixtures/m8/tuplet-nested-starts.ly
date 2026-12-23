\version "2.26.0"
\language "english"
\header { title = "Nested tuplets – separate levels" tagline = ##f }

mel.1 = { \tuplet 3/2 { \tuplet 3/2 { c''8 d''8 e''8 } f''4 g''4 } c''2 }
mel.2 = { \tuplet 3/2 { c'4 \tuplet 3/2 { d'8 e'8 f'8 } g'4 } c'2 }
mel.3 = { \tuplet 2/3 { \tuplet 3/2 { c''8[ d''8 e''8 f''8] } } g''2 }
mel.4 = { \tuplet 3/2 { \tuplet 3/2 { \slashedGrace { a'16 } c''8 d''8 e''8 } f''4 g''4 } c''2 }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \mel.3 | \mel.4 | \bar "|." }
\score { \new Staff \with { midiInstrument = "violin" } \melody \layout {} \midi {} }
