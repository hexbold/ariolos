\version "2.26.0"
\language "english"

\header { title = "acc" tagline = ##f }

mel.1 = { cs'4 css'4 bf'4 bff'4 }
mel.2 = { c'!4 c'?4 cs'4 cs'?4 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
