\version "2.26.0"
\language "english"

\header {
  title = "Cross Heads"
  tagline = ##f
}

mel.1 = { \override NoteHead.style = #'cross c''4 d''4 e''2 }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \bar "|." }

\score {
  \new Staff \with { instrumentName = "Flute" midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
