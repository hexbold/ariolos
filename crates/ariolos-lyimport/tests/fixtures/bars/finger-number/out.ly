\version "2.26.0"
\language "english"

\header {
  title = "Finger Numbers"
  tagline = ##f
}

melody.1 = { c''2\finger 2 d''2\finger 1 }

melody.2 = { e''4\finger 4 f''4^\finger 3 g''4\finger 5 a''4-\finger 2 }

melody.3 = { c''1 }

melody = { \clef treble \key c \major \time 4/4 \melody.1 | \melody.2 | \melody.3 | \bar "|." }

\score {
  \new Staff \with { midiInstrument = "oboe" } \melody
  \layout {}
  \midi {}
}
