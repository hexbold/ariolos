\version "2.26.0"
\language "english"

\header { title = "text" tagline = ##f }

mel.1 = { c''4^"pizz." d''4 e''4_"arco" f''4 }
mel.2 = { c''2_\markup { \italic "dolce" } c''2 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
