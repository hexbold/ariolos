\version "2.26.0"
\language "english"

\header {
  title = "Room Kit"
  tagline = ##f
}

dr.1 = \drummode { bd4 sn4 bd4 sn4 }
dr.2 = \drummode { bd1 }

drumsPart = { \time 4/4 \dr.1 | \dr.2 | \bar "|." }

\score {
  \new DrumStaff \with { midiInstrument = "room kit" } \drumsPart
  \layout {}
  \midi {}
}
