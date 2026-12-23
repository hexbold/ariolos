\version "2.26.0"
\language "english"

\header { title = "Double Accidentals" tagline = ##f }

% Double sharp and double flat, then restating naturals.

mel.1 = { css'4 gff'4 c'4 g'4 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
