\version "2.26.0"
\language "english"

\header { title = "poly3" tagline = ##f }

mel.1 = { << { g''2 a''2 } \\ { c''2 d''2 } \\ { e''4 f''4 e''2 } >> }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
