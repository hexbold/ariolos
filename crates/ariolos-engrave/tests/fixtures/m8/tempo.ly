\version "2.26.0"
\language "english"

\header { title = "tempo" tagline = ##f }

mel.1 = { c''1 }
mel.2 = { c''1 }

mel = {
  \clef treble \key c \major \time 4/4 \tempo "Andante" 4 = 72
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
