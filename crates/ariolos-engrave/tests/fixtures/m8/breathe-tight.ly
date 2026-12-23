\version "2.26.0"
\language "english"

\header { title = "breathetight" tagline = ##f }

mel.1 = { c''16 d''16 e''16 f''16 \breathe g''16 a''16 b''16 c'''16 e'16 f'16 g'16 a'16 \breathe b'16 a'16 g'16 f'16 \breathe }
mel.2 = { e'16 g'16 c''16 e''16 \caesura g''16 e''16 c''16 g'16 c''4 \breathe c''4 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "flute" } \mel
  \layout {}
  \midi {}
}
