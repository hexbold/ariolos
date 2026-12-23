\version "2.26.0"
\language "english"

\header {
  title = "Stray Slur End"
  tagline = ##f
}

fl.1 = { c''4( d''4 e''4) f''4) }
fl.2 = { g''4 a''4) b''2 }

flute = { \clef treble \key c \major \time 4/4 \fl.1 | \fl.2 | \bar "|." }

\score {
  \new Staff \with { midiInstrument = "flute" } \flute
  \layout {}
  \midi {}
}
