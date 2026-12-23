\version "2.26.0"
\language "english"

\header { title = "Beam Slopes" tagline = ##f }

% Beams follow the melodic direction; flat for repeated notes, leaps, far above and below the staff.

mel.1 = { c'8 d'8 e'8 f'8 g'8 a'8 b'8 c''8 }
mel.2 = { c''8 b'8 a'8 g'8 f'8 e'8 d'8 c'8 }
mel.3 = { c'8 g'8 c''8 g'8 c'8 g'8 c''8 g'8 }
mel.4 = { g'8 g'8 g'8 g'8 d''8 d''8 d''8 d''8 }
mel.5 = { e''8 f''8 g''8 a''8 b''8 c'''8 d'''8 e'''8 }
mel.6 = { a8 b8 c'8 d'8 e'8 f'8 g'8 a'8 }
mel.7 = { a'8 b'8 c''8 d''8 c''8 b'8 a'8 g'8 }
mel.8 = { c'16 g'16 e'16 g'16 c'16 g'16 e'16 g'16 c'16 g'16 e'16 g'16 c'16 g'16 e'16 g'16 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \mel.7 | \mel.8 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
