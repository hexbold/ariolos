\version "2.26.0"
\language "english"

\header { title = "Drum Mode Assembly" tagline = ##f }

dr.1 = \drummode { bd4 sn4 bd4 sn4 }
dr.2 = \drummode { bd4 sn4 bd8 bd8 sn4 }
dr.3 = { r1 }

drumsPart = \drummode {
  \time 4/4
  \dr.1 | \dr.2 | \dr.3 | \bar "|."
}

\score {
  \new DrumStaff \with { instrumentName = "Drums" shortInstrumentName = "Dr." } \drumsPart
  \layout {}
  \midi {}
}
