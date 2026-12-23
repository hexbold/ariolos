\version "2.26.0"
\language "english"

\header { title = "ttext" tagline = ##f }

mel.1 = { c''1 }

mel = {
  \clef treble \key c \major \time 4/4 \tempo "Andante"
  \mel.1 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
