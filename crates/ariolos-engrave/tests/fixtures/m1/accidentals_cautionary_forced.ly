\version "2.26.0"
\language "english"

\header { title = "Cautionary and Forced Accidentals" tagline = ##f }

% The note f'? prints a parenthesised natural, f'! and d'! a plain one.

mel.1 = { e'4 fs'4 g'4 a'4 }
mel.2 = { g'4 f'?4 e'4 f'!4 }
mel.3 = { d'!4 e'4 c'2 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
