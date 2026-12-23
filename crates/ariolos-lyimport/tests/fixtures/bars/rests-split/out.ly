\version "2.26.0"
\language "english"

\header {
  title = "Waiting"
  tagline = ##f
}

flute.1 = { R2.  }
pedal.1 = { c2.~ }

flute.2 = { R2. }
pedal.2 = { c2. }

flute.3 = { R2.   }
pedal.3 = { s2.\p }

flute.4 = { c''2. }
pedal.4 = { s2.   }

flute = { \clef treble \key c \major \time 3/4 \flute.1 | \flute.2 | \flute.3 | \flute.4 | }

pedal = { \clef bass \key c \major \time 3/4 \pedal.1 | \pedal.2 | \pedal.3 | \pedal.4 | }

\score {
  <<
    \new Staff \with { instrumentName = "Flute" shortInstrumentName = "Fl." midiInstrument = "flute" } \flute
    \new Staff \with { instrumentName = "Cello" shortInstrumentName = "Vc." midiInstrument = "cello" } \pedal
  >>
  \layout {}
  \midi {}
}
