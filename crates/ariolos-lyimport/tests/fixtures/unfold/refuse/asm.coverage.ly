\version "2.26.0"
\language "english"

\header { title = "Uneven Assemblies" tagline = ##f }

mel.1 = { c''1 }
gtr.1 = { <c e g>1 }

mel.2 = { d''1 }

mel.3 = { e''1 }
gtr.3 = { <c e g>1 }

melody = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \bar "|."
}
guitar = {
  \clef treble \key c \major \time 4/4
  \gtr.1 | \gtr.3 | \bar "|."
}

\score {
  <<
    \new Staff \with { instrumentName = "Voice" shortInstrumentName = "V." midiInstrument = "choir aahs" } \melody
    \new Staff \with { instrumentName = "Guitar" shortInstrumentName = "Gtr." midiInstrument = "acoustic guitar (nylon)" } \guitar
  >>
  \layout {}
  \midi {}
}
