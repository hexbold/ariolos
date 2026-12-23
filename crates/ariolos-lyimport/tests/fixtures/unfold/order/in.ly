\version "2.26.0"
\language "english"

\header { title = "Bars Out of Order" tagline = ##f }

mel.1 = { f'4 g'4 a'2 }
gtr.1 = { <f a c'>1 }

mel.2 = { g'2 f'2 }
gtr.2 = { <c e g>1 }

mel.3 = { c'1 }
gtr.3 = { <c e g>1 }

melody = {
  \clef treble \key f \major \time 4/4
  \mel.3 | \mel.1 | \mel.2 | \mel.1 | \mel.2 | \bar "|."
}
guitar = {
  \clef treble \key f \major \time 4/4
  \gtr.3 | \gtr.1 | \gtr.2 | \gtr.1 | \gtr.2 | \bar "|."
}

\score {
  <<
    \new Staff \with { instrumentName = "Voice" shortInstrumentName = "V." midiInstrument = "choir aahs" } \melody
    \new Staff \with { instrumentName = "Guitar" shortInstrumentName = "Gtr." midiInstrument = "acoustic guitar (nylon)" } \guitar
  >>
  \layout {}
  \midi {}
}
