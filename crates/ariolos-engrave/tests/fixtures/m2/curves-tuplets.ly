\version "2.26.0"
\language "english"

\header { title = "Tuplets" tagline = ##f }

% Simple tuplets: beamed eighth triplets (number only, on the beam side), unbeamed triplets and quarter triplets (bracket), quintuplets and sextuplets of sixteenths, tuplets with rests.

mel.1 = { \tuplet 3/2 { c''8 d''8 e''8 } \tuplet 3/2 { f''8 e''8 d''8 } \tuplet 3/2 { e'8 f'8 g'8 } \tuplet 3/2 { a'8 g'8 f'8 } }
mel.2 = { \tuplet 3/2 { c''4 d''4 e''4 } \tuplet 3/2 { f'4 g'4 a'4 } }
mel.3 = { \tuplet 3/2 { c''8 r8 e''8 } \tuplet 3/2 { r8 g'8 a'8 } \tuplet 3/2 { b'4 g'8 } \tuplet 3/2 { e'8 g'4 } }
mel.4 = { \tuplet 5/4 { c''16 d''16 e''16 f''16 g''16 } \tuplet 5/4 { g'16 f'16 e'16 d'16 c'16 } \tuplet 6/4 { c''16 d''16 e''16 f''16 g''16 a''16 } \tuplet 6/4 { a'16 g'16 f'16 e'16 d'16 c'16 } }
mel.5 = { \tuplet 3/2 { e''8 g''8 c'''8 } \tuplet 3/2 { c'8 g'8 e''8 } \tuplet 3/2 { a''8 e''8 c''8 } \tuplet 3/2 { g''8 b'8 d'8 } }
mel.6 = { \tuplet 3/2 { r4 c''4 d''4 } \tuplet 3/2 { e''4 r4 r4 } }
mel.7 = { \tuplet 3/2 { g'4 b'4 d''4 } \tuplet 3/2 { f''2 e''4 } }
mel.8 = { c''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \mel.7 | \mel.8 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
