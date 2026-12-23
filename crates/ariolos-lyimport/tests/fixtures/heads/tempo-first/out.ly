\version "2.26.0"
\language "english"

\header {
  title = "Tempo in the First Stream"
  tagline = ##f
}

fl.1 = { c''1 }
vc.1 = { c1   }

fl.2 = { g'1 }
vc.2 = { g,1 }

fl = {
  \clef treble \key c \major \time 4/4 \tempo "Largo" 4 = 50
  \fl.1 | \tempo "Presto" 4 = 168 \mark \default \fl.2 | \bar "|."
}

vc = { \clef bass \key c \major \time 4/4 \vc.1 | \vc.2 | \bar "|." }

\score {
  <<
    \new Staff \with { instrumentName = "Flute" shortInstrumentName = "Fl." midiInstrument = "flute" } \fl
    \new Staff \with { instrumentName = "Cello" shortInstrumentName = "Vc." midiInstrument = "cello" } \vc
  >>
  \layout {}
  \midi {}
}
