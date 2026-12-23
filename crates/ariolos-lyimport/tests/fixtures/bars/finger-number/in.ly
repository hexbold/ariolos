\version "2.26.0"
\language "english"

\header { title = "Finger Numbers" tagline = ##f }

melody = {
  \clef treble \key c \major \time 4/4
  c''2\finger 2 d''2\finger 1 |
  e''4\finger 4 f''4^\finger 3 g''4\finger 5 a''4-\finger 2 |
  c''1 |
  \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "oboe" } \melody
  \layout {}
  \midi {}
}
