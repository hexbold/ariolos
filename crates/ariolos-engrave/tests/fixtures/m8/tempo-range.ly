\version "2.26.0"
\language "english"

\header { title = "trange" tagline = ##f }

mel.1 = { c''1 }

mel = {
  \clef treble \key c \major \time 4/4 \tempo 4 = 60-70
  \mel.1 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
