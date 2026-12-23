\version "2.26.0"
\language "english"

\header { title = "hp" tagline = ##f }

mel.1 = { c''4\< d''4 e''4 f''4\! }
mel.2 = { g''4\> f''4 e''4 d''4\p }
mel.3 = { c''4\< d''4\f e''4\> f''4\pp }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
