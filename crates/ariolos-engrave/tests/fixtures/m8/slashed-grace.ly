\version "2.26.0"
\language "english"

\header { title = "sgr" tagline = ##f }

mel.1 = { \slashedGrace { d''8 } c''4 c''2. }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
