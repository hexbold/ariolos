\version "2.26.0"
\language "english"

\header {
  title = "Implicit Score of Two Staves"
  tagline = ##f
}

up.1 = { e''2 d''2 }
lo.1 = { c'1       }

up.2 = { c''1 }
lo.2 = { c1   }

up = { \clef treble \key c \major \time 4/4 \up.1 | \up.2 | \bar "|." }

lo = { \clef bass \key c \major \time 4/4 \lo.1 | \lo.2 | \bar "|." }

\score {
  <<
    \new Staff \with { instrumentName = "Flute" shortInstrumentName = "Fl." midiInstrument = "flute" } \up
    \new Staff \with { instrumentName = "Cello" shortInstrumentName = "Vc." midiInstrument = "cello" } \lo
  >>
  \layout {}
  \midi {}
}
