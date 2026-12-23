\version "2.26.0"
\language "english"

\header { title = "Alto and Tenor Clef" tagline = ##f }

% A C clef on the middle line, then on the fourth line.

mel.1 = { c'4 d'4 e'4 f'4 }
mel.2 = { c4 d4 e4 f4 }

mel = {
  \clef alto \key c \major \time 4/4
  \mel.1 | \clef tenor \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
