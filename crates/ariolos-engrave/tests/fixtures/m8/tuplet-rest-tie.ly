\version "2.26.0"
\language "english"

\header { title = "tupr" tagline = ##f }

mel.1 = { \tuplet 3/2 { r8 c''8 d''8~ } \tuplet 3/2 { d''8 e''8 r8 } c''2 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
