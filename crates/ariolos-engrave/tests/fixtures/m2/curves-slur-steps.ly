\version "2.26.0"
\language "english"

\header { title = "Slurs over Steps" tagline = ##f }

% Slurs over stepwise lines: stems up (slur below), stems down (above), mixed stems (above), half notes, slurs that end where the next begins.

mel.1 = { e'4( f'4 g'4 a'4) }
mel.2 = { c''4( d''4 e''4 f''4) }
mel.3 = { g'4( a'4 b'4 c''4) }
mel.4 = { f''4( e''4 d''4 c''4) }
mel.5 = { a'4( g'4) f'4( e'4) }
mel.6 = { d''2( c''2) }
mel.7 = { g'2( a'4 b'4) }
mel.8 = { c''4( b'4 a'4 g'4) }
mel.9 = { e''4( d''4 c''4 b'4) }
mel.10 = { d'4( e'4 f'4 g'4) }
mel.11 = { a''4( g''4 f''4 e''4) }
mel.12 = { c''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \mel.7 | \mel.8 | \mel.9 | \mel.10 |
  \mel.11 | \mel.12 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
