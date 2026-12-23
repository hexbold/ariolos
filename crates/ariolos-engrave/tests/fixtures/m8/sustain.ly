\version "2.26.0"
\language "english"

\header { title = "sus" tagline = ##f }

mel.1 = { c'4\sustainOn d'4 e'4\sustainOff\sustainOn f'4\sustainOff }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
