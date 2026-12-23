\version "2.26.0"
\language "english"

\header {
  title = "Layout Only"
  tagline = ##f
}

mel.1 = { c''4\p d''4 e''2 }

mel.2 = { g''2\f e''2 }

mel.3 = { c''1 }

melody = { \clef treble \key c \major \time 4/4 \tempo 4 = 90 \mel.1 | \mel.2 | \mel.3 | \bar "|." }

\score {
  \new Staff \with { instrumentName = "Flute" midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
