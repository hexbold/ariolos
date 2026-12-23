\version "2.26.0"
\language "english"

\header {
  title = "End Bar in the Score"
  tagline = ##f
}

vlnI.1 = { g'1 }
vc.1   = { g,1 }

vlnI.2 = { d''1 }
vc.2   = { d1   }

vlnI = { \clef treble \key g \major \time 4/4 \vlnI.1 | \vlnI.2 | \bar "|." }

vc = { \clef bass \key g \major \time 4/4 \vc.1 | \vc.2 | \bar "|." }

\score {
  <<
    \new Staff \with { instrumentName = "Violin" shortInstrumentName = "Vln." midiInstrument = "violin" } \vlnI
    \new Staff \with { instrumentName = "Cello" shortInstrumentName = "Vc." midiInstrument = "cello" } \vc
  >>
  \layout {}
  \midi {}
}
