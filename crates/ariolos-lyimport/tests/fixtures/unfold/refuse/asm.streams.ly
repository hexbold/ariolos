\version "2.26.0"
\language "english"

\header { title = "Two Streams in One" tagline = ##f }

mel.1 = { c''1 }
gtr.1 = { <c e g>1 }

mel.2 = { d''1 }
gtr.2 = { <d f a>1 }

melody = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \gtr.2 | \bar "|."
}
guitar = {
  \clef treble \key c \major \time 4/4
  \gtr.1 | \mel.2 | \bar "|."
}

\score {
  <<
    \new Staff \with { instrumentName = "Voice" shortInstrumentName = "V." midiInstrument = "choir aahs" } \melody
    \new Staff \with { instrumentName = "Guitar" shortInstrumentName = "Gtr." midiInstrument = "acoustic guitar (nylon)" } \guitar
  >>
  \layout {}
  \midi {}
}
