\version "2.26.0"
\language "english"

\header {
  title = "Default Instrument"
  tagline = ##f
}

mel.1 = { e''4 g''4 c'''2 }
rh.1  = { e'4  g'4  c''2  }
lh.1  = { c4   g4   c'2   }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \bar "|." }

upper = { \clef treble \key c \major \time 4/4 \rh.1 | \bar "|." }

lower = { \clef bass \key c \major \time 4/4 \lh.1 | \bar "|." }

\score {
  <<
    \new Staff \with { instrumentName = "Melody" shortInstrumentName = "Mel." midiInstrument = "acoustic grand" } \melody
    \new PianoStaff \with { instrumentName = "Piano" shortInstrumentName = "Pno." midiInstrument = "acoustic grand" } <<
      \new Staff \upper
      \new Staff \lower
    >>
  >>
  \layout {}
  \midi {}
}
