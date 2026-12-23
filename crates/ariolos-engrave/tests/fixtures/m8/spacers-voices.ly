\version "2.26.0"
\language "english"

\header { title = "spacers" tagline = ##f }

mel.1 = { << { e''2 d''2 } \\ { c''4 b'4 s2 } >> }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
