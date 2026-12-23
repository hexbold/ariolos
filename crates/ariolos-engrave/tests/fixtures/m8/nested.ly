\version "2.26.0"
\language "english"

\header { title = "Nested groups" tagline = ##f }

% Groups inside a group: a staff group of two winds and a choir staff of two strings, under one bracket.
fl.1 = { c'''1 }
ob.1 = { e''1 }
vn.1 = { g'1 }
vc.1 = { c1 }
fl.2 = { b''1 }
ob.2 = { d''1 }
vn.2 = { g'1 }
vc.2 = { g,1 }

flPart = { \clef treble \key c \major \time 4/4 \fl.1 | \fl.2 | \bar "|." }
obPart = { \clef treble \key c \major \time 4/4 \ob.1 | \ob.2 | \bar "|." }
vnPart = { \clef treble \key c \major \time 4/4 \vn.1 | \vn.2 | \bar "|." }
vcPart = { \clef bass \key c \major \time 4/4 \vc.1 | \vc.2 | \bar "|." }

\score {
  \new StaffGroup <<
    \new StaffGroup <<
      \new Staff \with { instrumentName = "Flute" shortInstrumentName = "Fl." midiInstrument = "flute" } \flPart
      \new Staff \with { instrumentName = "Oboe" shortInstrumentName = "Ob." midiInstrument = "oboe" } \obPart
    >>
    \new ChoirStaff <<
      \new Staff \with { instrumentName = "Violin" shortInstrumentName = "Vn." midiInstrument = "violin" } \vnPart
      \new Staff \with { instrumentName = "Cello" shortInstrumentName = "Vc." midiInstrument = "cello" } \vcPart
    >>
  >>
  \layout {}
  \midi {}
}
