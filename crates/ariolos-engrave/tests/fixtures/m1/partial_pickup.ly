\version "2.26.0"
\language "english"

\header { title = "Pickup Bar" tagline = ##f }

% A quarter-note pickup (bar 0).

mel.0 = { g'4 }
mel.1 = { c''4 b'4 a'4 g'4 }
mel.2 = { f'4 e'4 d'4 c'4 }

mel = {
  \clef treble \key c \major \time 4/4 \partial 4
  \mel.0 | \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
