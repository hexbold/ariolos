\version "2.26.0"
\language "english"

\header { title = "Bass Positions" tagline = ##f }

% Same ladder on the bass staff: the stem flips at the middle line (D3).

mel.1 = { f,,4 g,,4 a,,4 b,,4 }
mel.2 = { c,4 d,4 e,4 f,4 }
mel.3 = { g,4 a,4 b,4 c4 }
mel.4 = { d4 e4 f4 g4 }
mel.5 = { a4 b4 c'4 d'4 }
mel.6 = { e'4 f'4 g'4 a'4 }

mel = {
  \clef bass \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
