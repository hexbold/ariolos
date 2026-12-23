\version "2.26.0"
\language "english"

\header { title = "poly2" tagline = ##f }

mel.1 = { << { e''4 f''4 g''2 } \\ { c''2 b'2 } >> }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
