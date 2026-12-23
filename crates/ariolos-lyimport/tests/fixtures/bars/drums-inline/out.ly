\version "2.26.0"
\language "english"

\header {
  title = "Groove"
  tagline = ##f
}

drumStaffA.1 = \drummode { bd4 sn4 bd4 sn4 }

drumStaffA.2 = \drummode { bd4 sn4 bd8 bd8 sn4 }

drumStaffA = { \time 4/4 \drumStaffA.1 | \drumStaffA.2 | \bar "|." }

\score {
  \new DrumStaff \with { instrumentName = "Drums" shortInstrumentName = "Dr." } \drumStaffA
  \layout {}
  \midi {}
}
