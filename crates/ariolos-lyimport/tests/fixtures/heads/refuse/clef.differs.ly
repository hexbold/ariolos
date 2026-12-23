\version "2.26.0"
\language "english"

\header { title = "Two Clefs" tagline = ##f }

mel.1 = { c'1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "cello" } { \clef bass \mel }
  \layout {}
  \midi {}
}
