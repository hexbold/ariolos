\version "2.26.0"
\language "english"

\header {
  title = "Voice no staff"
  tagline = ##f
}

mel.1 = { c''4 d''4 e''2 }

mel.2 = { f''1 }

mel = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | }

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \new Voice = "v" \mel
  \layout {}
  \midi {}
}
