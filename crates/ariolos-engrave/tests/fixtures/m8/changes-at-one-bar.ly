\version "2.26.0"
\language "english"

\header { title = "Multi" tagline = ##f }

vn.1 = { c''1 }
vc.1 = { c1 }

vn.2 = { R2. }
vc.2 = { R2. }

vnPart = { \clef treble \key c \major \time 4/4 \vn.1 | \key g \major \time 3/4 \vn.2 | \bar "|." }
vcPart = { \clef bass \key c \major \time 4/4 \vc.1 | \key g \major \time 3/4 \vc.2 | \bar "|." }

\score {
  <<
    \new Staff \with { instrumentName = "Violin" shortInstrumentName = "Vl." midiInstrument = "violin" } \vnPart
    \new Staff \with { instrumentName = "Cello" shortInstrumentName = "Vc." midiInstrument = "cello" } \vcPart
  >>
  \layout {}
  \midi {}
}
