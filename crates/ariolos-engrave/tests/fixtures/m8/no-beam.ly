\version "2.26.0"
\language "english"

\header { title = "nobeam" tagline = ##f }

mel.1 = { c''8 d''8\noBeam e''8 f''8 c''2 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
