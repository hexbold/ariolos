\version "2.26.0"
\language "english"

\header { title = "Percussion clef" tagline = ##f }

% The percussion clef on a pitched staff, at the start and in the middle of a bar.
mel.1 = { c'4 d'4 e'4 f'4 }
mel.2 = { g'2 \clef treble g'2 }
mel.3 = { c''1 }

mel = {
  \clef percussion \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "marimba" } \mel
  \layout {}
  \midi {}
}
