\version "2.26.0"
\language "english"

\header { title = "Accidentals" tagline = ##f }

% Sharp, flat, then a natural that cancels the sharp's memory.

mel.1 = { cs'4 df'4 c'4 e'4 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
