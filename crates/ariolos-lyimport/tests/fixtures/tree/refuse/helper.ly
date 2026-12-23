\version "2.26.0"
\language "english"

\header { title = "Assembly of Assemblies" tagline = ##f }

mel.1 = { c'1 }
mel.2 = { d'1 }

partA = {
  \clef treble \key c \major \time 4/4
  \mel.1 |
}
partB = {
  \mel.2 | \bar "|."
}
whole = { \partA \partB }

\score {
  \new Staff \with { midiInstrument = "flute" } \whole
  \layout {}
  \midi {}
}
