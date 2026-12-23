\version "2.26.0"
\language "english"

\header { title = "Beams and Rests" tagline = ##f }

% Eighth rests inside a run of eighths.

mel.1 = { c'8 d'8 r8 e'8 f'8 g'8 r8 a'8 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
