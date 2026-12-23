\version "2.26.0"
\language "english"
\header { title = "Slashed grace groups" tagline = ##f }

mel.1 = { \slashedGrace { ds''16 e''16 fs''16 } g''4 g''2. }
mel.2 = { << { c''1 } \\ { \slashedGrace { <c' e'>16 <d' f'>16 } <e' g'>1 } >> }
mel.3 = { \tuplet 3/2 { \slashedGrace { cs''8 } d''4 e''4 f''4 } g''2 }
mel.4 = { \slashedGrace { d''8( } c''4) c''2. }
mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \bar "|."
}
\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
