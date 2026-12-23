\version "2.26.0"
\language "english"

\header {
  title = "T"
  tagline = ##f
}

mel.1  = { c''1 } % tonic, first statement
bass.1 = { c1   } % root

mel.2  = { d''1 }
bass.2 = { g,1  }

mel.3  = { c''1 }
bass.3 = { c1   }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \mel.3 | }

bassPart = { \clef bass \key c \major \time 4/4 \bass.1 | \bass.2 | \bass.3 | }

\score {
  <<
    \new Staff \with { midiInstrument = "flute" } \melody
    \new Staff \with { midiInstrument = "cello" } \bassPart
  >>
  \layout {}
  \midi {}
}
