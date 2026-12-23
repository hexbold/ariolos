\version "2.26.0"
\language "english"

\header { title = "Ties" tagline = ##f }

% A tie over the bar line.

mel.1 = { c'2 g'2~ }
mel.2 = { g'2 e'2 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
