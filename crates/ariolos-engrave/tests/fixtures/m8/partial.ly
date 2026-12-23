\version "2.26.0"
\language "english"

\header { title = "partial" tagline = ##f }

mel.0 = { c''8 }
mel.1 = { c''2. }
mel.2 = { c''2. }

mel = {
  \clef treble \key c \major \time 3/4 \partial 8
  \mel.0 | \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
