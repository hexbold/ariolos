\version "2.26.0"
\language "english"

\header { title = "mark" tagline = ##f }

mel.1 = { c''1 }
mel.2 = { c''1 }
mel.3 = { c''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mark \default \mel.2 | \mark \default \mel.3 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
