\version "2.26.0"
\language "english"

\header { title = "tup68" tagline = ##f }

mel.1 = { \tuplet 2/3 { c''8 d''8 } c''4. }

mel = {
  \clef treble \key c \major \time 6/8
  \mel.1 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
