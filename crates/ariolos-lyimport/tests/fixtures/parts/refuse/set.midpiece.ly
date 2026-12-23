\version "2.26.0"
\language "english"

\header {
  title = "Instrument Change"
  tagline = ##f
}

mel.1 = { c''4 d''4 e''2 }

mel.2 = { \set Staff.midiInstrument = "violin" g''2 e''2 }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \bar "|." }

\score {
  \new Staff \with { instrumentName = "Flute" midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
