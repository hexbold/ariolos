\version "2.26.0"
\language "english"

\header { title = "chords" tagline = ##f }

mel.1 = { <c' e' g'>4 <d' f' a'>2 <c' e' g' c''>4 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
