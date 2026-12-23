\version "2.26.0"
\language "english"

\header { title = "mrest" tagline = ##f }

mel.1 = { R1\fermata }
mel.2 = { r4\fermata r4^"tacet" r4\p r4 }
mel.3 = { R1^"solo" }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
