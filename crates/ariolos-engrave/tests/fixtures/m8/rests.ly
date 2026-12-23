\version "2.26.0"
\language "english"

\header { title = "rests" tagline = ##f }

mel.1 = { r4 r8 r16 r16 r2 }
mel.2 = { R1 }
mel.3 = { r2. r4 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
