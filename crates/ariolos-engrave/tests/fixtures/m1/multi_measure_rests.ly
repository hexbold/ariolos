\version "2.26.0"
\language "english"

\header { title = "Whole-Bar Rests" tagline = ##f }

% Three bars of R1 (not compressed), then notes.

mel.1 = { R1 }
mel.2 = { R1 }
mel.3 = { R1 }
mel.4 = { c'4 d'4 e'4 f'4 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
