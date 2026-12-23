\version "2.26.0"
\language "english"

\header {
  title = "Drum Instrument"
  tagline = ##f
}

cym.1 = \drummode { cymc4 r4 cymc4 r4 }
cym.2 = \drummode { cymc2-> r2 }
kit.1 = \drummode { bd4 sn4 bd4 sn4 }
kit.2 = \drummode { bd4 sn4 bd2 }

cymbals = { \time 4/4 \cym.1 | \cym.2 | \bar "|." }

kit = { \time 4/4 \kit.1 | \kit.2 | \bar "|." }

\score {
  <<
    \new DrumStaff \with { instrumentName = "Cymbals" midiInstrument = "crash cymbals" } \cymbals
    \new DrumStaff \with { instrumentName = "Kit" midiInstrument = "drums" } \kit
  >>
  \layout {}
  \midi {}
}
