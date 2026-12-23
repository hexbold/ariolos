\version "2.26.0"
\language "english"

\header { title = "R2." tagline = ##f }

mel.1 = { c''2. }
mel.2 = { R2. }

mel = {
  \clef treble \key c \major \time 3/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
