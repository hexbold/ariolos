\version "2.26.0"
\language "english"

\header { title = "Wrong Pickup" tagline = ##f }

pick = { g'8 a'8 b'8 }

mel.1 = { c''1 }

mel = {
  \clef treble \key c \major \time 4/4 \partial 4 \pick |
  \mel.1 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "flute" } \mel
  \layout {}
  \midi {}
}
