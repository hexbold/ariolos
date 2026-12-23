\version "2.26.0"
\language "english"

\header { title = "ott" tagline = ##f }

mel.1 = { \ottava #1 c'''4 d'''4 \ottava #0 c''2 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
