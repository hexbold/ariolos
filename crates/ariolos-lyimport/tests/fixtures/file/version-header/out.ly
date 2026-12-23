\version "2.26.0"
\language "english"

\header {
  title = "Old File"
  subtitle = "Op. 3"
  tagline = ##f
}

mel.1 = { c''4 d''4 e''2 }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \bar "|." }

\score {
  \new Staff \with { instrumentName = "Flute" midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
