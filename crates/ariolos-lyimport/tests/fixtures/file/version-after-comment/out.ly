\version "2.26.0"
\language "english"

% My piece
\header {
  title = "Strict"
  tagline = ##f
}

mel.1 = { c'1 }

mel = { \clef treble \key c \major \time 4/4 \mel.1 | }

\score {
  \new Staff \with { midiInstrument = "flute" } \mel
  \layout {}
  \midi {}
}
