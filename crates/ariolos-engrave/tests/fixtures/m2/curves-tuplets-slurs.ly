\version "2.26.0"
\language "english"

\header { title = "Tuplets with Slurs" tagline = ##f }

% Tuplets under slurs and in voices: slurred triplets, a slur from a triplet to a quarter, triplets in two voices, tuplets in the bass clef.

up.1 = { \tuplet 3/2 { c''8( d''8 e''8) } \tuplet 3/2 { f''8( e''8 d''8) } c''2 }
up.2 = { \tuplet 3/2 { e'8( g'8 c''8 } e''4) \tuplet 3/2 { d''4( b'4 g'4) } }
up.3 = { << { \tuplet 3/2 { e''8 f''8 g''8 } a''4 \tuplet 3/2 { g''4 f''4 e''4 } } \\ { \tuplet 3/2 { c''8 b'8 a'8 } g'4 \tuplet 3/2 { e'4 f'4 g'4 } } >> }
up.4 = { \tuplet 5/4 { c''16( d''16 e''16 f''16 g''16) } a''4 \tuplet 6/4 { g''16( f''16 e''16 d''16 c''16 b'16) } c''4 }
up.5 = { c''1 }

low.1 = { \tuplet 3/2 { c8 e8 g8 } c'4 \tuplet 3/2 { g4 e4 c4 } }
low.2 = { \tuplet 3/2 { a,8( c8 e8) } a4 \tuplet 3/2 { e8 c8 a,8 } a,4 }
low.3 = { \tuplet 3/2 { f4 a4 c'4 } \tuplet 3/2 { e'8 r8 c'8 } a4 }
low.4 = { \tuplet 3/2 { g,8 b,8 d8 } g4 \tuplet 3/2 { d4 b,4 g,4 } }
low.5 = { c1 }

up = {
  \clef treble \key c \major \time 4/4
  \up.1 | \up.2 | \up.3 | \up.4 | \up.5 | \bar "|."
}
low = {
  \clef bass \key c \major \time 4/4
  \low.1 | \low.2 | \low.3 | \low.4 | \low.5 | \bar "|."
}

\score {
  \new PianoStaff <<
    \new Staff \with { midiInstrument = "acoustic grand" } \up
    \new Staff \with { midiInstrument = "acoustic grand" } \low
  >>
  \layout {}
  \midi {}
}
