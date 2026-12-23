\version "2.26.0"
\language "english"

\header { title = "Helper in a Bar" tagline = ##f }

faster = { \tempo 4 = 132 }

mel.1 = { c''4 d''4 e''4 f''4 }
mel.2 = { \faster g''4 f''4 e''4 d''4 }
mel.3 = { c''1 }

mel = {
  \clef treble \key c \major \time 4/4 \tempo 4 = 96
  \mel.1 | \mel.2 | \mel.3 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "flute" } \mel
  \layout {}
  \midi {}
}
