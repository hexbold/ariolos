\version "2.26.0"
\language "english"

\header { title = "Percussion clef" tagline = ##f }

% A drum staff whose assembly writes the percussion clef it already has.
dr.1 = \drummode { bd4 sn4 bd4 sn4 }
dr.2 = \drummode { bd4 hh4 sn4 hh4 }

drumsPart = { \clef percussion \time 4/4 \dr.1 | \dr.2 | \bar "|." }

\score {
  \new DrumStaff \with { instrumentName = "Drums" shortInstrumentName = "Dr." } \drumsPart
  \layout {}
  \midi {}
}
