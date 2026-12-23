\version "2.26.0"
\language "english"

\header { title = "Accidental Memory" tagline = ##f }

% Memory per octave and bar; a tied note across the bar line prints none.

mel.1 = { fs'8 f'8 a'4 fs''4 f'4 }
mel.2 = { f''4 d''4 fs'2~ }
mel.3 = { fs'4 f'4 e'4 f'4 }
mel.4 = { e'4 d'4 c'2 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
