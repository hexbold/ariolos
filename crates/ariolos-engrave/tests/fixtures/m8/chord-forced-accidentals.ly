\version "2.26.0"
\language "english"

\header { title = "chf" tagline = ##f }

mel.1 = { <c'! e'? g'>2 <cs' e' gs'?>2 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
