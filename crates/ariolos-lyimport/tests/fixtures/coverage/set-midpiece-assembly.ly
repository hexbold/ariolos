% expect: set.midpiece
% what: instrumentName
\version "2.26.0"
\language "english"

\header { title = "ic" tagline = ##f }

mel.1 = { c''1 }
mel.2 = { c''1 }

mel = { \clef treble \key c \major \time 4/4 \mel.1 | \set Staff.instrumentName = "Flute" \mel.2 | \bar "|." }

\score {
  \new Staff \with { instrumentName = "Oboe" shortInstrumentName = "Ob." midiInstrument = "oboe" } \mel
  \layout {}
  \midi {}
}
