\version "2.26.0"
\language "english"

% German note names: b is B flat, h is B.
\header {
  title = "German Names"
  tagline = ##f
}

mel.1 = { fs'4 bf'4 b'4 ef''4 }

mel.2 = { c''1 }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \bar "|." }

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
