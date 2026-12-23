\version "2.26.0"
\language "english"

\header {
  title = "Case"
  tagline = ##f
}

fl.1 = { << { c''2 d''2 } { e'2 f'2 } >> }
fl.2 = { g''1 }

flute = { \clef treble \key c \major \time 4/4 \fl.1 | \fl.2 | \bar "|." }

\score {
  \new Staff \with { midiInstrument = "flute" } \flute
  \layout {}
  \midi {}
}
