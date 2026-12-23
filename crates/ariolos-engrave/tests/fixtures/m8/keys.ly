\version "2.26.0"
\language "english"

\header { title = "keys" tagline = ##f }

mel.1 = { c''1 }
mel.2 = { c''1 }
mel.3 = { c''1 }
mel.4 = { c''1 }
mel.5 = { c''1 }
mel.6 = { c''1 }
mel.7 = { c''1 }
mel.8 = { c''1 }

mel = {
  \clef treble \key d \major \time 4/4
  \mel.1 | \key c \minor \mel.2 | \key d \dorian \mel.3 | \key e \phrygian \mel.4 | \key f \lydian \mel.5 | \key g \mixolydian \mel.6 | \key b \locrian \mel.7 | \key cs \major \mel.8 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
