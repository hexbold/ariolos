\version "2.26.0"
\language "english"

\header { title = "Octave Clef Positions" tagline = ##f }

% treble_8 (middle line B3) for three bars, then bass_8 (middle line D2).

mel.1 = { c4 d4 e4 f4 }
mel.2 = { g4 a4 b4 c'4 }
mel.3 = { d'4 e'4 f'4 g'4 }
mel.4 = { e,,4 f,,4 g,,4 a,,4 }
mel.5 = { b,,4 c,4 d,4 e,4 }
mel.6 = { f,4 g,4 a,4 b,4 }

mel = {
  \clef "treble_8" \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \clef "bass_8" \mel.4 | \mel.5 | \mel.6 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
