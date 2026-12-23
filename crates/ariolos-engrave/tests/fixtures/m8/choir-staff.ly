\version "2.26.0"
\language "english"

\header { title = "Choir" tagline = ##f }

sop.1 = { c''1 }
alt.1 = { c''1 }

sop.2 = { R1 }
alt.2 = { R1 }

sopPart = { \clef treble \key c \major \time 4/4 \sop.1 | \sop.2 | \bar "|." }
altPart = { \clef treble \key c \major \time 4/4 \alt.1 | \alt.2 | \bar "|." }

\score {
  <<
    \new ChoirStaff <<
      \new Staff \with { instrumentName = "Soprano" shortInstrumentName = "S." midiInstrument = "choir aahs" } \sopPart
      \new Staff \with { instrumentName = "Alto" shortInstrumentName = "A." midiInstrument = "choir aahs" } \altPart
    >>
  >>
  \layout {}
  \midi {}
}
