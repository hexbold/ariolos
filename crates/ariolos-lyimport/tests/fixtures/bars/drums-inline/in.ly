\version "2.26.0"
\language "english"

\header { title = "Groove" tagline = ##f }

\score {
  \new DrumStaff \with { instrumentName = "Drums" shortInstrumentName = "Dr." } \drummode {
    \time 4/4
    bd4 sn4 bd4 sn4 | bd4 sn4 bd8 bd8 sn4 | \bar "|."
  }
  \layout {}
  \midi {}
}
