\version "2.26.0"
\language "english"

\header { title = "Roman Labels" tagline = ##f }

mel.i = { c''2 d''2 }
gtr.i = { <c e g>1 }

mel.ii = { e''1 }
gtr.ii = { <g, b, d>1 }

melody = {
  \clef treble \key c \major \time 4/4
  \mel.i | \mel.ii | \bar "|."
}
guitar = {
  \clef treble \key c \major \time 4/4
  \gtr.i | \gtr.ii | \bar "|."
}

\score {
  <<
    \new Staff \with { instrumentName = "Voice" shortInstrumentName = "V." midiInstrument = "choir aahs" } \melody
    \new Staff \with { instrumentName = "Guitar" shortInstrumentName = "Gtr." midiInstrument = "acoustic guitar (nylon)" } \guitar
  >>
  \layout {}
  \midi {}
}
