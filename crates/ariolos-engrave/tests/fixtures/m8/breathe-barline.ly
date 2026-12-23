\version "2.26.0"
\language "english"

\header { title = "breathebar" tagline = ##f }

mel.1 = { c''4 d''4 e''4 f''4 \breathe }
mel.2 = { g''2 a'2 \breathe }
mel.3 = { c''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "flute" } \mel
  \layout {}
  \midi {}
}
