\version "2.26.0"
\language "english"

\header { title = "Key Change Inside a Note" tagline = ##f }

globalPart = { \time 4/4 s2 \key g \major }
melody = { \clef treble c''1 | d''1 | }

\score {
  \new Staff \with { midiInstrument = "flute" } << \globalPart \melody >>
  \layout {}
  \midi {}
}
