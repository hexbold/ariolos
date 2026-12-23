\version "2.24.0"
\language "english"

\header {
  title = "Old File"
  subtitle = \markup { \center-column { \abs-fontsize #16 "Op. 3" \vspace #1 } }
}

mel.1 = { c''4 d''4 e''2 }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \bar "|." }

\score {
  \new Staff \with { instrumentName = "Flute" midiInstrument = "flute" } \melody
  \layout {}
}
