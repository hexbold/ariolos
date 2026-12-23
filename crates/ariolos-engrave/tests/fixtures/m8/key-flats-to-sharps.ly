\version "2.26.0"
\language "english"

\header { title = "keyswap" tagline = ##f }

mel.1 = { c''1 }
mel.2 = { c''1 }
mel.3 = { c''1 }

mel = {
  \clef treble \key ef \major \time 4/4
  \mel.1 | \key a \major \mel.2 | \key c \major \mel.3 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
