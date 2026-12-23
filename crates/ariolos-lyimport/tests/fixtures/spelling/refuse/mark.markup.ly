\version "2.26.0"
\language "english"

\header {
  title = "Boxed Mark"
  tagline = ##f
}

mel.1 = { c''4 d''4 e''2 }

mel.2 = { g''2 e''2 }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mark \markup { \box "A" } \mel.2 | \bar "|." }

\score {
  \new Staff \with { instrumentName = "Flute" midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
