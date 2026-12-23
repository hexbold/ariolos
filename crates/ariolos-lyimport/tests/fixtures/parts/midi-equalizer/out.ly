\version "2.26.0"
\language "english"

\header {
  title = "Name"
  tagline = ##f
}

mel.1 = { c''4 d''4 e''4 f''4 }

mel = { \clef treble \key c \major \time 4/4 \mel.1 | }

\score {
  \new Staff \with { instrumentName = "flute" midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
