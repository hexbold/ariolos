\version "2.26.0"
\language "english"

\header { title = "Slurs over Leaps" tagline = ##f }

% Slurs whose notes leap: a high note inside a low slur, wide leaps between the ends, arpeggios up and down, octaves.

mel.1 = { c'8( c'''8 g'8 e''8~ e''4 f'4) }
mel.2 = { g'4( g''4) e''4( c'4) }
mel.3 = { c'8( e'8 g'8 c''8 e''8 g''8 c'''8 e'''8) }
mel.4 = { e'''8( c'''8 g''8 e''8 c''8 g'8 e'8 c'8) }
mel.5 = { a4( a''4) d''4( d'4) }
mel.6 = { f'4( a''4 g''4 c''4) }
mel.7 = { b'4( d'4 f'4 b'4) }
mel.8 = { e''2( e'2) }
mel.9 = { c''4( g'4 e''4 c'''4) }
mel.10 = { g''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \mel.7 | \mel.8 | \mel.9 | \mel.10 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
