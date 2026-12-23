\version "2.26.0"
\language "english"

\header {
  title = "Time for the Drums"
  tagline = ##f
}

mel.1 =           { e''4 d''4 c''2    }
dr.1  = \drummode { bd4  sn4  bd4 sn4 }

mel.2 =           { c''1            }
dr.2  = \drummode { bd4 sn4 bd4 sn4 }

mel = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \bar "|." }

drumsPart = { \time 4/4 \dr.1 | \dr.2 | \bar "|." }

\score {
  <<
    \new Staff \with { instrumentName = "Flute" shortInstrumentName = "Fl." midiInstrument = "flute" } \mel
    \new DrumStaff \with { instrumentName = "Drums" shortInstrumentName = "Dr." } \drumsPart
  >>
  \layout {}
  \midi {}
}
