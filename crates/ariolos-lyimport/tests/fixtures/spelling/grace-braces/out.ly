\version "2.26.0"
\language "english"

\header {
  title = "Grace Notes"
  tagline = ##f
}

mel.1 = { \acciaccatura { d''8 } c''4 e''4 \appoggiatura { a''8 } g''2 }

mel.2 = { \grace { e''16 } d''2 c''2 }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \bar "|." }

\score {
  \new Staff \with { instrumentName = "Flute" midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
