\version "2.26.0"
\language "english"

\header { title = "Beams with Many Levels" tagline = ##f }

% Thirty-second and sixty-fourth beams, mixed values in one group; three and four beams must clear the heads.

mel.1 = { c'32 d'32 e'32 f'32 g'32 a'32 b'32 c''32 c''32 b'32 a'32 g'32 f'32 e'32 d'32 c'32 c'32 d'32 e'32 f'32 g'32 a'32 b'32 c''32 c''32 b'32 a'32 g'32 f'32 e'32 d'32 c'32 }
mel.2 = { c'64 d'64 e'64 f'64 g'64 a'64 b'64 c''64 c''64 b'64 a'64 g'64 f'64 e'64 d'64 c'64 c'64 d'64 e'64 f'64 g'64 a'64 b'64 c''64 c''64 b'64 a'64 g'64 f'64 e'64 d'64 c'64 }
mel.3 = { c''8 e''16 g''16 c'''8 g''32 e''32 c''32 g'32 c''4 r4 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \time 2/4 \mel.2 | \time 4/4 \mel.3 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
