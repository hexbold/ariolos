\version "2.26.0"
\language "english"

\header { title = "rtie" tagline = ##f }

mel.1 = { c''2 c''2\repeatTie }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
