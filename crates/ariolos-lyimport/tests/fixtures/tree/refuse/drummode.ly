\version "2.26.0"
\language "english"

\header { title = "Note Mode Bar" tagline = ##f }

dr.1 = { c'4 c'4 c'4 c'4 }

drumsPart = \drummode {
  \time 4/4
  \dr.1 | \bar "|."
}

\score {
  \new DrumStaff \with { instrumentName = "Drums" shortInstrumentName = "Dr." } \drumsPart
  \layout {}
  \midi {}
}
