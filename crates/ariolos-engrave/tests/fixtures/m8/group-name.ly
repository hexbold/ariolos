\version "2.26.0"
\language "english"

\header { title = "GroupName" tagline = ##f }

vn.1 = { c''1 }
vc.1 = { c1 }

vn.2 = { R1 }
vc.2 = { R1 }

vnPart = { \clef treble \key c \major \time 4/4 \vn.1 | \vn.2 | \bar "|." }
vcPart = { \clef bass \key c \major \time 4/4 \vc.1 | \vc.2 | \bar "|." }

\score {
  <<
    \new StaffGroup \with { instrumentName = "Strings" } <<
      \new Staff \with { instrumentName = "Violins" shortInstrumentName = "Vlns." midiInstrument = "violin" } \vnPart
      \new Staff \with { instrumentName = "Cellos" shortInstrumentName = "Vcs." midiInstrument = "cello" } \vcPart
    >>
  >>
  \layout {}
  \midi {}
}
