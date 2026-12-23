\version "2.26.0"
\language "english"

\header { title = "tchg" tagline = ##f }

mel.1 = { c''1 }
mel.2 = { c''1 }

mel = {
  \clef treble \key c \major \time 4/4 \tempo "Allegro" 4 = 120
  \mel.1 | \tempo "Adagio" 4 = 60 \mark \default \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
