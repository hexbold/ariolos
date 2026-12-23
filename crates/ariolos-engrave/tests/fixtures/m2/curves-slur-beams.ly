\version "2.26.0"
\language "english"

\header { title = "Slurs over Beams" tagline = ##f }

% Slurs over beamed groups: on the beam side (stem ends) and on the head side, sixteenth runs, a slur from a beamed group to a quarter, dotted rhythms, accidentals inside.

mel.1 = { g'8( a'8 b'8 c''8) d''8( c''8 b'8 a'8) }
mel.2 = { c''16( d''16 e''16 f''16 g''16 a''16 b''16 c'''16) c'''4 r4 }
mel.3 = { e'16( f'16 g'16 a'16) b'16( a'16 g'16 f'16) e'4 r4 }
mel.4 = { d''8( b'8 g'8 b'8) d''4 r4 }
mel.5 = { g'8.( a'16 b'8. c''16 d''2) }
mel.6 = { f'8( fs'8 g'8 gs'8 a'8 bf'8 b'8 c''8) }
mel.7 = { e''8( c''8 a'8 f'8 d'8 f'8 a'8 c''8) }
mel.8 = { b'16( c''16 d''16 e''16 f''8 d''8 b'4) r4 }
mel.9 = { c''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \mel.7 | \mel.8 | \mel.9 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
