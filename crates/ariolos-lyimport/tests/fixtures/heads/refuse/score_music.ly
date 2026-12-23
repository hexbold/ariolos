\version "2.26.0"
\language "english"

\header { title = "Two Assemblies on a Staff" tagline = ##f }

up.1 = { c'1 }
dn.1 = { d'1 }

partA = {
  \clef treble \key c \major \time 4/4
  \up.1 |
}
partB = {
  \clef treble \key c \major \time 4/4
  \dn.1 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "flute" } { \partA \partB }
  \layout {}
  \midi {}
}
