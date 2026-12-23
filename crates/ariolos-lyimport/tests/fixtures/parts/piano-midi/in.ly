\version "2.26.0"
\language "english"

\header {
  title = "Piano Instrument"
  tagline = ##f
}

rh.1 = { e''4 g''4 c'''2 }

lh.1 = { c4 g4 c'2 }

upper = { \clef treble \key c \major \time 4/4 \rh.1 | \bar "|." }

lower = { \clef bass \key c \major \time 4/4 \lh.1 | \bar "|." }

\score {
  \new PianoStaff <<
    \new Staff \with { instrumentName = "Harpsichord" shortInstrumentName = "Hpd." midiInstrument = "harpsichord" } \upper
    \new Staff \with { midiInstrument = "harpsichord" } \lower
  >>
  \layout {}
  \midi {}
}
