\version "2.26.0"
\language "english"

\header { title = "pickup" tagline = ##f }

mel.0 = { r4 }
mel.1 = { c''2. }

mel = {
  \clef treble \key c \major \time 3/4 \partial 4
  \mel.0 | \mel.1 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
