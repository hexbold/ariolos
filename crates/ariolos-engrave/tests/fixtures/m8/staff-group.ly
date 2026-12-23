\version "2.26.0"
\language "english"

\header { title = "Groups" tagline = ##f }

fl.1 = { c''1 }
ob.1 = { c''1 }
vn.1 = { c''1 }
vc.1 = { c1 }

fl.2 = { R1 }
ob.2 = { R1 }
vn.2 = { R1 }
vc.2 = { R1 }

flPart = { \clef treble \key c \major \time 4/4 \fl.1 | \fl.2 | \bar "|." }
obPart = { \clef treble \key c \major \time 4/4 \ob.1 | \ob.2 | \bar "|." }
vnPart = { \clef treble \key c \major \time 4/4 \vn.1 | \vn.2 | \bar "|." }
vcPart = { \clef bass \key c \major \time 4/4 \vc.1 | \vc.2 | \bar "|." }

\score {
  <<
    \new StaffGroup <<
      \new Staff \with { instrumentName = "Flute" shortInstrumentName = "Fl." midiInstrument = "flute" } \flPart
      \new Staff \with { instrumentName = "Oboe" shortInstrumentName = "Ob." midiInstrument = "oboe" } \obPart
    >>
    \new StaffGroup <<
      \new Staff \with { instrumentName = "Violins" shortInstrumentName = "Vlns." midiInstrument = "violin" } \vnPart
      \new Staff \with { instrumentName = "Cellos" shortInstrumentName = "Vcs." midiInstrument = "cello" } \vcPart
    >>
  >>
  \layout {}
  \midi {}
}
