\version "2.26.0"
\language "english"

\header { title = "C Clef Positions" tagline = ##f }

% Alto clef (middle line C4) for three bars, then tenor clef (middle line A3).

mel.1 = { d4 e4 f4 g4 }
mel.2 = { a4 b4 c'4 d'4 }
mel.3 = { e'4 f'4 g'4 a'4 }
mel.4 = { b,4 c4 d4 e4 }
mel.5 = { f4 g4 a4 b4 }
mel.6 = { c'4 d'4 e'4 f'4 }

mel = {
  \clef alto \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \clef tenor \mel.4 | \mel.5 | \mel.6 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
