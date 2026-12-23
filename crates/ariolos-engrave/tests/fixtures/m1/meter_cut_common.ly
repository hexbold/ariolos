\version "2.26.0"
\language "english"

\header { title = "Cut and Common Time" tagline = ##f }

% 2/2 prints the cut-time sign, 4/4 the common-time sign.

mel.1 = { c'2 d'2 }
mel.2 = { e'4 f'4 g'4 a'4 }

mel = {
  \clef treble \key c \major \time 2/2
  \mel.1 | \time 4/4 \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
