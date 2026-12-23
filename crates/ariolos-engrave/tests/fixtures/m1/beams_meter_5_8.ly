\version "2.26.0"
\language "english"

\header { title = "Beams in 5/8" tagline = ##f }

% Five eighths, one group.

mel.1 = { c'8 d'8 e'8 f'8 g'8 }

mel = {
  \clef treble \key c \major \time 5/8
  \mel.1 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
