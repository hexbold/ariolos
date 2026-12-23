\version "2.26.0"
\language "english"

\header {
  title = "Beat"
  tagline = ##f
}

drumsPart.1 = \drummode { bd4 sn4 bd4 sn4 }

drumsPart.2 = \drummode { bd4 sn4 bd8 bd8 sn4 }

drumsPart = { \time 4/4 \drumsPart.1 | \drumsPart.2 | }

\score {
  \new DrumStaff \drumsPart
  \layout {}
  \midi {}
}
