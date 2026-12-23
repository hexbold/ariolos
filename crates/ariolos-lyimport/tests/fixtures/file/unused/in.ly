\version "2.26.0"
\language "english"

\header {
  title = "Unused Variables"
  tagline = ##f
}

mel.1 = { c''4 d''4 e''2 }
alt.1 = { g'1 }

mel.2 = { g''2 e''2 }
alt.2 = { c'1 }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \bar "|." }

oldWords = \lyricmode { la la }

altoPart = { \clef treble \key c \major \time 4/4 \alt.1 | \alt.2 | \bar "|." }

\score {
  \new Staff \with { instrumentName = "Flute" midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
