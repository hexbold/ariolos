\version "2.26.0"
\language "english"

\header { title = "Waiting" tagline = ##f }

flute = {
  \clef treble \key c \major \time 3/4
  R2.*3 | c''2. |
}
pedal = {
  \clef bass \key c \major \time 3/4
  c2.~ | c2. | s2.*2\p |
}

\score {
  <<
    \new Staff \with { instrumentName = "Flute" shortInstrumentName = "Fl." midiInstrument = "flute" } \flute
    \new Staff \with { instrumentName = "Cello" shortInstrumentName = "Vc." midiInstrument = "cello" } \pedal
  >>
  \layout {}
  \midi {}
}
