\version "2.26.0"
\language "english"

\header { title = "breathe-after-scripts" tagline = ##f }

mel.1 = { e''4\fermata \breathe f''4 g''4\prallmordent \breathe a''4 }
mel.2 = { c''16 d''16\upprall \breathe e''16 f''16 g''4\trill \caesura a''4 g''4 }
mel.3 = { c''2 b'2\fermata \breathe }
mel.4 = { c''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "flute" } \mel
  \layout {}
  \midi {}
}
