\version "2.26.0"
\language "english"

\header { title = "Single Staff" tagline = ##f }

% Two plain bars on a treble staff.

mel.1 = { c'4 d'4 e'4 f'4 }
mel.2 = { g'4 a'4 b'4 c''4 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
