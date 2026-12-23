\version "2.26.0"
\language "english"

\header { title = "Two Meters" tagline = ##f }

fl.1 = { d''2. }
vc.1 = { d1 }

fl = {
  \clef treble \key d \major \time 3/4
  \fl.1 | \bar "|."
}
vc = {
  \clef bass \key d \major \time 4/4
  \vc.1 | \bar "|."
}

\score {
  <<
    \new Staff \with { instrumentName = "Flute" shortInstrumentName = "Fl." midiInstrument = "flute" } \fl
    \new Staff \with { instrumentName = "Cello" shortInstrumentName = "Vc." midiInstrument = "cello" } \vc
  >>
  \layout {}
  \midi {}
}
