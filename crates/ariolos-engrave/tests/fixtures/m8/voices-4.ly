\version "2.26.0"
\language "english"

\header { title = "poly4" tagline = ##f }

mel.1 = { << { g''2 a''2 } \\ { c''2 d''2 } \\ { e''2 f''2 } \\ { a'2 b'2 } >> }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
