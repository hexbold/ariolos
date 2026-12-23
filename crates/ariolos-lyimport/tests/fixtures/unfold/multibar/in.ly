\version "2.26.0"
\language "english"

\header { title = "Two Bars in One" tagline = ##f }

% bars 1-2
mel.1 = { c''4 d''4 e''4 f''4 g''1 }
gtr.1 = { R1*2 }

mel.3 = { c''1 }
gtr.3 = { <c e g>1 }

melody = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.3 | \bar "|."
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
