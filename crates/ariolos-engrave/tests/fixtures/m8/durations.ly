\version "2.26.0"
\language "english"

\header { title = "dur" tagline = ##f }

mel.1 = { c''1 }
mel.2 = { c''2 c''4 c''8 c''16 c''32 c''64 c''128 c''128 }
mel.3 = { c''2. c''8. c''16 }
mel.4 = { c''2.. c''8 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
