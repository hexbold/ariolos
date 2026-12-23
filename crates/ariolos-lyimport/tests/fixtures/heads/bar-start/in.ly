\version "2.26.0"
\language "english"

\header { title = "Changes at Bar Starts" tagline = ##f }

fl.1 = { d''2 a'2 }
vc.1 = { d2 a,2 }

fl.2 = { \key ef \major \time 3/4 ef''2. }
vc.2 = { \key ef \major ef2. \bar "||" }

fl.3 = { \clef bass bf2. }
vc.3 = { bf,2. }

fl = {
  \clef treble \key d \major \time 4/4
  \fl.1 | \fl.2 | \fl.3 | \bar "|."
}
vc = {
  \clef bass \key d \major \time 4/4
  \vc.1 | \vc.2 | \vc.3 | \bar "|."
}

\score {
  <<
    \new Staff \with { instrumentName = "Flute" shortInstrumentName = "Fl." midiInstrument = "flute" } \fl
    \new Staff \with { instrumentName = "Cello" shortInstrumentName = "Vc." midiInstrument = "cello" } \vc
  >>
  \layout {}
  \midi {}
}
