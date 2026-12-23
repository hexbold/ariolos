\version "2.26.0"
\language "english"

\header { title = "Sixteenth Beams" tagline = ##f }

% Sixteen sixteenths in groups of four.

mel.1 = { c'16 d'16 e'16 f'16 g'16 a'16 b'16 c''16 d''16 e''16 f''16 g''16 a''16 b''16 c'''16 d'''16 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
