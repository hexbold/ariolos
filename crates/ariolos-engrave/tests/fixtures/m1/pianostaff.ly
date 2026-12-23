\version "2.26.0"
\language "english"

\header { title = "Piano Staff" tagline = ##f }

% Brace, shared bar lines, two clefs.

upper.1 = { c'4 d'4 e'4 f'4 }
lower.1 = { c4  e4  g4  c'4 }

upper.2 = { g'1 }
lower.2 = { c1 }

upper = {
  \clef treble \key c \major \time 4/4
  \upper.1 | \upper.2 | \bar "|."
}
lower = {
  \clef bass \key c \major \time 4/4
  \lower.1 | \lower.2 | \bar "|."
}

\score {
  \new PianoStaff \with { midiInstrument = "acoustic grand" } <<
    \new Staff \upper
    \new Staff \lower
  >>
  \layout {}
  \midi {}
}
